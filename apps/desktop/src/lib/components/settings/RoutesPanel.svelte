<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { settingsLayout } from "$lib/actions/settings-layout";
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
        name: t("routes_panel.new_route", { number: routes.length + 1 }),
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
    return options.find((item) => item.key === key)?.label ?? t("routes_panel.removed_model");
  }
</script>

<div class="settings-split" use:settingsLayout>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (独立滚动区域需要键盘焦点，以支持方向键和翻页键) -->
  <aside class="settings-list" aria-label={t("routes_panel.route_list")} tabindex="0">
    <div class="settings-list-heading">
      <span>{t("routes_panel.named_routes")}</span><IconButton
        label={t("routes_panel.add_route")}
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
          <strong>{route.name || t("routes_panel.unnamed_route")}</strong><small>
            {t("routes_panel.target_count", { count: route.targets.length })} {route.failover
              ? t("routes_panel.failover_enabled")
              : t("routes_panel.primary_only")}
          </small>
        </span>
      </button>{/each}
    {#if !routes.length}<p class="settings-hint">
        {t("routes_panel.group_models_from_different_providers_for_the_same_purpose")}
      </p>{/if}
  </aside>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (独立滚动区域需要键盘焦点，以支持方向键和翻页键) -->
  <section class="settings-form" aria-label={t("routes_panel.route_configuration")} tabindex="0">
    {#if current}
      <div class="settings-section-heading">
        <div>
          <h2>{t("routes_panel.route_queue")}</h2>
          <p>{t("routes_panel.targets_are_tried_in_order_with_the_first_as_primary")}</p>
        </div>
        <IconButton label={t("routes_panel.remove_route")} onclick={remove} disabled={saving}>
          <Trash2 size={16} />
        </IconButton>
      </div>
      <div class="settings-fields">
        <label>
          {t("routes_panel.route_name")}<input bind:value={current.name} disabled={saving} />
        </label>
        <label class="settings-check">
          <input
            type="checkbox"
            bind:checked={current.failover}
            disabled={saving}
          />{t("routes_panel.switch_to_the_next_target_on_failure")}
        </label>
        <div class="grid gap-2" aria-label={t("routes_panel.targets_ordered_by_priority")}>
          {#each current.targets as key, index (`${key}-${index}`)}<div
              class="route-member"
            >
              <span class="route-priority">{index + 1}</span><span
                class="min-w-0 flex-1 truncate"
              >
                {label(key)}
              </span><IconButton
                label={t("routes_panel.move_up", { name: label(key) })}
                onclick={() => move(index, -1)}
                disabled={saving || index === 0}
              >
                <ArrowUp size={14} />
              </IconButton><IconButton
                label={t("routes_panel.move_down", { name: label(key) })}
                onclick={() => move(index, 1)}
                disabled={saving || index === current.targets.length - 1}
              >
                <ArrowDown size={14} />
              </IconButton><IconButton
                label={t("routes_panel.remove_target", { name: label(key) })}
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
              {t("routes_panel.add_target")}<select bind:value={adding} disabled={saving}>
                <option value="">
                  {t("routes_panel.select_provider_and_model")}
                </option>{#each available as item}<option value={item.key}>
                    {item.label}
                  </option>{/each}
              </select>
            </label><IconButton
              label={t("routes_panel.add_to_route_queue")}
              onclick={append}
              disabled={saving || !adding}
            >
              <Plus size={16} />
            </IconButton>
          </div>{/if}
        {#if !current.targets.length}<p class="settings-hint">
            {t("routes_panel.add_at_least_one_target_before_saving_the_route")}
          </p>{/if}
        <div class="settings-two-columns">
          <label>
            {t("routes_panel.request_first_chunk_timeout_ms")}<input
              type="number"
              min="1"
              max="600000"
              bind:value={current.requestTimeoutMs}
              disabled={saving}
            />
          </label>
          <label>
            {t("routes_panel.stream_idle_timeout_ms")}<input
              type="number"
              min="1"
              max="600000"
              bind:value={current.streamIdleTimeoutMs}
              disabled={saving}
            />
          </label>
          <label>
            {t("routes_panel.consecutive_failure_threshold")}<input
              type="number"
              min="1"
              max="100"
              bind:value={current.failureThreshold}
              disabled={saving}
            />
          </label>
          <label>
            {t("routes_panel.failure_cooldown_ms")}<input
              type="number"
              min="1"
              max="3600000"
              bind:value={current.cooldownMs}
              disabled={saving}
            />
          </label>
        </div>
        <p class="settings-hint">
          {t("routes_panel.transient_network_errors_timeouts_rate_limits_and_server_errors_can_trigger_fail")}
        </p>
      </div>
    {:else}<div class="settings-empty">
        <Route size={30} strokeWidth={1.4} />
        <h2>{t("routes_panel.give_your_models_a_backup")}</h2>
        <p>{t("routes_panel.configure_providers_and_models_then_add_a_named_route")}</p>
        <IconButton
          label={t("routes_panel.add_route")}
          onclick={add}
          disabled={!options.length}
          variant="outline"
        >
          <Plus size={18} />
        </IconButton>
      </div>{/if}
  </section>
</div>
