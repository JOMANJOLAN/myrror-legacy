//! 已完成的单对话历史。
//!
//! 这里只保存**已经结束**的执行事件；一次执行中的临时状态在
//! [`crate::agent::ExecutionContext`] 里。调用方持有 `Conversation`，Agent 不持有。

use crate::agent::Event;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// 唯一的一段对话。
#[derive(Debug, Clone)]
pub struct Conversation {
    /// 对话 id。
    pub id: String,

    /// 已完成的事件。
    pub events: Vec<Event>,

    /// 创建时间。
    pub created_at: DateTime<Utc>,

    /// 更新时间。
    pub updated_at: DateTime<Utc>,
}

impl Default for Conversation {
    fn default() -> Self {
        Self::new()
    }
}

impl Conversation {
    /// 新建空对话。
    pub fn new() -> Self {
        let now = Utc::now();

        Self {
            id: Uuid::now_v7().to_string(),
            events: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }

    /// 用已有事件恢复对话（配合 `store` 的持久化）。
    pub fn from_events(id: impl Into<String>, events: Vec<Event>) -> Self {
        let now = Utc::now();

        Self {
            id: id.into(),
            events,
            created_at: now,
            updated_at: now,
        }
    }

    /// 追加一个已完成的事件。
    pub fn add_event(&mut self, event: Event) {
        self.events.push(event);
        self.updated_at = Utc::now();
    }
}
