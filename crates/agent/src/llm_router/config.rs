//! 供应商中心配置。结构参考 cc-switch，由 Myrror 独立保存；不读取旧模型配置。
//!
//! 例如 providers["deepseek"].models 中 id="flash"、model="deepseek-flash"：
//! model:deepseek:flash 是应用内的稳定选择键，真正发给 API 的名称是 deepseek-flash。
//! route:daily 则先找到 daily 路由，再按它的 targets 选择具体模型；resolve_model 不解析路由。
//! JSON 使用 camelCase（如 baseUrl / apiKeyEnv），Serde 转为 Rust 的 snake_case 字段。

use super::RouteConfig;
use crate::AgentError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    #[default]
    ChatCompletions,
}

/// 一个供应商下的模型。ID 是稳定引用，model 是发给供应商的实际模型名称。
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelConfig {
    pub id: String,

    pub model: String,

    #[serde(default)]
    pub stream: bool,

    #[serde(default)]
    pub extra_body: Option<Value>,
}

/// 供应商的 URL 与凭据由其下的模型共享，不在各模型中复制密钥。
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provider {
    pub id: String,

    pub name: String,

    pub provider_type: String,

    pub base_url: String,

    #[serde(default)]
    pub api_key: Option<String>,

    #[serde(default)]
    pub api_key_env: Option<String>,

    #[serde(default)]
    pub protocol: Protocol,

    pub models: Vec<ModelConfig>,

    #[serde(default)]
    pub website_url: Option<String>,

    #[serde(default)]
    pub notes: Option<String>,

    #[serde(default)]
    pub sort_index: u32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderRegistry {
    pub providers: HashMap<String, Provider>,

    #[serde(default)]
    pub routes: HashMap<String, RouteConfig>,

    #[serde(default)]
    pub current_target: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetView {
    pub key: String,

    pub label: String,

    pub is_route: bool,
}

impl ProviderRegistry {
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, AgentError> {
        Self::from_json(&std::fs::read_to_string(path).map_err(AgentError::Io)?)
    }

    /// 只反序列化结构；入口还需调用 validate 检查跨字段引用与配置语义。
    pub fn from_json(text: &str) -> Result<Self, AgentError> {
        serde_json::from_str(text).map_err(AgentError::Json)
    }

    pub fn resolve_model(&self, key: &str) -> Result<(&Provider, &ModelConfig), AgentError> {
        // model:deepseek:flash → (deepseek, flash)，分别查供应商 map 和该供应商的模型列表。
        let (provider_id, model_id) = key
            .strip_prefix("model:")
            .and_then(|key| key.split_once(':'))
            .ok_or_else(|| AgentError::Config("invalid provider/model target".into()))?;

        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| AgentError::Config("target provider does not exist".into()))?;

        let model = provider
            .models
            .iter()
            .find(|model| model.id == model_id)
            .ok_or_else(|| AgentError::Config("target model does not exist".into()))?;

        Ok((provider, model))
    }

    pub fn contains_target(&self, key: &str) -> bool {
        key.strip_prefix("route:")
            .is_some_and(|id| self.routes.contains_key(id))
            || self.resolve_model(key).is_ok()
    }

    pub fn targets(&self) -> Vec<TargetView> {
        let mut providers = self.providers.values().collect::<Vec<_>>();

        providers
            .sort_by(|a, b| (a.sort_index, &a.name, &a.id).cmp(&(b.sort_index, &b.name, &b.id)));

        let mut targets = Vec::new();

        for provider in providers {
            for model in &provider.models {
                targets.push(TargetView {
                    key: format!("model:{}:{}", provider.id, model.id),
                    label: format!("{} / {}", provider.name, model.model),
                    is_route: false,
                });
            }
        }

        let mut routes = self.routes.iter().collect::<Vec<_>>();
        routes.sort_by(|a, b| a.1.name.cmp(&b.1.name));

        targets.extend(routes.into_iter().map(|(id, route)| TargetView {
            key: format!("route:{id}"),
            label: route.name.clone(),
            is_route: true,
        }));

        targets
    }

    pub fn target_id(&self, override_id: Option<&str>) -> Result<String, AgentError> {
        let key = override_id
            .map(str::to_owned)
            .or_else(|| self.current_target.clone())
            .or_else(|| self.targets().first().map(|target| target.key.clone()))
            .ok_or_else(|| {
                AgentError::Config("尚未配置供应商，请打开设置添加供应商与模型。".into())
            })?;

        if !self.contains_target(&key) {
            return Err(AgentError::Config("selected target does not exist".into()));
        }

        Ok(key)
    }

    pub fn validate(&self) -> Result<(), AgentError> {
        // 上限约束配置规模；后续分别校验身份、地址、模型和路由引用，不在这里发网络请求。
        if self.providers.len() > 128 || self.routes.len() > 128 {
            return Err(AgentError::Config("too many providers or routes".into()));
        }

        for (id, provider) in &self.providers {
            valid_id(id)?;

            if provider.id != *id
                || provider.name.trim().is_empty()
                || provider.provider_type.trim().is_empty()
                || provider.models.is_empty()
                || provider.models.len() > 128
            {
                return Err(AgentError::Config(
                    "invalid provider identity, name or models".into(),
                ));
            }

            // URL 仅负责服务地址，凭据走独立字段；query / fragment 会干扰 SDK 追加路径。
            let url = reqwest::Url::parse(&provider.base_url)
                .map_err(|_| AgentError::Config("invalid provider URL".into()))?;

            if !matches!(url.scheme(), "https" | "http")
                || url.host_str().is_none()
                || !url.username().is_empty()
                || url.password().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
            {
                return Err(AgentError::Config(
                    "provider URL must be http(s) without embedded credentials".into(),
                ));
            }

            if provider
                .api_key
                .as_ref()
                .is_some_and(|key| key.chars().any(char::is_control))
            {
                return Err(AgentError::Config(
                    "API key contains control characters".into(),
                ));
            }

            // 同一供应商内 ID 唯一，否则 model:p:m 无法唯一定位；不同供应商允许相同模型 ID。
            let mut models = HashSet::new();

            for model in &provider.models {
                valid_id(&model.id)?;
                if !models.insert(&model.id)
                    || model.model.trim().is_empty()
                    || model
                        .extra_body
                        .as_ref()
                        .is_some_and(|value| !value.is_object())
                {
                    return Err(AgentError::Config(
                        "invalid or duplicate provider model".into(),
                    ));
                }
            }
        }

        for (id, route) in &self.routes {
            valid_id(id)?;

            if route.name.trim().is_empty() {
                return Err(AgentError::Config("route name is required".into()));
            }

            route.validate()?;

            let mut seen = HashSet::new();

            // 路由只引用已存在的具体模型，不递归嵌套路由；重复目标也不能提供额外回退能力。
            for target in &route.targets {
                self.resolve_model(target)?;
                if !seen.insert(target) {
                    return Err(AgentError::Config("duplicate route target".into()));
                }
            }
        }

        if self
            .current_target
            .as_ref()
            .is_some_and(|key| !self.contains_target(key))
        {
            return Err(AgentError::Config("selected target does not exist".into()));
        }

        Ok(())
    }
}

fn valid_id(id: &str) -> Result<(), AgentError> {
    if id.is_empty() || id != id.trim() || id.contains(':') || id.chars().any(char::is_control) {
        return Err(AgentError::Config(
            "IDs must be stable, nonempty and contain no colon or control character".into(),
        ));
    }
    Ok(())
}
