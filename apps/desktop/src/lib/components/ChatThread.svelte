<script lang="ts">
  import { tick } from "svelte";
  import { Button } from "$lib/components/ui/button";
  import type { ChatMessage, PendingConfirmation } from "$lib/types";
  import MessageItem from "./MessageItem.svelte";
  import ConfirmationPanel from "./ConfirmationPanel.svelte";

  let {
    messages,
    pending,
    desktopAvailable,
    busy,
    onDecide,
    onPrompt,
  }: {
    messages: ChatMessage[];
    pending: PendingConfirmation[];
    desktopAvailable: boolean;
    busy: boolean;
    onDecide: (approved: boolean) => void;
    onPrompt: (prompt: string) => void;
  } = $props();

  const prompts = [
    {
      title: "回看一次对话",
      text: "我想复盘一段对话，看看当时双方表达了什么需求。",
    },
    {
      title: "梳理一种感受",
      text: "最近有一种感受反复出现，我想从具体经历开始梳理。",
    },
    {
      title: "观察自己的变化",
      text: "我想看看，最近面对同一类事情时，自己的回应发生了什么变化。",
    },
  ];

  let viewport: HTMLElement | undefined = $state();
  let following = $state(true);
  let hasNew = $state(false);

  function scrollChanged() {
    if (!viewport) return;
    following =
      viewport.scrollHeight - viewport.scrollTop - viewport.clientHeight < 100;
    if (following) hasNew = false;
  }

  function toLatest() {
    if (!viewport) return;
    viewport.scrollTop = viewport.scrollHeight;
    following = true;
    hasNew = false;
  }

  $effect(() => {
    messages;
    pending;
    busy;
    void tick().then(() => {
      if (following) toLatest();
      else hasNew = true;
    });
  });
</script>

<div class="thread-region">
  <section
    class="thread-scroll"
    aria-label="对话"
    bind:this={viewport}
    onscroll={scrollChanged}
  >
    <div class="reading-width thread-content">
      {#if messages.length === 0}
        <div class="empty-conversation">
          <span class="empty-mark" aria-hidden="true">m.</span>
          <h1>从一件具体的事开始。</h1>
          <p class="empty-description">
            发生了什么，你当时如何回应？<br />一起从经历里，寻找更清楚的理解。
          </p>
          <div class="prompt-grid">
            {#each prompts as prompt}
              <button
                class="prompt-card"
                type="button"
                onclick={() => onPrompt(prompt.text)}
                disabled={busy}
              >
                <span>{prompt.title}</span><span
                  class="prompt-arrow"
                  aria-hidden="true"
                >
                  ↗
                </span>
              </button>
            {/each}
          </div>
          {#if !desktopAvailable}<p class="preview-note">
              浏览预览 · 在桌面端连接你的资料与模型
            </p>{/if}
        </div>
      {:else}
        <div class="message-list">
          {#each messages as message}
            <MessageItem {message} />
          {/each}
          {#if busy}
            <div class="working-indicator" role="status">
              <span class="loading-spinner" aria-hidden="true"></span><span>
                正在整理这次回应…
              </span>
            </div>
          {/if}
          {#if pending.length > 0}
            <ConfirmationPanel {pending} {busy} {onDecide} />
          {/if}
        </div>
      {/if}
    </div>
  </section>
  {#if hasNew && messages.length > 0}
    <div class="latest-button">
      <Button variant="outline" size="sm" onclick={toLatest}>回到最新 ↓</Button>
    </div>
  {/if}
</div>
