//! 应用运行配置。缺省字段使用默认值，配置在入口加载并传给各模块。
//!
//! AppConfig 定义并校验运行参数，ConfigPaths 决定文件位置；入口加载后将配置传给 Agent / Store。
//! 供应商凭据单独保存；ConfigPaths 负责文件位置，配置结构只负责参数含义。
//! 文件位置由 MYRROR_HOME 主目录统一确定；开发构建通过 dotenvy 加载 .env，详见 docs/configuration.md。

use crate::AgentError;
use myrror_store::config::{QueryConfig, StoreConfig};
use serde::{Deserialize, Serialize};

pub mod files;

pub use files::{ConfigPaths, load_environment};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppConfig {
    pub ui: UiConfig,

    pub agent: AgentConfig,

    pub database: StoreConfig,

    pub query: QueryConfig,

    pub logging: LoggingConfig,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum UiLocale {
    #[default]
    #[serde(rename = "system")]
    System,

    #[serde(rename = "zh-CN")]
    ZhCn,

    #[serde(rename = "en")]
    En,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiConfig {
    pub locale: UiLocale,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentConfig {
    pub max_steps: u32,

    pub max_output_tokens: Option<u32>,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            max_steps: 10,
            max_output_tokens: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LoggingConfig {
    pub filter: String,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            filter: "info".into(),
        }
    }
}

impl AppConfig {
    /// 读取应用配置；文件不存在时使用结构默认值，但解析、读取及校验错误仍返回调用方。
    /// 参数校验与文件路径冲突预检完成后才交给业务模块，不在此选择默认供应商或模型。
    pub fn load(paths: &ConfigPaths) -> Result<Self, AgentError> {
        let config = match std::fs::read_to_string(&paths.app_file) {
            Ok(text) => serde_json::from_str::<Self>(&text).map_err(AgentError::Json)?,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(err) => return Err(AgentError::Io(err)),
        };

        config.validate()?;
        paths.validate()?;

        Ok(config)
    }

    pub fn validate(&self) -> Result<(), AgentError> {
        if !(1..=1000).contains(&self.agent.max_steps) {
            return Err(AgentError::Config(
                "agent.max_steps must be between 1 and 1000".into(),
            ));
        }

        if self.agent.max_output_tokens == Some(0) {
            return Err(AgentError::Config(
                "agent.max_output_tokens must be positive".into(),
            ));
        }

        self.database.validate().map_err(AgentError::Store)?;
        self.query.validate().map_err(AgentError::Store)?;

        tracing_subscriber::EnvFilter::try_new(&self.logging.filter)
            .map_err(|err| AgentError::Config(format!("invalid logging.filter: {err}")))?;

        Ok(())
    }

    /// 优先读取主目录内的提示词；文件不存在时使用内置内容，其他读取错误仍报错。
    pub fn instructions(&self, paths: &ConfigPaths) -> Result<Option<String>, AgentError> {
        if let Some(path) = &paths.instructions_file {
            match std::fs::read_to_string(path) {
                Ok(text) => return Ok(Some(text)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(AgentError::Io(error)),
            }
        }

        Ok(Some(
            include_str!("../../../config/prompts/reflection.md").into(),
        ))
    }
}

/// RUST_LOG 优先于 logging.filter；路径覆盖与日志过滤等环境变量分别由对应边界解释。
pub fn init_logging(config: &LoggingConfig) -> Result<(), AgentError> {
    let filter = match std::env::var("RUST_LOG") {
        Ok(value) => tracing_subscriber::EnvFilter::try_new(value),
        Err(_) => tracing_subscriber::EnvFilter::try_new(&config.filter),
    }
    .map_err(|err| AgentError::Config(format!("invalid logging filter: {err}")))?;

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .try_init()
        .map_err(|err| AgentError::Config(format!("logging initialization failed: {err}")))
}
