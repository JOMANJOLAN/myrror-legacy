<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { applyProviderPreset } from "$lib/settings/provider-preset";
  import { settingsLayout } from "$lib/actions/settings-layout";
  import { autoHeight } from "$lib/actions/auto-height";
  import { Plus, Trash2, Eye, EyeOff, Server, ChevronDown } from "@lucide/svelte";
  import IconButton from "../IconButton.svelte";
  import {
    modelKey,
    targetsFor,
    type ProviderDraft,
    type RouteDraft,
  } from "$lib/settings/types";
  let {
    providers = $bindable(),
    routes = $bindable(),
    defaultTarget = $bindable(),
    saving = false,
  }: {
    providers: ProviderDraft[];
    routes: RouteDraft[];
    defaultTarget: string;
    saving?: boolean;
  } = $props();
  // Remember generated labels by stable ID; locale and list position may change.
  const generatedNames = new Map<string, string>();
  let selected = $state(0);
  let showKey = $state(false);
  let current = $derived(providers[selected] ?? null);
  $effect(() => {
    current?.id;
    showKey = false;
  });
  const presets = [
    { type: "deepseek", name: "DeepSeek", url: "https://api.deepseek.com" },
    { type: "openai", name: "OpenAI", url: "https://api.openai.com/v1" },
    {
      type: "openrouter",
      name: "OpenRouter",
      url: "https://openrouter.ai/api/v1",
    },
    { type: "ollama", name: "Ollama", url: "http://127.0.0.1:11434/v1" },
  ];
  function newModel() {
    return {
      id: crypto.randomUUID(),
      model: "",
      stream: false,
      extraBody: null,
      extraBodyText: "",
    };
  }
  function add() {
    const id = crypto.randomUUID();
    const model = newModel();
    const name = t("providers_panel.new_provider", { number: providers.length + 1 });
    generatedNames.set(id, name);
    providers = [
      ...providers,
      {
        id,
        name,
        providerType: "custom",
        baseUrl: "",
        apiKeyEnv: "",
        hasApiKey: false,
        apiKey: "",
        clearApiKey: false,
        protocol: "chat_completions",
        models: [model],
        websiteUrl: "",
        notes: "",
        sortIndex: providers.length,
      },
    ];
    selected = providers.length - 1;
    if (!defaultTarget) defaultTarget = modelKey(id, model.id);
  }
  function prune(keys: Set<string>) {
    routes = routes.map((route) => ({
      ...route,
      targets: route.targets.filter((key) => !keys.has(key)),
    }));
    if (keys.has(defaultTarget))
      defaultTarget = targetsFor(providers)[0]?.key ?? "";
  }
  function remove() {
    if (!current) return;
    const keys = new Set(
      current.models.map((model) => modelKey(current.id, model.id)),
    );
    const id = current.id;
    generatedNames.delete(id);
    providers = providers.filter((provider) => provider.id !== id);
    prune(keys);
    selected = Math.min(selected, Math.max(0, providers.length - 1));
  }
  function removeModel(id: string) {
    if (!current) return;
    const key = modelKey(current.id, id);
    current.models = current.models.filter((model) => model.id !== id);
    prune(new Set([key]));
  }
  function preset(type: string) {
    if (!current) return;
    current.providerType = type;
    const item = presets.find((item) => item.type === type);
    applyProviderPreset(current, item, generatedNames.get(current.id));
  }
</script>

