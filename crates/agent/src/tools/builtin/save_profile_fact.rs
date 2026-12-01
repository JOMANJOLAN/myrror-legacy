use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use myrror_common::MessageRef;
use myrror_store::Store;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// 保存一条人物档案事实（需要人工确认）。
pub struct SaveProfileFactTool {
    store: Arc<Store>,
}

impl SaveProfileFactTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize, JsonSchema)]
struct SaveProfileFactArgs {
    #[schemars(description = "session key or name", required)]
    person_key: String,

    #[schemars(description = "fact to record", required)]
    fact: String,

    #[serde(default)]
    #[schemars(description = "supporting evidence")]
    evidence: Vec<MessageRef>,
}

#[async_trait::async_trait]
impl Tool for SaveProfileFactTool {
    fn name(&self) -> &str {
        "save_profile_fact"
    }

    fn description(&self) -> &str {
        "Save a fact about a person to their profile"
    }

    fn parameters(&self) -> Value {
        serde_json::json!(schemars::schema_for!(SaveProfileFactArgs))
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: SaveProfileFactArgs = parse_args(arguments)?;
        let fact = self
            .store
            .save_profile_fact(&args.person_key, &args.fact, &args.evidence)
            .await
            .map_err(AgentError::Store)?;
        serde_json::to_string(&fact).map_err(AgentError::Json)
    }

    fn requires_confirmation(&self) -> bool {
        true
    }
}
