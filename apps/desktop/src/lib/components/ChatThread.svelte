<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { UI } from "$lib/config/ui";
  import { buildRailTurns } from "$lib/chat/rail-turns";
  import {
    ArrowDown,
    MessageSquareText,
    Heart,
    HeartHandshake,
    HeartPulse,
    TrendingUp,
    Star,
    StarHalf,
    StarPlus,
    StarMinus,
    StarOff,
    StarCheck,
    Sparkles,
    WandSparkles,
    Flower,
    Flower2,
    Sun,
    SunMoon,
    Sunrise,
    Sunset,
    Moon,
    MoonStar,
    Gem,
    Gift,
    Crown,
    Flame,
    FlameKindling,
    Zap,
    PartyPopper,
    Snowflake,
    Leaf,
    LeafyGreen,
    Shell,
    Balloon,
    Palette,
  } from "@lucide/svelte";
  import { tick, untrack, type Snippet } from "svelte";
  import { flip } from "svelte/animate";
  import { fly } from "svelte/transition";
  import IconButton from "./IconButton.svelte";
  import type { ChatMessage, PendingConfirmation } from "$lib/types";
  import MessageItem from "./MessageItem.svelte";
  import ConfirmationPanel from "./ConfirmationPanel.svelte";

  let {
    messages,
    active = true,
    hasOlder = false,
    loadingOlder = false,
    onLoadOlder,
    pending,
    desktopAvailable,
    busy,
    composer,
    onDecide,
    onPrompt,
    viewKey,
  }: {
    messages: ChatMessage[];
    active?: boolean;
    hasOlder?: boolean;
    loadingOlder?: boolean;
    onLoadOlder?: (beforePrepend?: () => void) => Promise<{ added: number; failed?: boolean }>;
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

  const railIcons = [
    Star,
    Heart,
    Sparkles,
    WandSparkles,
    HeartHandshake,
    HeartPulse,
    StarHalf,
    StarPlus,
    StarMinus,
    StarOff,
    StarCheck,
    Flower,
    Flower2,
    Sun,
    SunMoon,
    Sunrise,
    Sunset,
    Moon,
    MoonStar,
    Gem,
    Gift,
    Crown,
    Flame,
    FlameKindling,
    Zap,
    PartyPopper,
    Snowflake,
    Leaf,
    LeafyGreen,
    Shell,
    Balloon,
    Palette,
  ];

  function railSeed(value: string) {
    let hash = 2166136261;
    for (let index = 0; index < value.length; index += 1) {
      hash ^= value.charCodeAt(index);
      hash = Math.imul(hash, 16777619);
    }
    return hash >>> 0;
  }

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
  let olderRequest = false;
  let preservingScroll = false;
  let olderFailed = $state(false);
  let failedMessages: ChatMessage[] | undefined;
  const shownMessages = $derived(renderKey === "chat" ? messages : []);
  const shownPending = $derived(renderKey === "chat" ? pending : []);
  const railTurns = $derived(
    buildRailTurns(shownMessages)
      .map((turn) => {
        const seed = railSeed(`${turn.question}\u0000${turn.answer}`);
        return {
          ...turn,
          icon: railIcons[seed % railIcons.length] ?? Star,
          duration: 12 + (seed % 100) / 10,
          direction: seed & 1 ? 1 : -1,
          start: (seed >>> 8) % 360,
        };
      }),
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
      if (!active || !viewport) return;
      viewport.scrollTop = unchanged ? savedScrollTop : viewport.scrollHeight;
      following =
        viewport.scrollHeight - viewport.scrollTop - viewport.clientHeight <
        UI.chat.followThreshold;
      if (following) hasNew = false;
    });
  });

  async function maybeLoadOlder() {
    if (!active || !viewport || !onLoadOlder || !hasOlder || olderRequest || loadingOlder || busy
      || viewKey !== "chat" || renderKey !== "chat") return;
    olderRequest = true;
    preservingScroll = true;
    let anchor: { top: number; height: number } | undefined;
    try {
      const result = await onLoadOlder(() => {
        // Network latency must not rewind scrolling or a rail jump made while waiting.
        if (active && viewport && viewKey === "chat" && renderKey === "chat") {
          anchor = { top: viewport.scrollTop, height: viewport.scrollHeight };
        }
      });
      olderFailed = result.failed ?? false;
      if (olderFailed) failedMessages = shownMessages;
      if (result.added > 0) {
        await tick();
        if (active && viewport && anchor && viewKey === "chat" && renderKey === "chat")
          viewport.scrollTop = anchor.top + (viewport.scrollHeight - anchor.height);
      }
    } finally {
      olderRequest = false;
      preservingScroll = false;
    }
  }

  $effect(() => {
    // A successful reconnect replaces the snapshot and allows short-page loading again.
    if (olderFailed && shownMessages !== failedMessages) olderFailed = false;
    const count = shownMessages.length;
    if (!active || viewKey !== "chat" || renderKey !== "chat" || !hasOlder || loadingOlder || busy || olderFailed) return;
    void tick().then(() => {
      // Short/empty pages cannot produce a scroll event; fill the viewport first.
      if (active && viewKey === "chat" && renderKey === "chat" && viewport && viewport.scrollHeight <= viewport.clientHeight && shownMessages.length === count)
        void maybeLoadOlder();
    });
  });

  function scrollChanged() {
    if (!active || !viewport || viewKey !== "chat" || renderKey !== "chat") return;
    if (!olderRequest) olderFailed = false;
    if (viewport.scrollTop < UI.chat.loadThreshold && hasOlder) {
      following = false;
      void maybeLoadOlder();
      return;
    }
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
    if (!active || preservingScroll) return;
    void tick().then(() => {
      if (!active) return;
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
      {#each railTurns as turn (turn.key)}
        <button
          type="button"
          class="rail-tick"
          animate:flip={{ duration: 220 }}
          in:fly={{ x: -10, duration: 220 }}
          aria-label={`${railPreview(turn.question)} ${railPreview(turn.answer)}`.trim()}
          onclick={() => jumpToMessage(turn.index)}
        >
          <span class="rail-icon-scale">
            <span
              class="rail-icon"
              style:--rail-duration={`${turn.duration}s`}
              style:--rail-start={`${turn.start}deg`}
              style:--rail-rotation={`${turn.direction * 360}deg`}
            >
              <turn.icon size={14} strokeWidth={1.8} />
            </span>
          </span>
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
