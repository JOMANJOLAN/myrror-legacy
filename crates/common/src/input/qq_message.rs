//! QQ 聊天消息模型。
//!
//! 数据来源是「qq-chat-exporter」（shuakami/qq-chat-exporter）导出的 JSON。本模块的字段
//! 与它的 `CleanMessage` / `Sender` / `ChatInfo` 线格式一一对应：全部为 camelCase，
//! 消息类型和会话类型都落在 `type` 键上。
//!
//! # 结构要点
//!
//! - 导出文件的顶层是 `{ metadata, chatInfo, statistics, messages, avatars?,
//!   exportOptions? }`，消息在 `messages` 数组里；顶层信封的解析属于 `import` crate。
//! - [`QqMessage::content`] 是一个对象，包含纯文本、结构化元素、资源与提及；元素本身是
//!   `{ type, data }`，`data` 随类型而异，上游即按弱类型透传，这里同样用
//!   [`serde_json::Value`] 保留，不做枚举猜测。
//! - [`QqMessage::timestamp`] 在导出文件中是**毫秒**；本模型统一为 **unix 秒**，
//!   由 `import` 在反序列化后除以 1000。
//! - 未建模的字段（如 `time`、`sender.avatarBase64`、`metadata`）由 serde 忽略；
//!   需要时从 [`QqMessage::raw_message`] 取原始消息。

use serde::{Deserialize, Serialize};

/// 单条 QQ 聊天消息，对应导出文件的 `CleanMessage`。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QqMessage {
    /// 消息 id。
    pub id: String,
    /// 消息序号。
    #[serde(default)]
    pub seq: String,
    /// 发送时间，unix 秒（导出文件为毫秒，导入时归一）。
    pub timestamp: i64,
    /// 发送者信息。
    pub sender: QqSender,
    /// 消息类型码（对应 `type` 键，如 `"type_1"`）。取值集合未见文档，故保留字符串。
    #[serde(rename = "type", default)]
    pub message_type: String,
    /// 消息内容。
    #[serde(default)]
    pub content: QqMessageContent,
    /// 是否已撤回。
    #[serde(default)]
    pub recalled: bool,
    /// 是否系统消息。
    #[serde(default)]
    pub system: bool,
    /// 原始消息 JSON（对应 `rawMessage`），保留未建模的字段。
    #[serde(default)]
    pub raw_message: Option<serde_json::Value>,
}

/// QQ 消息发送者，对应导出文件的 `Sender`。
///
/// 同一个人的显示名有多个来源（`name` / `nickname` / `group_card` / `remark`），
/// 展示时选哪个由调用方决定，这里不做取舍。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QqSender {
    /// 发送者 uid。
    pub uid: String,
    /// 发送者 QQ 号。
    #[serde(default)]
    pub uin: Option<String>,
    /// 显示名。
    pub name: String,
    /// 昵称。
    #[serde(default)]
    pub nickname: Option<String>,
    /// 群名片，仅群消息有值。
    #[serde(default)]
    pub group_card: Option<String>,
    /// 备注名。
    #[serde(default)]
    pub remark: Option<String>,
    /// 群头衔（如群主、管理员）。
    #[serde(default)]
    pub title: Option<String>,
}

/// QQ 会话信息，对应导出文件的 `chatInfo`（一次导出一份）。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QqChatInfo {
    /// 会话名（群名或联系人名）。
    pub name: String,
    /// 会话类型（对应 `type` 键）。
    #[serde(rename = "type")]
    pub chat_type: QqChatType,
    /// 自己的 uid。
    #[serde(default)]
    pub self_uid: Option<String>,
    /// 自己的 QQ 号。
    #[serde(default)]
    pub self_uin: Option<String>,
    /// 自己的昵称。
    #[serde(default)]
    pub self_name: Option<String>,
    /// 对方/群的 uid。
    #[serde(default)]
    pub peer_uid: Option<String>,
    /// 对方/群的 QQ 号。
    #[serde(default)]
    pub peer_uin: Option<String>,
    /// 会话头像 URL。
    #[serde(default)]
    pub avatar: Option<String>,
    /// 参与人数，群聊有值。
    #[serde(default)]
    pub participant_count: Option<u64>,
}

