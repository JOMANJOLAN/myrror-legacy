<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import ChatThread from "$lib/components/ChatThread.svelte";
  import Composer from "$lib/components/Composer.svelte";
  import Sidebar from "$lib/components/Sidebar.svelte";
  import type {
    AppStatus,
    ChatMessage,
    ChatOutcome,
    PendingConfirmation,
  } from "$lib/types";

  function hasTauriBridge(): boolean {
    return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  }

  let input = $state("");
  let messages = $state<ChatMessage[]>([]);
  let pending = $state<PendingConfirmation[]>([]);
  let status = $state<AppStatus | null>(null);
  let lastMeta = $state("");
  let error = $state("");
  let busy = $state(false);
  let desktopAvailable = $state(true);

  onMount(() => {
    desktopAvailable = hasTauriBridge();
    if (!desktopAvailable) return;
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

  async function send() {
    const text = input.trim();
    if (!desktopAvailable || !text || busy || pending.length > 0) return;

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
    if (!desktopAvailable || busy || pending.length === 0) return;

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

<div class="app-shell">
  <Sidebar />
  <main>
    <header class="content-width">
      <div>
        <h1>Myrror</h1>
        <p>回到具体经历，看看行为是怎么发生的。</p>
      </div>
      {#if status}
        <dl>
          <div>
            <dt>模型</dt>
            <dd>{status.model_id}</dd>
          </div>
          <div>
            <dt>数据库</dt>
            <dd>{status.db_path}</dd>
          </div>
        </dl>
      {/if}
    </header>

    {#if !desktopAvailable}
      <p class="notice content-width">请在桌面端使用</p>
    {:else if error}
      <p class="error content-width" role="alert">{error}</p>
    {/if}

    <ChatThread
      {messages}
      {pending}
      {desktopAvailable}
      {busy}
      onDecide={decide}
    />
    <Composer
      bind:value={input}
      meta={lastMeta}
      disabled={!desktopAvailable || pending.length > 0}
      {busy}
      onSend={send}
    />
  </main>
</div>

<style>
  :global(body) {
    margin: 0;
    background: #f5f4f1;
    color: #262522;
    font-family: "Segoe UI", "Microsoft YaHei", system-ui, sans-serif;
  }

  .app-shell {
    display: flex;
    height: 100vh;
  }

  main {
    box-sizing: border-box;
    display: flex;
    flex: 1;
    min-width: 0;
    flex-direction: column;
    gap: 16px;
    height: 100%;
    width: 100%;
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

  .notice {
    margin: 0;
    padding: 10px 14px;
    border-radius: 8px;
    background: #eeece6;
    color: #6e6a62;
    font-size: 14px;
  }

  .content-width {
    box-sizing: border-box;
    width: 100%;
    max-width: 860px;
    margin-right: auto;
    margin-left: auto;
  }
</style>
