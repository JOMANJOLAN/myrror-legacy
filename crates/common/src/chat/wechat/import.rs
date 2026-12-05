//! 微信规范化资料集合；与具体导出工具和数据库实现无关。

use super::{WeChatChat, WeChatContact, WeChatMember, WeChatMessage, WeChatUser};
use serde::{Deserialize, Serialize};

/// 一份属于本人的微信聊天资料。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeChatImport {
    /// 本人的源库 username / wxid，用于识别“我”和备注归属。
    pub owner_wxid: String,

    /// 本人、联系人和群消息作者的用户资料。
    pub users: Vec<WeChatUser>,

    /// 本人对联系人的备注。
    pub contacts: Vec<WeChatContact>,

    /// 本人的私聊和群聊会话。
    pub chats: Vec<WeChatChat>,

    /// 各群成员及群内显示名。
    pub members: Vec<WeChatMember>,

    /// 微信消息；由会话和 server_id 去重。
    pub messages: Vec<WeChatMessage>,
}
