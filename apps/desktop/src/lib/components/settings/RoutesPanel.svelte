<script lang="ts">
  import { Plus, Trash2, ArrowUp, ArrowDown, Route } from "@lucide/svelte";
  import IconButton from "../IconButton.svelte";
  import {
    targetsFor,
    type ProviderDraft,
    type RouteDraft,
  } from "$lib/settings/types";
  let {
    providers,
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
  let adding = $state("");
  let current = $derived(routes[selected] ?? null);
  let options = $derived(targetsFor(providers));
  let available = $derived(
    options.filter((item) => !current?.targets.includes(item.key)),
  );
  function add() {
    routes = [
      ...routes,
      {
        id: crypto.randomUUID(),
        name: `路由 ${routes.length + 1}`,
        targets: options[0] ? [options[0].key] : [],
        failover: true,
        requestTimeoutMs: 60000,
        streamIdleTimeoutMs: 120000,
        failureThreshold: 3,
        cooldownMs: 30000,
      },
    ];
    selected = routes.length - 1;
  }
  function remove() {
    if (!current) return;
    const id = current.id;
    routes = routes.filter((route) => route.id !== id);
    if (defaultTarget === `route:${id}`) defaultTarget = options[0]?.key ?? "";
    selected = Math.min(selected, Math.max(0, routes.length - 1));
  }
  function move(index: number, direction: number) {
    if (!current) return;
    const queue = [...current.targets];
    [queue[index], queue[index + direction]] = [
      queue[index + direction],
      queue[index],
    ];
    current.targets = queue;
  }
  function append() {
    if (!current || !adding || !available.some((item) => item.key === adding))
      return;
    current.targets = [...current.targets, adding];
    adding = "";
  }
  function label(key: string) {
    return options.find((item) => item.key === key)?.label ?? "已移除的模型";
  }
</script>

<div class="settings-split">
  <aside class="settings-list">
    <div class="settings-list-heading">
      <span>命名路由</span><IconButton
        label="新增路由"
        onclick={add}
        disabled={saving || !options.length}
      >
        <Plus size={16} />
      </IconButton>
    </div>
    {#each routes as route, index (route.id)}<button
        type="button"
        class="settings-row"
        class:chosen={selected === index}
        onclick={() => (selected = index)}
      >
        <Route size={16} aria-hidden="true" /><span class="min-w-0">
          <strong>{route.name || "未命名路由"}</strong><small>
            {route.targets.length} 个目标 · {route.failover
              ? "主备切换"
              : "仅主连接"}
          </small>
        </span>
      </button>{/each}
    {#if !routes.length}<p class="settings-hint">
        为同一用途组织不同供应商的模型。
      </p>{/if}
  </aside>
  <section class="settings-form" aria-label="路由配置">
    {#if current}
      <div class="settings-section-heading">
        <div>
          <h2>路由队列</h2>
          <p>按顺序尝试，排在第一位的是主目标。</p>
        </div>
        <IconButton label="移除路由" onclick={remove} disabled={saving}>
          <Trash2 size={16} />
        </IconButton>
      </div>
      <div class="settings-fields">
        <label>
          路由名称<input bind:value={current.name} disabled={saving} />
        </label>
        <label class="settings-check">
          <input
            type="checkbox"
            bind:checked={current.failover}
            disabled={saving}
          />失败时切换到下一个目标
        </label>
        <div class="grid gap-2" aria-label="按优先级排列的目标队列">
          {#each current.targets as key, index (`${key}-${index}`)}<div
              class="route-member"
            >
              <span class="route-priority">{index + 1}</span><span
                class="min-w-0 flex-1 truncate"
              >
                {label(key)}
              </span><IconButton
                label={`上移 ${label(key)}`}
                onclick={() => move(index, -1)}
                disabled={saving || index === 0}
              >
                <ArrowUp size={14} />
              </IconButton><IconButton
                label={`下移 ${label(key)}`}
                onclick={() => move(index, 1)}
                disabled={saving || index === current.targets.length - 1}
              >
                <ArrowDown size={14} />
              </IconButton><IconButton
                label={`移出队列 ${label(key)}`}
                onclick={() => {
                  if (current)
                    current.targets = current.targets.filter(
                      (_, i) => i !== index,
                    );
                }}
                disabled={saving}
              >
                <Trash2 size={14} />
              </IconButton>
            </div>{/each}
        </div>
        {#if available.length}<div class="flex items-end gap-2">
            <label class="flex-1">
              添加目标<select bind:value={adding} disabled={saving}>
                <option value="">
                  选择供应商与模型
                </option>{#each available as item}<option value={item.key}>
                    {item.label}
                  </option>{/each}
              </select>
            </label><IconButton
              label="加入路由队列"
              onclick={append}
              disabled={saving || !adding}
            >
              <Plus size={16} />
            </IconButton>
          </div>{/if}
        {#if !current.targets.length}<p class="settings-hint">
            路由至少需要一个目标，保存前请补充队列。
          </p>{/if}
        <div class="settings-two-columns">
          <label>
            请求 / 首块超时（毫秒）<input
              type="number"
              min="1"
              max="600000"
              bind:value={current.requestTimeoutMs}
              disabled={saving}
            />
          </label>
          <label>
            流式块间超时（毫秒）<input
              type="number"
              min="1"
              max="600000"
              bind:value={current.streamIdleTimeoutMs}
              disabled={saving}
            />
          </label>
          <label>
            连续失败阈值<input
              type="number"
              min="1"
              max="100"
              bind:value={current.failureThreshold}
              disabled={saving}
            />
          </label>
          <label>
            失败冷却时间（毫秒）<input
              type="number"
              min="1"
              max="3600000"
              bind:value={current.cooldownMs}
              disabled={saving}
            />
          </label>
        </div>
        <p class="settings-hint">
          临时网络错误、超时、限流和服务端错误可触发切换。认证与参数错误直接返回。流式响应开始后不会重放请求。
        </p>
      </div>
    {:else}<div class="settings-empty">
        <Route size={30} strokeWidth={1.4} />
        <h2>让模型有主有备</h2>
        <p>先配置供应商与模型，再添加命名路由。</p>
        <IconButton
          label="新增路由"
          onclick={add}
          disabled={!options.length}
          variant="outline"
        >
          <Plus size={18} />
        </IconButton>
      </div>{/if}
  </section>
</div>
