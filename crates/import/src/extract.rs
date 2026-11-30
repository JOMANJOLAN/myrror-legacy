//! 提取阶段：从已解密的本地数据库读取聊天记录，并写入 [`Store`]。
//!
//! 数据来源用 trait 抽象：当前只有 `Dev*` 两个实现，分别读微信 `db_storage` 和 QQ
//! `nt_msg_export.db`。以后要支持官方 JSON、其他工具或远端来源，新增实现即可，不必
//! 改动存储或模型。

pub mod dev;
pub mod error;

use myrror_common::{QqChatInfo, QqMessage};
use myrror_store::Store;

pub use dev::{DevQqExtractor, DevWeChatExtractor};
pub use error::ExtractError;

/// 微信提取器：读取数据源并写入 store。
#[async_trait::async_trait]
pub trait WeChatExtractor {
    /// 执行提取。没有 `server_id` 的消息会被跳过，数量计入
    /// [`ExtractStats::skipped_without_server_id`]。
    async fn extract(&self, store: &Store) -> Result<ExtractStats, ExtractError>;
}

/// QQ 提取器：读取数据源并写入 store。
#[async_trait::async_trait]
pub trait QqExtractor {
    /// 执行提取。每个会话是一个 [`QqChatExport`]。
    async fn extract(&self, store: &Store) -> Result<ExtractStats, ExtractError>;
}

/// 一次提取的统计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExtractStats {
    /// 新写入的消息数（去重后）。
    pub inserted: usize,
    /// 因缺少有效 `server_id` 而跳过的消息数（仅微信）。
    pub skipped_without_server_id: usize,
    /// 处理的会话数（仅 QQ）。
    pub chats: usize,
}

/// 一个 QQ 会话的提取结果。
#[derive(Debug, Clone)]
pub struct QqChatExport {
    /// 会话信息，必定存在。
    pub info: QqChatInfo,
    /// 按时间排序的消息。
    pub messages: Vec<QqMessage>,
}
