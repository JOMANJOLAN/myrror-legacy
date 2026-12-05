//! 外部工具材料读取与规范化错误。

/// 源适配器读取和解析材料时可能出现的错误。
#[derive(Debug, thiserror::Error)]
pub enum ExtractError {
    /// 文件或目录访问失败。
    #[error("io error: {0}")]
    Io(#[source] std::io::Error),

    /// JSON 格式解析失败。
    #[error("json error: {0}")]
    Json(#[source] serde_json::Error),
}
