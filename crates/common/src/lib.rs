//! Myrror 共享数据模型：用户记录、分平台聊天导入数据和分平台消息键及观察、行动、人物事实。
//!
//! 聊天输入不派生 JsonSchema；表单录入的 DiaryEntry、Note、ManualEntry 提供 schema。
//! 消息与其他业务记录的时间均使用 Unix 秒；未知消息时间保留为空。
//!
//! common 仅定义稳定数据契约；第三方工具解析属于 import，SQL 行映射与持久化属于 store。

pub mod chat;
pub mod input;
pub mod records;

pub use input::{DiaryEntry, ManualEntry, Note};
