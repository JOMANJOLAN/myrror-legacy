//! Tauri 命令：只向前端暴露可序列化的状态与结果。

use crate::{
    error::{CommandErrorCode, CommandResult},
    session::{
        AppState, AppStatus, ChatHistoryPage, ChatMessageView, ChatOutcome, PendingConfirmation,
    },
};
use myrror_agent::ToolConfirmation;
use myrror_store::ConversationEventCursor;
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct ConfirmationDecision {
    pub tool_call_id: String,
    pub approved: bool,
    pub reason: Option<String>,
}

#[tauri::command]
pub async fn app_status(state: State<'_, AppState>) -> CommandResult<AppStatus> {
    let _operation = state.shutdown.operation().await?;

    let session = state.session().await?;
    let session = session.lock().await;
    Ok(session.status())
}

#[tauri::command]
pub async fn chat_history(state: State<'_, AppState>) -> CommandResult<Vec<ChatMessageView>> {
    let _operation = state.shutdown.operation().await?;

    let session = state.session().await?;
    let session = session.lock().await;
    Ok(session.history())
}

#[expect(
    clippy::await_holding_invalid_type,
    reason = "分页读取与待确认快照必须来自同一会话锁"
)]
#[tauri::command]
pub async fn chat_history_page(
    cursor: Option<ConversationEventCursor>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> CommandResult<ChatHistoryPage> {
    let _operation = state.shutdown.operation().await?;

    let session = state.session().await?;
    let session = session.lock().await;
    let limit = limit.unwrap_or(20).clamp(1, 100);
    Ok(session.history_page(cursor, limit).await?)
}

#[tauri::command]
pub async fn pending_confirmations(
    state: State<'_, AppState>,
) -> CommandResult<Vec<PendingConfirmation>> {
    let _operation = state.shutdown.operation().await?;

    let session = state.session().await?;
    let session = session.lock().await;
    Ok(session.pending_confirmations())
}

#[expect(
    clippy::await_holding_invalid_type,
    reason = "单轮执行必须持有会话独占锁，防止事件和待确认状态交错"
)]
#[tauri::command]
pub async fn chat_send(input: String, state: State<'_, AppState>) -> CommandResult<ChatOutcome> {
    let _operation = state.shutdown.operation().await?;

    let input = input.trim();
    if input.is_empty() {
        return Err(anyhow::Error::new(CommandErrorCode::InvalidInput).into());
    }

    let session = state.session().await?;
    let mut session = session.lock().await;
    session.send(input).await.map_err(Into::into)
}

#[expect(
    clippy::await_holding_invalid_type,
    reason = "确认恢复必须与会话状态更新串行，防止重复执行待确认工具"
)]
#[tauri::command]
pub async fn chat_confirm(
    decisions: Vec<ConfirmationDecision>,
    state: State<'_, AppState>,
) -> CommandResult<ChatOutcome> {
    let _operation = state.shutdown.operation().await?;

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
    session.confirm(confirmations).await.map_err(Into::into)
}

#[tauri::command]
pub async fn provider_settings(
    state: State<'_, AppState>,
) -> CommandResult<crate::settings::ProviderSettings> {
    let _operation = state.shutdown.operation().await?;

    state.provider_settings().await.map_err(Into::into)
}

#[tauri::command]
pub async fn save_provider_settings(
    input: crate::settings::SaveProviderSettings,
    state: State<'_, AppState>,
) -> CommandResult<crate::settings::ProviderSettings> {
    let _operation = state.shutdown.operation().await?;

    state
        .save_provider_settings(input)
        .await
        .map_err(Into::into)
}

#[tauri::command]
pub async fn general_settings(
    state: State<'_, AppState>,
) -> CommandResult<crate::general_settings::GeneralSettings> {
    let _operation = state.shutdown.operation().await?;

    state.general_settings().await.map_err(Into::into)
}

#[tauri::command]
pub async fn save_general_settings(
    input: crate::general_settings::GeneralSettings,
    state: State<'_, AppState>,
) -> CommandResult<crate::general_settings::GeneralSettings> {
    let _operation = state.shutdown.operation().await?;

    state.save_general_settings(input).await.map_err(Into::into)
}

#[tauri::command]
pub async fn ui_settings(
    state: State<'_, AppState>,
) -> CommandResult<crate::ui_settings::UiSettings> {
    let _operation = state.shutdown.operation().await?;
    state.ui_settings().await.map_err(Into::into)
}

#[tauri::command]
pub async fn save_ui_settings(
    input: crate::ui_settings::UiSettings,
    state: State<'_, AppState>,
) -> CommandResult<crate::ui_settings::UiSettingsSaved> {
    let _operation = state.shutdown.operation().await?;
    state.save_ui_settings(input).await.map_err(Into::into)
}
