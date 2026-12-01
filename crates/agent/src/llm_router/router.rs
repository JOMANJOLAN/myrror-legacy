//! 按模型 id 选择客户端。

use super::config::{ModelRegistry, Protocol};
use crate::{
    error::AgentError,
    llm::{ChatCompletionClient, ChatModel},
};
use std::sync::Arc;

/// 根据注册表构建模型客户端。
pub fn build_client(
    registry: &ModelRegistry,
    model_id: &str,
) -> Result<Arc<dyn ChatModel>, AgentError> {
    let config = registry
        .get(model_id)
        .ok_or_else(|| AgentError::Config(format!("model config not found: {model_id}")))?;

    match config.protocol {
        Protocol::ChatCompletions => Ok(Arc::new(ChatCompletionClient::new(config)?)),
    }
}
