//! 跨层共享的业务资料；不包含 SQL 行映射或存储操作。

use crate::chat::{QqMessageKey, WeChatMessageKey};
use serde::{Deserialize, Serialize};

/// 一条人物档案记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileFact {
    /// id。
    pub id: String,

    /// 调用方提供的人物资料业务标识，不自动关联或合并 QQ、微信账号。
    pub person_key: String,

    /// 事实/认识。
    pub fact: String,

    /// QQ 证据，每项由 QQ 会话和原生 msg_id 定位。
    pub qq_evidence: Vec<QqMessageKey>,

    /// 微信证据，每项由微信会话和原生 server_id 定位。
    pub wechat_evidence: Vec<WeChatMessageKey>,

    /// 创建时间。
    pub created_at: i64,

    /// 更新时间。
    pub updated_at: i64,
}
