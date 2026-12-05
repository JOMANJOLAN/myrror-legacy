//! 微信 聊天资料的事务导入与独立读取。

mod import;
mod read;

pub(super) use import::import;
pub use read::WeChatMessageRecord;
