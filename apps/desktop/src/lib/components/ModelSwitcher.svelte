<script lang="ts">
  import { t, message } from "$lib/i18n/catalog.svelte";
  import { desktopErrorMessage } from "$lib/api/errors";
  import { Check, ChevronDown } from "@lucide/svelte";
  import { desktop, isDesktop } from "$lib/api/desktop";
  import type { ProviderSettingsData } from "$lib/types";
  let {
    model = "",
    disabled = false,
    busy = false,
    onChanged,
  }: {
    model?: string;
    disabled?: boolean;
    busy?: boolean;
    onChanged: () => Promise<void>;
  } = $props();
  let open = $state(false);
  let loading = $state(false);
  let switching = $state(false);
  let failure = $state<unknown>(null);
  let error = $derived(desktopErrorMessage(failure));
  let snapshot = $state<ProviderSettingsData | null>(null);
  let loadedFor = $state<string | null>(null);
  let activeModel = $derived(snapshot?.effectiveTarget ?? model);
  let label = $derived(
    snapshot?.targets.find((target) => target.key === activeModel)?.label ??
      t("model_switcher.select_model"),
  );
  $effect(() => {
    if (loadedFor !== model && isDesktop()) {
      loadedFor = model;
      void desktop
        .providerSettings()
        .then((data) => (snapshot = data))
        .catch(() => {});
    }
  });
  async function toggle() {
    if (disabled || busy || switching) return;
    open = !open;
    if (!open) return;
    loading = true;
    failure = null;
    try {
      if (!isDesktop()) {
        failure = message("model_switcher.use_the_desktop_app_to_switch_targets");
        return;
      }
      snapshot = await desktop.providerSettings();
    } catch (err) {
      failure = err;
    } finally {
      loading = false;
    }
  }
  async function choose(key: string) {
    if (!snapshot || switching || disabled || busy) return;
    switching = true;
    failure = null;
    try {
      const providers = snapshot.providers.map(
        ({ hasApiKey, ...provider }) => ({
          ...provider,
          apiKey: null,
          clearApiKey: false,
        }),
      );
      snapshot = await desktop.saveProviderSettings({
        providers,
        routes: snapshot.routes,
        currentTarget: key,
        revision: snapshot.revision,
      });
      open = false;
      await onChanged();
    } catch (err) {
      failure = err;
    } finally {
      switching = false;
    }
  }
  function onWindowClick(event: MouseEvent) {
    if (
      open &&
      !(
        event.target instanceof Element &&
        event.target.closest(".model-switcher")
      )
    )
      open = false;
  }
</script>

<svelte:window
  onclick={onWindowClick}
  onkeydown={(event) => {
    if (event.key === "Escape") open = false;
  }}
/>
<div class="model-switcher">
  <button
    type="button"
    class="model-trigger"
    onclick={toggle}
    disabled={disabled || busy || switching}
    aria-haspopup="menu"
    aria-expanded={open}
    title={t("model_switcher.switch_provider_model_or_route")}
  >
    <span class="truncate">{label}</span><ChevronDown
      size={12}
      strokeWidth={1.8}
      aria-hidden="true"
    />
  </button>
  {#if open}<div class="model-menu" role="menu" aria-label={t("model_switcher.switch_target")}>
      {#if loading}<p class="model-message">{t("model_switcher.loading_configuration")}</p>{:else if error}<p
          class="model-message model-error"
        >
          {error}
        </p>{:else if !snapshot?.targets.length}<p class="model-message">
          {t("model_switcher.no_providers_or_models_configured")}
        </p>
      {:else}{#each snapshot.targets as target (target.key)}<button
            type="button"
            role="menuitemradio"
            aria-checked={target.key === activeModel}
            class="model-option"
            onclick={() => choose(target.key)}
            disabled={switching}
          >
            <span class="truncate">
              {target.isRoute ? t("model_switcher.route") : ""}{target.label}
            </span>{#if target.key === activeModel}<Check
                size={13}
                strokeWidth={2}
                class="shrink-0 text-primary"
                aria-hidden="true"
              />{/if}
          </button>{/each}{/if}
    </div>{/if}
</div>

<style>
  .model-switcher {
    position: relative;
    min-width: 0;
  }

  .model-trigger {
    display: flex;
    max-width: 220px;
    align-items: center;
    gap: 5px;
    padding: 5px 8px;
    border: 1px solid transparent;
    border-radius: 7px;
    background: transparent;
    color: var(--muted-foreground);
    font-size: 11px;
    line-height: 1.3;
    cursor: pointer;
  }

  .model-trigger:hover:not(:disabled) {
    border-color: var(--border);
    background: var(--muted);
    color: var(--foreground);
  }

  .model-trigger:disabled {
    opacity: 0.55;
    cursor: default;
  }

  .model-menu {
    position: absolute;
    right: 0;
    bottom: calc(100% + 8px);
    z-index: 20;
    min-width: 180px;
    max-height: 240px;
    overflow-y: auto;
    padding: 5px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--card);
    box-shadow: 0 10px 30px rgb(0 0 0 / 10%);
  }

  .model-option {
    display: flex;
    width: 100%;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 9px;
    border-radius: 6px;
    background: transparent;
    color: var(--foreground);
    font-size: 12px;
    text-align: left;
    cursor: pointer;
  }

  .model-option:hover:not(:disabled),
  .model-option[aria-checked="true"] {
    background: var(--muted);
  }

  .model-option:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .model-message {
    padding: 8px 9px;
    color: var(--muted-foreground);
    font-size: 11px;
    line-height: 1.5;
  }

  .model-error {
    color: var(--destructive);
  }
</style>
