import { t } from "$lib/i18n/catalog.svelte";
import { desktopErrorMessage } from "$lib/api/errors";
import { desktop, isDesktop } from "$lib/api/desktop";
import { UI } from "$lib/config/ui";
import type {
  AppStatus,
  ChatMessage,
  ChatOutcome,
  ChatHistoryPage,
  HistoryCursor,
  PendingConfirmation,
} from "$lib/types";

type Phase = "initializing" | "idle" | "sending" | "confirming";

export function createChat() {
  let input = $state("");
  let messages = $state<ChatMessage[]>([]);
  let cursor = $state<HistoryCursor | null>(null);
  let hasMore = $state(false);
  let loadingOlder = $state(false);
  let historyVersion = 0;
  let refreshVersion = 0;
  let pending = $state<PendingConfirmation[]>([]);
  let status = $state<AppStatus | null>(null);
  let phase = $state<Phase>("idle");
  let loaded = $state(false);
  let available = $state(isDesktop());
  let failure = $state<unknown>(null);
  let error = $derived(desktopErrorMessage(failure));
  let usage = $state<{ steps: number; tokens: number } | null>(null);
  let meta = $derived(usage ? t("chat.usage", usage) : "");

  async function applyOutcome(outcome: ChatOutcome) {
    // A successful mutation stays successful even if refreshing its page fails.
    historyVersion += 1;
    messages = outcome.messages;
    cursor = null;
    hasMore = false;
    if (outcome.kind === "pending") {
      pending = outcome.confirmations;
      usage = null;
    } else {
      pending = [];
      usage = { steps: outcome.steps, tokens: outcome.total_tokens };
    }
    try {
      await reload();
    } catch (err) {
      failure = err;
    }
  }

  async function visiblePage(page: ChatHistoryPage, version: number) {
    // The Store pages events, including tool-only events with no visible text.
    while (!page.messages.length && page.has_more && page.cursor) {
      if (version !== historyVersion) return null;
      page = await desktop.historyPage(page.cursor, UI.chat.pageSize);
    }
    return version === historyVersion ? page : null;
  }

  async function reload() {
    const version = ++historyVersion;
    const snapshot = await desktop.snapshot();
    const page = await visiblePage(snapshot.history, version);
    if (!page) return;
    status = snapshot.status;
    messages = page.messages;
    cursor = page.cursor;
    hasMore = page.has_more;
    pending = snapshot.pending;
    loaded = true;
  }

  async function loadOlder(beforePrepend?: () => void) {
    if (!hasMore || loadingOlder || !cursor || phase !== "idle") return { added: 0 };
    loadingOlder = true;
    const version = historyVersion;
    try {
      const first = await desktop.historyPage(cursor, UI.chat.pageSize);
      const page = await visiblePage(first, version);
      if (!page) return { added: 0 };
      // Capture the reader's current position after I/O, immediately before DOM changes.
      beforePrepend?.();
      messages = [...page.messages, ...messages];
      cursor = page.cursor;
      hasMore = page.has_more;
      return { added: page.messages.length };
    } catch (err) {
      if (version === historyVersion) failure = err;
      return { added: 0, failed: version === historyVersion };
    } finally {
      loadingOlder = false;
    }
  }

  async function refresh(force = false) {
    available = isDesktop();
    if (!available) {
      phase = "idle";
      return;
    }
    if (phase === "sending" || phase === "confirming") return;
    if (loaded && !force) return;
    const version = ++refreshVersion;
    phase = "initializing";
    failure = null;
    try {
      await reload();
    } catch (err) {
      if (version === refreshVersion) failure = err;
    } finally {
      if (version === refreshVersion) phase = "idle";
    }
  }

  async function send() {
    const text = input.trim();
    if (!available || !text || phase !== "idle" || pending.length > 0) return;

    if (!status) await refresh();
    if (!status || phase !== "idle" || pending.length > 0) return;

    historyVersion += 1;
    phase = "sending";
    failure = null;
    usage = null;
    const previous = messages;
    messages = [...messages, { role: "user", content: text }];
    input = "";
    try {
      await applyOutcome(await desktop.send(text));
    } catch (err) {
      messages = previous;
      if (input === "") input = text;
      failure = err;
    } finally {
      phase = "idle";
    }
  }

  async function decide(approved: boolean) {
    if (!available || phase !== "idle" || pending.length === 0) return;
    historyVersion += 1;
    phase = "confirming";
    failure = null;
    try {
      await applyOutcome(await desktop.confirm(pending, approved));
    } catch (err) {
      failure = err;
      try {
        await reload();
      } catch {
        // Keep the known approval state and surface the original failure.
      }
    } finally {
      phase = "idle";
    }
  }

  return {
    get input() { return input; },
    set input(value: string) { input = value; },
    get messages() { return messages; },
    get hasOlder() { return hasMore; },
    get loadingOlder() { return loadingOlder; },
    get pending() { return pending; },
    get status() { return status; },
    get phase() { return phase; },
    get available() { return available; },
    get error() { return error; },
    get meta() { return meta; },
    get busy() { return phase !== "idle"; },
    refresh,
    loadOlder,
    send,
    decide,
  };
}
