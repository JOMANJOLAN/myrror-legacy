export type ChatMessage = {
  role: "user" | "assistant";
  content: string;
};

export type PendingConfirmation = {
  tool_call_id: string;
  name: string;
  message: string;
};

export type ChatOutcome =
  | {
    kind: "completed";
    output: string;
    steps: number;
    total_tokens: number;
    messages: ChatMessage[];
  }
  | {
    kind: "pending";
    confirmations: PendingConfirmation[];
    messages: ChatMessage[];
  };

export type AppStatus = {
  model_id: string;
  conversation_id: string;
  db_path: string;
  pending_count: number;
};

export type LibraryEntryKind = "people" | "diary" | "notes" | "saved";
