//! 开发期的提取器实现。
//!
//! 目前只有读取本地解密库的两个实现：
//!
//! - [`DevWeChatExtractor`]：微信 4.x 的 `db_storage`；
//! - [`DevQqExtractor`]：QQ 的 `nt_msg_export.db`。
//!
//! 它们依赖具体工具的产物，属于「先把链路跑通」的实现。以后新增官方 JSON、其他工具
//! 或远端来源时，在这里（或其它模块）实现 [`crate::extract::WeChatExtractor`] /
//! [`crate::extract::QqExtractor`] 即可，存储和模型不变。

pub mod qq;
pub mod wechat;

pub use qq::DevQqExtractor;
pub use wechat::DevWeChatExtractor;
