//! Agent 错误类型。
//!
//! 按失败所属阶段区分模型、工具、配置、执行流程与存储错误。
//!
//! #[source] 保留错误来源链，不自动生成类型转换；调用点仍显式 map_err。
//! Llm / Store / Io / Json 保留底层原因，Tool / Config / Run 描述所属业务阶段。

/// Agent 运行期间可能出现的错误。
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    /// 模型调用失败。
    #[error("llm error: {0}")]
    Llm(#[source] LlmError),

    /// 工具执行失败。
    #[error("tool error: {0}")]
    Tool(String),

    /// MCP 连接、协议调用或远端工具拒绝。
    #[error("mcp error: {0}")]
    Mcp(#[source] McpError),

    /// 检索向量或索引不满足要求。
    #[error("retrieval error: {0}")]
    Retrieval(#[source] RetrievalError),

    /// 配置错误。
    #[error("config error: {0}")]
    Config(String),

    /// 执行流程错误（步数上限等）。
    #[error("run error: {0}")]
    Run(String),

    /// 文件读写失败。
    #[error("io error: {0}")]
    Io(#[source] std::io::Error),

    /// JSON 序列化/反序列化失败。
    #[error("json error: {0}")]
    Json(#[source] serde_json::Error),

    /// 存储访问失败。
    #[error("store error: {0}")]
    Store(#[source] myrror_store::StoreError),

    /// 尚未实现的路径。
    #[error("not implemented: {0}")]
    NotImplemented(String),
}

#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("model request timed out")]
    RequestTimeout,

    #[error("model stream ended before returning data")]
    EmptyStream,

    #[error("model stream stalled")]
    StreamTimeout,

    #[error("openai error: {0}")]
    OpenAIError(#[source] async_openai::error::OpenAIError),
}

/// MCP 失败阶段；协议错误保留原始来源，不依赖错误字符串分类。
/// 各 SDK 阶段的底层错误由 anyhow::Error 承载，保留来源链并支持附加上下文；
/// 枚举分支继续标明失败阶段，便于调用方按类型处理。
#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("server process could not start: {0}")]
    Start(#[source] std::io::Error),

    #[error("initialization failed: {0}")]
    Initialize(#[source] anyhow::Error),

    #[error("tool discovery failed: {0}")]
    Discovery(#[source] anyhow::Error),

    #[error("tool call failed: {0}")]
    Call(#[source] anyhow::Error),

    #[error("shutdown failed: {0}")]
    Shutdown(#[source] anyhow::Error),

    #[error("arguments must be a JSON object")]
    InvalidArguments,

    /// 远端工具正常返回协议响应，但将执行结果标为失败；保留完整结果给 Agent。
    #[error("remote tool returned an error: {0}")]
    ToolRejected(String),
}

/// 当前内存检索的输入错误；尚无嵌入模型后端，不预设其网络错误。
#[derive(Debug, thiserror::Error)]
pub enum RetrievalError {
    #[error("query vector must be nonempty and finite")]
    InvalidQueryVector,

    #[error("indexed vectors must be finite and match query dimensions")]
    IncompatibleIndex,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn mcp_errors_keep_context_and_the_underlying_source() {
        let source = anyhow::Error::new(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "fixture transport failure",
        ))
        .context("fixture request context");
        let error = AgentError::Mcp(McpError::Call(source));
        let context = error.source().unwrap().source().unwrap();

        assert_eq!(context.to_string(), "fixture request context");
        assert_eq!(
            context
                .source()
                .unwrap()
                .downcast_ref::<std::io::Error>()
                .unwrap()
                .kind(),
            std::io::ErrorKind::BrokenPipe
        );
    }

    #[test]
    fn mcp_call_errors_keep_the_original_source_chain() {
        let error = AgentError::Mcp(McpError::Call(anyhow::Error::new(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "fixture transport failure",
        ))));

        let mcp = error.source().unwrap();

        assert!(mcp.downcast_ref::<McpError>().is_some());
        assert_eq!(
            mcp.source()
                .unwrap()
                .downcast_ref::<std::io::Error>()
                .unwrap()
                .kind(),
            std::io::ErrorKind::BrokenPipe
        );
    }
}
