//! 仅校验应用和供应商配置，不打开数据库，不发送模型请求或输出凭据。
//!
//! 模型目标与凭据仅使用 providers.json 中的设置，不接受临时目标覆盖。

use agent::{
    config::{AppConfig, ConfigPaths, load_environment},
    llm_router::{ProviderRegistry, build_client},
};
use anyhow::{Context, Result};

fn main() -> Result<()> {
    load_environment().context("failed to load development environment")?;
    let paths = ConfigPaths::from_env().context("failed to locate application configuration")?;
    AppConfig::load(&paths).context("failed to load application configuration")?;

    let registry = ProviderRegistry::from_file(&paths.providers_file)
        .context("failed to load provider configuration")?;
    registry
        .validate()
        .context("invalid provider configuration")?;

    let target = registry
        .target_id()
        .context("failed to resolve model target")?;
    let _client = build_client(&registry, &target).context("failed to build model client")?;

    println!(
        "Provider configuration is valid: {} provider(s), {} model(s), {} route(s).",
        registry.providers.len(),
        registry
            .providers
            .values()
            .map(|provider| provider.models.len())
            .sum::<usize>(),
        registry.routes.len()
    );

    Ok(())
}
