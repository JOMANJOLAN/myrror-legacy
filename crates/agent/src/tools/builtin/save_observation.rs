use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use myrror_common::MessageRef;
use myrror_store::Store;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// 保存一条观察（需要人工确认）。
pub struct SaveObservationTool {
    store: Arc<Store>,
}

impl SaveObservationTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize, JsonSchema)]
struct SaveObservationArgs {
    #[schemars(description = "observation text", required)]
    text: String,

    #[serde(default)]
    #[schemars(
        description = "message references supporting the observation",
        required
    )]
    evidence: Vec<MessageRef>,
}

#[async_trait::async_trait]
impl Tool for SaveObservationTool {
    fn name(&self) -> &str {
        "save_observation"
    }

    fn description(&self) -> &str {
        "Save a revisable observation linked to source messages"
    }

    fn parameters(&self) -> Value {
        serde_json::json!(schemars::schema_for!(SaveObservationArgs))
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: SaveObservationArgs = parse_args(arguments)?;
        let observation = self
            .store
            .save_observation(&args.text, &args.evidence)
            .await
            .map_err(AgentError::Store)?;
        serde_json::to_string(&observation).map_err(AgentError::Json)
    }

    fn requires_confirmation(&self) -> bool {
        true
    }
}
