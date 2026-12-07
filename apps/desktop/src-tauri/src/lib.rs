//! 桌面应用入口：注册 Tauri 命令、加载启动配置并安装退出处理。
//!
//! 已接入独立界面语言偏好与结构化错误；DTO 类型生成仍待单独评审。
//! 参考 Codex 的集中协议定义与 TS 导出，不引入独立 app-server。
//!
//! 后端诊断使用英文；前端按稳定错误码显示本地化提示。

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
    load_environment().context("Failed to load the development environment")?;
    // Tauri 生成的应用上下文包含框架内部退出分支；例外仅限该宏展开。
    #[expect(
        clippy::disallowed_methods,
        reason = "Tauri 应用入口的上下文宏内部使用进程退出"
    )]
    let context = tauri::generate_context!();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let paths =
                ConfigPaths::from_env().context("Failed to locate application configuration")?;
            let config =
                AppConfig::load(&paths).context("Failed to read application configuration")?;
            init_logging(&config.logging).context("Failed to initialize logging")?;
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
        .build(context)
        .context("Failed to start the desktop application")?;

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
