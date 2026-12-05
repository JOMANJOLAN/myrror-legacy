import { desktop, isDesktop } from "$lib/api/desktop";
import type { UiLocale, UiSettingsSaved } from "$lib/types";
import { applyLocale, language } from "./catalog.svelte";

let preferenceVersion = 0;

export async function loadLocale(): Promise<void> {
  if (!isDesktop()) return;
  const version = preferenceVersion;
  const settings = await desktop.uiSettings();
  if (version === preferenceVersion) applyLocale(settings.locale);
}

export async function saveLocale(preference: UiLocale): Promise<UiSettingsSaved | null> {
  preferenceVersion += 1;
  if (!isDesktop()) {
    applyLocale(preference);
    return null;
  }
  const saved = await desktop.saveUiSettings({ locale: preference });
  applyLocale(saved.locale);
  return saved;
}

export function followSystemLanguage(): () => void {
  const changed = () => {
    if (language.preference === "system") applyLocale("system");
  };
  window.addEventListener("languagechange", changed);
  return () => window.removeEventListener("languagechange", changed);
}
