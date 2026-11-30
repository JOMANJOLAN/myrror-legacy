//! 模型配置与选择。

pub mod config;
pub mod router;

pub use config::{ModelConfig, ModelRegistry, Protocol};
pub use router::build_client;
