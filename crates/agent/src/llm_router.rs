//! 模型配置与选择。

pub mod config;
pub mod router;

pub use config::{ModelConfig, ModelRegistry, Protocol, default_db_path, find_model_config};
pub use router::build_client;
