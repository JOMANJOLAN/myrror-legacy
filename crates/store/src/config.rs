//! 数据库连接池与 Agent 查询的运行配置。

use crate::StoreError;
use serde::{Deserialize, Serialize};

/// 数据库连接运行参数；文件路径由应用入口通过环境变量提供。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StoreConfig {
    /// 业务写入与普通读取所用的连接池配置，不影响 Agent 只读权限。
    pub write_pool: WritePoolConfig,

    /// Agent 独立只读查询池的连接数量、等待和回收参数。
    pub query_pool: QueryPoolConfig,

    /// 文件数据库的 SQLite 日志模式；不决定数据库路径。
    pub journal_mode: JournalMode,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            write_pool: WritePoolConfig::default(),
            query_pool: QueryPoolConfig::default(),
            journal_mode: JournalMode::Wal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WritePoolConfig {
    /// 本连接池的最大并发连接数；不是工具并行执行的开关。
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
    /// 使用预写日志，读写可并行；默认模式。
    Wal,
    /// 使用回滚日志，提交后删除日志文件。
    Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QueryPoolConfig {
    /// 本连接池的最大并发连接数；不是工具并行执行的开关。
    pub max_connections: u32,

    /// 等待池中可用连接的最长时间，单位毫秒，不计入 SQL 执行预算。
    pub acquire_timeout_ms: u64,

    /// SQLite 遇到锁占用时的等待上限，单位毫秒；0 表示立即失败。
    pub busy_timeout_ms: u64,

    /// 连接从创建起允许使用的最长时间，单位毫秒；None 不设置寿命上限。
    pub max_lifetime_ms: Option<u64>,

    /// 空闲连接回收时间，单位毫秒；None 不启用空闲回收。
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
    /// 单次 Agent 查询最多返回的行数；超过时报告截断。
    pub max_rows: usize,

    /// 查询结果序列化为 JSON 的字节上限，不是 SQLite 内存分配上限。
    pub max_result_bytes: usize,

    /// 输入 SQL 文本的字节上限。
    pub max_sql_bytes: usize,

    /// 单次查询可绑定的标量参数个数上限。
    pub max_parameters: usize,

    /// 参数数组序列化为 JSON 后的字节上限。
    pub max_parameter_bytes: usize,

    /// 查询结果的列数上限。
    pub max_columns: usize,

    /// SQLite 虚拟机指令预算，由进度回调近似检查。
    pub max_vm_steps: u64,

    /// 取得连接后执行查询的时间预算，单位毫秒；不包含连接池等待。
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
