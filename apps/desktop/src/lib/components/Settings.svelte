<script lang="ts">
  import { onMount } from "svelte";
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
    AppStatus,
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
    busy = false,
    pendingCount = 0,
    status = null,
    onBack,
    onSaved,
  }: {
    busy?: boolean;
    pendingCount?: number;
    status?: AppStatus | null;
    onBack: () => void;
    onSaved: () => Promise<void>;
  } = $props();
  const sections = [
    { id: "providers", label: "供应商", icon: Server },
    { id: "routes", label: "路由", icon: Route },
    { id: "general", label: "常规", icon: SlidersHorizontal },
  ];
  let section = $state("providers");
  let snapshot = $state<ProviderSettingsData | null>(null);
  let providers = $state<ProviderDraft[]>([]);
  let routes = $state<RouteDraft[]>([]);
  let defaultTarget = $state("");
  let general = $state<GeneralSettingsData | null>(null);
  let loading = $state(false);
  let saving = $state(false);
  let error = $state("");
  let notice = $state("");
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
    error = "";
    notice = "";
    try {
      if (!isDesktop()) {
        notice = "浏览器预览：可以查看与编辑，保存需要桌面运行环境。";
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
      throw new Error("设置正在被其他操作修改，请重新加载。");
    } catch (err) {
      error = String(err);
    } finally {
      loading = false;
    }
  }

  async function save() {
    if (!canSave) return;
    saving = true;
    error = "";
    notice = "";
    try {
      if (section === "general" && general) {
        general = await desktop.saveGeneralSettings(general);
        if (snapshot) snapshot.revision = general.revision;
        notice = general.restart_required
          ? "设置已保存。查询、连接池或日志参数需要重启后生效。"
          : "设置已保存并应用。";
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
              throw new Error("额外请求参数必须是 JSON 对象。");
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
        notice = "供应商、模型与路由已保存并应用。";
      }
      await onSaved();
    } catch (err) {
      error =
        err instanceof SyntaxError
          ? "额外请求参数的 JSON 格式有误。"
          : String(err);
    } finally {
      saving = false;
    }
  }
  onMount(() => {
    void load();
  });
</script>

