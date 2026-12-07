//! 常规运行设置；Store 与日志改动保存后提示重启。

use crate::{
    error::CommandErrorCode,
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
        let config =
            AppConfig::load(&self.paths).context("Failed to read application configuration")?;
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
            revision: revision(&self.paths.app_file, &self.paths.providers_file)?,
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
                    .map_err(|_| anyhow::Error::new(CommandErrorCode::Busy))?,
            ),
            None => None,
        };
        if let Some(session) = session.as_ref() {
            session.ensure_configurable()?;
        }
        let mut config =
            AppConfig::load(&self.paths).context("Failed to read application configuration")?;
        let providers_path = self.paths.providers_file.clone();
        if input.revision != revision(&self.paths.app_file, &providers_path)? {
            bail!(CommandErrorCode::ConfigurationChanged);
        }
        if session.is_none() {
            ensure_no_saved_pending(&self.paths, &config).await?;
        }
        let before = serde_json::to_value((&config.database, &config.query, &config.logging))
            .context("Failed to serialize runtime settings")?;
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
        config
            .validate()
            .context("Failed to validate runtime settings")?;
        let changed = before
            != serde_json::to_value((&config.database, &config.query, &config.logging))
                .context("Failed to serialize runtime settings")?;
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
        write_json(&self.paths.app_file, &config)
            .context("Failed to save application configuration")?;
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

    #[tokio::test]
    async fn general_save_keeps_paths_validates_and_rejects_stale_revisions() {
        let root = std::env::temp_dir().join(format!("myrror-general-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let paths = crate::test_paths(root.join("app.json"));
        let config = AppConfig::default();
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
        assert_eq!(AppConfig::load(&paths).unwrap().agent.max_steps, 19);
        assert_eq!(state.paths.database_file, paths.database_file);
        assert_eq!(state.paths.providers_file, paths.providers_file);
        let mut stale = saved;
        stale.revision = old_revision;
        assert!(state.save_general_settings(stale).await.is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
