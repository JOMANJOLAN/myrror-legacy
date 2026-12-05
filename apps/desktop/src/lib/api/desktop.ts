import { invoke } from "@tauri-apps/api/core";
import type {
  AppStatus,
  UiSettings,
  UiSettingsSaved,
  ChatMessage,
  ChatOutcome,
  PendingConfirmation,
  ProviderSettingsData,
  ProviderSettingsInput,
  GeneralSettingsData,
} from "$lib/types";

export function isDesktop(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export const desktop = {
  uiSettings() { return invoke<UiSettings>("ui_settings"); },
  saveUiSettings(input: UiSettings) { return invoke<UiSettingsSaved>("save_ui_settings", { input }); },
  generalSettings() {
    return invoke<GeneralSettingsData>("general_settings");
  },
  saveGeneralSettings(input: GeneralSettingsData) {
    return invoke<GeneralSettingsData>("save_general_settings", { input });
  },
  providerSettings() {
    return invoke<ProviderSettingsData>("provider_settings");
  },
  saveProviderSettings(input: ProviderSettingsInput) {
    return invoke<ProviderSettingsData>("save_provider_settings", { input });
  },
  async snapshot() {
    // Keep the displayed history and pending state together.
    const [status, messages, pending] = await Promise.all([
      invoke<AppStatus>("app_status"),
      invoke<ChatMessage[]>("chat_history"),
      invoke<PendingConfirmation[]>("pending_confirmations"),
    ]);
    return { status, messages, pending };
  },
  send(input: string) {
    return invoke<ChatOutcome>("chat_send", { input });
  },
  confirm(pending: PendingConfirmation[], approved: boolean) {
    const decisions = pending.map((item) => ({
      tool_call_id: item.tool_call_id,
      approved,
      reason: approved ? null : "用户在桌面端拒绝",
    }));
    return invoke<ChatOutcome>("chat_confirm", { decisions });
  },
};
