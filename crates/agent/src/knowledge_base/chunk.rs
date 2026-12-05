//! 检索用的文本块。
//!
//! 当前来源结构使用聊天消息引用与时间范围，文本和 metadata 允许保存额外检索内容。
//! Chunk 和向量索引当前只在内存中使用，没有落库流程；不因可序列化就引入持久化。
//! 接入其他材料类型时再扩展原文引用，目前不实现版本或缓存失效机制。

use myrror_common::chat::{QqMessageKey, WeChatMessageKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 一个可检索的文本块。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chunk {
    /// 块 id。
    pub id: String,

    /// 文本。
    pub text: String,

    /// 来源（会话、时间范围）。
    #[serde(default)]
    pub source: Option<ChunkSource>,

    /// 额外元数据。
    #[serde(default)]
    pub metadata: Value,
}

impl Chunk {
    /// 创建文本块。
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            source: None,
            metadata: Value::Null,
        }
    }
}

/// 文本块的来源。
///
/// 两个平台的消息键分别保存；时间范围只是辅助，不参与消息身份判断。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChunkSource {
    /// 块涉及的 QQ 消息，不与微信消息混装。
    #[serde(default)]
    pub qq_messages: Vec<QqMessageKey>,

    /// 块涉及的微信消息，不与 QQ 消息混装。
    #[serde(default)]
    pub wechat_messages: Vec<WeChatMessageKey>,

    /// 起始时间，unix 秒。
    pub start_timestamp: i64,

    /// 结束时间，unix 秒。
    pub end_timestamp: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_sources_keep_both_platform_keys_in_distinct_fields() {
        let source = ChunkSource {
            qq_messages: vec![QqMessageKey {
                chat_id: "qq-chat".into(),
                msg_id: "1".into(),
            }],
            wechat_messages: vec![WeChatMessageKey {
                chat_id: "wx-chat".into(),
                server_id: "1".into(),
            }],
            start_timestamp: 100,
            end_timestamp: 200,
        };

        let json = serde_json::to_value(&source).unwrap();
        assert_eq!(json["qq_messages"][0]["msg_id"], "1");
        assert_eq!(json["wechat_messages"][0]["server_id"], "1");
        assert!(json.get("refs").is_none());
        assert!(
            serde_json::from_value::<ChunkSource>(
                serde_json::json!({"refs":[],"start_timestamp":100,"end_timestamp":200})
            )
            .is_err()
        );

        let restored: ChunkSource = serde_json::from_value(json).unwrap();
        assert_eq!(restored.qq_messages, source.qq_messages);
        assert_eq!(restored.wechat_messages, source.wechat_messages);
    }
}
