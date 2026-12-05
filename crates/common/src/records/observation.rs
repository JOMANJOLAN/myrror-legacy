//! 跨层共享的业务资料；不包含 SQL 行映射或存储操作。

use crate::chat::{QqMessageKey, WeChatMessageKey};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// 观察的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservationStatus {
    /// 有效。
    Active,

    /// 已撤回。
    Retracted,
}

impl FromStr for ObservationStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "retracted" => Ok(Self::Retracted),
            "active" => Ok(Self::Active),
            _ => Err(format!("unexpected observation status: {}", s)),
        }
    }
}

/// 一条观察。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    /// id。
    pub id: String,

    /// 内容。
    pub text: String,

    /// QQ 证据，每项由 QQ 会话和原生 msg_id 定位。
    pub qq_evidence: Vec<QqMessageKey>,

    /// 微信证据，每项由微信会话和原生 server_id 定位。
    pub wechat_evidence: Vec<WeChatMessageKey>,

    /// 状态。
    pub status: ObservationStatus,

    /// 创建时间。
    pub created_at: i64,

    /// 更新时间。
    pub updated_at: i64,
}
