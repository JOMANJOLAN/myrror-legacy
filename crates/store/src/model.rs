//! 存储层的数据模型。

use myrror_common::MessageRef;
use serde::{Deserialize, Serialize};

/// 从库里读出的一条消息。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredMessage {
    /// 稳定引用。
    pub reference: MessageRef,
    /// 会话键。
    pub session_key: String,
    /// 发送者显示名。
    pub sender: String,
    /// 时间戳，unix 秒。
    pub timestamp: i64,
    /// 文本内容。
    pub text: String,
    /// 消息类型（`type_N`）。
    pub message_type: String,
}

/// 观察的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservationStatus {
    /// 有效。
    Active,
    /// 已撤回。
    Retracted,
}

/// 一条观察。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    /// id。
    pub id: String,
    /// 内容。
    pub text: String,
    /// 证据（消息引用）。
    pub evidence: Vec<MessageRef>,
    /// 状态。
    pub status: ObservationStatus,
    /// 创建时间。
    pub created_at: i64,
    /// 更新时间。
    pub updated_at: i64,
}

/// 行动的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionStatus {
    /// 待尝试。
    Open,
    /// 已完成。
    Done,
    /// 已放弃。
    Dropped,
}

/// 一条可执行的行动。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionItem {
    /// id。
    pub id: String,
    /// 内容。
    pub text: String,
    /// 状态。
    pub status: ActionStatus,
    /// 创建时间。
    pub created_at: i64,
    /// 计划回访时间。
    pub due_at: Option<i64>,
    /// 结果。
    pub result: Option<String>,
}

/// 一条人物档案记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileFact {
    /// id。
    pub id: String,
    /// 关联的人（会话键或姓名）。
    pub person_key: String,
    /// 事实/认识。
    pub fact: String,
    /// 证据（消息引用）。
    pub evidence: Vec<MessageRef>,
    /// 创建时间。
    pub created_at: i64,
    /// 更新时间。
    pub updated_at: i64,
}