/// QQ 会话类型。
///
/// 导出工具输出 `"group"` / `"private"` / `"temp"` 三个值。未来出现新值时保留在
/// [`QqChatType::Other`] 中，既不丢失也不会导致解析失败。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(from = "String", into = "String")]
pub enum QqChatType {
    /// 群聊。
    Group,
    /// 私聊。
    Private,
    /// 临时会话。
    Temp,
    /// 未识别的类型，原样保留。
    Other(String),
}

impl From<String> for QqChatType {
    fn from(value: String) -> Self {
        match value.as_str() {
            "group" => Self::Group,
            "private" => Self::Private,
            "temp" => Self::Temp,
            _ => Self::Other(value),
        }
    }
}

impl From<QqChatType> for String {
    fn from(value: QqChatType) -> Self {
        match value {
            QqChatType::Group => "group".to_string(),
            QqChatType::Private => "private".to_string(),
            QqChatType::Temp => "temp".to_string(),
            QqChatType::Other(raw) => raw,
        }
    }
}

/// QQ 消息内容，对应导出文件的 `MessageContent`。
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QqMessageContent {
    /// 纯文本内容（工具已拼好的完整文本）。
    #[serde(default)]
    pub text: String,
    /// 预渲染 HTML。
    #[serde(default)]
    pub html: Option<String>,
    /// 结构化元素。
    #[serde(default)]
    pub elements: Vec<QqMessageElement>,
    /// 资源列表（图片、音视频、文件）。
    #[serde(default)]
    pub resources: Vec<QqMessageResource>,
    /// @ 提及列表。
    #[serde(default)]
    pub mentions: Vec<QqMention>,
}

/// 单条消息元素，对应导出文件的 `MessageElement`。
///
/// `data` 的结构随 `element_type` 而异（text / image / face / reply / forward …），
/// 上游即按弱类型透传，这里保持一致。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct QqMessageElement {
    /// 元素类型。
    #[serde(rename = "type")]
    pub element_type: String,
    /// 元素数据，结构随类型而异。
    #[serde(default)]
    pub data: serde_json::Value,
}

/// 消息资源，对应导出文件的 `MessageResource`。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QqMessageResource {
    /// 资源类型：image / video / audio / file。
    #[serde(rename = "type", default)]
    pub resource_type: String,
    /// 文件名。
    #[serde(default)]
    pub filename: Option<String>,
    /// 文件大小（字节）。
    #[serde(default)]
    pub size: Option<u64>,
    /// 原始 URL。
    #[serde(default)]
    pub url: Option<String>,
    /// 本地路径。
    #[serde(default)]
    pub local_path: Option<String>,
    /// 图片宽度。
    #[serde(default)]
    pub width: Option<u32>,
    /// 图片高度。
    #[serde(default)]
    pub height: Option<u32>,
    /// 音视频时长（秒）。
    #[serde(default)]
    pub duration: Option<f64>,
}

/// @ 提及，对应导出文件的 `Mention`。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QqMention {
    /// 被提及者 uid。
    #[serde(default)]
    pub uid: String,
    /// 被提及者名称。
    #[serde(default)]
    pub name: Option<String>,
    /// 提及类型：user / all。
    #[serde(rename = "type", default = "default_mention_type")]
    pub mention_type: String,
}

fn default_mention_type() -> String {
    "user".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserialize_real_message_shape() {
        let v = serde_json::json!({
            "id": "1", "seq": "2", "timestamp": 1700000000000_i64,
            "sender": {"uid": "u1", "uin": "123", "name": "Zhang San"},
            "type": "type_1",
            "content": {
                "text": "hello",
                "elements": [{"type": "text", "data": {"text": "hello"}}],
                "resources": [{"type": "image", "filename": "a.jpg", "size": 10}],
                "mentions": [{"uid": "u9", "name": "Li Si"}]
            },
            "recalled": false, "system": false
        });
        let msg = serde_json::from_value::<QqMessage>(v).unwrap();
        assert_eq!(msg.message_type, "type_1");
        assert_eq!(msg.content.text, "hello");
        assert_eq!(msg.content.elements[0].element_type, "text");
        assert_eq!(msg.content.resources[0].filename.as_deref(), Some("a.jpg"));
        assert_eq!(msg.content.mentions[0].mention_type, "user");
    }

    #[test]
    fn element_without_data() {
        let el: QqMessageElement =
            serde_json::from_value::<QqMessageElement>(serde_json::json!({"type": "face"}))
                .unwrap();
        assert_eq!(el.element_type, "face");
        assert_eq!(el.data, serde_json::Value::Null);
    }
}
