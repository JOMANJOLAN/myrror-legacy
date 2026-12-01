//! 提取层错误。

/// 读取本地数据库或写入存储时可能出现的错误。
#[derive(Debug, thiserror::Error)]
pub enum ExtractError {
    /// SQLite 读写失败。
    #[error("sqlite error: {0}")]
    Sqlite(#[source] rusqlite::Error),

    /// 文件或目录访问失败。
    #[error("io error: {0}")]
    Io(#[source] std::io::Error),

    /// JSON 序列化失败。
    #[error("json error: {0}")]
    Json(#[source] serde_json::Error),

    /// 写入 store 失败。
    #[error("store error: {0}")]
    Store(#[source] myrror_store::StoreError),

    /// 数据库结构不符合预期。
    #[error("schema error: {0}")]
    Schema(String),
}
