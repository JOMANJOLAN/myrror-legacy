//! QQ 与微信各自的来源适配协议。
//!
//! 工具输出格式与主机环境可能变化，具体适配器负责转换为 common 的本平台数据。
//! 两个 trait 分别维护平台语义，不接收 Store，也不提供跨平台统一消息对象。

use crate::ExtractError;
use myrror_common::chat::{QqImport, WeChatImport};

pub mod dev;

/// 将一种工具的资料转换为 Qq 规范化输入，不接收或操作数据库。
/// 当前是同步的本地材料解析；异步入口应将较大的阻塞提取放到阻塞任务中运行。
/// 与另一平台的 Extractor 独立，不能用统一消息对象抹平身份或内容差异。
pub trait QqExtractor: Send + Sync {
    /// 读取与规范化；有效性过滤和来源字段解释属于实现，去重落库交给 Store。
    fn extract(&self) -> Result<QqImport, ExtractError>;
}

/// 将一种工具的资料转换为 WeChat 规范化输入，不接收或操作数据库。
/// 当前是同步的本地材料解析；异步入口应将较大的阻塞提取放到阻塞任务中运行。
/// 与另一平台的 Extractor 独立，不能用统一消息对象抹平身份或内容差异。
pub trait WeChatExtractor: Send + Sync {
    /// 读取与规范化；有效性过滤和来源字段解释属于实现，去重落库交给 Store。
    fn extract(&self) -> Result<WeChatImport, ExtractError>;
}
