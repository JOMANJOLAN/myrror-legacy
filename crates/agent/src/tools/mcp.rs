//! MCP 客户端与 MCP 工具。
//!
//! 外部 MCP 服务提供的工具会被包装成 [`crate::tools::Tool`]，和内置工具一起注册进工具箱。
//! 每个远程工具独立包装为 Tool；MCP 还支持资源、提示等能力，并非只有传输。
//! 当前只接 stdio 子进程，不自动启动或注册到桌面会话。

mod client;
mod models;
mod tool;

pub use client::McpClient;
pub use models::{McpServerConfig, McpToolInfo};
pub use tool::McpTool;
