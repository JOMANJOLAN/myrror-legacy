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
                r"Prefer one query that retrieves all fields needed for the current task, using joins or CTEs ",
                r"instead of repeated per-message or per-person lookups; do not dump unrelated data. ",
                r"Keep queries within result limits; if truncated, narrow the scope, aggregate or paginate ",
                r"with a stable order, and never assume a truncated result is complete. ",
                r"QQ records use qq_users/contacts/chats/members/messages; WeChat records use the corresponding wechat_* tables. ",
                r"All timestamps are Unix seconds; a null message timestamp means the source time is unknown. ",
                r"Join messages.sender_id to users.id and messages.chat_id to chats.id within the same platform. ",
                r"chats.owner_id identifies the user whose records were imported; compare sender_id to owner_id to identify their messages. ",
                r"Contact remarks belong to owner_id/user_id; group-specific member names are in members by chat_id/user_id. ",
                r"QQ uin is the display QQ number and uid is the native identifier; WeChat wechat_id is the display handle and wxid is the native identifier. ",
                r"content_json stores structured message content and media references. ",
                r"avatar is binary image data (BLOB); select avatar is not null or length(avatar), not the raw BLOB. ",
                r"QQ evidence uses chat_id and native msg_id; WeChat evidence uses chat_id and native server_id. ",
                r"Message tables have composite primary keys and no separate message UUID. ",
                r"Store these in qq_evidence and wechat_evidence separately; corresponding database fields are ",
                r"qq_evidence_json and wechat_evidence_json. Never exchange keys between platforms. ",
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
