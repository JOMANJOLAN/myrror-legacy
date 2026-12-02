<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type ChatMessage = { role: "user" | "assistant"; content: string };
  type PendingConfirmation = {
    tool_call_id: string;
    name: string;
    message: string;
  };
  type ChatOutcome =
    | {
        kind: "completed";
        output: string;
        steps: number;
        total_tokens: number;
        messages: ChatMessage[];
      }
    | {
        kind: "pending";
        confirmations: PendingConfirmation[];
        messages: ChatMessage[];
      };
  type AppStatus = {
    model_id: string;
    conversation_id: string;
    db_path: string;
    pending_count: number;
  };

  let input = $state("");
  let messages = $state<ChatMessage[]>([]);
  let pending = $state<PendingConfirmation[]>([]);
  let status = $state<AppStatus | null>(null);
  let lastMeta = $state("");
  let error = $state("");
  let busy = $state(false);

  onMount(() => {
    void refresh();
  });

  async function reload() {
    status = await invoke<AppStatus>("app_status");
    messages = await invoke<ChatMessage[]>("chat_history");
    pending = await invoke<PendingConfirmation[]>("pending_confirmations");
  }

  async function refresh() {
    // 初始加载期间禁止发送，避免历史赋值覆盖刚加入的用户消息。
    busy = true;
    error = "";
    try {
      await reload();
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  function applyOutcome(outcome: ChatOutcome) {
    if (outcome.kind === "pending") {
      pending = outcome.confirmations;
      messages = outcome.messages;
      return;
    }
    pending = [];
    messages = outcome.messages;
    lastMeta = `${outcome.steps} 步 · ${outcome.total_tokens} tokens`;
  }

  async function send(event: SubmitEvent) {
    event.preventDefault();
    const text = input.trim();
    if (!text || busy || pending.length > 0) return;

    busy = true;
    error = "";
    const previousMessages = messages;
    messages = [...messages, { role: "user", content: text }];
    input = "";
    try {
      applyOutcome(await invoke<ChatOutcome>("chat_send", { input: text }));
    } catch (err) {
      // 请求失败：撤回乐观消息，避免显示成已经发出；输入未被覆盖时也恢复原文。
      messages = previousMessages;
      if (input === "") input = text;
      error = String(err);
    } finally {
      busy = false;
    }
  }

  async function decide(approved: boolean) {
    if (busy || pending.length === 0) return;

    busy = true;
    error = "";
    const decisions = pending.map((item) => ({
      tool_call_id: item.tool_call_id,
      approved,
      reason: approved ? null : "用户在桌面端拒绝",
    }));
    try {
      applyOutcome(await invoke<ChatOutcome>("chat_confirm", { decisions }));
    } catch (err) {
      // 后端已终止这次执行，确认区不再有效：清掉并重新拉取状态。
      error = String(err);
      pending = [];
      try {
        await reload();
      } catch {
        // 保留审批失败信息，重新拉取失败不覆盖它。
      }
    } finally {
      busy = false;
    }
  }
</script>

<svelte:head>
  <title>Myrror</title>
</svelte:head>

<main>
  <header>
    <div>
      <h1>Myrror</h1>
      <p>回到具体经历，看看行为是怎么发生的。</p>
    </div>
    {#if status}
      <dl>
        <div><dt>模型</dt><dd>{status.model_id}</dd></div>
        <div><dt>数据库</dt><dd>{status.db_path}</dd></div>
      </dl>
    {/if}
  </header>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  <section class="thread" aria-label="对话">
    {#if messages.length === 0}
      <p class="hint">从一个具体问题开始：发生了什么，你当时怎么回应，现在想知道什么？</p>
    {/if}
    {#each messages as message}
      <article class="bubble" class:mine={message.role === "user"}>
        <span class="role">{message.role === "user" ? "你" : "Myrror"}</span>
        <p>{message.content}</p>
      </article>
    {/each}
  </section>

  {#if pending.length > 0}
    <section class="confirm">
      <h2>需要确认</h2>
      {#each pending as item (item.tool_call_id)}
        <div class="pending-item">
          <strong>{item.name}</strong>
          <p>{item.message}</p>
        </div>
      {/each}
      <div class="actions">
        <button type="button" onclick={() => decide(false)} disabled={busy}>拒绝</button>
        <button type="button" class="primary" onclick={() => decide(true)} disabled={busy}>批准</button>
      </div>
    </section>
  {/if}

  <form onsubmit={send}>
    <textarea
      bind:value={input}
      rows="3"
      placeholder="写下你想复盘的一件事…"
      aria-label="输入消息"
    ></textarea>
    <div class="form-row">
      <span class="meta">{lastMeta}</span>
      <button type="submit" class="primary" disabled={busy || pending.length > 0 || input.trim() === ""}>
        {busy ? "处理中…" : "发送"}
      </button>
    </div>
  </form>
</main>

<style>
  :global(body) {
    margin: 0;
    background: #f5f4f1;
    color: #262522;
    font-family: "Segoe UI", "Microsoft YaHei", system-ui, sans-serif;
  }

  main {
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 16px;
    height: 100vh;
    max-width: 860px;
    margin: 0 auto;
    padding: 24px;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 24px;
  }

  h1 {
    margin: 0;
    font-size: 24px;
    font-weight: 650;
  }

  header p {
    margin: 6px 0 0;
    color: #6e6a62;
    font-size: 14px;
  }

  dl {
    margin: 0;
    font-size: 12px;
    color: #6e6a62;
    text-align: right;
  }

  dl div {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
  }

  dt::after {
    content: "：";
  }

  dd {
    margin: 0;
    max-width: 260px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .error {
    margin: 0;
    padding: 10px 14px;
    border-radius: 8px;
    background: #fbe9e7;
    color: #8c2f22;
    font-size: 14px;
  }

  .thread {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 4px 4px 12px;
  }

  .hint {
    margin: auto;
    color: #8a857c;
    text-align: center;
  }

  .bubble {
    align-self: flex-start;
    max-width: 78%;
    padding: 10px 14px;
    border: 1px solid #e3e0d9;
    border-radius: 12px 12px 12px 4px;
    background: #fff;
    white-space: pre-wrap;
  }

  .bubble.mine {
    align-self: flex-end;
    border-color: #d5dfd8;
    border-radius: 12px 12px 4px 12px;
    background: #eaf1ec;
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

  .confirm {
    padding: 14px;
    border: 1px solid #e6d5a8;
    border-radius: 10px;
    background: #fdf7e6;
  }

  .confirm h2 {
    margin: 0 0 10px;
    font-size: 15px;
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

  form {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid #e3e0d9;
  }

  textarea {
    box-sizing: border-box;
    width: 100%;
    resize: vertical;
    padding: 10px 12px;
    border: 1px solid #d9d5cc;
    border-radius: 8px;
    background: #fff;
    color: inherit;
    font: inherit;
  }

  .form-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .meta {
    color: #8a857c;
    font-size: 12px;
  }

  button {
    padding: 8px 18px;
    border: 1px solid #d9d5cc;
    border-radius: 8px;
    background: #fff;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  button.primary {
    border-color: #3f6b52;
    background: #3f6b52;
    color: #fff;
  }

  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
