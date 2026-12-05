//! 一次执行的上下文。
//!
//! `ExecutionContext` 只属于一次执行：事件、临时状态、步数、token 用量、待确认调用。
//! 执行结束后，事件会被追加到 [`crate::agent::Conversation`]；需要确认时，整个上下文
//! 作为 `PendingExecution` 返回给调用方。

use crate::agent::{Event, PendingToolCall};
use async_openai::types::chat::CompletionUsage;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    ops::{Add, AddAssign},
};
use uuid::Uuid;

/// 执行期间的临时状态（工具确认、压缩结果等）。
pub type State = HashMap<String, Value>;

/// token 用量。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    /// 输入 token。
    pub prompt_tokens: u32,

    /// 输出 token。
    pub completion_tokens: u32,

    /// 总计。
    pub total_tokens: u32,
}

impl From<CompletionUsage> for TokenUsage {
    fn from(usage: CompletionUsage) -> Self {
        Self {
            prompt_tokens: usage.prompt_tokens,
            completion_tokens: usage.completion_tokens,
            total_tokens: usage.total_tokens,
        }
    }
}

impl Add for TokenUsage {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self::Output {
            prompt_tokens: self.prompt_tokens + rhs.prompt_tokens,
            completion_tokens: self.completion_tokens + rhs.completion_tokens,
            total_tokens: self.total_tokens + rhs.total_tokens,
        }
    }
}

impl AddAssign for TokenUsage {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs
    }
}

/// 一次执行。
#[derive(Debug, Serialize, Deserialize)]
pub struct ExecutionContext {
    /// 本次执行 id。
    pub execution_id: String,

    /// 本次执行产生的事件。
    pub events: Vec<Event>,

    /// 执行期间的临时状态。
    pub state: State,

    /// 当前步数。
    pub current_step: u32,

    /// 最终回答。
    pub final_result: Option<String>,

    /// 本次执行的 token 用量。
    pub usage: TokenUsage,

    /// 等待用户确认的工具调用。
    pub pending_tool_calls: Vec<PendingToolCall>,
}

impl ExecutionContext {
    /// 新建一次执行。
    pub fn new() -> Self {
        Self {
            execution_id: Uuid::now_v7().to_string(),
            events: Vec::new(),
            state: State::new(),
            current_step: 0,
            final_result: None,
            usage: TokenUsage::default(),
            pending_tool_calls: Vec::new(),
        }
    }

    /// 本次执行的事件。
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// 可变的临时状态。
    pub fn state_mut(&mut self) -> &mut State {
        &mut self.state
    }

    /// 追加事件。
    pub fn add_event(&mut self, event: Event) {
        self.events.push(event);
    }

    /// 前进一步。
    pub fn increment_step(&mut self) {
        self.current_step += 1;
    }
}

impl Default for ExecutionContext {
    fn default() -> Self {
        Self::new()
    }
}
