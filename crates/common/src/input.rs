//! 输入层数据模型。
//!
//! Myrror 的一手材料分两类：从平台导入的聊天记录，以及用户自己书写的记录。
//! 本模块把两者建模为互不耦合的独立结构体——聊天消息带有发送者、会话、消息类型等平台语义，
//! 日记、笔记、线下经历只是「某个时刻的一段记录」，因此不复用同一个结构体，也不靠 `source`
//! 枚举区分。
//!
//! # 约定
//!
//! - 每种输入形式对应一个模型、一个文件；
//! - 时间统一为 `i64` unix 秒，与导出工具和 `chrono` / `SystemTime` 的原始表示一致；
//! - 类型码与自增 id 使用无符号整数；
//! - 反序列化以容错优先：缺失字段得 `None`，QQ 消息里未建模的部分保留在
//!   [`QqMessage::raw_message`] 与 [`QqMessageElement::data`] 中，不让一条消息毁掉整份导入。
//!
//! 这些结构体只描述「导出的数据长什么样」，不做规范化（时间转换、文本抽取、去重等），
//! 那属于 `import` crate 的职责。

pub mod diary_entry;
pub mod manual_entry;
pub mod note;
pub mod qq_message;
pub mod wechat_message;

pub use diary_entry::DiaryEntry;
pub use manual_entry::ManualEntry;
pub use note::Note;
pub use qq_message::{
    QqChatInfo, QqChatType, QqMention, QqMessage, QqMessageContent, QqMessageElement,
    QqMessageResource, QqSender,
};
pub use wechat_message::WeChatMessage;
