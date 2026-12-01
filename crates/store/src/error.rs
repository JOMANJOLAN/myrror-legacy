//! 存储层错误。

/// 访问 SQLite 或序列化数据时的错误。
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// SQLite 错误。
    #[error("sqlite error: {0}")]
    Sqlite(#[source] sqlx::Error),

    /// 迁移错误。
    #[error("migration error: {0}")]
    Migrate(#[source] sqlx::migrate::MigrateError),

    /// JSON 错误。
    #[error("json error: {0}")]
    Json(#[source] serde_json::Error),

    /// I/O 错误。
    #[error("io error: {0}")]
    Io(#[source] std::io::Error),

    /// 数据不一致或参数错误。
    #[error("data error: {0}")]
    Data(String),
}
