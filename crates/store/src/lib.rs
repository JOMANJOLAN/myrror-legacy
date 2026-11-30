//! Myrror 的持久化层。
//!
//! 用 `sqlx` 访问 SQLite，负责：
//!
//! - 读取导入的聊天消息（按引用取消息、取上下文、关键词检索）；
//! - 对话与未完成执行的持久化；
//! - 观察、行动、人物档案的增删改查。
//!
//! 写入聊天消息仍由 `import` 的 `SqliteStore`（rusqlite）负责；两边共用
//! `migrations/0001_init.sql` 的表结构。

pub mod error;
pub mod messages;
pub mod model;
pub mod records;
pub mod store;

pub use error::StoreError;
pub use model::{
    ActionItem, ActionStatus, Observation, ObservationStatus, ProfileFact, StoredMessage,
};
pub use store::Store;
