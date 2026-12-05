//! Store 本体、连接池生命周期与数据库迁移。

use crate::{
    config::{JournalMode, QueryConfig, QueryPoolConfig, StoreConfig},
    error::StoreError,
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{path::Path, time::Duration};

/// SQLite 存储。
#[derive(Clone)]
pub struct Store {
    pub(crate) pool: SqlitePool,

    pub(crate) query_pool: SqlitePool,

    pub(crate) query_config: QueryConfig,
}

impl Store {
    /// 显式关闭共享连接池，并等待连接释放；克隆的 Store 也会停止接收查询。
    pub async fn close(&self) {
        self.query_pool.close().await;
        self.pool.close().await;
    }

    pub async fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_with_config(path, &StoreConfig::default(), &QueryConfig::default()).await
    }

    /// 使用调用方提供的数据库路径；相对路径在此按进程工作目录转为绝对路径。
    /// 配置只提供连接池和查询参数，不参与文件位置发现。
    pub async fn open_with_config(
        path: impl AsRef<Path>,
        config: &StoreConfig,
        query_config: &QueryConfig,
    ) -> Result<Self, StoreError> {
        config.validate()?;
        query_config.validate()?;

        let path = std::path::absolute(path.as_ref()).map_err(StoreError::Io)?;

        tracing::debug!(path = %path.display(), "opening store");

        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(match config.journal_mode {
                JournalMode::Wal => SqliteJournalMode::Wal,
                JournalMode::Delete => SqliteJournalMode::Delete,
            });
        let pool = SqlitePoolOptions::new()
            .max_connections(config.write_pool.max_connections)
            .connect_with(options)
            .await
            .map_err(StoreError::Sqlite)?;

        sqlx::migrate!("../../migrations")
            .run(&pool)
            .await
            .map_err(StoreError::Migrate)?;

        tracing::debug!(path = %path.display(), "store opened and migrated");
        tracing::debug!(path = %path.display(), "creating read-only query pool");

        let query_pool = query_pool(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(false)
                .read_only(true),
            &config.query_pool,
        );

        Ok(Self {
            pool,
            query_pool,
            query_config: query_config.clone(),
        })
    }

    pub async fn in_memory() -> Result<Self, StoreError> {
        Self::in_memory_with_config(&StoreConfig::default(), &QueryConfig::default()).await
    }

    pub async fn in_memory_with_config(
        config: &StoreConfig,
        query_config: &QueryConfig,
    ) -> Result<Self, StoreError> {
        config.validate()?;
        query_config.validate()?;

        tracing::debug!("opening in-memory store");

        let name = format!(
            "file:myrror-{}?mode=memory&cache=shared",
            uuid::Uuid::new_v4()
        );
        let options = SqliteConnectOptions::new()
            .filename(&name)
            .in_memory(true)
            .shared_cache(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .max_lifetime(None)
            .idle_timeout(None)
            .connect_with(options.clone())
            .await
            .map_err(StoreError::Sqlite)?;

        sqlx::migrate!("../../migrations")
            .run(&pool)
            .await
            .map_err(StoreError::Migrate)?;

        tracing::debug!("creating in-memory read-only query pool");

        let query_pool = query_pool(options, &config.query_pool);

        Ok(Self {
            pool,
            query_pool,
            query_config: query_config.clone(),
        })
    }

    pub fn query_config(&self) -> &QueryConfig {
        &self.query_config
    }
}

/// Agent 查询池独立于业务池，统一管理只读权限、复用和等待预算。
fn query_pool(options: SqliteConnectOptions, config: &QueryPoolConfig) -> SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(config.max_connections)
        .max_lifetime(config.max_lifetime_ms.map(Duration::from_millis))
        .idle_timeout(config.idle_timeout_ms.map(Duration::from_millis))
        .acquire_timeout(Duration::from_millis(config.acquire_timeout_ms))
        .connect_lazy_with(
            options
                .pragma("query_only", "on")
                .busy_timeout(Duration::from_millis(config.busy_timeout_ms)),
        )
}
