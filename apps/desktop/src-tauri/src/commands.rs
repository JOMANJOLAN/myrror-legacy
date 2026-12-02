//! Tauri 命令：只向前端暴露可序列化的状态与结果。

use crate::session::{AppState, AppStatus, ChatMessageView, ChatOutcome, PendingConfirmation};
use myrror_agent::ToolConfirmation;
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct ConfirmationDecision {
    pub tool_call_id: String,
    pub approved: bool,
    pub reason: Option<String>,
}

#[tauri::command]
pub async fn app_status(state: State<'_, AppState>) -> Result<AppStatus, String> {
    let session = state.session().await?;
    let session = session.lock().await;
    Ok(session.status())
}

#[tauri::command]
pub async fn chat_history(state: State<'_, AppState>) -> Result<Vec<ChatMessageView>, String> {
    let session = state.session().await?;
    let session = session.lock().await;
    Ok(session.history())
}

#[tauri::command]
pub async fn pending_confirmations(
    state: State<'_, AppState>,
) -> Result<Vec<PendingConfirmation>, String> {
    let session = state.session().await?;
    let session = session.lock().await;
    Ok(session.pending_confirmations())
}

#[tauri::command]
pub async fn chat_send(input: String, state: State<'_, AppState>) -> Result<ChatOutcome, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("input is empty".to_owned());
    }

    let session = state.session().await?;
    let mut session = session.lock().await;
    session.send(input).await
}

#[tauri::command]
pub async fn chat_confirm(
    decisions: Vec<ConfirmationDecision>,
    state: State<'_, AppState>,
) -> Result<ChatOutcome, String> {
    let confirmations = decisions
        .into_iter()
        .map(|decision| ToolConfirmation {
            tool_call_id: decision.tool_call_id,
            approved: decision.approved,
            reason: decision.reason,
            modified_arguments: None,
        })
        .collect();

    let session = state.session().await?;
    let mut session = session.lock().await;
    session.confirm(confirmations).await
}
