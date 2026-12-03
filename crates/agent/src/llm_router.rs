//! 供应商配置、模型选择与进程内路由。
pub mod config;
pub mod route;
pub mod router;

pub use config::{ModelConfig, Protocol, Provider, ProviderRegistry, TargetView};
pub use route::{RouteConfig, RoutedModel};
pub use router::build_client;
