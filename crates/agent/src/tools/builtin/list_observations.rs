use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use myrror_store::Store;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// 列出最近的观察。
pub struct ListObservationsTool {
    store: Arc<Store>,
}

impl ListObservationsTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize, JsonSchema)]
struct ListObservationsArgs {
    #[serde(default = "list_observations_default_limit")]
    #[schemars(default = "list_observations_default_limit")]
    limit: Option<u64>,
}

fn list_observations_default_limit() -> Option<u64> {
    Some(10)
}

#[async_trait::async_trait]
impl Tool for ListObservationsTool {
    fn name(&self) -> &str {
        "list_observations"
    }

    fn description(&self) -> &str {
        "List recent observations"
    }

    fn parameters(&self) -> Value {
        serde_json::json!(schemars::schema_for!(ListObservationsArgs))
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: ListObservationsArgs = parse_args(arguments)?;
        let observations = self
            .store
            .list_observations(args.limit.unwrap_or(10) as usize)
            .await
            .map_err(AgentError::Store)?;
        serde_json::to_string(&observations).map_err(AgentError::Json)
    }
}
