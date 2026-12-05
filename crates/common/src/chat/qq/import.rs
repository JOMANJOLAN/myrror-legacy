//! QQ规范化资料集合；与具体导出工具和数据库实现无关。

use super::{QqChat, QqContact, QqMember, QqMessage, QqUser};
use serde::{Deserialize, Serialize};

/// 一份属于本人的 QQ 聊天资料。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QqImport {
    /// 本人 QQ UID，用于识别“我”和备注归属，不是登录凭据。
    pub owner_uid: String,

    /// 本人、好友和群消息作者的用户资料。
    pub users: Vec<QqUser>,

    /// 本人对联系人的备注。
    pub contacts: Vec<QqContact>,

    /// 本人的私聊和群聊会话。
    pub chats: Vec<QqChat>,

    /// 各群成员及群名片。
    pub members: Vec<QqMember>,

    /// QQ 消息；由会话和 msg_id 去重。
    pub messages: Vec<QqMessage>,
}
