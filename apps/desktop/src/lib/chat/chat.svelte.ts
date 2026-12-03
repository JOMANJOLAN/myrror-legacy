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
  let error = $state("");
  let meta = $state("");

  function apply(outcome: ChatOutcome) {
    messages = outcome.messages;
    if (outcome.kind === "pending") {
      pending = outcome.confirmations;
      meta = "";
    } else {
      pending = [];
      meta = `${outcome.steps} 步 · ${outcome.total_tokens} tokens`;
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
    error = "";
    try {
      await reload();
    } catch (err) {
      error = String(err);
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
    error = "";
    meta = "";
    const previous = messages;
    messages = [...messages, { role: "user", content: text }];
    input = "";
    try {
      apply(await desktop.send(text));
    } catch (err) {
      messages = previous;
      if (input === "") input = text;
      error = String(err);
    } finally {
      phase = "idle";
    }
  }

  async function decide(approved: boolean) {
    if (!available || phase !== "idle" || pending.length === 0) return;
    phase = "confirming";
    error = "";
    try {
      apply(await desktop.confirm(pending, approved));
    } catch (err) {
      error = String(err);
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
