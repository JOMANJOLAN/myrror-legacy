//! 独立的界面偏好，不初始化 Agent，不受对话执行与审批状态限制。
use crate::{session::AppState, settings::revision};
use anyhow::{Context, Result};
use myrror_agent::config::{AppConfig, UiLocale, files::write_json};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiSettings {
    pub locale: UiLocale,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiSettingsSaved {
    pub locale: UiLocale,
    pub previous_revision: String,
    pub revision: String,
}

impl AppState {
    pub async fn ui_settings(&self) -> Result<UiSettings> {
        let _guard = self.settings_lock.lock().await;
        let config = AppConfig::load(&self.paths).context("Failed to read UI settings")?;
        Ok(UiSettings {
            locale: config.ui.locale,
        })
    }

    pub async fn save_ui_settings(&self, input: UiSettings) -> Result<UiSettingsSaved> {
        let _guard = self.settings_lock.lock().await;
        // 先读取最新配置，仅更新 UI 字段，不用旧快照覆盖其他设置。
        let mut config = AppConfig::load(&self.paths).context("Failed to read UI settings")?;
        let previous_revision = revision(&self.paths.app_file, &self.paths.providers_file)?;
        config.ui.locale = input.locale;
        write_json(&self.paths.app_file, &config).context("Failed to save UI settings")?;
        Ok(UiSettingsSaved {
            locale: config.ui.locale,
            previous_revision,
            revision: revision(&self.paths.app_file, &self.paths.providers_file)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[tokio::test]
    async fn language_preferences_do_not_initialize_agent_or_overwrite_runtime_settings() {
        let root = std::env::temp_dir().join(format!("myrror-ui-{}", test_nonce()));
        fs::create_dir_all(&root).unwrap();
        let paths = crate::test_paths(root.join("app.json"));
        write_json(
            &paths.app_file,
            &serde_json::json!({"agent":{"max_steps":23}}),
        )
        .unwrap();
        let state = AppState::new(paths);
        assert_eq!(state.ui_settings().await.unwrap().locale, UiLocale::System);
        let result = state
            .save_ui_settings(UiSettings {
                locale: UiLocale::En,
            })
            .await
            .unwrap();
        assert_ne!(result.previous_revision, result.revision);
        assert_eq!(state.ui_settings().await.unwrap().locale, UiLocale::En);
        let config = AppConfig::load(&state.paths).unwrap();
        assert_eq!(config.agent.max_steps, 23);
        assert!(state.session.get().is_none());
        assert!(!state.paths.database_file.exists());
        fs::remove_dir_all(root).unwrap();
    }

    fn test_nonce() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    }
}
