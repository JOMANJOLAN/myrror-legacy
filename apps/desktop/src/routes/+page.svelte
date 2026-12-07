<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { tick, untrack } from "svelte";
  import { AlertCircle, RefreshCw } from "@lucide/svelte";
  import Settings from "$lib/components/Settings.svelte";
  import IconButton from "$lib/components/IconButton.svelte";
  import AppShell from "$lib/components/AppShell.svelte";
  import ChatThread from "$lib/components/ChatThread.svelte";
  import Composer from "$lib/components/Composer.svelte";
  import LibraryEntryEditor from "$lib/components/LibraryEntryEditor.svelte";
  import { createChat } from "$lib/chat/chat.svelte";
  import type { LibraryEntryKind } from "$lib/types";

  const chat = createChat();
  let chatOpened = $state(false);
  let settingsOpen = $state(false);
  let activeEntry = $state<LibraryEntryKind | null>(null);
  let entryViews = $state<LibraryEntryKind[]>([]);
  let renderedView = $state("chat");
  let viewOpacity = $state(1);
  let previousViewKey = "chat";
  const viewKey = $derived(
    settingsOpen ? "settings" : activeEntry ? `entry-${activeEntry}` : "chat",
  );

  $effect(() => {
    const target = viewKey;
    if (target === previousViewKey) return;
    previousViewKey = target;
    if (target === untrack(() => renderedView)) {
      viewOpacity = 1;
      return;
    }
    viewOpacity = 0;
    const timer = setTimeout(() => {
      renderedView = target;
      viewOpacity = 1;
      if (target === "chat") void focusComposer();
    }, 180);
    return () => clearTimeout(timer);
  });

  function openEntry(id: string) {
    const kind = id as LibraryEntryKind;
    settingsOpen = false;
    activeEntry = kind;
    if (!entryViews.includes(kind)) entryViews = [...entryViews, kind];
  }

  function openSettings() {
    activeEntry = null;
    settingsOpen = true;
  }

  function closeEditor() {
    activeEntry = null;
    settingsOpen = false;
  }

  async function focusComposer() {
    await tick();
    document
      .querySelector<HTMLTextAreaElement>("#chat-composer textarea")
      ?.focus();
  }

  async function openChat() {
    closeEditor();
    if (!chatOpened) {
      chatOpened = true;
      await chat.refresh();
    }
    await focusComposer();
  }

  function goHome() {
    chatOpened = false;
    chat.input = "";
    closeEditor();
  }

  async function choosePrompt(prompt: string) {
    chat.input = prompt;
    await openChat();
  }

  async function sendMessage() {
    chatOpened = true;
    await chat.send();
  }

  async function refreshOpenedChat() {
    if (chatOpened) await chat.refresh(true);
  }
</script>

<svelte:head><title>{t("pagepage.myrror_conversation_reflection")}</title></svelte:head>

{#snippet composerArea()}
  <div class="composer-area" id="chat-composer">
    {#if chatOpened && chat.pending.length > 0}<p class="composer-notice">
        {t("pagepage.review_the_save_requests_above_before_continuing")}
      </p>{/if}
    <Composer
      bind:value={chat.input}
      meta={chat.meta}
      model={chat.status?.model_id ?? ""}
      disabled={!chat.available ||
        chat.phase === "initializing" ||
        chat.pending.length > 0}
      busy={chat.busy}
      onSend={sendMessage}
      onModelChanged={refreshOpenedChat}
    />
  </div>
{/snippet}

<AppShell
  onSettings={openSettings}
  onOpenEntry={openEntry}
  onNavigateChat={openChat}
  onHome={goHome}
>
  <div class="main-view" style:opacity={viewOpacity}>
    <div
      class="view-slot"
      class:active={renderedView === "chat"}
      aria-hidden={renderedView !== "chat"}
      inert={renderedView !== "chat"}
    >
      {#if chat.error}
        <div class="error-banner" role="alert">
          <AlertCircle size={17} class="shrink-0" />
          <div>
            <strong>{t("pagepage.this_operation_could_not_be_completed")}</strong>
            <p>{chat.error}</p>
          </div>
          <IconButton
            label={t("pagepage.reconnect")}
            variant="outline"
          onclick={() => chat.refresh(true)}
          disabled={chat.busy}
          >
            <RefreshCw size={17} />
          </IconButton>
        </div>
      {/if}
      <ChatThread
        active={renderedView === "chat"}
        messages={chat.messages}
        hasOlder={chat.hasOlder}
        loadingOlder={chat.loadingOlder}
        onLoadOlder={chat.loadOlder}
        pending={chat.pending}
        desktopAvailable={chat.available}
        busy={chat.busy}
        composer={composerArea}
        onDecide={chat.decide}
        onPrompt={choosePrompt}
        viewKey={chatOpened ? "chat" : "home"}
      />
    </div>

    <div
      class="view-slot"
      class:active={renderedView === "settings"}
      aria-hidden={renderedView !== "settings"}
      inert={renderedView !== "settings"}
    >
      <Settings
        active={renderedView === "settings"}
        busy={chat.busy}
        pendingCount={chat.pending.length}
        onBack={closeEditor}
        onSaved={refreshOpenedChat}
      />
    </div>

    {#each entryViews as kind (kind)}
      <div
        class="view-slot"
        class:active={renderedView === `entry-${kind}`}
        aria-hidden={renderedView !== `entry-${kind}`}
        inert={renderedView !== `entry-${kind}`}
      >
        <LibraryEntryEditor
          {kind}
          active={renderedView === `entry-${kind}`}
          onBack={closeEditor}
        />
      </div>
    {/each}
  </div>
</AppShell>
