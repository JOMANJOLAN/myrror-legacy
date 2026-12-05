<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { tick } from "svelte";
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
  let entrySession = $state(0);

  function openEntry(id: string) {
    settingsOpen = false;
    activeEntry = id as LibraryEntryKind;
    entrySession += 1;
  }

  function openSettings() {
    activeEntry = null;
    settingsOpen = true;
  }

  function closeEditor() {
    activeEntry = null;
    settingsOpen = false;
    void focusComposer();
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

  async function choosePrompt(prompt: string) {
    chat.input = prompt;
    await openChat();
  }

  async function sendMessage() {
    chatOpened = true;
    await chat.send();
  }

  async function refreshOpenedChat() {
    if (chatOpened) await chat.refresh();
  }
</script>

<svelte:head><title>{t("pagepage.myrror_conversation_reflection")}</title></svelte:head>

{#snippet composerArea()}
  <div class="composer-area" id="chat-composer">
    {#if chat.pending.length > 0}<p class="composer-notice">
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
>
  {#if settingsOpen}
    <Settings
      busy={chat.busy}
      pendingCount={chat.pending.length}
      status={chat.status}
      onBack={closeEditor}
      onSaved={refreshOpenedChat}
    />
  {:else if activeEntry}
    {#key `${activeEntry}-${entrySession}`}
      <LibraryEntryEditor kind={activeEntry} onBack={closeEditor} />
    {/key}
  {:else}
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
          onclick={chat.refresh}
          disabled={chat.busy}
        >
          <RefreshCw size={17} />
        </IconButton>
      </div>
    {/if}
    <ChatThread
      messages={chat.messages}
      pending={chat.pending}
      desktopAvailable={chat.available}
      busy={chat.busy}
      composer={composerArea}
      onDecide={chat.decide}
      onPrompt={choosePrompt}
    />
  {/if}
</AppShell>
