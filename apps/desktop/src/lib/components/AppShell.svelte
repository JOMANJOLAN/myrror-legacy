<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { onMount, type Snippet } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { isDesktop } from "$lib/api/desktop";
  import { UI, readUiPreferences, saveUiPreferences } from "$lib/config/ui";
  import { Database, PanelLeft } from "@lucide/svelte";
  import { Button } from "$lib/components/ui/button";
  import Sidebar from "./Sidebar.svelte";
  import WindowControls from "./WindowControls.svelte";

  let {
    children,
    onSettings,
    onOpenEntry,
    onNavigateChat,
  }: {
    children: Snippet;
    onSettings: () => void;
    onOpenEntry: (id: string) => void;
    onNavigateChat: () => void;
  } = $props();

  let shuttingDown = $state(false);
  let collapsed = $state(false);
  let sidebarWidth = $state<number>(UI.sidebar.defaultWidth);
  let resizing = $state(false);
  let shell: HTMLDivElement | undefined = $state();

  let preferencesReady = $state(false);

  onMount(() => {
    const preferences = readUiPreferences();
    collapsed = preferences.collapsed;
    setWidth(preferences.sidebarWidth);
    preferencesReady = true;
  });

  onMount(() => {
    if (!isDesktop()) return;

    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen("app-shutdown", () => (shuttingDown = true))
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch((error) => console.error("Failed to listen for shutdown", error));

    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  $effect(() => {
    if (preferencesReady) saveUiPreferences({ sidebarWidth, collapsed });
  });

  function maximumWidth() {
    return Math.max(
      UI.sidebar.minWidth,
      Math.floor((shell?.clientWidth ?? 800) * UI.sidebar.maxRatio),
    );
  }

  function setWidth(width: number) {
    sidebarWidth = Math.max(
      UI.sidebar.minWidth,
      Math.min(maximumWidth(), width),
    );
  }

  function startResize(event: PointerEvent) {
    if (event.button !== 0) return;
    event.preventDefault();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    resizing = true;
  }

  function resize(event: PointerEvent) {
    if (resizing && shell)
      setWidth(event.clientX - shell.getBoundingClientRect().left);
  }

  function resizeKey(event: KeyboardEvent) {
    if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      event.preventDefault();
      setWidth(
        sidebarWidth +
          (event.key === "ArrowLeft"
            ? -UI.sidebar.keyboardStep
            : UI.sidebar.keyboardStep),
      );
    }
  }
</script>

<svelte:window onresize={() => setWidth(sidebarWidth)} />

<div
  class="app-shell"
  inert={shuttingDown}
  class:sidebar-collapsed={collapsed}
  class:resizing
  bind:this={shell}
  style:--sidebar-width={`${sidebarWidth}px`}
  style:--sidebar-collapsed-width={`${UI.sidebar.collapsedWidth}px`}
  style:--editor-max-height={`${UI.editor.maxHeight}px`}
  style:--editor-min-height={`${UI.editor.minHeight}px`}
>
  <aside
    id="desktop-library"
    class="desktop-sidebar"
    class:collapsed
    aria-label={t("app_shell.material_navigation")}
  >
    <div class="sidebar-expanded" hidden={collapsed} inert={collapsed}>
      <Sidebar {onOpenEntry} {onNavigateChat} {onSettings} />
    </div>
    {#if collapsed}
      <div class="sidebar-rail" aria-hidden="true">
        <div class="rail-mark">
          <Database size={18} strokeWidth={1.6} />
        </div>
      </div>
    {/if}
    {#if !collapsed}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (A focusable WAI-ARIA window splitter supports arrow-key resizing.) -->
      <div
        class="sidebar-resize"
        role="separator"
        tabindex="0"
        aria-label={t("app_shell.resize_sidebar")}
        aria-orientation="vertical"
        aria-valuemin={UI.sidebar.minWidth}
        aria-valuemax={maximumWidth()}
        aria-valuenow={sidebarWidth}
        onpointerdown={startResize}
        onpointermove={resize}
        onpointerup={() => (resizing = false)}
        onpointercancel={() => (resizing = false)}
        onlostpointercapture={() => (resizing = false)}
        onkeydown={resizeKey}
      ></div>
    {/if}
  </aside>
  <div class="main-pane">
    <header class="app-header" data-tauri-drag-region>
      <div class="header-left">
        <Button
          class="desktop-toggle icon-button"
          aria-expanded={!collapsed}
          aria-controls="desktop-library"
          size="icon"
          variant="ghost"
          onclick={() => (collapsed = !collapsed)}
          aria-label={collapsed ? t("app_shell.expand_sidebar") : t("app_shell.collapse_sidebar")}
          title={collapsed ? t("app_shell.expand_sidebar") : t("app_shell.collapse_sidebar")}
        >
          <PanelLeft size={18} strokeWidth={1.6} />
        </Button>
      </div>
      <div class="header-right">
        <WindowControls />
      </div>
    </header>
    <main class="main-content">{@render children()}</main>
  </div>
</div>

{#if shuttingDown}
  <div class="fixed inset-0 z-50 flex flex-col items-center justify-center gap-3 bg-background/95 text-foreground" role="status" aria-live="polite">
    <span class="loading-spinner" aria-hidden="true"></span>
    <strong>{t("app_shell.closing")}</strong>
    <p class="text-sm text-muted-foreground">{t("app_shell.waiting_for_current_operations_and_closing_the_database")}</p>
  </div>
{/if}
