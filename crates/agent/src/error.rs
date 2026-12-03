//! Agent 错误类型。

/// Agent 运行期间可能出现的错误。
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    /// 模型调用失败。
    #[error("llm error: {0}")]
    Llm(#[source] LlmError),

    /// 工具执行失败。
    #[error("tool error: {0}")]
    Tool(String),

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
