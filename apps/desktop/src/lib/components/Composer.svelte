<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import { Textarea } from "$lib/components/ui/textarea";

  let {
    value = $bindable(""),
    meta = "",
    disabled = false,
    busy = false,
    onSend,
  }: {
    value?: string;
    meta?: string;
    disabled?: boolean;
    busy?: boolean;
    onSend: () => void;
  } = $props();

  let inputEl: HTMLTextAreaElement | undefined = $state();

  $effect(() => {
    value;
    if (!inputEl) return;
    inputEl.style.height = "auto";
    const height = inputEl.scrollHeight;
    inputEl.style.height = `${Math.min(height, 180)}px`;
    inputEl.style.overflowY = height > 180 ? "auto" : "hidden";
  });

  function send(event: SubmitEvent) {
    event.preventDefault();
    if (!disabled && !busy && value.trim()) onSend();
  }

  function keydown(event: KeyboardEvent) {
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      if (!disabled && !busy && value.trim()) onSend();
    }
  }
</script>

<form class="composer-wrap" onsubmit={send}>
  <div class="composer-surface">
    <Textarea
      bind:ref={inputEl}
      bind:value
      onkeydown={keydown}
      rows={2}
      placeholder="写下一件事，或一个还没想明白的问题…"
      aria-label="输入复盘消息"
      class="composer-textarea"
      {disabled}
    />
    <div class="composer-toolbar">
      <span class="composer-shortcut">
        <kbd>Ctrl</kbd> + <kbd>Enter</kbd> 发送
      </span>
      <Button
        type="submit"
        size="sm"
        disabled={disabled || busy || value.trim() === ""}
      >
        {#if busy}<span class="loading-spinner" aria-hidden="true"></span>{/if}
        {busy ? "处理中" : "发送"}
        {#if !busy}<span aria-hidden="true">↑</span>{/if}
      </Button>
    </div>
  </div>
  {#if meta}<div class="composer-foot"><span>{meta}</span></div>{/if}
</form>
