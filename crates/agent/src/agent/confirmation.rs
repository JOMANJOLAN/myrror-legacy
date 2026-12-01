//! 人工确认（HITL）的数据结构。
//!
//! 需要确认的工具调用会在一次执行结束时返回；调用方确认后，带着
//! [`ToolConfirmation`] 再执行一次。

use crate::agent::ToolCall;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// 等待确认的工具调用。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingToolCall {
    /// 给用户看的确认文案。
    pub confirmation_message: String,

    /// 待执行的调用。
    pub tool_call: ToolCall,
}

/// 用户对一次工具调用的决定。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolConfirmation {
    /// 对应的工具调用 id。
    pub tool_call_id: String,

    /// 拒绝原因。
    pub reason: Option<String>,

    /// 是否批准。
    pub approved: bool,

    /// 用户修改后的参数。
    pub modified_arguments: Option<Map<String, Value>>,
}
