//! 面向 Agent 的只读 SQL 入口，统一使用 SQLx 连接与执行。

use crate::{Store, StoreError, config::QueryConfig};
use futures::TryStreamExt;
use serde::Serialize;
use serde_json::Value;
use sqlx::{
    Arguments, AssertSqlSafe, Column, Either, Executor, Row, SqlSafeStr, Sqlite, SqliteConnection,
    Statement, Type, ValueRef,
    pool::PoolConnection,
    sqlite::{SqliteArguments, SqliteRow},
};
use std::time::{Duration, Instant};

/// 只有完成回调清理的连接才能归还池；错误、超时和取消均关闭连接。
struct QueryConnection {
    connection: PoolConnection<Sqlite>,

    reusable: bool,
}

impl Drop for QueryConnection {
    fn drop(&mut self) {
        if !self.reusable {
            tracing::debug!("closing query connection before reuse was enabled");

            self.connection.close_on_drop();
        }
    }
}

/// 查询结果使用列名与行数组，保留重名列和 SQLite 标量类型。
#[derive(Debug, Serialize)]
pub struct QueryResult {
    /// 按查询顺序排列的列名。
    pub columns: Vec<String>,

    /// 结果行，值的顺序与 columns 对应。
    pub rows: Vec<Vec<Value>>,

    /// 是否因行数或结果体积限制省略了后续行。
    pub truncated: bool,
}

/// 与迁移文件共用应用表结构，仅用于工具说明，不作为访问白名单。
pub fn query_schema() -> &'static str {
    include_str!("../../../migrations/0001_init.sql")
}

impl Store {
    /// 通过只读池执行 SQL。正常连接清理后复用，错误或取消时丢弃。
    pub async fn query_database(
        &self,
        sql: &str,
        parameters: &[Value],
    ) -> Result<QueryResult, StoreError> {
        let config = &self.query_config;

        if sql.len() > config.max_sql_bytes {
            return Err(StoreError::Data(format!(
                "SQL exceeds {} bytes",
                config.max_sql_bytes
            )));
        }

        if parameters.len() > config.max_parameters
            || serde_json::to_vec(parameters)
                .map_err(StoreError::Json)?
                .len()
                > config.max_parameter_bytes
        {
            return Err(StoreError::Data("query parameters exceed limits".into()));
        }

        let arguments = query_arguments(parameters)?;

        // 连接等待使用池预算；取得连接后单独计算执行预算。
        let started = Instant::now();

        tracing::debug!(
            sql_bytes = sql.len(),
            parameters = parameters.len(),
            pool_size = self.query_pool.size(),
            idle_connections = self.query_pool.num_idle(),
            "waiting for query connection"
        );

        let connection = self
            .query_pool
            .acquire()
            .await
            .map_err(StoreError::Sqlite)?;
        let budget = Duration::from_millis(config.budget_ms);
        let deadline = Instant::now() + budget;
        let max_vm_steps = config.max_vm_steps;

        tokio::time::timeout(budget, async {
            let mut lease = QueryConnection {
                connection,
                reusable: false,
            };
            tracing::debug!(
                wait_ms = started.elapsed().as_millis() as u64,
                pool_size = self.query_pool.size(),
                idle_connections = self.query_pool.num_idle(),
                "query connection acquired"
            );

            let mut vm_steps = 0_u64;

            lease
                .connection
                .lock_handle()
                .await
                .map_err(StoreError::Sqlite)?
                .set_progress_handler(1000, move || {
                    vm_steps += 1000;

                    // SQLx 的回调返回 true 表示继续，false 表示中断。
                    vm_steps < max_vm_steps && Instant::now() < deadline
                });

            let result = run_query(
                &mut lease.connection,
                sql,
                arguments,
                parameters.len(),
                config,
            )
            .await?;

            lease
                .connection
                .lock_handle()
                .await
                .map_err(StoreError::Sqlite)?
                .remove_progress_handler();

            lease.reusable = true;
            lease.connection.return_to_pool().await;

            tracing::debug!(
                elapsed_ms = started.elapsed().as_millis() as u64,
                rows = result.rows.len(),
                columns = result.columns.len(),
                truncated = result.truncated,
                "query completed and connection returned"
            );

            Ok(result)
        })
        .await
        .map_err(|_| {
            tracing::debug!(
                elapsed_ms = started.elapsed().as_millis() as u64,
                "query execution budget exceeded"
            );

            StoreError::Data("query execution budget exceeded".into())
        })?
    }
}

