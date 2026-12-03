//! 常规运行设置；Store 与日志改动保存后提示重启。

use crate::{
    session::{AppState, build_agent},
    settings::{ensure_no_saved_pending, read_registry, revision},
};
use anyhow::{Context, Result, bail};
use myrror_agent::config::{AppConfig, files::write_json};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;

#[derive(Serialize, Deserialize)]
pub struct GeneralSettings {
    pub max_steps: u32,

    pub max_output_tokens: Option<u32>,

    pub log_filter: String,

    pub max_rows: usize,

    pub max_result_bytes: usize,

    pub budget_ms: u64,

    pub query_connections: u32,

    pub write_connections: u32,

    pub acquire_timeout_ms: u64,

    pub busy_timeout_ms: u64,

    pub revision: String,

    #[serde(default)]
    pub restart_required: bool,
}

impl AppState {
    pub async fn general_settings(&self) -> Result<GeneralSettings> {
        let _guard = self.settings_lock.lock().await;
        self.read_general_settings()
    }

    fn read_general_settings(&self) -> Result<GeneralSettings> {
        let config = AppConfig::load(&self.paths).context("读取应用配置失败")?;
        Ok(GeneralSettings {
            max_steps: config.agent.max_steps,
            max_output_tokens: config.agent.max_output_tokens,
            log_filter: config.logging.filter.clone(),
            max_rows: config.query.max_rows,
            max_result_bytes: config.query.max_result_bytes,
            budget_ms: config.query.budget_ms,
            query_connections: config.database.query_pool.max_connections,
            write_connections: config.database.write_pool.max_connections,
            acquire_timeout_ms: config.database.query_pool.acquire_timeout_ms,
            busy_timeout_ms: config.database.query_pool.busy_timeout_ms,
            revision: revision(&self.paths.app_file, &self.paths.providers_file(&config))?,
            restart_required: self.restart_required.load(Ordering::Relaxed),
        })
    }

    #[expect(
        clippy::await_holding_invalid_type,
        reason = "保存配置期间必须串行保护配置与会话"
    )]
    pub async fn save_general_settings(&self, input: GeneralSettings) -> Result<GeneralSettings> {
        let _guard = self.settings_lock.lock().await;
        let mut session = match self.session.get() {
            Some(session) => Some(
                session
                    .try_lock()
                    .map_err(|_| anyhow::anyhow!("对话正在运行，请结束后再保存设置。"))?,
            ),
            None => None,
        };
        if let Some(session) = session.as_ref() {
            session.ensure_configurable()?;
        }
        let mut config = AppConfig::load(&self.paths).context("读取应用配置失败")?;
        let providers_path = self.paths.providers_file(&config);
        if input.revision != revision(&self.paths.app_file, &providers_path)? {
            bail!("配置已被其他操作修改，请重新加载后再保存。");
        }
        if session.is_none() {
            ensure_no_saved_pending(&self.paths, &config).await?;
        }
        let before = serde_json::to_value((&config.database, &config.query, &config.logging))
            .context("序列化运行设置失败")?;
        config.agent.max_steps = input.max_steps;
        config.agent.max_output_tokens = input.max_output_tokens;
        config.logging.filter = input.log_filter;
        config.query.max_rows = input.max_rows;
        config.query.max_result_bytes = input.max_result_bytes;
        config.query.budget_ms = input.budget_ms;
        config.database.query_pool.max_connections = input.query_connections;
        config.database.write_pool.max_connections = input.write_connections;
        config.database.query_pool.acquire_timeout_ms = input.acquire_timeout_ms;
        config.database.query_pool.busy_timeout_ms = input.busy_timeout_ms;
        config.validate().context("运行设置校验失败")?;
        let changed = before
            != serde_json::to_value((&config.database, &config.query, &config.logging))
                .context("序列化运行设置失败")?;
        let candidate = if let Some(session) = session.as_ref() {
            let registry = read_registry(&providers_path)?;
            let id = session.status().model_id;
            Some((
                build_agent(&config, &self.paths, &registry, &id, session.store())?,
                id,
            ))
        } else {
            None
        };
        write_json(&self.paths.app_file, &config).context("保存应用配置失败")?;
        if let (Some(session), Some((agent, id))) = (session.as_mut(), candidate) {
            session.replace_agent(agent, id);
        }
        if changed {
            self.restart_required.store(true, Ordering::Relaxed);
        }
        self.read_general_settings()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use myrror_agent::config::ConfigPaths;

    #[tokio::test]
    async fn general_save_keeps_paths_validates_and_rejects_stale_revisions() {
        let root = std::env::temp_dir().join(format!("myrror-general-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let paths = ConfigPaths::at(root.join("app.json")).unwrap();
        let mut config = AppConfig::default();
        config.database.path = Some(root.join("data.db"));
        config.agent.providers_file = "providers.json".into();
        write_json(&paths.app_file, &config).unwrap();
        let state = AppState::new(paths.clone());
        let mut invalid = state.general_settings().await.unwrap();
        invalid.max_steps = 0;
        assert!(state.save_general_settings(invalid).await.is_err());
        let mut edit = state.general_settings().await.unwrap();
        let old_revision = edit.revision.clone();
        edit.max_steps = 19;
        edit.max_rows = 17;
        let saved = state.save_general_settings(edit).await.unwrap();
        assert!(saved.restart_required);
        assert_eq!(saved.max_steps, 19);
        let config = AppConfig::load(&paths).unwrap();
        assert_eq!(config.database.path, Some(root.join("data.db")));
        assert_eq!(config.agent.providers_file.to_str(), Some("providers.json"));
        let mut stale = saved;
        stale.revision = old_revision;
        assert!(state.save_general_settings(stale).await.is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
