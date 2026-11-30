//! Myrror 共享数据模型。
//!
//! 本 crate 存放 Myrror 各层共用的数据模型。目前只有输入层 [`input`]，即从 QQ、微信
//! 聊天记录以及日记、笔记、线下经历等一手材料导入的数据结构；分析层（观察、行动、
//! 修订记录）等模型将在后续加入并保持同样的分层方式。
//!
//! # 约定
//!
//! - 模型统一派生 `Serialize`、`Deserialize`、`Clone`、`Debug`、`PartialEq`。聊天记录等
//!   导入模型不加 `JsonSchema`——它们是模型读取的数据；只有由表单录入的
//!   [`DiaryEntry`]、[`Note`]、[`ManualEntry`] 派生 `JsonSchema`，调用方可用
//!   `schemars::schema_for!` 直接生成表单 schema；
//! - 时间戳统一为 `i64` unix 秒。

pub mod input;
pub mod message_ref;

pub use input::{
    DiaryEntry, ManualEntry, Note, QqChatInfo, QqChatType, QqMention, QqMessage, QqMessageContent,
    QqMessageElement, QqMessageResource, QqSender, WeChatMessage,
};
pub use message_ref::MessageRef;
