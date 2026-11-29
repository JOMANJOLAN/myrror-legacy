//! Myrror 导入层。
//!
//! 只保留**提取**这一阶段：
//!
//! 1. 从**已解密**的本地数据库读取聊天记录；
//! 2. 通过 [`SqliteStore`] 直接写入数据库，按稳定键去重。
//!
//! 数据来源用 trait 抽象：
//!
//! - [`WeChatExtractor`]：微信；当前实现是 [`DevWeChatExtractor`]（读 `db_storage`）；
//! - [`QqExtractor`]：QQ；当前实现是 [`DevQqExtractor`]（读 `nt_msg_export.db`）。
//!
//! 取密钥和解密仍由外部工具完成；本 crate 不修改原始数据库，也不提供二进制入口。

pub mod extract;
pub mod store;

pub use extract::{
    DevQqExtractor, DevWeChatExtractor, ExtractError, ExtractStats, QqChatExport, QqExtractor,
    WeChatExtractor,
};
pub use store::{SqliteStore, UpsertStats};
