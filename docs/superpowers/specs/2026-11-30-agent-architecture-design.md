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

SQLite 分别保存已完成的对话事件和待确认的执行。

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

`PendingExecution` 是 `ExecutionContext` 的别名：它带着执行 id、事件、步数、usage 和待确认调用；Agent 将待确认的执行保存到 Store，调用方收集确认并传回执行上下文。

### 3. HITL 只保留一套

- 主机制：`PendingExecution` + `ToolConfirmation`；
- `BeforeToolCallback` 可以返回一条错误结果来阻止执行。暂停与恢复由 `PendingExecution` 流程负责；
- 拒绝某个调用 → 回填 `ToolResultStatus::Error`（“用户拒绝”），循环继续；
- 缺少确认的待确认调用默认视为拒绝；
- 确认按 `tool_call_id` 对应；
- 删除 `callback/approval.rs`（避免第二套审批机制）。

### 4. 工具注册

`into_toolbox` 返回 `Result`，重名直接报错，不再静默覆盖。MCP 工具的命名规则留待客户端接入时确定。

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

`myrror_store::Store` 提供 `get_message`、`get_context` 和 `search_messages`。当前按子串检索。

### 6. 存储与 sqlx

`store` 使用 SQLx 访问 Myrror 的 SQLite 库，负责聊天写入、原文查询、对话、执行和业务记录。
`import` 用 `rusqlite` 只读外部源库，通过 `Store` 写入。详见 [Store 设计](2026-11-30-store-design.md)。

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
- 人物档案自动更新。

## 下一步

现阶段通过聊天示例验证单对话、工具执行、确认与持久化。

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
`AgentConfig::default()` 给出。下面是当前客户端读取的服务商数组格式。

```json
[
  {
    "models": ["deepseek-flash", "deepseek-v4-pro"],
    "base_url": "https://api.deepseek.com",
    "api_key": "REPLACE_ME",
    "extra_body": {
      "thinking": { "type": "disabled" }
    }
  }
]
```

- `models`：该 provider 下的模型 id，每个 id 都会注册；
- `api_key`：本地写入，文件不提交；
- `api_key_env`：可选，优先于 `api_key`；
- `extra_body` 直接填写要附加到请求顶层的字段，流式和非流式请求共用。仓库示例里的旧 `Agent::run` 包装应在本地配置中展开。
- `stream`：省略或 `false` 时走非流式 `complete`（验证阶段默认）；显式设 `true` 才启用流式；
- 也兼容 `{ "models": { id: {...} } }` 映射形式。

仓库只提交 `config/models.json.example`，本地配置 `config/models.json` 已加入 `.gitignore`。

## 仓库代码约定

- 模块入口使用同名文件与子目录，例如 `tools.rs` 与 `tools/`。
- 模块级导入集中放在文件顶部，子模块导入单独分组。模块声明及公开重导出放在文件末尾，先声明模块，再重导出。
- crate 依赖从 workspace 继承，在各 crate 的清单里按 `# Internal` 和 `# External` 分组。测试和示例专用依赖放在 `[dev-dependencies]`。
- 需要在调用处标明泛型实参时使用 turbofish。宏在调用处使用限定路径，例如 `tracing::debug!`、`rusqlite::params!`、`serde_json::json!` 和 `schemars::schema_for!`。
- 运行时消息使用英文，SQL 关键字使用小写。错误在调用处通过 `map_err` 映射，错误变体用 `#[source]` 保留底层原因。
