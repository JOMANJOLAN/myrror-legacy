//! Myrror 的持久化层。
//!
//! 用 `sqlx` 访问 SQLite，负责：
//!
//! - 分别写入 QQ 与微信消息（按平台原生消息键去重）；
//! - 读取聊天消息（按引用取消息、取上下文、关键词检索）；
//! - 对话与未完成执行的持久化；
//! - 观察、行动、人物档案的增删改查。
//!
//! `import` 负责将各工具的来源材料转为 common 数据；当前 dev 读取规范化 JSON，
//! 持久化由调用方显式交给这里的 [`Store`]。
//!
//! store 管理连接，conversation 管理对话执行，chats 分别管理 QQ 与微信聊天资料；
//! records 提供业务资料读写，chats 的平台模块分别提供消息读取，query 提供 Agent 的受限只读 SQL 入口。

pub mod config;
mod conversation;
pub mod error;
pub mod query;
pub mod records;
pub mod store;

pub use conversation::{ConversationEventCursor, ConversationEventsPage};
pub use error::StoreError;
pub use store::Store;

pub mod chats;
