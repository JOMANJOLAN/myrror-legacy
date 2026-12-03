//! Store 本体与对话/执行的持久化。

use crate::{
    config::{JournalMode, QueryConfig, QueryPoolConfig, StoreConfig},
    error::StoreError,
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{path::Path, time::Duration};

/// SQLite 存储。
#[derive(Clone)]
pub struct Store {
    pub(crate) pool: SqlitePool,

    pub(crate) query_pool: SqlitePool,

    pub(crate) query_config: QueryConfig,
}

impl Store {
    /// 显式关闭共享连接池，并等待连接释放；克隆的 Store 也会停止接收查询。
    pub async fn close(&self) {
        self.query_pool.close().await;
        self.pool.close().await;
    }

    pub async fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_with_config(path, &StoreConfig::default(), &QueryConfig::default()).await
    }

    /// 显式路径优先；配置中的相对路径由应用层解析。
    pub async fn open_with_config(
        path: impl AsRef<Path>,
        config: &StoreConfig,
        query_config: &QueryConfig,
    ) -> Result<Self, StoreError> {
        config.validate()?;
        query_config.validate()?;

        let path = std::path::absolute(path.as_ref()).map_err(StoreError::Io)?;

        tracing::debug!(path = %path.display(), "opening store");

        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(match config.journal_mode {
                JournalMode::Wal => SqliteJournalMode::Wal,
                JournalMode::Delete => SqliteJournalMode::Delete,
            });
        let pool = SqlitePoolOptions::new()
            .max_connections(config.write_pool.max_connections)
            .connect_with(options)
            .await
            .map_err(StoreError::Sqlite)?;

        sqlx::migrate!("../../migrations")
            .run(&pool)
            .await
            .map_err(StoreError::Migrate)?;

        tracing::debug!(path = %path.display(), "store opened and migrated");
        tracing::debug!(path = %path.display(), "creating read-only query pool");

        let query_pool = query_pool(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(false)
                .read_only(true),
            &config.query_pool,
        );

        Ok(Self {
            pool,
            query_pool,
            query_config: query_config.clone(),
        })
    }

    pub async fn in_memory() -> Result<Self, StoreError> {
        Self::in_memory_with_config(&StoreConfig::default(), &QueryConfig::default()).await
    }

    pub async fn in_memory_with_config(
        config: &StoreConfig,
        query_config: &QueryConfig,
    ) -> Result<Self, StoreError> {
        config.validate()?;
        query_config.validate()?;

        tracing::debug!("opening in-memory store");

        let name = format!(
            "file:myrror-{}?mode=memory&cache=shared",
            uuid::Uuid::new_v4()
        );
        let options = SqliteConnectOptions::new()
            .filename(&name)
            .in_memory(true)
            .shared_cache(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .max_lifetime(None)
            .idle_timeout(None)
            .connect_with(options.clone())
            .await
            .map_err(StoreError::Sqlite)?;

        sqlx::migrate!("../../migrations")
            .run(&pool)
            .await
            .map_err(StoreError::Migrate)?;

        tracing::debug!("creating in-memory read-only query pool");

        let query_pool = query_pool(options, &config.query_pool);

        Ok(Self {
            pool,
            query_pool,
            query_config: query_config.clone(),
        })
    }

    pub fn query_config(&self) -> &QueryConfig {
        &self.query_config
    }

    /// 确保对话行存在。
    pub async fn ensure_conversation(&self, id: &str) -> Result<(), StoreError> {
        let now = chrono::Utc::now().timestamp();

        sqlx::query(
            "insert or ignore into conversations (id, created_at, updated_at) values (?, ?, ?)",
        )
        .bind(id)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(())
    }

    /// 追加已完成的事件；参数是 `(event_id, event_json)`。
    pub async fn append_conversation_events(
        &self,
        conversation_id: &str,
        events: &[(String, String)],
    ) -> Result<(), StoreError> {
        let now = chrono::Utc::now().timestamp();

        tracing::debug!(
            conversation_id,
            events = events.len(),
            "appending conversation events"
        );

        let mut tx = self.pool.begin().await.map_err(StoreError::Sqlite)?;

        for (id, json) in events {
            sqlx::query(
                "
                insert into conversation_events (id, conversation_id, event_json, created_at)
                values (?, ?, ?, ?)
                ",
            )
            .bind(id.as_str())
            .bind(conversation_id)
            .bind(json.as_str())
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(StoreError::Sqlite)?;
        }

        sqlx::query(
            "
            update conversations
            set updated_at = ?
            where id = ?
            ",
        )
        .bind(now)
        .bind(conversation_id)
        .execute(&mut *tx)
        .await
        .map_err(StoreError::Sqlite)?;

        tx.commit().await.map_err(StoreError::Sqlite)?;
        Ok(())
    }

    /// 读取某个对话的全部事件 JSON，按写入顺序。
    pub async fn load_conversation_events(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<String>, StoreError> {
        let rows = sqlx::query_as(
            "
            select event_json
            from conversation_events
            where conversation_id = ?
            order by created_at, rowid
            ",
        )
        .bind(conversation_id)
        .fetch_all(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(rows.into_iter().map(|(json,)| json).collect())
    }

    /// 保存（或覆盖）一次未完成的执行。
    pub async fn save_execution(
        &self,
        execution_id: &str,
        conversation_id: &str,
        status: &str,
        payload_json: &str,
    ) -> Result<(), StoreError> {
        let now = chrono::Utc::now().timestamp();

        tracing::debug!(execution_id, conversation_id, status, "saving execution");

        sqlx::query(
            "
            insert into executions (id, conversation_id, status, payload_json, created_at, updated_at)
            values (?, ?, ?, ?, ?, ?)
            on conflict(id) do update set
                status = excluded.status,
                payload_json = excluded.payload_json,
                updated_at = excluded.updated_at
            "
        )
        .bind(execution_id)
        .bind(conversation_id)
        .bind(status)
        .bind(payload_json)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(())
    }

    /// 读取一次未完成的执行：`(conversation_id, payload_json)`。
    pub async fn load_execution(
        &self,
        execution_id: &str,
    ) -> Result<Option<(String, String)>, StoreError> {
        let row = sqlx::query_as(
            "
            select conversation_id, payload_json
            from executions
            where id = ?
            ",
        )
        .bind(execution_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(row)
    }

    /// 读取某个对话最近一次待确认执行：`(execution_id, payload_json)`。
    pub async fn load_pending_execution(
        &self,
        conversation_id: &str,
    ) -> Result<Option<(String, String)>, StoreError> {
        let row = sqlx::query_as(
            "
            select id, payload_json
            from executions
            where conversation_id = ? and status = 'pending'
            order by updated_at desc
            limit 1
            ",
        )
        .bind(conversation_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(row)
    }

    /// 领取一次待确认执行：只在记录仍为 pending 时把它标记为 running。
    /// 返回是否领取成功，避免两个会话或重启后重复执行已批准的写入。
    pub async fn claim_pending_execution(&self, execution_id: &str) -> Result<bool, StoreError> {
        let now = chrono::Utc::now().timestamp();

        let result = sqlx::query(
            "
            update executions
            set status = 'running', updated_at = ?
            where id = ? and status = 'pending'
            ",
        )
        .bind(now)
        .bind(execution_id)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(result.rows_affected() == 1)
    }

    /// 删除一次执行。
    pub async fn delete_execution(&self, execution_id: &str) -> Result<(), StoreError> {
        tracing::debug!(execution_id, "deleting execution");

        sqlx::query("delete from executions where id = ?")
            .bind(execution_id)
            .execute(&self.pool)
            .await
            .map_err(StoreError::Sqlite)?;

        Ok(())
    }
}

/// Agent 查询池独立于业务池，统一管理只读权限、复用和等待预算。
fn query_pool(options: SqliteConnectOptions, config: &QueryPoolConfig) -> SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(config.max_connections)
        .max_lifetime(config.max_lifetime_ms.map(Duration::from_millis))
        .idle_timeout(config.idle_timeout_ms.map(Duration::from_millis))
        .acquire_timeout(Duration::from_millis(config.acquire_timeout_ms))
        .connect_lazy_with(
            options
                .pragma("query_only", "on")
                .busy_timeout(Duration::from_millis(config.busy_timeout_ms)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn conversation_events_round_trip() {
        let store = Store::in_memory().await.unwrap();
        store.ensure_conversation("c1").await.unwrap();
        store
            .append_conversation_events(
                "c1",
                &[
                    ("e1".into(), r#"{"id":"e1"}"#.into()),
                    ("e2".into(), r#"{"id":"e2"}"#.into()),
                ],
            )
            .await
            .unwrap();

        let events = store.load_conversation_events("c1").await.unwrap();
        assert_eq!(events.len(), 2);
    }

    #[tokio::test]
    async fn execution_round_trip() {
        let store = Store::in_memory().await.unwrap();
        store
            .save_execution("x1", "c1", "pending", r#"{"step":1}"#)
            .await
            .unwrap();

        let loaded = store.load_execution("x1").await.unwrap().unwrap();
        assert_eq!(loaded.0, "c1");
        assert_eq!(loaded.1, r#"{"step":1}"#);

        store.delete_execution("x1").await.unwrap();
        assert!(store.load_execution("x1").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn claiming_pending_execution_prevents_restore() {
        let store = Store::in_memory().await.unwrap();
        store
            .save_execution("x2", "c1", "pending", r#"{"step":1}"#)
            .await
            .unwrap();

        assert!(store.claim_pending_execution("x2").await.unwrap());
        assert!(!store.claim_pending_execution("x2").await.unwrap());
        assert!(store.load_pending_execution("c1").await.unwrap().is_none());
        assert!(store.load_execution("x2").await.unwrap().is_some());
    }
}
