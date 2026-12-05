//! 模型接口。业务使用中性类型，具体供应商由适配器完成协议转换。

use crate::{agent::event::ToolCall, error::AgentError};

pub mod chat_completion;
pub mod models;

pub use chat_completion::ChatCompletionClient;
pub use models::{
    ChatDelta, ChatMessage, ChatRequest, ChatResponse, ChatStream, Role, ToolCallAccumulator,
    ToolCallDelta,
};

/// 模型接口。
#[async_trait::async_trait]
pub trait ChatModel: Send + Sync {
    /// 是否原生支持流式；默认不支持，Agent 据此选择 complete。
    /// 默认 stream 方法仍可把 complete 的结果包装成单个增量。
    fn supports_streaming(&self) -> bool {
        false
    }

    /// 一次性完成。
    async fn complete(&self, request: ChatRequest) -> Result<ChatResponse, AgentError>;

    /// 流式完成。
    async fn stream(&self, request: ChatRequest) -> Result<ChatStream, AgentError> {
        let ChatResponse {
            content,
            tool_calls,
            usage,
        } = self.complete(request).await?;

        let tool_calls_delta = tool_calls
            .into_iter()
            .enumerate()
            .map(|(index, tool_call)| {
                let ToolCall {
                    tool_call_id,
                    name,
                    arguments,
                } = tool_call;

                let tool_call_delta = ToolCallDelta {
                    index: index as u32,
                    id: Some(tool_call_id),
                    name: Some(name),
                    arguments: Some(serde_json::to_string(&arguments).map_err(AgentError::Json)?),
                };

                Ok(tool_call_delta)
            })
            .collect::<Result<_, AgentError>>()?;

        let delta = ChatDelta {
            content,
            tool_calls: tool_calls_delta,
            usage: Some(usage),
        };

        Ok(Box::pin(futures::stream::iter(std::iter::once(Ok(delta)))))
    }
}
