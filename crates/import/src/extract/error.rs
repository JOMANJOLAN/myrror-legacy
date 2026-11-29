//! 提取层错误。

/// 读取本地数据库或写入存储时可能出现的错误。
#[derive(Debug, thiserror::Error)]
pub enum ExtractError {
    /// SQLite 读写失败。
    #[error("SQLite 错误: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// 文件或目录访问失败。
    #[error("I/O 错误: {0}")]
    Io(#[from] std::io::Error),
    /// JSON 序列化失败。
    #[error("JSON 错误: {0}")]
    Json(#[from] serde_json::Error),
    /// 数据库结构不符合预期。
    #[error("数据库结构不符合预期: {0}")]
    Schema(String),
}