<div class="settings-page" aria-busy={loading || saving}>
  <header class="settings-header">
    <IconButton label="返回对话" onclick={onBack} disabled={saving}>
      <ArrowLeft size={18} />
    </IconButton>
    <div>
      <h1>设置</h1>
      <p>管理供应商、模型、请求路由与应用偏好。</p>
    </div>
  </header>
  <div class="settings-body">
    <nav class="settings-navigation" aria-label="设置分类">
      {#each sections as item}<IconButton
          label={item.label}
          class={section === item.id
            ? "bg-accent text-primary"
            : "text-muted-foreground"}
          aria-pressed={section === item.id}
          onclick={() => (section = item.id)}
        >
          <item.icon size={19} strokeWidth={1.6} />
        </IconButton>{/each}
    </nav>
    <div class="settings-content">
      {#if error}<p class="settings-feedback error" role="alert">
          {error}
        </p>{/if}
      {#if notice}<p class="settings-feedback" role="status">{notice}</p>{/if}
      {#if loading}<p class="p-6 text-sm text-muted-foreground">
          正在读取设置…
        </p>
      {:else if section === "providers"}<ProvidersPanel
          bind:providers
          bind:routes
          bind:defaultTarget
          {saving}
        />
      {:else if section === "routes"}<RoutesPanel
          {providers}
          bind:routes
          bind:defaultTarget
          {saving}
        />
      {:else if general}<GeneralPanel bind:value={general} {saving} />{/if}
    </div>
  </div>
  <footer class="settings-footer">
    <div class="min-w-0 flex-1">
      {#if section !== "general" && providers.length}<label
          class="settings-default"
        >
          默认目标<select bind:value={defaultTarget} disabled={saving}>
            {#each targets as target (target.key)}<option value={target.key}>
                {target.isRoute ? "路由 · " : ""}{target.label}
              </option>{/each}
          </select>
        </label>{/if}
      <p class="settings-hint mt-2">
        {pendingCount > 0
          ? "请先处理待确认工具，再保存设置。"
          : busy
            ? "对话结束后可以保存设置。"
            : section === "general"
              ? "查询、连接池和日志修改需重启。"
              : "API Key 仅保存在本机配置文件，不回显已保存的密钥。"}
      </p>
      {#if snapshot?.overrideTarget}<p class="settings-hint">
          环境变量指定当前目标：{snapshot.overrideTarget}
        </p>{/if}
      <details class="settings-diagnostics">
        <summary>配置位置与当前状态</summary>
        <p>当前目标：{status?.model_id ?? "尚未连接"}</p>
        {#if snapshot}<p>供应商配置：{snapshot.providersPath}</p>
          <p>应用配置：{snapshot.appPath}</p>{/if}
      </details>
    </div>
    <div class="flex shrink-0 items-center gap-2">
      <IconButton
        label="重新加载设置"
        onclick={load}
        disabled={loading || saving}
      >
        <RefreshCw size={17} />
      </IconButton><IconButton
        label="取消并返回对话"
        variant="outline"
        onclick={onBack}
        disabled={saving}
      >
        <X size={17} />
      </IconButton><IconButton
        label={saving ? "保存中" : "保存并应用设置"}
        variant="default"
        onclick={save}
        disabled={!canSave}
      >
        <FolderCheck size={18} />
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
    display: flex;
    align-items: center;
    gap: 12px;
    flex-shrink: 0;
    padding: 18px 24px;
    border-bottom: 1px solid var(--border);
  }
  h1 {
    font-size: 17px;
    font-weight: 600;
  }
  .settings-header p {
    margin-top: 4px;
    font-size: 12px;
    color: var(--muted-foreground);
  }
  .settings-body {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .settings-navigation {
    display: flex;
    width: 62px;
    flex-shrink: 0;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    border-right: 1px solid var(--border);
    padding: 16px 0;
  }
  .settings-content {
    flex: 1;
    min-width: 0;
    overflow: auto;
  }
  .settings-footer {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: 20px;
    border-top: 1px solid var(--border);
    padding: 16px 24px;
  }
  .settings-default {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 12px;
  }
  .settings-default select {
    max-width: 240px;
  }
  .settings-feedback {
    margin: 16px 20px;
    padding: 10px 14px;
    border-radius: 8px;
    background: var(--muted);
    color: var(--primary);
    font-size: 13px;
  }
  .settings-feedback.error {
    color: var(--destructive);
  }
  .settings-diagnostics {
    margin-top: 8px;
    color: var(--muted-foreground);
    font-size: 11px;
    overflow-wrap: anywhere;
  }
  .settings-diagnostics summary {
    cursor: pointer;
  }
  .settings-page :global(.settings-split) {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    min-height: 100%;
  }
  .settings-page :global(.settings-list) {
    min-width: 0;
    background: var(--muted);
    padding: 18px 12px;
    border-right: 1px solid var(--border);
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
    display: flex;
    width: 100%;
    min-width: 0;
    align-items: center;
    gap: 10px;
    padding: 11px 10px;
    border-radius: 8px;
    margin-bottom: 4px;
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
    min-width: 0;
    padding: 24px;
  }
  .settings-page :global(.settings-section-heading) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 22px;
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
    gap: 18px;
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
    min-height: 300px;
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
      grid-template-columns: 1fr;
    }
    .settings-page :global(.settings-list) {
      border-right: 0;
      border-bottom: 1px solid var(--border);
    }
    .settings-page :global(.settings-row) {
      padding: 8px 10px;
    }
  }
  @media (max-width: 540px) {
    .settings-header {
      padding: 14px;
    }
    .settings-footer {
      padding: 14px;
      align-items: flex-end;
      gap: 10px;
      flex-wrap: wrap;
    }
    .settings-page :global(.settings-form) {
      padding: 18px;
    }
    .settings-page :global(.settings-two-columns) {
      grid-template-columns: 1fr;
    }
    .settings-navigation {
      width: 50px;
    }
  }
</style>
