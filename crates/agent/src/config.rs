//! 应用运行配置。缺省字段使用默认值，配置在入口加载并传给各模块。

pub mod files;

use crate::AgentError;
pub use files::ConfigPaths;
use myrror_store::config::{QueryConfig, StoreConfig};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppConfig {
    pub agent: AgentConfig,

    pub database: StoreConfig,

    pub query: QueryConfig,

    pub logging: LoggingConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentConfig {
    pub providers_file: PathBuf,

    pub max_steps: u32,

    pub max_output_tokens: Option<u32>,

    pub instructions_file: Option<PathBuf>,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            providers_file: PathBuf::from("providers.json"),
            max_steps: 10,
            max_output_tokens: None,
            instructions_file: None,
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
    pub fn load(paths: &ConfigPaths) -> Result<Self, AgentError> {
        let config = match std::fs::read_to_string(&paths.app_file) {
            Ok(text) => serde_json::from_str::<Self>(&text).map_err(AgentError::Json)?,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(err) => return Err(AgentError::Io(err)),
        };

        config.validate()?;
        paths.validate_files(&config)?;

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

        if self.agent.providers_file.as_os_str().is_empty() {
            return Err(AgentError::Config(
                "agent.providers_file cannot be empty".into(),
            ));
        }

        self.database.validate().map_err(AgentError::Store)?;
        self.query.validate().map_err(AgentError::Store)?;
        tracing_subscriber::EnvFilter::try_new(&self.logging.filter)
            .map_err(|err| AgentError::Config(format!("invalid logging.filter: {err}")))?;

        Ok(())
    }

    pub fn instructions(&self, paths: &ConfigPaths) -> Result<Option<String>, AgentError> {
        match &self.agent.instructions_file {
            Some(path) => std::fs::read_to_string(paths.resolve(path))
                .map(Some)
                .map_err(AgentError::Io),
            None => Ok(Some(
                include_str!("../../../config/prompts/reflection.md").into(),
            )),
        }
    }
}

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
