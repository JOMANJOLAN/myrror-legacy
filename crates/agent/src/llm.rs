//! 模型协议。
//!
//! 第一版只实现 Chat Completions。这里的类型是中性的，不直接依赖
//! `async-openai`，方便以后加兼容层。

use crate::{
    agent::{context::TokenUsage, event::ToolCall},
    error::AgentError,
    tools::tool::ToolSpec,
};
use futures::Stream;
use serde::{Deserialize, Serialize};
use std::pin::Pin;

pub mod chat_completion;

pub use chat_completion::ChatCompletionClient;

/// 消息角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// 系统提示。
    System,

    /// 用户输入。
    User,

    /// 模型输出。
    Assistant,

    /// 工具结果。
    Tool,
}

impl<T> From<&T> for Role
where
    T: AsRef<str>,
{
    fn from(value: &T) -> Self {
        match value.as_ref() {
            "system" => Role::System,
            "assistant" => Role::Assistant,
            "tool" => Role::Tool,
            _ => Role::User,
        }
    }
}

/// 一条发给模型的消息。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// 角色。
    pub role: Role,

    /// 文本内容。
    pub content: Option<String>,

    /// 模型发起的工具调用（仅 assistant 消息）。
    #[serde(default)]
    pub tool_calls: Vec<ToolCall>,

    /// 工具调用 id（仅 tool 消息）。
    pub tool_call_id: Option<String>,
}

impl ChatMessage {
    /// 系统消息。
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: Role::System,
            content: Some(content.into()),
            tool_calls: Vec::new(),
            tool_call_id: None,
        }
    }

    /// 用户消息。
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: Some(content.into()),
            tool_calls: Vec::new(),
            tool_call_id: None,
        }
    }

    /// 助手消息。
    pub fn assistant(content: Option<String>, tool_calls: Vec<ToolCall>) -> Self {
        Self {
            role: Role::Assistant,
            content,
            tool_calls,
            tool_call_id: None,
        }
    }

    /// 工具结果消息。
    pub fn tool(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: Role::Tool,
            content: Some(content.into()),
            tool_calls: Vec::new(),
            tool_call_id: Some(tool_call_id.into()),
        }
    }
}

/// 一次模型请求。
#[derive(Debug, Clone)]
pub struct ChatRequest {
    /// 模型 id。
    pub model: String,

    /// 消息列表。
    pub messages: Vec<ChatMessage>,

    /// 可用的工具。
    pub tools: Vec<ToolSpec>,

    /// 最大输出 token。
    pub max_tokens: Option<u32>,
}

/// 一次模型响应。
#[derive(Debug, Clone)]
pub struct ChatResponse {
    /// 文本内容。
    pub content: Option<String>,

    /// 工具调用。
    pub tool_calls: Vec<ToolCall>,

    /// token 用量。
    pub usage: TokenUsage,
}

/// 流式增量。
#[derive(Debug, Clone)]
pub struct ChatDelta {
    /// 文本增量。
    pub content: Option<String>,

    /// 工具调用的增量片段。
    pub tool_calls: Vec<ToolCallDelta>,

    /// 最后一个 chunk 可能带 usage。
    pub usage: Option<TokenUsage>,
}

/// 工具调用的增量片段；按 `index` 拼接。
#[derive(Debug, Clone)]
pub struct ToolCallDelta {
    /// 调用序号。
    pub index: u32,

    /// 调用 id（通常只出现一次）。
    pub id: Option<String>,

    /// 工具名（通常只出现一次）。
    pub name: Option<String>,

    /// 参数 JSON 的增量。
    pub arguments: Option<String>,
}

/// 流式输出。
pub type ChatStream = Pin<Box<dyn Stream<Item = Result<ChatDelta, AgentError>> + Send>>;

/// 模型接口。
#[async_trait::async_trait]
pub trait ChatModel: Send + Sync {
    /// 是否支持流式；默认支持。不支持时 Agent 会退回 `complete`。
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
