//! 跨层共享的业务资料；不包含 SQL 行映射或存储操作。

use serde::{Deserialize, Serialize};
use std::str::FromStr;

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

impl FromStr for ActionStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "done" => Ok(ActionStatus::Done),
            "dropped" => Ok(ActionStatus::Dropped),
            "open" => Ok(ActionStatus::Open),
            _ => Err(format!("unexpected action status: {}", s)),
        }
    }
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
