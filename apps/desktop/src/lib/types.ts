export type ChatMessage = {
  role: "user" | "assistant";
  content: string;
};

export type HistoryCursor = {
  created_at: number;
  row_id: number;
};

export type ChatHistoryPage = {
  messages: ChatMessage[];
  cursor: HistoryCursor | null;
  has_more: boolean;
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

export type ProviderModel = {
  id: string;
  model: string;
  stream: boolean;
  extraBody: Record<string, unknown> | null;
};

export type ProviderView = {
  id: string;
  name: string;
  providerType: string;
  baseUrl: string;
  apiKeyEnv: string | null;
  hasApiKey: boolean;
  protocol: "chat_completions";
  models: ProviderModel[];
  websiteUrl: string | null;
  notes: string | null;
  sortIndex: number;
};

export type TargetView = { key: string; label: string; isRoute: boolean };

export type RouteConfig = {
  name: string;
  targets: string[];
  failover: boolean;
  requestTimeoutMs: number;
  streamIdleTimeoutMs: number;
  failureThreshold: number;
  cooldownMs: number;
};

export type ProviderSettingsData = {
  providers: ProviderView[];
  routes: Record<string, RouteConfig>;
  targets: TargetView[];
  currentTarget: string | null;
  effectiveTarget: string | null;
  overrideTarget: string | null;
  providersPath: string;
  appPath: string;
  revision: string;
};

export type ProviderSettingsInput = {
  providers: (Omit<ProviderView, "hasApiKey"> & {
    apiKey: string | null;
    clearApiKey: boolean;
  })[];
  routes: Record<string, RouteConfig>;
  currentTarget: string | null;
  revision: string;
};

export type GeneralSettingsData = {
  max_steps: number;
  max_output_tokens: number | null;
  log_filter: string;
  max_rows: number;
  max_result_bytes: number;
  budget_ms: number;
  query_connections: number;
  write_connections: number;
  acquire_timeout_ms: number;
  busy_timeout_ms: number;
  revision: string;
  restart_required: boolean;
};

export type UiLocale = "system" | "zh-CN" | "en";
export type UiSettings = { locale: UiLocale };
export type UiSettingsSaved = UiSettings & { previousRevision: string; revision: string };
