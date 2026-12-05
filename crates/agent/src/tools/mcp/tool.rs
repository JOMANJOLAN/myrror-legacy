//! 将 MCP 远程工具适配为 Agent 工具。

use super::{McpClient, McpToolInfo};
use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};
use serde_json::Value;
use std::sync::Arc;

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

    // 当前没有可信的远程读写权限配置，沿用人工确认流程，不把外部写操作当作只读工具。
    fn requires_confirmation(&self) -> bool {
        true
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
