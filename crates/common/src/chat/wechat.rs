//! WeChat 平台规范化资料；不同导入工具都转换到本模块的数据契约。
//! 平台原生身份与 Myrror 会话键各自保留，不与其他平台消息混装。

mod chat;
mod import;
mod message;
mod user;

pub use chat::*;
pub use import::*;
pub use message::*;
pub use user::*;
