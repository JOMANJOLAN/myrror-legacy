> 历史阶段记录：正文中的统一 chat_*、消息 UUID、混合引用或 import 直接写 Store 等内容，不代表当前接口。现行设计以 [平台资料](../../platform-chat-storage.md)、[crate 职责](../../crate-boundaries.md) 和 [数据库结构](../../database-schema.md) 为准；正文仅保留当时的决策与验证结果。

# Store 设计

日期：2026-11-30

## 意图

`store` crate 是 Myrror 的持久化层：用 `sqlx` 访问 SQLite，供 `agent` 的工具与对话运行时使用。聊天消息的写入也由 `store` 统一负责；`import` 只从源数据库提取，不直接写 SQLite。

## 结构

```
crates/store/src/
├── lib.rs
├── error.rs        // StoreError
├── model.rs        // StoredMessage / Observation / ActionItem / ProfileFact
├── chat_import.rs  // 聊天消息写入（微信/QQ upsert）
├── store.rs        // Store 本体 + 对话/执行持久化
├── messages.rs     // 消息读取、上下文、检索
└── records.rs      // 观察、行动、人物档案
migrations/0001_init.sql   // 共享 schema
```

## 连接与迁移

- `Store::open(path).await` / `Store::in_memory().await`。
- `SqliteConnectOptions`：`create_if_missing`、`foreign_keys`、`journal_mode=Wal`；
- `sqlx::migrate!("../../migrations")` 自动执行迁移；
- `import` 不直接写表；它通过 `store::Store` 的 `upsert_wechat_messages(&messages)` / `upsert_qq_chat(&info, &messages)` 写入。

## 消息读取

- `get_message(&MessageRef)`：按 `(talker_id, server_id)` 或 `(chat_key, msg_id)` 取单条；
- `get_context(&MessageRef, before, after)`：取前后各若干条，按时间排序；
- `search_messages(query, limit)`：使用 SQLite `like` 做子串匹配，转义查询中的通配符。向量/混合检索后续再加。

## 对话与执行

- `ensure_conversation(id)`；
- `append_conversation_events(conversation_id, &[(event_id, json)])`；
- `load_conversation_events(id)`；
- `save_execution(execution_id, conversation_id, status, payload_json)`；
- `load_execution(id)` / `delete_execution(id)`。

`agent` 负责把 `Event` / `ExecutionContext` 序列化成 JSON；`store` 不依赖 `agent` 类型。

## 业务记录

- 观察：`save_observation`、`list_observations`、`revise_observation`、`retract_observation`；
- 行动：`save_action`、`list_actions`、`complete_action`；
- 人物档案：`save_profile_fact`、`list_profile_facts`。

## 查询方式

- 查询使用运行时 `sqlx::query`、`sqlx::query_as::<_, Row>` 和 `sqlx::query_scalar`。SQL 关键字使用小写，长语句采用紧凑的多行字符串。
- 行结构体用 `#[derive(sqlx::FromRow)]`，映射后再转成 `StoredMessage` 等领域模型；
- 构建不需要 `DATABASE_URL`，也不需要 `.sqlx` 离线缓存；
- SQLx、迁移和 JSON 错误在调用处用 `map_err(StoreError::...)` 显式转换。

## 测试

- 对话事件与执行往返；
- 按引用读取、上下文、检索；
- 观察修订/撤回、人物档案过滤；
- 写入后按引用读取、上下文与检索。

## 非目标

- 不负责解析微信/QQ 源数据库；
- 不做向量索引；
- 不做多会话。
