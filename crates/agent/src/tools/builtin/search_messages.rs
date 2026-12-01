use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use myrror_store::Store;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// 在聊天记录中检索。
pub struct SearchMessagesTool {
    store: Arc<Store>,
}

impl SearchMessagesTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize, JsonSchema)]
struct SearchMessagesArgs {
    #[schemars(description = "keyword", required)]
    query: String,

    #[serde(default = "search_args_default_limit")]
    #[schemars(
        description = "maximum number of results",
        default = "search_args_default_limit"
    )]
    limit: Option<u64>,
}

fn search_args_default_limit() -> Option<u64> {
    Some(10)
}

#[async_trait::async_trait]
impl Tool for SearchMessagesTool {
    fn name(&self) -> &str {
        "search_messages"
    }

    fn description(&self) -> &str {
        "Search local chat messages by keyword"
    }

    fn parameters(&self) -> Value {
        serde_json::json!(schemars::schema_for!(SearchMessagesArgs))
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: SearchMessagesArgs = parse_args(arguments)?;
        let hits = self
            .store
            .search_messages(&args.query, args.limit.unwrap_or(10) as usize)
            .await
            .map_err(AgentError::Store)?;
        serde_json::to_string(&hits).map_err(AgentError::Json)
    }
}