fn query_arguments(parameters: &[Value]) -> Result<SqliteArguments, StoreError> {
    let mut arguments = SqliteArguments::default();

    for value in parameters {
        let result =
            match value {
                Value::Null => arguments.add(Option::<i64>::None),
                Value::Bool(value) => arguments.add(*value),
                Value::Number(value) if value.is_i64() => arguments.add(
                    value
                        .as_i64()
                        .ok_or_else(|| StoreError::Data("invalid integer".into()))?,
                ),
                Value::Number(value) if value.is_f64() => arguments.add(
                    value
                        .as_f64()
                        .ok_or_else(|| StoreError::Data("invalid number".into()))?,
                ),
                Value::String(value) => arguments.add(value.clone()),
                _ => return Err(StoreError::Data(
                    "parameters must be null, booleans, signed 64-bit integers, real numbers or strings".into(),
                )),
            };

        result.map_err(|err| StoreError::Data(format!("invalid query parameter: {err}")))?;
    }

    Ok(arguments)
}

async fn run_query(
    connection: &mut SqliteConnection,
    sql: &str,
    arguments: SqliteArguments,
    parameter_count: usize,
    config: &QueryConfig,
) -> Result<QueryResult, StoreError> {
    // 动态 SQL 直接交给 SQLite 解析；AssertSqlSafe 是 SQLx 的类型标记，不执行校验。
    let statement = connection
        .prepare(AssertSqlSafe(sql).into_sql_str())
        .await
        .map_err(StoreError::Sqlite)?;

    if let Some(Either::Right(expected)) = statement.parameters()
        && expected != parameter_count
    {
        return Err(StoreError::Data(format!(
            "expected {expected} parameters, received {parameter_count}"
        )));
    }

    if statement.columns().is_empty() || statement.columns().len() > config.max_columns {
        return Err(StoreError::Data(format!(
            "queries must return between 1 and {} columns",
            config.max_columns
        )));
    }

    let mut result = QueryResult {
        columns: statement
            .columns()
            .iter()
            .map(|column| column.name().to_owned())
            .collect(),
        rows: Vec::new(),
        truncated: false,
    };

    if serde_json::to_vec(&result).map_err(StoreError::Json)?.len() > config.max_result_bytes {
        return Err(StoreError::Data(
            "query column names exceed result limit".into(),
        ));
    }

    let mut rows = sqlx::query_with::<Sqlite, _>(AssertSqlSafe(sql), arguments).fetch(connection);

    while let Some(row) = rows.try_next().await.map_err(StoreError::Sqlite)? {
        if result.rows.len() == config.max_rows {
            result.truncated = true;
            break;
        }

        let values = (0..result.columns.len())
            .map(|index| query_value(&row, index, config))
            .collect::<Result<Vec<_>, _>>()?;

        result.rows.push(values);

        if serde_json::to_vec(&result).map_err(StoreError::Json)?.len() > config.max_result_bytes {
            result.rows.pop();
            result.truncated = true;
            break;
        }
    }

    Ok(result)
}

