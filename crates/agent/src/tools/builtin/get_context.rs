use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use myrror_common::MessageRef;
use myrror_store::Store;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// 取某条消息前后的上下文。
pub struct GetContextTool {
    store: Arc<Store>,
}

impl GetContextTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize, JsonSchema)]
struct GetContextArgs {
    #[schemars(description = "message reference (MessageRef)", required)]
    reference: MessageRef,

    #[serde(default = "context_args_default_before")]
    #[schemars(default = "context_args_default_before")]
    before: Option<u64>,

    #[serde(default = "context_args_default_after")]
    #[schemars(default = "context_args_default_after")]
    after: Option<u64>,
}

fn context_args_default_before() -> Option<u64> {
    Some(3)
}

fn context_args_default_after() -> Option<u64> {
    Some(3)
}

#[async_trait::async_trait]
impl Tool for GetContextTool {
    fn name(&self) -> &str {
        "get_context"
    }

    fn description(&self) -> &str {
        "Fetch surrounding messages for context"
    }

    fn parameters(&self) -> Value {
        serde_json::json!(schemars::schema_for!(GetContextArgs))
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: GetContextArgs = parse_args(arguments)?;
        let messages = self
            .store
            .get_context(
                &args.reference,
                args.before.unwrap_or(3) as usize,
                args.after.unwrap_or(3) as usize,
            )
            .await
            .map_err(AgentError::Store)?;
        serde_json::to_string(&messages).map_err(AgentError::Json)
    }
}
