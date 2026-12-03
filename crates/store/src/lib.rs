//! Myrror 的持久化层。
//!
//! 用 `sqlx` 访问 SQLite，负责：
//!
//! - 写入导入的聊天消息（按稳定键去重）；
//! - 读取聊天消息（按引用取消息、取上下文、关键词检索）；
//! - 对话与未完成执行的持久化；
//! - 观察、行动、人物档案的增删改查。
//!
//! `import` 只负责从源数据库提取，写入统一走这里的 [`Store`]。

pub mod chat_import;
pub mod config;
pub mod error;
pub mod messages;
pub mod model;
pub mod query;
pub mod records;
pub mod store;

pub use chat_import::UpsertStats;
pub use error::StoreError;
pub use model::{
    ActionItem, ActionStatus, Observation, ObservationStatus, ProfileFact, StoredMessage,
};
pub use store::Store;
