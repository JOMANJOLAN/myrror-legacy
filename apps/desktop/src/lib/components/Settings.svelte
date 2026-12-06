<script lang="ts">
  import { t, message, type UiMessage } from "$lib/i18n/catalog.svelte";
  import { desktopErrorMessage } from "$lib/api/errors";
  import { onDestroy } from "svelte";
  import {
    ArrowLeft,
    FolderCheck,
    RefreshCw,
    Server,
    Route,
    SlidersHorizontal,
    X,
  } from "@lucide/svelte";
  import IconButton from "./IconButton.svelte";
  import ProvidersPanel from "./settings/ProvidersPanel.svelte";
  import RoutesPanel from "./settings/RoutesPanel.svelte";
  import GeneralPanel from "./settings/GeneralPanel.svelte";
  import { desktop, isDesktop } from "$lib/api/desktop";
  import type {
    UiSettingsSaved,
    ProviderSettingsData,
    GeneralSettingsData,
    RouteConfig,
  } from "$lib/types";
  import {
    targetsFor,
    type ProviderDraft,
    type RouteDraft,
  } from "$lib/settings/types";

  let {
    active = true,
    busy = false,
    pendingCount = 0,
    onBack,
    onSaved,
  }: {
    active?: boolean;
    busy?: boolean;
    pendingCount?: number;
    onBack: () => void;
    onSaved: () => Promise<void>;
  } = $props();
  let loaded = false;
  const sections = $derived([
    { id: "providers", label: t("providers_panel.providers"), icon: Server },
    { id: "routes", label: t("settings.routes"), icon: Route },
    { id: "general", label: t("settings.general"), icon: SlidersHorizontal },
  ]);
  let section = $state("providers");
  let renderedSection = $state("providers");
  let sectionOpacity = $state(1);
  let sectionTimer: ReturnType<typeof setTimeout> | undefined;
  let snapshot = $state<ProviderSettingsData | null>(null);
  let providers = $state<ProviderDraft[]>([]);
  let routes = $state<RouteDraft[]>([]);
  let defaultTarget = $state("");
  let general = $state<GeneralSettingsData | null>(null);
  let loading = $state(false);
  let saving = $state(false);
  let failure = $state<unknown>(null);
  let error = $derived(desktopErrorMessage(failure));
  let noticeMessage = $state<UiMessage | null>(null);
  let notice = $derived(noticeMessage ? t(noticeMessage.messageKey, noticeMessage.values) : "");
  let targets = $derived(targetsFor(providers, routes));
  let canSave = $derived(
    isDesktop() &&
      !loading &&
      !saving &&
      !busy &&
      pendingCount === 0 &&
      (section === "general" ? !!general : !!snapshot && providers.length > 0),
  );

  function apply(data: ProviderSettingsData) {
    snapshot = data;
    providers = data.providers.map((provider) => ({
      ...provider,
      apiKey: "",
      clearApiKey: false,
      models: provider.models.map((model) => ({
        ...model,
        extraBodyText: model.extraBody
          ? JSON.stringify(model.extraBody, null, 2)
          : "",
      })),
    }));
    routes = Object.entries(data.routes).map(([id, route]) => ({
      ...route,
      id,
    }));
    defaultTarget = data.currentTarget ?? targetsFor(providers)[0]?.key ?? "";
  }

  async function load() {
    loading = true;
    failure = null;
    noticeMessage = null;
    try {
      if (!isDesktop()) {
        noticeMessage = message("settings.browser_preview_viewing_and_editing_are_available_saving_requires_the_desktop_ap");
        providers = [];
        routes = [];
        snapshot = null;
        general = {
          max_steps: 10,
          max_output_tokens: null,
          log_filter: "info",
          max_rows: 200,
          max_result_bytes: 65536,
          budget_ms: 2000,
          query_connections: 4,
          write_connections: 5,
          acquire_timeout_ms: 2000,
          busy_timeout_ms: 100,
          revision: "",
          restart_required: false,
        };
        return;
      }
      for (let attempt = 0; attempt < 3; attempt++) {
        const [data, runtime] = await Promise.all([
          desktop.providerSettings(),
          desktop.generalSettings(),
        ]);
        if (data.revision === runtime.revision) {
          apply(data);
          general = runtime;
          return;
        }
      }
      throw message("settings.settings_changed_elsewhere_please_reload");
    } catch (err) {
      failure = err;
    } finally {
      loading = false;
    }
  }

  async function save() {
    if (!canSave) return;
    saving = true;
    failure = null;
    noticeMessage = null;
    try {
      if (section === "general" && general) {
        general = await desktop.saveGeneralSettings(general);
        if (snapshot) snapshot.revision = general.revision;
        noticeMessage = general.restart_required ? message("settings.settings_saved_restart_to_apply_query_pool_or_logging_changes") : message("settings.settings_saved_and_applied");
      } else if (snapshot) {
        const edits = providers.map((provider) => ({
          id: provider.id,
          name: provider.name,
          providerType: provider.providerType,
          baseUrl: provider.baseUrl,
          apiKeyEnv: provider.apiKeyEnv || null,
          apiKey: provider.apiKey || null,
          clearApiKey: provider.clearApiKey,
          protocol: provider.protocol,
          websiteUrl: provider.websiteUrl,
          notes: provider.notes,
          sortIndex: provider.sortIndex,
          models: provider.models.map((model) => {
            const extra = model.extraBodyText.trim()
              ? JSON.parse(model.extraBodyText)
              : null;
            if (
              extra !== null &&
              (typeof extra !== "object" || Array.isArray(extra))
            )
              throw message("settings.additional_request_parameters_must_be_a_json_object");
            return {
              id: model.id,
              model: model.model,
              stream: model.stream,
              extraBody: extra,
            };
          }),
        }));
        const routeMap: Record<string, RouteConfig> = Object.create(null);
        for (const route of routes) {
          routeMap[route.id] = {
            name: route.name,
            targets: route.targets,
            failover: route.failover,
            requestTimeoutMs: route.requestTimeoutMs,
            streamIdleTimeoutMs: route.streamIdleTimeoutMs,
            failureThreshold: route.failureThreshold,
            cooldownMs: route.cooldownMs,
          };
        }
        apply(
          await desktop.saveProviderSettings({
            providers: edits,
            routes: routeMap,
            currentTarget: defaultTarget || null,
            revision: snapshot.revision,
          }),
        );
        if (general && snapshot) general.revision = snapshot.revision;
        noticeMessage = message("settings.providers_models_and_routes_saved_and_applied");
      }
      await onSaved();
    } catch (err) {
      failure = err instanceof SyntaxError ? message("settings.additional_request_parameters_contain_invalid_json") : err;
    } finally {
      saving = false;
    }
  }
  function uiChanged(saved: UiSettingsSaved) {
    // 只更新基于同一配置版本的表单，不掩盖外部修改造成的冲突。
    if (general?.revision === saved.previousRevision) general.revision = saved.revision;
    if (snapshot?.revision === saved.previousRevision) snapshot.revision = saved.revision;
  }

  function selectSection(next: string) {
    if (next === section) return;
    section = next;
    if (sectionTimer) clearTimeout(sectionTimer);
    if (next === renderedSection) {
      sectionTimer = undefined;
      sectionOpacity = 1;
      return;
    }
    sectionOpacity = 0;
    sectionTimer = setTimeout(() => {
      renderedSection = next;
      sectionOpacity = 1;
      sectionTimer = undefined;
    }, 180);
  }

  $effect(() => {
    if (active && !loaded) {
      loaded = true;
      void load();
    }
  });

  onDestroy(() => {
    if (sectionTimer) clearTimeout(sectionTimer);
  });
