//! 按供应商/模型目标或命名路由构建客户端。
use super::{ProviderRegistry, RoutedModel};
use crate::{
    AgentError,
    llm::{ChatCompletionClient, ChatModel},
};
use std::sync::Arc;

pub fn build_client(
    registry: &ProviderRegistry,
    target: &str,
) -> Result<Arc<dyn ChatModel>, AgentError> {
    registry.validate()?;

    if let Some(route) = target
        .strip_prefix("route:")
        .and_then(|id| registry.routes.get(id))
    {
        let endpoints = route
            .targets
            .iter()
            .take(if route.failover {
                route.targets.len()
            } else {
                1
            })
            .map(|target| direct_client(registry, target).map(|client| (target.clone(), client)))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(Arc::new(RoutedModel::new(route.clone(), endpoints)));
    }

    direct_client(registry, target)
}

fn direct_client(
    registry: &ProviderRegistry,
    target: &str,
) -> Result<Arc<dyn ChatModel>, AgentError> {
    let (provider, model) = registry.resolve_model(target)?;
    Ok(Arc::new(ChatCompletionClient::new(provider, model)?))
}
