//! MCP 客户端与 MCP 工具。
//!
//! 外部 MCP 服务提供的工具会被包装成 [`Tool`]，和内置工具一起注册进工具箱。
//! 连接、列举、调用的实现留待接入 `rmcp`。

use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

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

/// MCP 客户端。
pub struct McpClient {
    #[allow(dead_code)] // 骨架：连接实现后使用
    config: McpServerConfig,
}

impl McpClient {
    /// 连接 MCP 服务。
    pub async fn connect(_config: McpServerConfig) -> Result<Self, AgentError> {
        todo!("McpClient::connect is not implemented")
    }

    /// 列出服务提供的工具。
    pub async fn list_tools(&self) -> Result<Vec<McpToolInfo>, AgentError> {
        todo!("McpClient::list_tools is not implemented")
    }

    /// 调用一个工具。
    pub async fn call_tool(&self, _name: &str, _arguments: Value) -> Result<String, AgentError> {
        todo!("McpClient::call_tool is not implemented")
    }
}

/// 包装成 Agent 工具的 MCP 工具。
pub struct McpTool {
    client: Arc<McpClient>,
    info: McpToolInfo,
}

impl McpTool {
    /// 创建 MCP 工具。
    pub fn new(client: Arc<McpClient>, info: McpToolInfo) -> Self {
        Self { client, info }
    }
}

#[async_trait::async_trait]
impl Tool for McpTool {
    fn name(&self) -> &str {
        &self.info.name
    }

    fn description(&self) -> &str {
        &self.info.description
    }

    fn parameters(&self) -> Value {
        self.info.parameters.clone()
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        self.client
            .call_tool(&self.info.name, arguments.clone())
            .await
    }
}
