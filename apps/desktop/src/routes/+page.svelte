<script lang="ts">
  import { onMount } from "svelte";
  import { RefreshCw, AlertCircle } from "@lucide/svelte";
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";
  import AppShell from "$lib/components/AppShell.svelte";
  import ChatThread from "$lib/components/ChatThread.svelte";
  import Composer from "$lib/components/Composer.svelte";
  import LibraryEntryEditor from "$lib/components/LibraryEntryEditor.svelte";
  import { createChat } from "$lib/chat/chat.svelte";
  import type { LibraryEntryKind } from "$lib/types";

  const chat = createChat();
  let diagnosticsOpen = $state(false);
  let activeEntry = $state<LibraryEntryKind | null>(null);
  let entrySession = $state(0);

  onMount(() => {
    void chat.refresh();
  });

  function openEntry(id: string) {
    activeEntry = id as LibraryEntryKind;
    entrySession += 1;
  }

  function closeEditor() {
    activeEntry = null;
    window.setTimeout(() => {
      document
        .querySelector<HTMLTextAreaElement>("#chat-composer textarea")
        ?.focus();
    }, 0);
  }

  function choosePrompt(prompt: string) {
    chat.input = prompt;
    document
      .getElementById("chat-composer")
      ?.querySelector("textarea")
      ?.focus();
  }
</script>

<svelte:head><title>Myrror · 对话复盘</title></svelte:head>

<AppShell
  onSettings={() => (diagnosticsOpen = true)}
  onOpenEntry={openEntry}
  onNavigateChat={closeEditor}
  model={chat.status?.model_id}
  busy={chat.busy}
>
  {#if activeEntry}
    {#key `${activeEntry}-${entrySession}`}
      <LibraryEntryEditor kind={activeEntry} onBack={closeEditor} />
    {/key}
  {:else}
    {#if chat.error}
      <div class="error-banner" role="alert">
        <AlertCircle size={17} class="shrink-0" />
        <div>
          <strong>暂时没能完成这次操作</strong>
          <p>{chat.error}</p>
        </div>
        <Button
          size="sm"
          variant="outline"
          onclick={chat.refresh}
          disabled={chat.busy}
        >
          重新连接
        </Button>
      </div>
    {/if}
    <ChatThread
      messages={chat.messages}
      pending={chat.pending}
      desktopAvailable={chat.available}
      busy={chat.busy}
      onDecide={chat.decide}
      onPrompt={choosePrompt}
    />
    <div class="composer-area" id="chat-composer">
      {#if chat.pending.length > 0}<p class="composer-notice">
          先处理上方的保存确认，再继续对话。
        </p>{/if}
      <Composer
        bind:value={chat.input}
        meta={chat.meta}
        disabled={!chat.available || !chat.status || chat.pending.length > 0}
        busy={chat.busy}
        onSend={chat.send}
      />
    </div>
  {/if}
</AppShell>

<Dialog.Root bind:open={diagnosticsOpen}>
  <Dialog.Content class="diagnostics-dialog">
    <Dialog.Header>
      <Dialog.Title>连接与诊断</Dialog.Title>
      <Dialog.Description>查看当前模型与本地会话信息。</Dialog.Description>
    </Dialog.Header>
    {#if chat.status}
      <dl class="diagnostic-list">
        <div>
          <dt>模型</dt>
          <dd>{chat.status.model_id}</dd>
        </div>
        <div>
          <dt>会话</dt>
          <dd>{chat.status.conversation_id}</dd>
        </div>
        <div>
          <dt>数据库</dt>
          <dd>{chat.status.db_path}</dd>
        </div>
        <div>
          <dt>待确认</dt>
          <dd>{chat.pending.length} 项</dd>
        </div>
      </dl>
    {:else}
      <p class="diagnostic-empty">
        {chat.available
          ? "暂未连接。请检查模型配置和本地数据库。"
          : "当前为浏览器预览。在桌面端运行以连接资料与模型。"}
      </p>
    {/if}
    <Dialog.Footer>
      <Button
        variant="outline"
        onclick={chat.refresh}
        disabled={chat.busy || !chat.available}
      >
        <RefreshCw size={14} />刷新连接
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
