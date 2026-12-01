//! 检索用的文本块。

pub use myrror_common::MessageRef;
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
/// `refs` 指向具体的原始消息，复盘时可以据此回到原文；时间范围只是辅助。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkSource {
    /// 块包含的消息引用。
    pub refs: Vec<MessageRef>,

    /// 起始时间，unix 秒。
    pub start_timestamp: i64,

    /// 结束时间，unix 秒。
    pub end_timestamp: i64,
}
