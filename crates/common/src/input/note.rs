//! 笔记模型（含零散感想）。
//!
//! 用户随手记录的笔记与零散感想。零散感想（原先单独设想的 `Thought`）并入此处——
//! 二者的形状完全一致，都是「一个时间点 + 一段文字 + 若干标签」，单独建模只会多一个
//! 几乎重复的类型。若将来两者需要挂不同的分析流程，再拆分成本也很低。

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 一条笔记或零散感想。
///
/// 与 [`crate::input::DiaryEntry`] 的区别只在语义：日记是有意识地书写的，
/// 笔记/感想更碎片化。结构上不再细分。
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub struct Note {
    /// 记录时间，unix 秒。
    pub created_at: i64,

    /// 内容。
    pub content: String,

    /// 标签。
    pub tags: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_has_expected_fields() {
        let schema = serde_json::to_value(schemars::schema_for!(Note)).unwrap();
        let props = schema.get("properties").unwrap();

        assert!(props.get("created_at").is_some());
        assert!(props.get("content").is_some());
        assert!(props.get("tags").is_some());
    }
}
