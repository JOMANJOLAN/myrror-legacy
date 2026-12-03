mod commands;
mod error;
mod general_settings;
mod session;
mod settings;
mod shutdown;

use anyhow::{Context, Result};
use commands::{
    app_status, chat_confirm, chat_history, chat_send, general_settings, pending_confirmations,
    provider_settings, save_general_settings, save_provider_settings,
};
use myrror_agent::config::{AppConfig, ConfigPaths, init_logging};
use session::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> Result<()> {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let fallback = app
                .path()
                .app_config_dir()
                .context("获取应用配置目录失败")?;
            let paths = ConfigPaths::discover(Some(&fallback)).context("定位应用配置失败")?;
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
            pending_confirmations,
            chat_send,
            chat_confirm,
            provider_settings,
            save_provider_settings,
            general_settings,
            save_general_settings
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
