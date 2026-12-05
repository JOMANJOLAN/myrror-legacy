//! 微信会话与群成员；与具体导出工具和数据库实现无关。

use crate::chat::ChatKind;
use serde::{Deserialize, Serialize};

/// 微信私聊或群聊会话。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeChatChat {
    /// 私聊对象 wxid 或群 username，群一般以 @chatroom 结尾。
    pub talker_id: String,

    /// private 为私聊，group 为群聊。
    pub kind: ChatKind,

    /// 会话展示名或群名。
    pub name: Option<String>,

    /// 会话头像图片的原始二进制内容；未取得时为空。
    pub avatar: Option<Vec<u8>>,
}

/// 微信群内用户及其群昵称。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeChatMember {
    /// 所属群的 username，对应 chats.talker_id。
    pub talker_id: String,

    /// 成员的源库 wxid，对应 users.wxid。
    pub wxid: String,

    /// 该用户在这个群中的显示名；未取得时为空。
    pub display_name: Option<String>,
}
