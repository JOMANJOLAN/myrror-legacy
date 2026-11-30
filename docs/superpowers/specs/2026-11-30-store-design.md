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

- `Store::open(path)` / `Store::in_memory()`；
- `SqliteConnectOptions`：`create_if_missing`、`foreign_keys`、`journal_mode=Wal`；
- `sqlx::migrate!("../../migrations")` 自动执行迁移；
- `import` 不直接写表；它通过 `store::Store` 的 `upsert_wechat_messages` / `upsert_qq_chat` 写入。

## 消息读取

- `get_message(&MessageRef)`：按 `(talker_id, server_id)` 或 `(chat_key, msg_id)` 取单条；
- `get_context(&MessageRef, before, after)`：取前后各若干条，按时间排序；
- `search_messages(query, limit)`：大小写不敏感的 `LIKE`，中文按子串匹配。向量/混合检索后续再加。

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

- 所有 SQL 使用运行时 `sqlx::query` / `sqlx::query_as::<_, Row>`；
- 行结构体用 `#[derive(sqlx::FromRow)]`，映射后再转成 `StoredMessage` 等领域模型；
- 构建不需要 `DATABASE_URL`，也不需要 `.sqlx` 离线缓存；
- SQL 错误由 store 的测试覆盖；动态过滤条件可以直接用 `QueryBuilder`。

## 测试

- 对话事件与执行往返；
- 按引用读取、上下文、检索；
- 观察修订/撤回、人物档案过滤；
- 写入后按引用读取、上下文与检索。

## 非目标

- 不负责解析微信/QQ 源数据库；
- 不做向量索引；
- 不做多会话。
