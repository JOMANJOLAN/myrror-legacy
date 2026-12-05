<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import LanguageSelector from "../LanguageSelector.svelte";
  import type { UiSettingsSaved } from "$lib/types";
  import type { GeneralSettingsData } from "$lib/types";
  import { ChevronDown } from "@lucide/svelte";
  let {
    value = $bindable(),
    saving = false,
    onUiChanged,
  }: { value: GeneralSettingsData; saving?: boolean; onUiChanged?: (saved: UiSettingsSaved) => void } = $props();

  const logLevels = [
    { value: "off", label: "OFF" },
    { value: "error", label: "ERROR" },
    { value: "warn", label: "WARN" },
    { value: "info", label: "INFO" },
    { value: "debug", label: "DEBUG" },
    { value: "trace", label: "TRACE" },
  ];
  const hasCustomLogFilter = $derived(
    !logLevels.some((level) => level.value === value.log_filter),
  );
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (独立滚动区域需要键盘焦点，以支持方向键和翻页键) -->
<section class="settings-form mx-auto w-full max-w-3xl" aria-label={t("general_panel.general_settings")} tabindex="0">
  <LanguageSelector onSaved={onUiChanged} disabled={saving} />
  <div class="settings-section-heading mt-5">
    <div>
      <h2>{t("general_panel.conversation_execution")}</h2>
      <p>{t("general_panel.step_and_output_limits_can_be_saved_and_applied_while_idle")}</p>
    </div>
  </div>
  <div class="settings-fields">
    <div class="settings-two-columns">
      <label>
        {t("general_panel.maximum_steps_per_turn")}<input
          type="number"
          min="1"
          max="1000"
          bind:value={value.max_steps}
          disabled={saving}
        />
      </label><label>
        {t("general_panel.maximum_output_tokens_per_request")}<input
          type="number"
          min="1"
          value={value.max_output_tokens ?? ""}
          oninput={(event) =>
            (value.max_output_tokens = event.currentTarget.value
              ? Number(event.currentTarget.value)
              : null)}
          placeholder={t("general_panel.leave_blank_to_use_the_server_default")}
          disabled={saving}
        />
      </label>
    </div>
    <div class="settings-section-heading mt-5">
      <div>
        <h2>{t("general_panel.queries_and_connection_pools")}</h2>
        <p>{t("general_panel.the_following_settings_take_effect_after_restarting")}</p>
      </div>
    </div>
    <div class="settings-two-columns">
      <label>
        {t("general_panel.maximum_query_result_rows")}<input
          type="number"
          min="1"
          max="10000"
          bind:value={value.max_rows}
          disabled={saving}
        />
      </label>
      <label>
        {t("general_panel.maximum_query_result_bytes")}<input
          type="number"
          min="256"
          max="16777216"
          bind:value={value.max_result_bytes}
          disabled={saving}
        />
      </label>
      <label>
        {t("general_panel.query_execution_budget_ms")}<input
          type="number"
          min="1"
          max="300000"
          bind:value={value.budget_ms}
          disabled={saving}
        />
      </label>
      <label>
        {t("general_panel.maximum_read_only_connections")}<input
          type="number"
          min="1"
          max="64"
          bind:value={value.query_connections}
          disabled={saving}
        />
      </label>
      <label>
        {t("general_panel.maximum_application_connections")}<input
          type="number"
          min="1"
          max="64"
          bind:value={value.write_connections}
          disabled={saving}
        />
      </label>
      <label>
        {t("general_panel.connection_acquisition_timeout_ms")}<input
          type="number"
          min="1"
          max="300000"
          bind:value={value.acquire_timeout_ms}
          disabled={saving}
        />
      </label>
      <label>
        {t("general_panel.sqlite_lock_timeout_ms")}<input
          type="number"
          min="0"
          max="300000"
          bind:value={value.busy_timeout_ms}
          disabled={saving}
        />
      </label>
    </div>
    <label>
      {t("general_panel.log_level")}
      <span class="log-level-select">
        <select bind:value={value.log_filter} disabled={saving}>
          {#if hasCustomLogFilter}
            <option value={value.log_filter} disabled>CUSTOM</option>
          {/if}
          {#each logLevels as level}
            <option value={level.value}>{level.label}</option>
          {/each}
        </select>
        <ChevronDown size={16} strokeWidth={1.6} aria-hidden="true" />
      </span>
      <span class="settings-hint">{t("general_panel.restart_to_apply_logging_changes_rust_log_takes_precedence")}</span>
    </label>
  </div>
</section>

<style>
  .log-level-select {
    position: relative;
    display: block;
    min-width: 0;
  }

  .settings-form .log-level-select select {
    font-family: ui-monospace, Consolas, monospace;
    appearance: none;
    padding-right: 40px;
  }

  .log-level-select :global(svg) {
    position: absolute;
    top: 50%;
    right: 12px;
    transform: translateY(-50%);
    color: var(--muted-foreground);
    pointer-events: none;
  }

  .log-level-select:has(select:disabled) :global(svg) {
    opacity: .5;
  }
</style>