<div class="settings-split" use:settingsLayout>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (独立滚动区域需要键盘焦点，以支持方向键和翻页键) -->
  <aside class="settings-list" aria-label={t("providers_panel.provider_list")} tabindex="0">
    <div class="settings-list-heading">
      <span>{t("providers_panel.providers")}</span><IconButton
        label={t("providers_panel.add_provider")}
        onclick={add}
        disabled={saving}
      >
        <Plus size={16} />
      </IconButton>
    </div>
    {#each providers as provider, index (provider.id)}
      <button
        type="button"
        class="settings-row"
        class:chosen={selected === index}
        onclick={() => (selected = index)}
      >
        <Server size={16} aria-hidden="true" /><span class="min-w-0">
          <strong>{provider.name || t("providers_panel.unnamed_provider")}</strong><small>
            {t("providers_panel.model_count", { count: provider.models.length })} {provider.providerType}
          </small>
        </span>
      </button>
    {/each}
    {#if !providers.length}<p class="settings-hint">
        {t("providers_panel.add_a_provider_then_configure_its_models")}
      </p>{/if}
  </aside>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (独立滚动区域需要键盘焦点，以支持方向键和翻页键) -->
  <section class="settings-form" aria-label={t("providers_panel.provider_configuration")} tabindex="0">
    {#if current}
      <div class="settings-section-heading">
        <div>
          <h2>{t("providers_panel.provider_configuration")}</h2>
          <p>{t("providers_panel.models_from_this_provider_share_a_url_and_credentials")}</p>
        </div>
        <IconButton label={t("providers_panel.remove_provider")} onclick={remove} disabled={saving}>
          <Trash2 size={16} />
        </IconButton>
      </div>
      <div class="settings-fields">
        <label>
          {t("providers_panel.provider_name")}<input
            bind:value={current.name}
            placeholder={t("providers_panel.enter_a_display_name")}
            disabled={saving}
          />
        </label>
        <label>
          {t("providers_panel.provider_type")}
          <span class="provider-select">
            <select
              value={current.providerType}
              onchange={(event) => preset(event.currentTarget.value)}
              disabled={saving}
            >
              <option value="custom">{t("providers_panel.custom")}</option>{#each presets as item}<option
                  value={item.type}
                >
                  {item.name}
                </option>{/each}{#if current.providerType !== "custom" && !presets.some((item) => item.type === current.providerType)}<option
                  value={current.providerType}
                >
                  {current.providerType}
                </option>{/if}
            </select>
            <ChevronDown size={16} strokeWidth={1.6} aria-hidden="true" />
          </span>
        </label>
        <label>
          API URL<input
            type="url"
            bind:value={current.baseUrl}
            placeholder="https://api.example.com/v1"
            disabled={saving}
          /><span class="settings-hint">
            {t("providers_panel.enter_the_base_url_without_chat_completions")}
          </span>
        </label>
        <div>
          <label for="provider-api-key">API Key</label>
          <div class="settings-secret">
            <input
              id="provider-api-key"
              type={showKey ? "text" : "password"}
              autocomplete="off"
              spellcheck="false"
              bind:value={current.apiKey}
              placeholder={current.hasApiKey
                ? t("providers_panel.saved_leave_blank_to_keep")
                : t("providers_panel.enter_an_api_key_or_specify_an_environment_variable")}
              disabled={saving || current.clearApiKey}
            /><IconButton
              label={showKey ? t("providers_panel.hide_new_key") : t("providers_panel.show_new_key")}
              onclick={() => (showKey = !showKey)}
              disabled={saving || !current.apiKey}
            >
              {#if showKey}<EyeOff size={16} />{:else}<Eye size={16} />{/if}
            </IconButton>
          </div>
        </div>
        {#if current.hasApiKey}<label class="settings-check">
            <input
              type="checkbox"
              bind:checked={current.clearApiKey}
              onchange={(event) => {
                if (current && event.currentTarget.checked) current.apiKey = "";
              }}
              disabled={saving}
            />{t("providers_panel.clear_this_provider_s_saved_api_key")}
          </label>{/if}
        <label>
          {t("providers_panel.api_key_environment_variable")}<input
            bind:value={current.apiKeyEnv}
            placeholder={t("providers_panel.for_example_deepseek_api_key_optional")}
            disabled={saving}
          /><span class="settings-hint">
            {t("providers_panel.only_this_provider_s_configured_credentials_are_used_a_global_api_key_is_not_inh")}
          </span>
        </label>
        <label>
          {t("providers_panel.api_protocol")}
          <span class="provider-select">
            <select disabled>
              <option>OpenAI Chat Completions</option>
            </select>
            <ChevronDown size={16} strokeWidth={1.6} aria-hidden="true" />
          </span>
        </label>
        <div class="settings-section-heading mt-3">
          <div>
            <h2>{t("providers_panel.models_label")}</h2>
            <p>{t("providers_panel.model_names_can_change_stable_ids_preserve_route_references")}</p>
          </div>
          <IconButton
            label={t("providers_panel.add_provider_model")}
            onclick={() => {
              if (current) current.models = [...current.models, newModel()];
            }}
            disabled={saving}
          >
            <Plus size={16} />
          </IconButton>
        </div>
        {#each current.models as model (model.id)}
          <section class="provider-model" aria-label={t("providers_panel.provider_model")}>
            <div class="flex items-end gap-2">
              <label class="min-w-0 flex-1">
                {t("providers_panel.model_name")}<input
                  bind:value={model.model}
                  placeholder={t("providers_panel.model_id_accepted_by_the_provider")}
                  disabled={saving}
                />
              </label><IconButton
                label={t("providers_panel.remove_provider_model")}
                onclick={() => removeModel(model.id)}
                disabled={saving || current.models.length === 1}
              >
                <Trash2 size={16} />
              </IconButton>
            </div>
            <label class="settings-check mt-4">
              <input
                type="checkbox"
                bind:checked={model.stream}
                disabled={saving}
              />{t("providers_panel.stream_responses")}
            </label>
            <details class="mt-4">
              <summary>{t("providers_panel.additional_request_parameters")}</summary><label class="mt-3">
                {t("providers_panel.json_object")}<textarea
                  class="font-mono text-xs"
                  rows={2}
                  use:autoHeight={model.extraBodyText}
                  bind:value={model.extraBodyText}
                  disabled={saving}></textarea><span class="settings-hint">
                  {t("providers_panel.group_by_chatcompletionclient_complete_chatcompletionclient_stream")}
                </span>
              </label>
            </details>
          </section>
        {/each}
        <details>
          <summary>{t("providers_panel.more_fields")}</summary>
          <div class="settings-fields mt-4">
            <label>
              {t("providers_panel.provider_website")}<input
                type="url"
                bind:value={current.websiteUrl}
                disabled={saving}
              />
            </label><label>
              {t("providers_panel.notes")}<textarea
                rows={2}
                bind:value={current.notes}
                use:autoHeight={current.notes}
                disabled={saving}></textarea>
            </label>
          </div>
        </details>
      </div>
    {:else}<div class="settings-empty">
        <Server size={30} strokeWidth={1.4} />
        <h2>{t("providers_panel.add_your_provider")}</h2>
        <p>{t("providers_panel.configure_a_name_url_and_api_key_then_add_the_provider_s_models")}</p>
        <IconButton label={t("providers_panel.add_provider")} onclick={add} variant="outline">
          <Plus size={18} />
        </IconButton>
      </div>{/if}
  </section>
</div>

<style>
  .provider-select {
    position: relative;
    display: block;
    min-width: 0;
  }

  .settings-form .provider-select select {
    appearance: none;
    padding-right: 40px;
  }

  .provider-select :global(svg) {
    position: absolute;
    top: 50%;
    right: 12px;
    transform: translateY(-50%);
    color: var(--muted-foreground);
    pointer-events: none;
  }

  .provider-select:has(select:disabled) :global(svg) {
    opacity: .5;
  }

  .provider-model {
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--card);
  }
</style>
