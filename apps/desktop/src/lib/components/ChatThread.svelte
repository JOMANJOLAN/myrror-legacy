<script lang="ts">
  import DOMPurify from "dompurify";
  import { marked } from "marked";
  import type { ChatMessage, PendingConfirmation } from "$lib/types";

  let {
    messages,
    pending,
    desktopAvailable,
    busy,
    onDecide,
  }: {
    messages: ChatMessage[];
    pending: PendingConfirmation[];
    desktopAvailable: boolean;
    busy: boolean;
    onDecide: (approved: boolean) => void;
  } = $props();

  function renderMarkdown(content: string): string {
    return DOMPurify.sanitize(
      marked.parse(content, { async: false }) as string,
    );
  }
</script>

<section class="thread" aria-label="对话">
  <div class="thread-content">
    {#if desktopAvailable && messages.length === 0}
      <p class="hint">
        从一个具体问题开始：发生了什么，你当时怎么回应，现在想知道什么？
      </p>
    {/if}
    {#each messages as message}
      <article class="bubble" class:mine={message.role === "user"}>
        <span class="role">{message.role === "user" ? "你" : "Myrror"}</span>
        {#if message.role === "assistant"}
          <div class="markdown">{@html renderMarkdown(message.content)}</div>
        {:else}
          <p>{message.content}</p>
        {/if}
      </article>
    {/each}
    {#if pending.length > 0}
      <section class="confirm" aria-label="工具确认">
        <span class="role">需要确认</span>
        {#each pending as item (item.tool_call_id)}
          <div class="pending-item">
            <strong>{item.name}</strong>
            <p>{item.message}</p>
          </div>
        {/each}
        <div class="actions">
          <button type="button" onclick={() => onDecide(false)} disabled={busy}>
            拒绝
          </button>
          <button
            type="button"
            class="primary"
            onclick={() => onDecide(true)}
            disabled={busy}
          >
            批准
          </button>
        </div>
      </section>
    {/if}
  </div>
</section>

<style>
  .thread-content {
    box-sizing: border-box;
    width: 100%;
    max-width: 860px;
    margin-right: auto;
    margin-left: auto;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 100%;
  }

  .thread {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    margin-right: -24px;
    padding: 4px 24px 12px 0;
  }

  .hint {
    margin: auto;
    color: #8a857c;
    text-align: center;
  }

  .bubble {
    box-sizing: border-box;
    align-self: flex-start;
    width: fit-content;
    max-width: min(720px, calc(100% - 48px));
    padding: 10px 14px;
    border: 1px solid #e3e0d9;
    border-radius: 12px 12px 12px 4px;
    background: #fff;
  }

  .bubble.mine {
    align-self: flex-end;
    border-color: #d5dfd8;
    border-radius: 12px 12px 4px 12px;
    background: #eaf1ec;
    white-space: pre-wrap;
  }

  .role {
    display: block;
    margin-bottom: 4px;
    font-size: 12px;
    color: #8a857c;
  }

  .bubble p {
    margin: 0;
    line-height: 1.6;
  }

  .markdown {
    line-height: 1.6;
    overflow-wrap: anywhere;
  }

  .markdown :global(p) {
    margin: 0 0 0.6em;
  }

  .markdown :global(p:last-child) {
    margin-bottom: 0;
  }

  .markdown :global(pre) {
    margin: 0.6em 0;
    padding: 10px;
    border-radius: 6px;
    background: #f4f4f2;
    overflow-x: auto;
  }

  .markdown :global(code) {
    font-family: ui-monospace, Consolas, monospace;
  }

  .markdown :global(a) {
    color: #2f5d8a;
  }

  .confirm {
    align-self: center;
    box-sizing: border-box;
    width: 100%;
    max-width: min(640px, calc(100% - 48px));
    padding: 14px;
    border: 1px solid #e6d5a8;
    border-radius: 12px;
    background: #fdf7e6;
    box-shadow: 0 6px 20px rgb(0 0 0 / 8%);
  }

  .pending-item {
    margin-bottom: 8px;
    font-size: 14px;
  }

  .pending-item p {
    margin: 4px 0 0;
    color: #6e6a62;
    white-space: pre-wrap;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .actions button {
    padding: 8px 18px;
    border: 1px solid #d9d5cc;
    border-radius: 8px;
    background: #fff;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .actions button.primary {
    border-color: #3f6b52;
    background: #3f6b52;
    color: #fff;
  }

  .actions button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
