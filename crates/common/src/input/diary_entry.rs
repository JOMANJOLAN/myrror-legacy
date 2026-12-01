//! 日记模型。
//!
//! 用户自己书写的日记，属于一手材料而非平台导入，因此没有发送者、会话等概念。
//! 与聊天记录相比它天然完整、时间连续，是复盘时很重要的时间锚点。

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 一篇日记。
///
/// `title` 可以为空：很多人写日记只记正文。`tags` 由用户自由打标，
/// 后续选择「哪些材料参与某次分析」时可以按它筛选。
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub struct DiaryEntry {
    /// 写作时间，unix 秒。
    pub written_at: i64,

    /// 标题，可缺省。
    pub title: Option<String>,

    /// 正文。
    pub content: String,

    /// 标签。
    pub tags: Vec<String>,
}
