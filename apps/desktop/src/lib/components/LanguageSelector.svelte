<script lang="ts">
  import { ChevronDown } from "@lucide/svelte";
  import { isUiLocale, language, t } from "$lib/i18n/catalog.svelte";
  import { saveLocale } from "$lib/i18n/preferences";
  import { desktopErrorMessage } from "$lib/api/errors";
  import type { UiSettingsSaved } from "$lib/types";

  let { onSaved, disabled = false }: { onSaved?: (saved: UiSettingsSaved) => void; disabled?: boolean } = $props();
  let saving = $state(false);
  let failure = $state<unknown>(null);
  let error = $derived(desktopErrorMessage(failure));

  async function change(event: Event) {
    const select = event.currentTarget as HTMLSelectElement;
    if (!isUiLocale(select.value) || saving) return;
    saving = true;
    failure = null;
    try {
      const saved = await saveLocale(select.value);
      if (saved) onSaved?.(saved);
    } catch (error) {
      failure = error;
    } finally {
      select.value = language.preference;
      saving = false;
    }
  }
</script>

<div class="settings-section-heading">
  <div><h2>{t("language.title")}</h2><p>{t("language.description")}</p></div>
</div>
<label class="mt-4">
  {t("language.title")}
  <span class="language-select">
    <select value={language.preference} onchange={change} disabled={disabled || saving}>
      <option value="system">{t("language.system")}</option>
      <option value="zh-CN" lang="zh-CN">简体中文</option>
      <option value="en" lang="en">English</option>
    </select>
    <ChevronDown size={16} strokeWidth={1.6} aria-hidden="true" />
  </span>
</label>
{#if saving}<p class="settings-hint" role="status">{t("language.saving")}</p>{/if}
{#if error}<p class="settings-error" role="alert">{error}</p>{/if}

<style>
  .language-select { position: relative; display: block; min-width: 0; }
  .language-select select { appearance: none; padding-right: 40px; }
  .language-select :global(svg) { position: absolute; top: 50%; right: 12px; transform: translateY(-50%); color: var(--muted-foreground); pointer-events: none; }
  .language-select:has(select:disabled) :global(svg) { opacity: .5; }
</style>
