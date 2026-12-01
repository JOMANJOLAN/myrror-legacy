//! 线下经历 / 手动补充模型。
//!
//! 对应 README 里「补充线下经历与后续进展」一类材料。它和聊天记录、日记的区别在于：
//! 内容不是从任何地方导出的，而是用户事后回填的，因此天然带有主观加工，使用时应当
//! 与其他材料区分开、并保留录入时间以便判断可靠性。
//!
//! `people` 存人名而非联系人 id：线下场景里往往拿不到平台标识，强行建模成 id 反而失真。

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 一条线下经历 / 手动补充记录。
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub struct ManualEntry {
    /// 事情发生的时间，unix 秒。与录入时间区分：回忆可能写于很久之后。
    pub happened_at: i64,

    /// 标题，可缺省。
    pub title: Option<String>,

    /// 发生了什么。
    pub content: String,

    /// 涉及的人（人名，非平台 id）。
    pub people: Vec<String>,

    /// 标签。
    pub tags: Vec<String>,
}
