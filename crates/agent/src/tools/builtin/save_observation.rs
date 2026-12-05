use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use myrror_common::chat::{QqMessageKey, WeChatMessageKey};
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
#[serde(deny_unknown_fields)]
struct SaveObservationArgs {
    #[schemars(description = "observation text", required)]
    text: String,

    #[serde(default)]
    #[schemars(description = "QQ evidence: chat_id and native msg_id")]
    qq_evidence: Vec<QqMessageKey>,

    #[serde(default)]
    #[schemars(description = "WeChat evidence: chat_id and native server_id")]
    wechat_evidence: Vec<WeChatMessageKey>,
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
            .save_observation(&args.text, &args.qq_evidence, &args.wechat_evidence)
            .await
            .map_err(AgentError::Store)?;
        serde_json::to_string(&observation).map_err(AgentError::Json)
    }

    fn requires_confirmation(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn evidence_fields_are_platform_specific_and_old_arguments_are_rejected() {
        let args: SaveObservationArgs = serde_json::from_value(json!({"text":"observation",
            "qq_evidence":[{"chat_id":"qq-chat","msg_id":"123"}],
            "wechat_evidence":[{"chat_id":"wx-chat","server_id":"123"}]
        }))
        .unwrap();
        assert_eq!(args.qq_evidence[0].msg_id, "123");
        assert_eq!(args.wechat_evidence[0].server_id, "123");
        assert!(
            serde_json::from_value::<SaveObservationArgs>(
                json!({"text":"observation","evidence":[]})
            )
            .is_err()
        );
        assert!(serde_json::from_value::<SaveObservationArgs>(json!({"text":"observation","qq_evidence":[{"chat_id":"qq-chat","server_id":"123"}]})).is_err());
    }
}
