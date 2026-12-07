//! MCP 连接生命周期、工具发现与调用。

use super::{McpServerConfig, McpToolInfo};
use crate::error::{AgentError, McpError};
use rmcp::{
    RoleClient, ServiceExt, model::CallToolRequestParams, service::RunningService,
    transport::TokioChildProcess,
};
use serde_json::Value;

/// MCP 客户端。
pub struct McpClient {
    service: RunningService<RoleClient, ()>,
}

impl McpClient {
    /// 启动配置指定的程序并完成 MCP 握手。command 是程序路径，不按 shell 命令解析。
    pub async fn connect(config: McpServerConfig) -> Result<Self, AgentError> {
        if config.command.trim().is_empty() {
            return Err(AgentError::Config("MCP command must not be empty".into()));
        }

        let mut command = tokio::process::Command::new(&config.command);
        command.args(&config.args);
        // 桌面程序启动后台服务时不弹出额外控制台窗口。
        #[cfg(windows)]
        command.creation_flags(0x08000000);

        let transport = TokioChildProcess::new(command)
            .map_err(|error| AgentError::Mcp(McpError::Start(error)))?;
        let service = ()
            .serve(transport)
            .await
            .map_err(|error| AgentError::Mcp(McpError::Initialize(anyhow::Error::new(error))))?;

        Ok(Self { service })
    }

    /// 列出所有分页中的工具；保留服务器声明的参数 JSON Schema。
    pub async fn list_tools(&self) -> Result<Vec<McpToolInfo>, AgentError> {
        let tools = self
            .service
            .list_all_tools()
            .await
            .map_err(|error| AgentError::Mcp(McpError::Discovery(anyhow::Error::new(error))))?;

        Ok(tools
            .into_iter()
            .map(|tool| McpToolInfo {
                name: tool.name.into_owned(),
                description: tool
                    .description
                    .map(|text| text.into_owned())
                    .unwrap_or_default(),
                parameters: Value::Object((*tool.input_schema).clone()),
            })
            .collect())
    }

    /// 调用工具并返回完整 MCP JSON 结果，不丢弃结构化内容和非文本内容。
    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<String, AgentError> {
        let arguments = match arguments {
            Value::Object(arguments) => arguments,
            Value::Null => serde_json::Map::new(),
            _ => {
                return Err(AgentError::Mcp(McpError::InvalidArguments));
            }
        };

        let result = self
            .service
            .call_tool(CallToolRequestParams::new(name.to_owned()).with_arguments(arguments))
            .await
            .map_err(|error| AgentError::Mcp(McpError::Call(anyhow::Error::new(error))))?;
        let content = serde_json::to_string(&result).map_err(AgentError::Json)?;

        if result.is_error == Some(true) {
            return Err(AgentError::Mcp(McpError::ToolRejected(content)));
        }

        Ok(content)
    }

    /// 消费客户端并等待连接关闭；所有 McpTool 持有者释放后才可取得独占所有权。
    /// 未显式关闭时 RunningService 的 Drop 仍会取消服务并清理子进程。
    pub async fn close(self) -> Result<(), AgentError> {
        self.service
            .cancel()
            .await
            .map_err(|error| AgentError::Mcp(McpError::Shutdown(anyhow::Error::new(error))))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{Tool, mcp::McpTool};
    use std::sync::Arc;

    #[tokio::test]
    async fn missing_executable_returns_an_error() {
        let result = McpClient::connect(McpServerConfig {
            command: "myrror-test-command-that-does-not-exist".into(),
            args: Vec::new(),
        })
        .await;
        assert!(matches!(result, Err(AgentError::Mcp(McpError::Start(_)))));
    }

    #[derive(Clone)]
    struct TestServer;

    impl rmcp::ServerHandler for TestServer {
        async fn list_tools(
            &self,
            request: Option<rmcp::model::PaginatedRequestParams>,
            _context: rmcp::service::RequestContext<rmcp::RoleServer>,
        ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
            let mut result = rmcp::model::ListToolsResult::default();
            let second_page = request.and_then(|request| request.cursor).is_some();
            result.tools.push(rmcp::model::Tool::new(
                if second_page { "fail" } else { "echo" },
                "Test tool",
                serde_json::json!({"type": "object"})
                    .as_object()
                    .unwrap()
                    .clone(),
            ));
            result.next_cursor = (!second_page).then(|| "second".into());
            Ok(result)
        }

        async fn call_tool(
            &self,
            request: rmcp::model::CallToolRequestParams,
            _context: rmcp::service::RequestContext<rmcp::RoleServer>,
        ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
            let content = vec![rmcp::model::ContentBlock::text("fixture")];
            let mut result = if request.name == "fail" {
                rmcp::model::CallToolResult::error(content)
            } else {
                rmcp::model::CallToolResult::success(content)
            };
            result.structured_content = Some(serde_json::json!({"answer": 42}));
            Ok(result.into())
        }
    }

    #[tokio::test]
    async fn discovers_pages_preserves_results_and_propagates_tool_errors() {
        let (server_transport, client_transport) = tokio::io::duplex(8192);
        let server_task = tokio::spawn(async move {
            TestServer
                .serve(server_transport)
                .await
                .unwrap()
                .waiting()
                .await
                .unwrap();
        });
        let client = McpClient {
            service: ().serve(client_transport).await.unwrap(),
        };
        let client = Arc::new(client);

        let tools = client.list_tools().await.unwrap();
        assert_eq!(
            tools
                .iter()
                .map(|tool| tool.name.as_str())
                .collect::<Vec<_>>(),
            ["echo", "fail"]
        );
        let tool = McpTool::new(client.clone(), tools[0].clone());
        assert!(tool.requires_confirmation());
        assert_eq!(tool.parameters()["type"], "object");
        drop(tool);

        let result = client
            .call_tool("echo", serde_json::json!({}))
            .await
            .unwrap();
        let result: Value = serde_json::from_str(&result).unwrap();
        assert_eq!(result["structuredContent"]["answer"], 42);
        assert_eq!(result["content"][0]["text"], "fixture");
        assert!(matches!(
            client.call_tool("fail", Value::Null).await,
            Err(AgentError::Mcp(McpError::ToolRejected(_)))
        ));
        assert!(matches!(
            client.call_tool("echo", serde_json::json!([])).await,
            Err(AgentError::Mcp(McpError::InvalidArguments))
        ));

        match Arc::try_unwrap(client) {
            Ok(client) => client.close().await.unwrap(),
            Err(_) => panic!("client still shared"),
        }
        server_task.await.unwrap();
    }
}
