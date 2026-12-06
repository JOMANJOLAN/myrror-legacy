import { t } from "$lib/i18n/catalog.svelte";
import { desktopErrorMessage } from "$lib/api/errors";
import { desktop, isDesktop } from "$lib/api/desktop";
import { UI } from "$lib/config/ui";
import type {
  AppStatus,
  ChatMessage,
  ChatOutcome,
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
    if (outcome.kind === "pending") {
      pending = outcome.confirmations;
      usage = null;
    } else {
      pending = [];
      usage = { steps: outcome.steps, tokens: outcome.total_tokens };
    }
    await reload();
  }

  async function reload() {
    const snapshot = await desktop.snapshot();
    status = snapshot.status;
    messages = snapshot.history.messages;
    cursor = snapshot.history.cursor;
    hasMore = snapshot.history.has_more;
    pending = snapshot.pending;
    loaded = true;
  }

  async function loadOlder() {
    if (!hasMore || loadingOlder || !cursor) return { added: 0 };
    loadingOlder = true;
    try {
      const page = await desktop.historyPage(cursor, UI.chat.pageSize);
      const previousCount = messages.length;
      messages = [...page.messages, ...messages];
      cursor = page.cursor;
      hasMore = page.has_more;
      return { added: messages.length - previousCount };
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
    phase = "initializing";
    failure = null;
    try {
      await reload();
    } catch (err) {
      failure = err;
    } finally {
      phase = "idle";
    }
  }

  async function send() {
    const text = input.trim();
    if (!available || !text || phase !== "idle" || pending.length > 0) return;

    if (!status) await refresh();
    if (!status || phase !== "idle" || pending.length > 0) return;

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
