//! 桌面应用入口：注册 Tauri 命令、加载启动配置并安装退出处理。
//!
//! 已接入独立界面语言偏好与结构化错误；DTO 类型生成仍待单独评审。
//! 参考 Codex 的集中协议定义与 TS 导出，不引入独立 app-server。

mod commands;
mod error;
mod general_settings;
mod session;
mod settings;
mod shutdown;
mod ui_settings;

use anyhow::{Context, Result};
use commands::{
    app_status, chat_confirm, chat_history, chat_history_page, chat_send, general_settings,
    pending_confirmations, provider_settings, save_general_settings, save_provider_settings,
    save_ui_settings, ui_settings,
};
use myrror_agent::config::{AppConfig, ConfigPaths, init_logging, load_environment};
use session::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> Result<()> {
    load_environment().context("加载开发环境失败")?;
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let paths = ConfigPaths::from_env().context("定位应用配置失败")?;
            let config = AppConfig::load(&paths).context("读取应用配置失败")?;
            init_logging(&config.logging).context("初始化日志失败")?;
            app.manage(AppState::new(paths));
            shutdown::listen_for_ctrl_c(app.handle().clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && !window.state::<AppState>().shutdown.is_finished()
            {
                api.prevent_close();
                shutdown::request_exit(window.app_handle(), 0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_status,
            chat_history,
            chat_history_page,
            pending_confirmations,
            chat_send,
            chat_confirm,
            provider_settings,
            save_provider_settings,
            general_settings,
            save_general_settings,
            ui_settings,
            save_ui_settings
        ])
        .build(tauri::generate_context!())
        .context("启动桌面应用失败")?;

    app.run(|app, event| {
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event
            && !app.state::<AppState>().shutdown.is_finished()
        {
            api.prevent_exit();
            shutdown::request_exit(app, code.unwrap_or(0));
        }
    });

    Ok(())
}

#[cfg(test)]
fn test_paths(app_file: std::path::PathBuf) -> ConfigPaths {
    ConfigPaths {
        providers_file: app_file.with_extension("providers.json"),
        database_file: app_file.with_extension("db"),
        instructions_file: None,
        app_file,
    }
}