fn query_value(row: &SqliteRow, index: usize, config: &QueryConfig) -> Result<Value, StoreError> {
    let raw = row.try_get_raw(index).map_err(StoreError::Sqlite)?;

    if raw.is_null() {
        return Ok(Value::Null);
    }

    match raw.type_info().as_ref() {
        info if info == &<i64 as Type<Sqlite>>::type_info()
            || info == &<bool as Type<Sqlite>>::type_info() =>
        {
            row.try_get::<i64, _>(index)
                .map(Value::from)
                .map_err(StoreError::Sqlite)
        }
        info if info == &<f64 as Type<Sqlite>>::type_info() => row
            .try_get::<f64, _>(index)
            .map(Value::from)
            .map_err(StoreError::Sqlite),
        info if info == &<str as Type<Sqlite>>::type_info() => {
            let value: &str = row.try_get(index).map_err(StoreError::Sqlite)?;

            if value.len() > config.max_result_bytes {
                return Err(StoreError::Data(
                    "query cell exceeds result size limit".into(),
                ));
            }

            Ok(Value::String(value.to_owned()))
        }
        _ => Err(StoreError::Data(
            "unsupported result type; select textual fields or explicitly cast values".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn file_queries_see_committed_writes_and_do_not_disable_business_writes() {
        let path = std::env::temp_dir().join(format!("myrror-query-{}.db", uuid::Uuid::new_v4()));
        let store = Store::open(&path).await.unwrap();

        store
            .save_profile_fact("Alice", "first", &[], &[])
            .await
            .unwrap();

        let result = store
            .query_database(
                "select fact from profile_facts where person_key = ?",
                &[json!("Alice")],
            )
            .await
            .unwrap();

        assert_eq!(result.rows, vec![vec![json!("first")]]);

        assert!(
            store
                .query_database("delete from profile_facts", &[])
                .await
                .is_err()
        );

        store
            .save_profile_fact("Alice", "second", &[], &[])
            .await
            .unwrap();

        let result = store
            .query_database("select count(*) from profile_facts", &[])
            .await
            .unwrap();

        assert_eq!(result.rows, vec![vec![json!(2)]]);

        store.query_pool.close().await;
        store.pool.close().await;
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn memory_stores_do_not_share_each_others_data() {
        let first = Store::in_memory().await.unwrap();
        let second = Store::in_memory().await.unwrap();
        first
            .save_observation("only first", &[], &[])
            .await
            .unwrap();

        let result = second
            .query_database("select count(*) from observations", &[])
            .await
            .unwrap();

        assert_eq!(result.rows, vec![vec![json!(0)]]);
    }

    #[test]
    fn schema_includes_only_current_material_and_application_tables() {
        let schema = query_schema();

        for table in [
            "qq_users",
            "qq_messages",
            "wechat_users",
            "wechat_messages",
            "profile_facts",
            "executions",
            "conversations",
            "conversation_events",
        ] {
            assert!(schema.contains(&format!("create table {table} (")));
        }

        for obsolete in [
            "chat_users",
            "chat_messages",
            "chat_imports",
            "chat_assets",
            "chat_message_sources",
        ] {
            assert!(!schema.contains(&format!("create table {obsolete} (")));
        }
    }

    #[tokio::test]
    async fn query_pool_reuses_connections_and_removes_progress_handlers() {
        let store = Store::in_memory().await.unwrap();

        for _ in 0..2 {
            let result = store.query_database("select 1", &[]).await.unwrap();

            assert_eq!(result.rows, vec![vec![json!(1)]]);
            assert_eq!(store.query_pool.size(), 1);
            assert_eq!(store.query_pool.num_idle(), 1);
        }

        let mut connection = store.query_pool.acquire().await.unwrap();
        let count: i64 = sqlx::query_scalar(concat!(
            "with recursive n(x) as (values(1) union all select x+1 from n ",
            "where x<100000) select sum(x) from n",
        ))
        .fetch_one(&mut *connection)
        .await
        .unwrap();

        assert_eq!(count, 5_000_050_000);

        let write = sqlx::query("delete from profile_facts")
            .execute(&mut *connection)
            .await;

        assert!(write.is_err());
    }

    #[tokio::test]
    async fn dropped_query_lease_discards_connection_with_active_handler() {
        let store = Store::in_memory().await.unwrap();
        let connection = store.query_pool.acquire().await.unwrap();
        let mut lease = QueryConnection {
            connection,
            reusable: false,
        };

        lease
            .connection
            .lock_handle()
            .await
            .unwrap()
            .set_progress_handler(1, || false);

        drop(lease);

        let result = store
            .query_database("select count(*) from observations", &[])
            .await
            .unwrap();

        assert_eq!(result.rows, vec![vec![json!(0)]]);
        assert!(store.query_pool.size() <= 4);
    }

    #[tokio::test]
    async fn query_error_does_not_poison_the_pool() {
        let store = Store::in_memory().await.unwrap();

        assert!(
            store
                .query_database("select missing_column from observations", &[])
                .await
                .is_err()
        );

        let result = store
            .query_database(
                "select 1.5, 7, 'text', null, true, false, cast(9 as int4)",
                &[],
            )
            .await
            .unwrap();

        assert_eq!(
            result.rows,
            vec![vec![
                json!(1.5),
                json!(7),
                json!("text"),
                Value::Null,
                json!(1),
                json!(0),
                json!(9)
            ]]
        );
        assert_eq!(store.query_pool.num_idle(), 1);
    }

    #[tokio::test]
    async fn query_pool_lends_four_connections_at_once() {
        let store = Store::in_memory().await.unwrap();
        let pool = &store.query_pool;

        let (mut first, mut second, mut third, mut fourth) = tokio::try_join!(
            pool.acquire(),
            pool.acquire(),
            pool.acquire(),
            pool.acquire(),
        )
        .unwrap();

        assert_eq!(pool.size(), 4);

        for connection in [&mut first, &mut second, &mut third, &mut fourth] {
            let value = sqlx::query_scalar::<_, i64>("select 1")
                .fetch_one(&mut **connection)
                .await
                .unwrap();

            assert_eq!(value, 1);
        }
    }
}