</script>

<div class="settings-page" aria-busy={loading || saving}>
  <header class="settings-header">
    <IconButton label={t("library_entry_editor.back_to_conversation")} onclick={onBack} disabled={saving}>
      <ArrowLeft size={18} />
    </IconButton>
    <h1>{t("settings.settings")}</h1>
  </header>
  <div class="settings-body">
    <nav class="settings-navigation" aria-label={t("settings.settings_sections")}>
      {#each sections as item}<IconButton
          label={item.label}
          class={section === item.id
            ? "bg-accent text-primary"
            : "text-muted-foreground"}
          aria-pressed={section === item.id}
          onclick={() => selectSection(item.id)}
        >
          <item.icon size={19} strokeWidth={1.6} />
        </IconButton>{/each}
    </nav>
    <div class="settings-content">
      {#if error}<p class="settings-feedback error" role="alert">
          {error}
        </p>{/if}
      {#if notice}<p class="settings-feedback" role="status">{notice}</p>{/if}
      <div class="settings-panel" style:opacity={sectionOpacity}>
        {#if loading}<p class="p-6 text-sm text-muted-foreground">
            {t("settings.loading_settings")}
          </p>
        {:else if renderedSection === "providers"}<ProvidersPanel
            bind:providers
            bind:routes
            bind:defaultTarget
            {saving}
          />
        {:else if renderedSection === "routes"}<RoutesPanel
            {providers}
            bind:routes
            bind:defaultTarget
            {saving}
          />
        {:else if general}<GeneralPanel bind:value={general} {saving} onUiChanged={uiChanged} />{/if}
      </div>
    </div>
  </div>
  <footer class="settings-footer">
    <div class="flex min-w-0 flex-1 items-center gap-3">
      {#if section !== "general" && providers.length}<label
          class="settings-default"
        >
          {t("settings.default_target")}<select bind:value={defaultTarget} disabled={saving}>
            {#each targets as target (target.key)}<option value={target.key}>
                {target.isRoute ? t("model_switcher.route") : ""}{target.label}
              </option>{/each}
          </select>
        </label>{/if}
      {#if snapshot?.overrideTarget}<p class="settings-hint">
          {t("settings.target_set_by_environment")}{snapshot.overrideTarget}
        </p>{/if}
    </div>
    <div class="flex shrink-0 items-center gap-1.5">
      <IconButton
        class="size-7"
        label={t("settings.reload_settings")}
        onclick={load}
        disabled={loading || saving}
      >
        <RefreshCw size={16} />
      </IconButton><IconButton
        class="size-7"
        label={t("settings.cancel_and_return_to_conversation")}
        variant="outline"
        onclick={onBack}
        disabled={saving}
      >
        <X size={16} />
      </IconButton><IconButton
        class="size-7"
        label={saving ? t("settings.saving") : t("settings.save_and_apply_settings")}
        variant="default"
        onclick={save}
        disabled={!canSave}
      >
        <FolderCheck size={16} />
      </IconButton>
    </div>
  </footer>
</div>

<style>
  .settings-page {
    display: flex;
    min-width: 0;
    min-height: 0;
    height: 100%;
    flex-direction: column;
  }
  .settings-header {
    transition: padding 240ms ease;
    display: flex;
    align-items: center;
    gap: 12px;
    flex-shrink: 0;
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
  }
  h1 {
    font-size: 17px;
    font-weight: 600;
  }
  .settings-body {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .settings-navigation {
    transition: width 120ms ease-out;
    display: flex;
    width: 54px;
    flex-shrink: 0;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    border-right: 1px solid var(--border);
    padding: 10px 0;
  }
  .settings-content {
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: 0;
    flex-direction: column;
    overflow: hidden;
  }
  .settings-panel {
    display: flex;
    flex: 1;
    min-height: 0;
    flex-direction: column;
    transition: opacity 180ms ease;
  }
  .settings-footer {
    transition: padding 240ms ease, gap 240ms ease;
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: 6px;
    min-height: 36px;
    overflow-x: auto;
    flex-wrap: nowrap;
    border-top: 1px solid var(--border);
    padding: 0 6px;
  }
  .settings-default {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 12px;
  }
  .settings-default select {
    height: 28px;
    max-width: 240px;
  }
  .settings-feedback {
    flex-shrink: 0;
    margin: 10px 12px;
    padding: 8px 12px;
    border-radius: 8px;
    background: var(--muted);
    color: var(--primary);
    font-size: 13px;
  }
  .settings-feedback.error {
    color: var(--destructive);
  }
  .settings-page :global(.settings-split) {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    gap: 3px;
    padding: 3px;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .settings-page :global(.settings-split > .settings-list),
  .settings-page :global(.settings-split > .settings-form) {
    border: 1px solid var(--border);
    border-radius: 3px;
  }
  .settings-page :global(.settings-list) {
    min-width: 0;
    min-height: 0;
    max-width: 100%;
    max-height: 100%;
    overflow-x: hidden;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    background: var(--muted);
    padding: 10px 8px;
  }
  .settings-page :global(.settings-list-heading) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 12px;
    font-size: 12px;
    color: var(--muted-foreground);
  }
  .settings-page :global(.settings-row) {
    transition: padding 120ms ease-out;
    display: flex;
    width: 100%;
    min-width: 0;
    align-items: center;
    gap: 8px;
    padding: 7px 8px;
    border-radius: 7px;
    margin-bottom: 2px;
    text-align: left;
  }
  .settings-page :global(.settings-row:hover),
  .settings-page :global(.settings-row.chosen) {
    background: var(--card);
  }
  .settings-page :global(.settings-row.chosen) {
    box-shadow: inset 0 0 0 1px var(--border);
  }
  .settings-page :global(.settings-row strong),
  .settings-page :global(.settings-row small) {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .settings-page :global(.settings-row strong) {
    font-size: 13px;
    font-weight: 500;
  }
  .settings-page :global(.settings-row small) {
    font-size: 11px;
    color: var(--muted-foreground);
    margin-top: 4px;
  }
  .settings-page :global(.settings-form) {
    transition: padding 240ms ease;
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow-x: hidden;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    padding: 16px;
  }
  .settings-page :global(.settings-section-heading) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
  }
  .settings-page :global(.settings-section-heading h2) {
    font-size: 14px;
    font-weight: 600;
  }
  .settings-page :global(.settings-section-heading p) {
    margin-top: 6px;
    font-size: 12px;
    color: var(--muted-foreground);
    line-height: 1.6;
  }
  .settings-page :global(.settings-fields) {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .settings-page :global(label) {
    display: grid;
    gap: 8px;
    font-size: 12px;
    font-weight: 500;
  }
  .settings-page :global(input:not([type="checkbox"])),
  .settings-page :global(select),
  .settings-page :global(textarea) {
    box-sizing: border-box;
    width: 100%;
    min-width: 0;
    border: 1px solid var(--input);
    border-radius: 8px;
    padding: 10px 12px;
    background: var(--card);
    color: var(--foreground);
    font-size: 13px;
    font-weight: 400;
  }
  .settings-page :global(.settings-default) {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }
  .settings-page :global(.settings-default select) {
    width: auto;
    min-width: 180px;
    max-width: 320px;
    height: 28px;
    padding: 4px 8px;
  }
  .settings-page :global(textarea) {
    min-height: var(--editor-min-height);
    max-height: var(--editor-max-height);
    resize: none;
    overflow-y: hidden;
  }

  .settings-page :global(input:focus-visible),
  .settings-page :global(select:focus-visible),
  .settings-page :global(textarea:focus-visible) {
    outline: 2px solid var(--ring);
    outline-offset: 2px;
  }
  .settings-page :global(.settings-check) {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .settings-page :global(input[type="checkbox"]) {
    accent-color: var(--primary);
  }
  .settings-page :global(.settings-hint) {
    color: var(--muted-foreground);
    font-size: 11px;
    line-height: 1.65;
    font-weight: 400;
  }
  .settings-page :global(.settings-secret) {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-top: 8px;
  }
  .settings-page :global(.settings-two-columns) {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 18px;
  }
  .settings-page :global(.settings-empty) {
    display: flex;
    height: 100%;
    min-height: 160px;
    align-items: center;
    justify-content: center;
    flex-direction: column;
    gap: 14px;
    text-align: center;
    color: var(--muted-foreground);
  }
  .settings-page :global(.settings-empty h2) {
    color: var(--foreground);
    font-size: 15px;
  }
  .settings-page :global(.settings-empty p) {
    max-width: 320px;
    font-size: 13px;
    line-height: 1.8;
  }
  .settings-page :global(.route-member) {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    font-size: 13px;
  }
  .settings-page :global(.route-priority) {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    margin-right: 6px;
    border-radius: 50%;
    background: var(--muted);
    color: var(--primary);
    font-size: 11px;
  }
  @media (max-width: 850px) {
    .settings-page :global(.settings-split) {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(100px, 1fr) minmax(0, 3fr);
    }
    .settings-page :global(.settings-row) {
      padding: 6px 8px;
    }
  }
  @media (max-width: 540px) {
    .settings-header {
      padding: 14px;
    }
    .settings-footer {
      padding: 0 6px;
      align-items: center;
      gap: 6px;
      flex-wrap: nowrap;
    }
    .settings-page :global(.settings-form) {
      padding: 14px;
    }
    .settings-page :global(.settings-two-columns) {
      grid-template-columns: 1fr;
    }
    .settings-navigation {
      width: 50px;
    }
  }
</style>
