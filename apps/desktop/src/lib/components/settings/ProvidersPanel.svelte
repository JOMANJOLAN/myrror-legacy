<script lang="ts">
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
    providers = [
      ...providers,
      {
        id,
        name: `新供应商 ${providers.length + 1}`,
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
    if (item && !current.baseUrl) current.baseUrl = item.url;
    if (item && current.name.startsWith("新供应商")) current.name = item.name;
  }
</script>

<div class="settings-split">
  <aside class="settings-list">
    <div class="settings-list-heading">
      <span>供应商</span><IconButton
        label="新增供应商"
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
          <strong>{provider.name || "未命名供应商"}</strong><small>
            {provider.models.length} 个模型 · {provider.providerType}
          </small>
        </span>
      </button>
    {/each}
    {#if !providers.length}<p class="settings-hint">
        添加供应商，再配置它提供的模型。
      </p>{/if}
  </aside>
  <section class="settings-form" aria-label="供应商配置">
    {#if current}
      <div class="settings-section-heading">
        <div>
          <h2>供应商配置</h2>
          <p>该供应商下的模型共用 URL 与凭据。</p>
        </div>
        <IconButton label="移除供应商" onclick={remove} disabled={saving}>
          <Trash2 size={16} />
        </IconButton>
      </div>
      <div class="settings-fields">
        <label>
          供应商名称<input
            bind:value={current.name}
            placeholder="填写显示名称"
            disabled={saving}
          />
        </label>
        <label>
          供应商类型
          <span class="provider-select">
            <select
              value={current.providerType}
              onchange={(event) => preset(event.currentTarget.value)}
              disabled={saving}
            >
              <option value="custom">自定义</option>{#each presets as item}<option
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
            填写基础地址，不包含 /chat/completions。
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
                ? "已保存，留空保留"
                : "填写 API Key，或指定环境变量"}
              disabled={saving || current.clearApiKey}
            /><IconButton
              label={showKey ? "隐藏新密钥" : "显示新密钥"}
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
            />清除该供应商已保存的 API Key
          </label>{/if}
        <label>
          密钥环境变量<input
            bind:value={current.apiKeyEnv}
            placeholder="例如：DEEPSEEK_API_KEY（选填）"
            disabled={saving}
          /><span class="settings-hint">
            仅使用该供应商明确配置的凭据，不自动继承全局 API Key。
          </span>
        </label>
        <label>
          接口协议
          <span class="provider-select">
            <select disabled>
              <option>OpenAI Chat Completions</option>
            </select>
            <ChevronDown size={16} strokeWidth={1.6} aria-hidden="true" />
          </span>
        </label>
        <div class="settings-section-heading mt-3">
          <div>
            <h2>模型</h2>
            <p>模型名称可修改，稳定 ID 保持路由引用不变。</p>
          </div>
          <IconButton
            label="新增供应商模型"
            onclick={() => {
              if (current) current.models = [...current.models, newModel()];
            }}
            disabled={saving}
          >
            <Plus size={16} />
          </IconButton>
        </div>
        {#each current.models as model (model.id)}
          <section class="provider-model" aria-label="供应商模型">
            <div class="flex items-end gap-2">
              <label class="min-w-0 flex-1">
                模型名称<input
                  bind:value={model.model}
                  placeholder="供应商实际接受的模型 ID"
                  disabled={saving}
                />
              </label><IconButton
                label="移除供应商模型"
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
              />流式响应
            </label>
            <details class="mt-4">
              <summary>额外请求参数</summary><label class="mt-3">
                JSON 对象<textarea
                  class="font-mono text-xs"
                  rows={2}
                  use:autoHeight={model.extraBodyText}
                  bind:value={model.extraBodyText}
                  disabled={saving}></textarea><span class="settings-hint">
                  按 ChatCompletionClient::complete /
                  ChatCompletionClient::stream 分组。
                </span>
              </label>
            </details>
          </section>
        {/each}
        <details>
          <summary>更多字段</summary>
          <div class="settings-fields mt-4">
            <label>
              供应商网站<input
                type="url"
                bind:value={current.websiteUrl}
                disabled={saving}
              />
            </label><label>
              备注<textarea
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
        <h2>添加你的供应商</h2>
        <p>配置名称、URL 和 API Key，再添加该供应商提供的模型。</p>
        <IconButton label="新增供应商" onclick={add} variant="outline">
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
