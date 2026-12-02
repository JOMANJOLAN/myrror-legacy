mod commands;
mod session;

use commands::{app_status, chat_confirm, chat_history, chat_send, pending_confirmations};
use session::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            app_status,
            chat_history,
            pending_confirmations,
            chat_send,
            chat_confirm
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| eprintln!("error while running tauri application: {err}"));
}
