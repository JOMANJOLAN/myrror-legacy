<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { UI } from "$lib/config/ui";
  import {
    ArrowDown,
    MessageSquareText,
    Heart,
    TrendingUp,
  } from "@lucide/svelte";
  import { tick, untrack, type Snippet } from "svelte";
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
    viewKey,
  }: {
    messages: ChatMessage[];
    pending: PendingConfirmation[];
    desktopAvailable: boolean;
    busy: boolean;
    composer?: Snippet;
    onDecide: (approved: boolean) => void;
    onPrompt: (prompt: string) => void;
    viewKey: string | number;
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
  let renderKey = $state(untrack(() => viewKey));
  let contentOpacity = $state(1);
  let previousRenderKey = untrack(() => renderKey);
  let previousViewKey = untrack(() => viewKey);
  let savedScrollTop = 0;
  let savedMessageCount = 0;
  let savedLastContent = "";
  const shownMessages = $derived(renderKey === "chat" ? messages : []);
  const shownPending = $derived(renderKey === "chat" ? pending : []);
  const railTurns = $derived(
    shownMessages.reduce<
      { index: number; question: string; answer: string }[]
    >((turns, message, index) => {
      if (message.role === "user") {
        turns.push({ index, question: message.content, answer: "" });
      } else {
        const turn = turns.at(-1);
        if (turn) {
          turn.answer = turn.answer
            ? `${turn.answer}\n${message.content}`
            : message.content;
        } else {
          turns.push({ index, question: "", answer: message.content });
        }
      }
      return turns;
    }, []),
  );

  $effect(() => {
    if (viewKey === previousViewKey) return;
    if (previousViewKey === "chat" && viewport) {
      savedScrollTop = viewport.scrollTop;
      savedMessageCount = messages.length;
      savedLastContent = messages.at(-1)?.content ?? "";
    }
    previousViewKey = viewKey;
    if (viewKey === renderKey) return;
    contentOpacity = 0;
    const timer = setTimeout(() => {
      renderKey = viewKey;
      contentOpacity = 1;
    }, 180);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    const current = renderKey;
    if (current === previousRenderKey) return;
    previousRenderKey = current;
    if (current !== "chat") return;
    const unchanged =
      messages.length === savedMessageCount &&
      (messages.at(-1)?.content ?? "") === savedLastContent;
    void tick().then(() => {
      if (!viewport) return;
      viewport.scrollTop = unchanged ? savedScrollTop : viewport.scrollHeight;
      following =
        viewport.scrollHeight - viewport.scrollTop - viewport.clientHeight <
        UI.chat.followThreshold;
      if (following) hasNew = false;
    });
  });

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

  function railPreview(content: string) {
    const text = content.trim().replace(/\s+/g, " ");
    return text.length > 32 ? `${text.slice(0, 32)}…` : text;
  }

  function jumpToMessage(index: number) {
    const target = viewport?.querySelector<HTMLElement>(
      `[data-message-index="${index}"]`,
    );
    if (!target) return;
    target.scrollIntoView({ behavior: "smooth", block: "center" });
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
  class:is-empty={shownMessages.length === 0 && shownPending.length === 0}
>
  <div class="thread-view">
    <section
      class="thread-scroll"
    aria-label={t("chat_thread.conversation")}
    bind:this={viewport}
    onscroll={scrollChanged}
  >
    <div class="reading-width thread-content" style:opacity={contentOpacity}>
        {#if shownMessages.length === 0}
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
            {#each shownMessages as message, index}
              <MessageItem {message} {index} />
            {/each}
            {#if busy}
              <div class="working-indicator" role="status">
                <span class="loading-spinner" aria-hidden="true"></span><span>
                  {t("chat_thread.preparing_a_response")}
                </span>
              </div>
            {/if}
            {#if shownPending.length > 0}
              <ConfirmationPanel pending={shownPending} {busy} {onDecide} />
            {/if}
          </div>
        {/if}
    </div>
  </section>
  {#if shownMessages.length > 0}
    <nav
      class="message-rail"
      aria-label={t("chat_thread.message_navigation")}
      style:opacity={contentOpacity}
    >
      {#each railTurns as turn (turn.index)}
        <button
          type="button"
          class="rail-tick"
          aria-label={`${railPreview(turn.question)} ${railPreview(turn.answer)}`.trim()}
          onclick={() => jumpToMessage(turn.index)}
        >
          <span class="rail-tooltip">
            {#if turn.question}<span class="rail-question">{railPreview(turn.question)}</span>{/if}
            {#if turn.answer}<span class="rail-answer">{railPreview(turn.answer)}</span>{/if}
          </span>
        </button>
      {/each}
    </nav>
  {/if}
  </div>
  {#if composer}
    <div class="composer-slot">
      {#if hasNew && shownMessages.length > 0}
        <div class="latest-button">
          <IconButton label={t("chat_thread.jump_to_latest")} variant="outline" onclick={toLatest}>
            <ArrowDown size={17} />
          </IconButton>
        </div>
      {/if}
      {@render composer()}
    </div>
  {/if}
</div>
