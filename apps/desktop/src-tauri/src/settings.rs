//! 供应商设置。凭据属于供应商，前端只收到是否已设置，不读取旧模型配置。

use crate::{
    error::CommandErrorCode,
    session::{AppState, CONVERSATION_ID, build_agent},
};
use anyhow::{Context, Result};
use myrror_agent::{
    config::{AppConfig, ConfigPaths, files::write_json},
    llm_router::{
        ModelConfig, Protocol, Provider, ProviderRegistry, RouteConfig, TargetView, build_client,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    path::Path,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSettings {
    pub providers: Vec<ProviderView>,

    pub routes: HashMap<String, RouteConfig>,

    pub targets: Vec<TargetView>,

    pub current_target: Option<String>,

    pub effective_target: Option<String>,

    pub override_target: Option<String>,

    pub providers_path: String,

    pub app_path: String,

    pub revision: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: String,

    pub name: String,

    pub provider_type: String,

    pub base_url: String,

    pub api_key_env: Option<String>,

    pub has_api_key: bool,

    pub protocol: Protocol,

    pub models: Vec<ModelConfig>,

    pub website_url: Option<String>,

    pub notes: Option<String>,

    pub sort_index: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveProviderSettings {
    pub providers: Vec<ProviderEdit>,

    pub routes: HashMap<String, RouteConfig>,

    pub current_target: Option<String>,

    pub revision: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderEdit {
    pub id: String,

    pub name: String,

    pub provider_type: String,

    pub base_url: String,

    pub api_key: Option<String>,

    pub api_key_env: Option<String>,

    #[serde(default)]
    pub clear_api_key: bool,

    pub protocol: Protocol,

    pub models: Vec<ModelConfig>,

    pub website_url: Option<String>,

    pub notes: Option<String>,

    #[serde(default)]
    pub sort_index: u32,
}

impl AppState {
    pub async fn provider_settings(&self) -> Result<ProviderSettings> {
        let _guard = self.settings_lock.lock().await;
        read_settings(&self.paths)
    }

    #[expect(
        clippy::await_holding_invalid_type,
        reason = "供应商保存与会话切换必须串行完成"
    )]
    pub async fn save_provider_settings(
        &self,
        input: SaveProviderSettings,
    ) -> Result<ProviderSettings> {
        let _guard = self.settings_lock.lock().await;
        let mut session = match self.session.get() {
            Some(session) => Some(
                session
                    .try_lock()
                    .map_err(|_| anyhow::Error::new(CommandErrorCode::Busy))?,
            ),
            None => None,
        };
        if let Some(session) = session.as_ref() {
            session.ensure_configurable()?;
        }
        let config = AppConfig::load(&self.paths).context("读取应用配置失败")?;
        let path = self.paths.providers_file.clone();
        if input.revision != revision(&self.paths.app_file, &path)? {
            anyhow::bail!(CommandErrorCode::ConfigurationChanged);
        }
        if session.is_none() {
            ensure_no_saved_pending(&self.paths, &config).await?;
        }
        let previous = read_registry(&path)?;
        let registry = ProviderRegistry {
            providers: merge_providers(input.providers, &previous)?,
            routes: input.routes,
            current_target: input.current_target,
        };
        registry.validate().context("供应商配置校验失败")?;
        let target = registry
            .target_id(std::env::var("MYRROR_TARGET").ok().as_deref())
            .context("解析当前模型目标失败")?;
        let candidate = match session.as_ref() {
            Some(session) => Some(build_agent(
                &config,
                &self.paths,
                &registry,
                &target,
                session.store(),
            )?),
            None => {
                build_client(&registry, &target).context("构建模型客户端失败")?;
                None
            }
        };
        // 供应商、模型、路由和当前目标位于同一文件，单次原子替换即可完成保存。
        write_json(&path, &registry).context("保存供应商配置失败")?;
        if let (Some(session), Some(agent)) = (session.as_mut(), candidate) {
            session.replace_agent(agent, target);
        }
        read_settings(&self.paths)
    }
}

pub(crate) async fn ensure_no_saved_pending(paths: &ConfigPaths, config: &AppConfig) -> Result<()> {
    let path = paths.database_file.clone();
    if path.exists() {
        let store = myrror_store::Store::open_with_config(&path, &config.database, &config.query)
            .await
            .context("打开数据库检查待确认执行失败")?;
        let pending = store.load_pending_execution(CONVERSATION_ID).await;
        store.close().await;
        if pending.context("检查待确认执行失败")?.is_some() {
            anyhow::bail!(CommandErrorCode::PendingConfirmation);
        }
    }
    Ok(())
}

pub(crate) fn read_registry(path: &Path) -> Result<ProviderRegistry> {
    match fs::read_to_string(path) {
        Ok(text) => ProviderRegistry::from_json(&text).context("解析供应商配置失败"),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(ProviderRegistry::default()),
        Err(err) => Err(err).context("读取供应商配置失败"),
    }
}

fn read_settings(paths: &ConfigPaths) -> Result<ProviderSettings> {
    AppConfig::load(paths).context("读取应用配置失败")?;
    let path = paths.providers_file.clone();
    let registry = read_registry(&path)?;
    let override_target = std::env::var("MYRROR_TARGET").ok();
    let mut providers = registry
        .providers
        .values()
        .map(|provider| ProviderView {
            id: provider.id.clone(),
            name: provider.name.clone(),
            provider_type: provider.provider_type.clone(),
            base_url: provider.base_url.clone(),
            api_key_env: provider.api_key_env.clone(),
            has_api_key: provider.api_key.as_ref().is_some_and(|key| !key.is_empty()),
            protocol: provider.protocol,
            models: provider.models.clone(),
            website_url: provider.website_url.clone(),
            notes: provider.notes.clone(),
            sort_index: provider.sort_index,
        })
        .collect::<Vec<_>>();
    providers.sort_by(|a, b| (a.sort_index, &a.name).cmp(&(b.sort_index, &b.name)));
    Ok(ProviderSettings {
        providers,
        targets: registry.targets(),
        current_target: registry.target_id(None).ok(),
        effective_target: registry.target_id(override_target.as_deref()).ok(),
        override_target,
        routes: registry.routes,
        providers_path: path.display().to_string(),
        app_path: paths.app_file.display().to_string(),
        revision: revision(&paths.app_file, &path)?,
    })
}

fn nonempty(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn merge_providers(
    edits: Vec<ProviderEdit>,
    previous: &ProviderRegistry,
) -> Result<HashMap<String, Provider>> {
    if edits.is_empty() || edits.len() > 128 {
        anyhow::bail!(CommandErrorCode::InvalidProviderCount);
    }
    let mut providers = HashMap::new();
    let mut ids = HashSet::new();
    for edit in edits {
        if !ids.insert(edit.id.clone()) {
            anyhow::bail!(CommandErrorCode::DuplicateProviderId);
        }
        let origin = previous.providers.get(&edit.id);
        let api_key_env = nonempty(edit.api_key_env);
        if let Some(origin) = origin
            && reqwest::Url::parse(&origin.base_url)
                .ok()
                .map(|url| url.origin())
                != reqwest::Url::parse(&edit.base_url)
                    .ok()
                    .map(|url| url.origin())
            && origin
                .api_key_env
                .as_ref()
                .is_some_and(|env| !env.is_empty() && api_key_env.as_ref() == Some(env))
        {
            anyhow::bail!(CommandErrorCode::CredentialEnvironmentChanged);
        }

        let replacement = nonempty(edit.api_key);
        if replacement.is_some() && edit.clear_api_key {
            anyhow::bail!(CommandErrorCode::ConflictingKeyChanges);
        }
        if replacement.is_none()
            && !edit.clear_api_key
            && let Some(origin) = origin
            && origin.api_key.as_ref().is_some_and(|key| !key.is_empty())
            && reqwest::Url::parse(&origin.base_url)
                .ok()
                .map(|url| url.origin())
                != reqwest::Url::parse(&edit.base_url)
                    .ok()
                    .map(|url| url.origin())
        {
            anyhow::bail!(CommandErrorCode::CredentialOriginChanged);
        }
        let api_key = if edit.clear_api_key {
            None
        } else {
            replacement.or_else(|| origin.and_then(|provider| provider.api_key.clone()))
        };
        providers.insert(
            edit.id.clone(),
            Provider {
                id: edit.id,
                name: edit.name.trim().to_owned(),
                provider_type: edit.provider_type.trim().to_owned(),
                base_url: edit.base_url.trim().to_owned(),
                api_key,
                api_key_env,
                protocol: edit.protocol,
                models: edit.models,
                website_url: nonempty(edit.website_url),
                notes: nonempty(edit.notes),
                sort_index: edit.sort_index,
            },
        );
    }
    Ok(providers)
}

pub(crate) fn revision(app: &Path, providers: &Path) -> Result<String> {
    fn bytes(path: &Path) -> Result<Option<Vec<u8>>> {
        match fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err).with_context(|| format!("读取配置版本失败：{}", path.display())),
        }
    }
    let mut hash = DefaultHasher::new();
    bytes(app)?.hash(&mut hash);
    bytes(providers)?.hash(&mut hash);
    Ok(format!("{:016x}", hash.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn registry() -> ProviderRegistry {
        ProviderRegistry::from_json(r#"{"providers":{"p":{"id":"p","name":"Test","providerType":"custom","baseUrl":"https://example.test/v1","apiKey":"old-secret","models":[{"id":"m","model":"remote"}]}}}"#).unwrap()
    }
    fn edit(key: Option<&str>, clear: bool) -> ProviderEdit {
        serde_json::from_value(json!({"id":"p","name":"Test","providerType":"custom","baseUrl":"https://example.test/v1",
            "apiKey":key,"apiKeyEnv":null,"clearApiKey":clear,"protocol":"chat_completions",
            "models":[{"id":"m","model":"remote"}],"websiteUrl":null,"notes":null})).unwrap()
    }
    #[test]
    fn credentials_are_owned_by_stable_provider_ids() {
        let previous = registry();
        assert_eq!(
            merge_providers(vec![edit(None, false)], &previous).unwrap()["p"]
                .api_key
                .as_deref(),
            Some("old-secret")
        );
        assert_eq!(
            merge_providers(vec![edit(Some("new-key"), false)], &previous).unwrap()["p"]
                .api_key
                .as_deref(),
            Some("new-key")
        );
        assert!(
            merge_providers(vec![edit(None, true)], &previous).unwrap()["p"]
                .api_key
                .is_none()
        );
        let mut new = edit(None, false);
        new.id = "new".into();
        assert!(
            merge_providers(vec![new], &previous).unwrap()["new"]
                .api_key
                .is_none()
        );
        assert!(merge_providers(vec![edit(None, false), edit(None, false)], &previous).is_err());
        let mut moved = edit(None, false);
        moved.base_url = "https://another.example/v1".into();
        assert!(merge_providers(vec![moved], &previous).is_err());
    }
    #[test]
    fn changing_origin_does_not_inherit_an_environment_credential() {
        let mut previous = registry();
        let provider = previous.providers.get_mut("p").unwrap();
        provider.api_key = None;
        provider.api_key_env = Some("OLD_PROVIDER_KEY".into());
        let mut moved = edit(None, true);
        moved.base_url = "https://another.example/v1".into();
        moved.api_key_env = Some("OLD_PROVIDER_KEY".into());
        assert!(merge_providers(vec![moved], &previous).is_err());
        let mut cleared = edit(None, true);
        cleared.base_url = "https://another.example/v1".into();
        assert!(merge_providers(vec![cleared], &previous).is_ok());
    }

    #[tokio::test]
    async fn first_provider_save_round_trips_models_routes_and_hides_keys() {
        let root = std::env::temp_dir().join(format!("myrror-provider-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let paths = crate::test_paths(root.join("app.json"));
        let state = AppState::new(paths.clone());
        let initial = state.provider_settings().await.unwrap();
        assert!(initial.providers.is_empty());
        let route = RouteConfig {
            name: "Daily".into(),
            targets: vec!["model:p:m".into()],
            ..Default::default()
        };
        let saved = state
            .save_provider_settings(SaveProviderSettings {
                providers: vec![edit(Some("new-test-key"), false)],
                routes: HashMap::from([("daily".into(), route)]),
                current_target: Some("route:daily".into()),
                revision: initial.revision.clone(),
            })
            .await
            .unwrap();
        assert_eq!(saved.current_target.as_deref(), Some("route:daily"));
        assert!(
            !serde_json::to_string(&saved)
                .unwrap()
                .contains("new-test-key")
        );
        assert!(state.session.get().is_none());
        let mut renamed = edit(None, false);
        renamed.name = "Renamed provider".into();
        let saved = state
            .save_provider_settings(SaveProviderSettings {
                providers: vec![renamed],
                routes: saved.routes,
                current_target: Some("route:daily".into()),
                revision: saved.revision,
            })
            .await
            .unwrap();
        assert_eq!(saved.routes["daily"].targets, ["model:p:m"]);
        assert!(
            state
                .save_provider_settings(SaveProviderSettings {
                    providers: vec![edit(None, false)],
                    routes: saved.routes,
                    current_target: Some("route:daily".into()),
                    revision: initial.revision
                })
                .await
                .is_err()
        );
        assert!(
            read_registry(&paths.providers_file).unwrap().providers["p"]
                .api_key
                .is_some()
        );
        fs::remove_dir_all(root).unwrap();
    }
}
