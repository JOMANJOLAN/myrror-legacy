import { t } from "$lib/i18n/catalog.svelte";
import { desktopErrorMessage } from "$lib/api/errors";
import { desktop, isDesktop } from "$lib/api/desktop";
import type { AppStatus, ChatMessage, ChatOutcome, PendingConfirmation } from "$lib/types";

type Phase = "initializing" | "idle" | "sending" | "confirming";

export function createChat() {
  let input = $state("");
  let messages = $state<ChatMessage[]>([]);
  let pending = $state<PendingConfirmation[]>([]);
  let status = $state<AppStatus | null>(null);
  let phase = $state<Phase>("idle");
  let available = $state(isDesktop());
  let failure = $state<unknown>(null);
  let error = $derived(desktopErrorMessage(failure));
  let usage = $state<{ steps: number; tokens: number } | null>(null);
  let meta = $derived(usage ? t("chat.usage", usage) : "");

  function apply(outcome: ChatOutcome) {
    messages = outcome.messages;
    if (outcome.kind === "pending") {
      pending = outcome.confirmations;
      usage = null;
    } else {
      pending = [];
      usage = { steps: outcome.steps, tokens: outcome.total_tokens };
    }
  }

  async function reload() {
    const snapshot = await desktop.snapshot();
    status = snapshot.status;
    messages = snapshot.messages;
    pending = snapshot.pending;
  }

  async function refresh() {
    available = isDesktop();
    if (!available) {
      phase = "idle";
      return;
    }
    if (phase === "sending" || phase === "confirming") return;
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
      apply(await desktop.send(text));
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
      apply(await desktop.confirm(pending, approved));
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
    get pending() { return pending; },
    get status() { return status; },
    get phase() { return phase; },
    get available() { return available; },
    get error() { return error; },
    get meta() { return meta; },
    get busy() { return phase !== "idle"; },
    refresh,
    send,
    decide,
  };
}
