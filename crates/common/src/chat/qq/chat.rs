//! QQ会话与群成员；与具体导出工具和数据库实现无关。

use crate::chat::ChatKind;
use serde::{Deserialize, Serialize};

/// QQ 私聊或群聊会话。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QqChat {
    /// 本次输入内的会话关联键，消息和成员通过它关联；不作为持久 UUID。
    pub key: String,

    /// private 为私聊，group 为群聊。
    pub kind: ChatKind,

    /// 私聊对象的 QQ UID；群聊为空。
    pub peer_uid: Option<String>,

    /// QQ 群号；私聊为空。
    pub group_id: Option<String>,

    /// 会话展示名或群名。
    pub name: Option<String>,

    /// 会话头像图片的原始二进制内容；未取得时为空。
    pub avatar: Option<Vec<u8>>,
}

/// QQ 群内用户及其群名片。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QqMember {
    /// 所属群聊在 chats 中的 key。
    pub chat_key: String,

    /// 群成员的 QQ UID，对应 users.uid。
    pub uid: String,

    /// 该用户在这个群中的群名片。
    pub card: Option<String>,
}
