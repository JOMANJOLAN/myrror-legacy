<script lang="ts">
  import type { Snippet } from "svelte";
  import { PanelLeft, Settings2, MessageCircle } from "@lucide/svelte";
  import { Button } from "$lib/components/ui/button";
  import Sidebar from "./Sidebar.svelte";

  let {
    children,
    onSettings,
    model,
    busy,
  }: {
    children: Snippet;
    onSettings: () => void;
    model?: string;
    busy: boolean;
  } = $props();

  let collapsed = $state(false);
  let sidebarWidth = $state(248);
  let resizing = $state(false);
  let shell: HTMLDivElement | undefined = $state();

  function maximumWidth() {
    return Math.max(200, Math.floor((shell?.clientWidth ?? 800) / 2));
  }

  function setWidth(width: number) {
    sidebarWidth = Math.max(200, Math.min(maximumWidth(), width));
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
      setWidth(sidebarWidth + (event.key === "ArrowLeft" ? -16 : 16));
    }
  }
</script>

<svelte:window onresize={() => setWidth(sidebarWidth)} />

<div
  class="app-shell"
  class:sidebar-collapsed={collapsed}
  class:resizing
  bind:this={shell}
  style:--sidebar-width={`${sidebarWidth}px`}
>
  <aside
    id="desktop-library"
    class="desktop-sidebar"
    class:collapsed
    aria-label="资料导航"
  >
    <div class="sidebar-expanded" hidden={collapsed} inert={collapsed}>
      <Sidebar />
    </div>
    {#if collapsed}
      <div class="sidebar-rail">
        <Button
          size="icon"
          variant="ghost"
          class="icon-button"
          onclick={() => (collapsed = false)}
          aria-label="展开资料侧栏"
          aria-expanded={false}
          aria-controls="desktop-library"
          title="展开资料侧栏"
        >
          <PanelLeft size={18} strokeWidth={1.6} />
        </Button>
        <span>资料库</span>
      </div>
    {/if}
    {#if !collapsed}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (A focusable WAI-ARIA window splitter supports arrow-key resizing.) -->
      <div
        class="sidebar-resize"
        role="separator"
        tabindex="0"
        aria-label="调整侧栏宽度"
        aria-orientation="vertical"
        aria-valuemin={200}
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
    <header class="app-header">
      <div class="header-left">
        <Button
          class="desktop-toggle icon-button"
          aria-expanded={!collapsed}
          aria-controls="desktop-library"
          size="icon"
          variant="ghost"
          onclick={() => (collapsed = !collapsed)}
          aria-label={collapsed ? "展开资料侧栏" : "收起资料侧栏"}
          title={collapsed ? "展开资料侧栏" : "收起资料侧栏"}
        >
          <PanelLeft size={18} strokeWidth={1.6} />
        </Button>
        <span class="header-divider" aria-hidden="true"></span>
        <MessageCircle size={15} class="header-chat-icon" strokeWidth={1.6} />
        <span class="header-title">对话复盘</span>
      </div>
      <div class="header-right">
        {#if model}
          <span class="model-indicator">
            <span class="status-dot" class:working={busy}></span>{model}
          </span>
        {/if}
        <Button
          size="icon"
          variant="ghost"
          class="icon-button"
          onclick={onSettings}
          aria-label="连接与诊断"
          title="连接与诊断"
        >
          <Settings2 size={17} strokeWidth={1.6} />
        </Button>
      </div>
    </header>
    <main class="main-content">{@render children()}</main>
  </div>
</div>
