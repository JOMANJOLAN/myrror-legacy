//! 统一的只读 SQL 查询工具。

use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::Tool};
use myrror_store::{Store, query::query_schema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// 让模型按应用表结构组织查询，修改仍通过业务工具完成。
pub struct QueryDatabaseTool {
    store: Arc<Store>,

    description: String,
}

impl QueryDatabaseTool {
    /// 创建查询工具，并缓存应用表结构说明。
    pub fn new(store: Arc<Store>) -> Self {
        let limits = store.query_config();
        let description = format!(
            concat!(
                r"Run one read-only SQLite query over local Myrror materials. ",
                r"SQL is executed as supplied through a read-only connection, without application policy checks. ",
                r"Use ? placeholders with scalar parameters. ",
                r"Return columns, rows and truncated; at most {rows} rows, {bytes} JSON bytes. ",
                r"Execution budget: {steps} VM instructions and {ms} ms, after pool acquisition. ",
                r"At most {parameters} parameters and {columns} columns, SQL at most {sql_bytes} bytes. ",
                r"Use filters and aggregations when results are truncated. ",
                r"Timestamps are Unix seconds; WeChat is_sender != 0 identifies the user. ",
                r"QQ self_uid/self_uin are in qq_chats; join messages using chat_key. ",
                r"QQ content_json contains exported JSON; evidence_json contains MessageRef arrays. ",
                r#"MessageRef: {{"WeChat":{{"talker_id":"...","server_id":123}}}} "#,
                r#"or {{"Qq":{{"chat_key":"...","msg_id":"..."}}}}. "#,
                r"Available table definitions: {}",
            ),
            query_schema(),
            rows = limits.max_rows,
            bytes = limits.max_result_bytes,
            steps = limits.max_vm_steps,
            ms = limits.budget_ms,
            parameters = limits.max_parameters,
            columns = limits.max_columns,
            sql_bytes = limits.max_sql_bytes,
        );

        Self { store, description }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct QueryDatabaseArgs {
    /// SQLite SQL to execute through the read-only query pool.
    sql: String,

    /// Positional scalar values for ? placeholders.
    #[serde(default)]
    parameters: Vec<Value>,
}

#[async_trait::async_trait]
impl Tool for QueryDatabaseTool {
    fn name(&self) -> &str {
        "query_database"
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn parameters(&self) -> Value {
        serde_json::json!(schemars::schema_for!(QueryDatabaseArgs))
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: QueryDatabaseArgs = parse_args(arguments)?;

        let result = self
            .store
            .query_database(&args.sql, &args.parameters)
            .await
            .map_err(AgentError::Store)?;

        serde_json::to_string(&result).map_err(AgentError::Json)
    }
}
