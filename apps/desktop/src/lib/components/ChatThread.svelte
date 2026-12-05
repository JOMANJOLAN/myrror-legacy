<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { UI } from "$lib/config/ui";
  import {
    ArrowDown,
    MessageSquareText,
    Heart,
    TrendingUp,
  } from "@lucide/svelte";
  import { tick, type Snippet } from "svelte";
  import IconButton from "./IconButton.svelte";
  import type { ChatMessage, PendingConfirmation } from "$lib/types";
  import MessageItem from "./MessageItem.svelte";
  import ConfirmationPanel from "./ConfirmationPanel.svelte";

  let {
    messages,
    pending,
    desktopAvailable,
    busy,
    composer,
    onDecide,
    onPrompt,
  }: {
    messages: ChatMessage[];
    pending: PendingConfirmation[];
    desktopAvailable: boolean;
    busy: boolean;
    composer?: Snippet;
    onDecide: (approved: boolean) => void;
    onPrompt: (prompt: string) => void;
  } = $props();

  const prompts = $derived([
    {
      title: t("chat_thread.reflect_on_a_conversation"),
      icon: MessageSquareText,
      text: t("chat_thread.i_would_like_to_reflect_on_a_conversation_and_understand_the_needs_both_people_e"),
    },
    {
      title: t("chat_thread.explore_a_feeling"),
      icon: Heart,
      text: t("chat_thread.a_feeling_has_been_recurring_recently_i_would_like_to_explore_it_through_specifi"),
    },
    {
      title: t("chat_thread.notice_your_changes"),
      icon: TrendingUp,
      text: t("chat_thread.i_would_like_to_understand_how_my_responses_to_similar_situations_have_changed_r"),
    },
  ]);

  let viewport: HTMLElement | undefined = $state();
  let following = $state(true);
  let hasNew = $state(false);

  function scrollChanged() {
    if (!viewport) return;
    following =
      viewport.scrollHeight - viewport.scrollTop - viewport.clientHeight <
      UI.chat.followThreshold;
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

<div
  class="thread-region"
  class:is-empty={messages.length === 0 && pending.length === 0}
  bind:this={viewport}
  onscroll={scrollChanged}
>
  <section class="thread-scroll" aria-label={t("chat_thread.conversation")}>
    <div class="reading-width thread-content">
      {#if messages.length === 0}
        <div class="empty-conversation">
          <span class="empty-mark" aria-hidden="true">m.</span>
          <h1>{t("chat_thread.start_with_a_specific_experience")}</h1>
          <p class="empty-description">
            {t("chat_thread.what_happened_and_how_did_you_respond")}<br />{t("chat_thread.explore_your_experiences_with_greater_clarity")}
          </p>
          <div class="prompt-grid">
            {#each prompts as prompt}
              <button
                class="prompt-card"
                type="button"
                onclick={() => onPrompt(prompt.text)}
                disabled={busy}
                aria-label={prompt.title}
              >
                <prompt.icon size={21} strokeWidth={1.6} aria-hidden="true" />
                <span class="prompt-label" aria-hidden="true">{prompt.title}</span>
              </button>
            {/each}
          </div>
          {#if !desktopAvailable}<p class="preview-note">
              {t("chat_thread.browser_preview_connect_your_materials_and_model_in_the_desktop_app")}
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
                {t("chat_thread.preparing_a_response")}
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
  {#if composer}
    <div class="composer-slot">{@render composer()}</div>
  {/if}
  {#if hasNew && messages.length > 0}
    <div class="latest-button">
      <IconButton label={t("chat_thread.jump_to_latest")} variant="outline" onclick={toLatest}>
        <ArrowDown size={17} />
      </IconButton>
    </div>
  {/if}
</div>
