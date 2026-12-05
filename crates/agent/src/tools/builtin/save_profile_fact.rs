use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use myrror_common::chat::{QqMessageKey, WeChatMessageKey};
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
#[serde(deny_unknown_fields)]
struct SaveProfileFactArgs {
    #[schemars(description = "session key or name", required)]
    person_key: String,

    #[schemars(description = "fact to record", required)]
    fact: String,

    #[serde(default)]
    #[schemars(description = "QQ evidence: chat_id and native msg_id")]
    qq_evidence: Vec<QqMessageKey>,

    #[serde(default)]
    #[schemars(description = "WeChat evidence: chat_id and native server_id")]
    wechat_evidence: Vec<WeChatMessageKey>,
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
            .save_profile_fact(
                &args.person_key,
                &args.fact,
                &args.qq_evidence,
                &args.wechat_evidence,
            )
            .await
            .map_err(AgentError::Store)?;
        serde_json::to_string(&fact).map_err(AgentError::Json)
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
        let args: SaveProfileFactArgs =
            serde_json::from_value(json!({"person_key":"person","fact":"fact",
                "qq_evidence":[{"chat_id":"qq-chat","msg_id":"123"}],
                "wechat_evidence":[{"chat_id":"wx-chat","server_id":"123"}]
            }))
            .unwrap();
        assert_eq!(args.qq_evidence[0].msg_id, "123");
        assert_eq!(args.wechat_evidence[0].server_id, "123");
        assert!(
            serde_json::from_value::<SaveProfileFactArgs>(
                json!({"person_key":"person","fact":"fact","evidence":[]})
            )
            .is_err()
        );
        assert!(serde_json::from_value::<SaveProfileFactArgs>(json!({"person_key":"person","fact":"fact","qq_evidence":[{"chat_id":"qq-chat","server_id":"123"}]})).is_err());
    }
}
