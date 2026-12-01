use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use myrror_store::Store;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// 列出人物档案。
pub struct ListProfileFactsTool {
    store: Arc<Store>,
}

impl ListProfileFactsTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize, JsonSchema)]
struct ListProfileFactsArgs {
    #[serde(default)]
    #[schemars(description = "person key; omit to list all")]
    person_key: Option<String>,

    #[serde(default)]
    #[schemars(default = "list_profile_facts_default_limit")]
    limit: Option<u64>,
}

fn list_profile_facts_default_limit() -> Option<u64> {
    Some(20)
}

#[async_trait::async_trait]
impl Tool for ListProfileFactsTool {
    fn name(&self) -> &str {
        "list_profile_facts"
    }

    fn description(&self) -> &str {
        "List facts recorded in person profiles"
    }

    fn parameters(&self) -> Value {
        serde_json::json!(schemars::schema_for!(ListProfileFactsArgs))
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: ListProfileFactsArgs = parse_args(arguments)?;
        let facts = self
            .store
            .list_profile_facts(
                args.person_key.as_deref(),
                args.limit.unwrap_or(20) as usize,
            )
            .await
            .map_err(AgentError::Store)?;
        serde_json::to_string(&facts).map_err(AgentError::Json)
    }
}
