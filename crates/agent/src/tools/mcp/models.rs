//! MCP 服务启动配置与远程工具描述。

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 一个 MCP 服务的启动配置。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    /// 启动命令。
    pub command: String,

    /// 命令参数。
    #[serde(default)]
    pub args: Vec<String>,
}

/// MCP 工具的描述。
#[derive(Debug, Clone)]
pub struct McpToolInfo {
    /// 工具名。
    pub name: String,

    /// 描述。
    pub description: String,

    /// 参数的 JSON Schema。
    pub parameters: Value,
}
