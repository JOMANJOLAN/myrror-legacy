//! 对话事件与内容项。
//!
//! 一次执行被记录成若干 [`Event`]；每个事件包含一组 [`ContentItem`]，
//! 分别表示消息、工具调用和工具结果。这个结构是后续“回到原文”和调试的基础。

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// 事件中的一项内容。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ContentItem {
    /// 一条消息（system / user / assistant / tool）。
    #[serde(rename = "message")]
    Message { role: String, content: String },

    /// 模型发起的一次工具调用。
    #[serde(rename = "tool_call")]
    ToolCall(ToolCall),

    /// 工具的执行结果。
    #[serde(rename = "tool_result")]
    ToolResult {
        tool_call_id: String,
        name: String,
        status: ToolResultStatus,
        content: String,
    },
}

/// 一次工具调用。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    /// 模型分配的工具调用 id。
    pub tool_call_id: String,

    /// 工具名。
    pub name: String,

    /// 调用参数。
    pub arguments: Value,
}

/// 工具结果状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolResultStatus {
    /// 成功。
    Success,

    /// 失败。
    Error,
}

/// 一次执行中的事件。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    /// 事件 id。
    pub id: String,

    /// 所属执行 id。
    pub execution_id: String,

    /// 时间戳，unix 秒。
    pub timestamp: i64,

    /// 产生者（`user` / `agent` / 工具名等）。
    pub author: String,

    /// 事件内容。
    pub content: Vec<ContentItem>,
}

impl Event {
    /// 创建一个事件。
    pub fn new(
        execution_id: impl Into<String>,
        author: impl Into<String>,
        content: Vec<ContentItem>,
    ) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            execution_id: execution_id.into(),
            timestamp: Utc::now().timestamp(),
            author: author.into(),
            content,
        }
    }
}
