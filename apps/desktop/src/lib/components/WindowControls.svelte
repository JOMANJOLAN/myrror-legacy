<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { Minimize, Minimize2, Square, X } from "@lucide/svelte";
  import { Button } from "$lib/components/ui/button";
  import { isDesktop } from "$lib/api/desktop";

  let maximized = $state(false);

  onMount(() => {
    if (!isDesktop()) return;

    const appWindow = getCurrentWindow();
    let unlisten: (() => void) | undefined;
    let disposed = false;

    void (async () => {
      try {
        maximized = await appWindow.isMaximized();
        const stop = await appWindow.onResized(() => {
          void appWindow.isMaximized().then((value) => (maximized = value));
        });
        if (disposed) stop();
        else unlisten = stop;
      } catch {
        maximized = false;
      }
    })();

    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  function minimize() {
    if (!isDesktop()) return;
    void getCurrentWindow().minimize();
  }

  function toggleMaximize() {
    if (!isDesktop()) return;
    void getCurrentWindow().toggleMaximize();
  }

  function close() {
    if (!isDesktop()) return;
    void getCurrentWindow().close();
  }
</script>

{#if isDesktop()}
  <div class="flex items-center gap-0.5" aria-label="窗口控制">
    <Button
      size="icon"
      variant="ghost"
      class="size-8 rounded-none text-muted-foreground hover:bg-accent hover:text-accent-foreground"
      onclick={minimize}
      aria-label="最小化"
      title="最小化"
    >
      <Minimize size={15} strokeWidth={1.6} />
    </Button>
    <Button
      size="icon"
      variant="ghost"
      class="size-8 rounded-none text-muted-foreground hover:bg-accent hover:text-accent-foreground"
      onclick={toggleMaximize}
      aria-label={maximized ? "还原窗口" : "最大化"}
      title={maximized ? "还原窗口" : "最大化"}
    >
      {#if maximized}
        <Minimize2 size={15} strokeWidth={1.6} />
      {:else}
        <Square size={14} strokeWidth={1.6} />
      {/if}
    </Button>
    <Button
      size="icon"
      variant="ghost"
      class="size-8 rounded-none text-muted-foreground hover:bg-[#c42b1c] hover:text-white"
      onclick={close}
      aria-label="关闭"
      title="关闭"
    >
      <X size={16} strokeWidth={1.6} />
    </Button>
  </div>
{/if}
