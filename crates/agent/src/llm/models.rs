//! 供应商无关的模型消息、请求、响应与流式增量。

use crate::{
    agent::{context::TokenUsage, event::ToolCall},
    error::AgentError,
    tools::tool::ToolSpec,
};
use futures::Stream;
use serde::{Deserialize, Serialize};
use std::pin::Pin;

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

/// 单个工具调用的流式累加状态；调用方按 ToolCallDelta::index 分组后传入。
/// ID 与名称使用最近一次提供的值，参数按接收顺序拼接，完整 JSON 在流结束后解析。
#[derive(Default)]
pub struct ToolCallAccumulator {
    pub id: Option<String>,
    pub name: Option<String>,
    pub arguments: String,
}

impl ToolCallAccumulator {
    /// 合并一个增量；缺失字段保留已有值，arguments 片段不会在此单独解析。
    pub fn accumulate(&mut self, call: ToolCallDelta) {
        if let Some(id) = call.id {
            self.id = Some(id);
        }
        if let Some(name) = call.name {
            self.name = Some(name);
        }
        if let Some(arguments) = call.arguments {
            self.arguments.push_str(&arguments);
        }
    }
}

/// 流式输出。
pub type ChatStream = Pin<Box<dyn Stream<Item = Result<ChatDelta, AgentError>> + Send>>;
