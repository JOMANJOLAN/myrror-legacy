# Agent 架构设计

日期：2026-11-30

## 意图

为 Myrror 的 `agent` 定下宏观结构：单对话、Tool、HITL、RAG 的落点，以及一次执行的暂停与恢复。目标是**先跑通**，不做多会话、不做 MCP 服务端、不做上下文压缩的优化。

## 决策

### 1. Conversation 与 Execution 分层

- **Conversation**：已完成的、落库的对话事件；唯一权威。
- **Execution**：一次执行中的临时状态（events、state、步数、usage、待确认调用）。
- 调用方持有 `Conversation`；`Agent` 不持有对话。
- 正常结束 → 本轮 events 追加进 `Conversation`；需要确认 → 返回 `PendingExecution`。

数据库对应两层（下一步实现）：

```
conversation_events   已完成对话
executions            未完成/被打断的执行（含 pending tool calls）
```

### 2. 显式区分新一轮与续跑

不用 `Option<&str>` + `Option<Vec<ToolConfirmation>>`，改成两个方法：

```rust
pub async fn run_turn(&self, conversation: &mut Conversation, user_input: &str)
    -> Result<AgentOutcome, AgentError>;
pub async fn resume(&self, conversation: &mut Conversation,
    pending: PendingExecution, confirmations: Vec<ToolConfirmation>)
    -> Result<AgentOutcome, AgentError>;
```

```rust
pub enum AgentOutcome {
    Completed(AgentResult),
    Pending(PendingExecution),
}
```

`PendingExecution` 是 `ExecutionContext` 的别名：它带着执行 id、事件、步数、usage 和待确认调用；调用方保存它，确认后原样传回。

### 3. HITL 只保留一套

- 主机制：`PendingExecution` + `ToolConfirmation`；
- `BeforeToolCallback` 只用于日志、改参数、压缩，不负责“是否暂停”；
- 拒绝某个调用 → 回填 `ToolResultStatus::Error`（“用户拒绝”），循环继续；
- 缺少确认的待确认调用默认视为拒绝；
- 确认按 `tool_call_id` 对应；
- 删除 `callback/approval.rs`（避免第二套审批机制）。

### 4. 工具注册

`into_toolbox` 返回 `Result`，重名直接报错，不再静默覆盖。MCP 工具将来加命名空间（`mcp__server__tool`）。

### 5. 原文追溯

```rust
pub enum MessageRef {
    WeChat { talker_id: String, server_id: u64 },
    Qq { chat_key: String, msg_id: String },
}

pub struct ChunkSource {
    pub refs: Vec<MessageRef>,
    pub start_timestamp: i64,
    pub end_timestamp: i64,
}
```

`SqliteStore` 下一步补三个读接口：按引用取消息、取上下文、检索。FTS/向量/混合选择推迟。

### 6. 存储与 sqlx

- 新增 `store`（或 `state`）crate，用 `sqlx` 访问 SQLite，负责 conversation / execution / 业务表；
- schema 用共享的 `migrations/`；
- `import` 的 `rusqlite` 写入保留，两者对同一个 SQLite 文件用 WAL；
- 不在这一步实现，先定接口。

### 7. clippy.toml

取 codex-rs 配置中适用的部分：

- `allow-expect-in-tests`、`allow-unwrap-in-tests`；
- `await-holding-invalid-types`（tokio 的 Mutex/RwLock guard）；
- `large-error-threshold = 256`；
- 不取 ratatui 规则；sqlx 连接禁用项等引入 shim 再说。

## 非目标

- 多会话/会话管理；
- MCP 服务端与外部服务；
- 上下文压缩、滑动窗口；
- embedding 模型选型；
- 人物档案实现（下一步，用 `after_llm_callback` 投递后台任务）。

## 下一步

1. 按本设计改骨架签名；
2. 新增 `store` crate（sqlx + migrations）与三个读接口；
3. 实现最小闭环：`run_turn` → 模型 → 工具 → 落库；
4. 人物档案与工具 CRUD。

## 实现状态（2026-11-30）

已完成：

- `store` crate：sqlx + 共享 `migrations/0001_init.sql`；消息读取/上下文/关键词检索；对话与执行持久化；观察、行动、人物档案。
- `Agent`：`run_turn` / `resume`；Chat Completions `complete`；工具调用；HITL 暂停/恢复；对话与执行落库。
- 内置工具：`search_messages`、`get_context`、`save_observation`、`list_observations`、`save_profile_fact`、`list_profile_facts`。
- 流式输出已实现（`ChatCompletionClient::stream`、`Agent::run_turn_stream` /
  `resume_stream`），但**验证阶段默认关闭**：`ModelConfig.stream` 省略或 `false` 时走
  `complete`，保证可用性；显式配 `"stream": true` 才启用。
- 测试：agent 8 个（完成、工具、HITL、重名、模型配置、流式、模型调用后回调）、store 7 个（含跨驱动读写）。

尚未实现：

- 向量 embedding 与混合检索（当前 `search_messages` 是大小写不敏感的 `LIKE`，中文可直接匹配子串）；
- MCP 客户端（只有结构）；
- 人物档案的自动更新逻辑（`after_llm_callback` 钩子已就绪，当前仍由工具手动写入）；
- 上下文压缩/滑动窗口。

## 模型配置

`ModelRegistry::from_file("config/models.json")` 读取模型配置，默认路径由
`AgentConfig::default()` 给出。文件格式与现有 `my-ai-agent` 一致：

```json
[
  {
    "models": ["deepseek-flash", "deepseek-v4-pro"],
    "base_url": "https://api.deepseek.com",
    "api_key": "REPLACE_ME",
    "extra_body": {
      "Agent::run": { "thinking": { "type": "disabled" } }
    }
  }
]
```

- `models`：该 provider 下的模型 id，每个 id 都会注册；
- `api_key`：本地写入，文件不提交；
- `api_key_env`：可选，优先于 `api_key`；
- `extra_body`：按操作名存放，`Agent::run` 会作为额外字段发送；
- `stream`：省略或 `false` 时走非流式 `complete`（验证阶段默认）；显式设 `true` 才启用流式；
- 也兼容 `{ "models": { id: {...} } }` 映射形式。

仓库只提交 `config/models.json.example`，本地配置 `config/models.json` 已加入 `.gitignore`。
