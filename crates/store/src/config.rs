//! 数据库连接池与 Agent 查询的运行配置。

use crate::StoreError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 数据库存储配置。path 由应用层解析，显式传给 Store。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StoreConfig {
    pub path: Option<PathBuf>,

    pub write_pool: WritePoolConfig,

    pub query_pool: QueryPoolConfig,

    pub journal_mode: JournalMode,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            path: None,
            write_pool: WritePoolConfig::default(),
            query_pool: QueryPoolConfig::default(),
            journal_mode: JournalMode::Wal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WritePoolConfig {
    pub max_connections: u32,
}

impl Default for WritePoolConfig {
    fn default() -> Self {
        Self { max_connections: 5 }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalMode {
    Wal,
    Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QueryPoolConfig {
    pub max_connections: u32,

    pub acquire_timeout_ms: u64,

    pub busy_timeout_ms: u64,

    pub max_lifetime_ms: Option<u64>,

    pub idle_timeout_ms: Option<u64>,
}

impl Default for QueryPoolConfig {
    fn default() -> Self {
        Self {
            max_connections: 4,
            acquire_timeout_ms: 2000,
            busy_timeout_ms: 100,
            max_lifetime_ms: None,
            idle_timeout_ms: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QueryConfig {
    pub max_rows: usize,

    pub max_result_bytes: usize,

    pub max_sql_bytes: usize,

    pub max_parameters: usize,

    pub max_parameter_bytes: usize,

    pub max_columns: usize,

    pub max_vm_steps: u64,

    pub budget_ms: u64,
}

impl Default for QueryConfig {
    fn default() -> Self {
        Self {
            max_rows: 200,
            max_result_bytes: 65_536,
            max_sql_bytes: 16_384,
            max_parameters: 128,
            max_parameter_bytes: 65_536,
            max_columns: 128,
            max_vm_steps: 1_000_000,
            budget_ms: 2000,
        }
    }
}

impl StoreConfig {
    pub fn validate(&self) -> Result<(), StoreError> {
        bounded(
            "database.write_pool.max_connections",
            u64::from(self.write_pool.max_connections),
            1,
            64,
        )?;
        bounded(
            "database.query_pool.max_connections",
            u64::from(self.query_pool.max_connections),
            1,
            64,
        )?;
        bounded(
            "database.query_pool.acquire_timeout_ms",
            self.query_pool.acquire_timeout_ms,
            1,
            300_000,
        )?;
        bounded(
            "database.query_pool.busy_timeout_ms",
            self.query_pool.busy_timeout_ms,
            0,
            300_000,
        )?;

        for (name, value) in [
            (
                "database.query_pool.max_lifetime_ms",
                self.query_pool.max_lifetime_ms,
            ),
            (
                "database.query_pool.idle_timeout_ms",
                self.query_pool.idle_timeout_ms,
            ),
        ] {
            if let Some(value) = value {
                bounded(name, value, 1, 86_400_000)?;
            }
        }

        Ok(())
    }
}

impl QueryConfig {
    pub fn validate(&self) -> Result<(), StoreError> {
        for (name, value, min, max) in [
            ("query.max_rows", self.max_rows as u64, 1, 10_000),
            (
                "query.max_result_bytes",
                self.max_result_bytes as u64,
                256,
                16_777_216,
            ),
            (
                "query.max_sql_bytes",
                self.max_sql_bytes as u64,
                64,
                262_144,
            ),
            ("query.max_parameters", self.max_parameters as u64, 1, 1024),
            (
                "query.max_parameter_bytes",
                self.max_parameter_bytes as u64,
                64,
                16_777_216,
            ),
            ("query.max_columns", self.max_columns as u64, 1, 2000),
            ("query.max_vm_steps", self.max_vm_steps, 1000, 1_000_000_000),
            ("query.budget_ms", self.budget_ms, 1, 300_000),
        ] {
            bounded(name, value, min, max)?;
        }

        Ok(())
    }
}

fn bounded(name: &str, value: u64, min: u64, max: u64) -> Result<(), StoreError> {
    if !(min..=max).contains(&value) {
        return Err(StoreError::Data(format!(
            "{name} must be between {min} and {max}"
        )));
    }

    Ok(())
}
