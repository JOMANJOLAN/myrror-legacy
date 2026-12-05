# Agent 内置工具

当前工具箱只包含四个入口：

| 工具 | 用途 | 人工确认 |
| --- | --- | --- |
| `query_database` | 按提供的表结构执行一条只读 SQLite 查询 | 无需 |
| `get_environment` | 读取当前时间、缓存的系统参数和当前执行状态 | 无需 |
| `save_observation` | 保存观察与证据引用 | 需要 |
| `save_profile_fact` | 保存人物档案条目与证据引用 | 需要 |

## 统一查询

`query_database` 接收 `sql` 与可省略的 `parameters` 数组，参数绑定采用 `?` 占位符。参数支持 null、布尔值、有符号 64 位整数、浮点数和字符串，不支持对象与数组值。

```json
{
  "sql": "select person_key, fact, qq_evidence_json, wechat_evidence_json from profile_facts where person_key = ? order by updated_at desc limit 20",
  "parameters": ["Alice"]
}
```

优先用一条查询（join/CTE/聚合）取齐当前任务需要的字段，避免对每条消息、每个人重复调用；不要求读取整个数据库。结果超限时缩小范围，或用稳定排序分页，不能把截断结果当作全集。

返回 `columns`、`rows`、`truncated`。行以数组形式返回，列名即使重复也不会丢失。BLOB 结果需要显式转换为文本，例如 `hex(...)`。如果结果被截断，模型应缩小时间范围、增加过滤或改为聚合，不能把当前结果当成全集。

模型每次请求都能从工具描述看到应用表结构，定义直接使用现有迁移文件。常用资料表包括：

- `qq_users` / `qq_contacts` / `qq_chats` / `qq_members` / `qq_messages`
- `wechat_users` / `wechat_contacts` / `wechat_chats` / `wechat_members` / `wechat_messages`
- `observations`
- `actions`
- `profile_facts`

时间戳使用 Unix 秒。两平台各自通过 messages.chat_id = chats.id 关联消息与会话；QQ 输入的 chat_key 和微信源 talker_id 不是消息表外键。两边结构化内容均在 content_json 中；观察和人物事实的证据分别位于 qq_evidence_json / wechat_evidence_json。模型可使用 SQLite JSON 标量函数读取内容。

读取能力取代原来的 `search_messages`、`get_context`、`list_observations`、`list_profile_facts` 工具。Store 的普通 Rust 查询方法保留，供应用其他模块使用。

### 执行边界

下面的数值是默认值，可通过 `app.json` 的 `database` 与 `query` 配置调整，详见 [应用配置](configuration.md)。工具描述使用实际生效的限制。

- Store 分别维护业务读写池和 Agent 只读查询池。查询池最多四个连接，按需创建并复用；文件连接设置 read_only，内存测试库的查询连接设置 query_only，不改变业务连接权限。
- SQL 原文直接交给 SQLx 与 SQLite，不再进行应用层语法解析、重写、表白名单或函数检查。内部表、PRAGMA 与表值函数不由应用层拦截。
- SQL 最多 16 KiB，参数最多 128 个且序列化后最多 64 KiB。
- 最多返回 200 行、64 KiB JSON；超出时设置 `truncated`。
- 结果列最多 128 个，单个文本结果最多 64 KiB。SQL 的语法与嵌套限制由 SQLite 自身处理。
- SQLx 没有安全封装的 sqlite3_limit 接口，因此这里没有 SQLite 内部字符串、行或内存分配的硬上限。输出限制在读取结果时检查，不能替代引擎内存限制；不再额外限制函数调用。
- 查询采用约一百万条 VM 指令与两秒时间预算，锁等待最多 100ms。进度钩子按指令间隔检查，并非硬实时截止。
- 通过 SQLx 的 lock_handle().set_progress_handler() 安全接口中断 SQLite，连接等待使用查询池的获取超时；拿到连接后再单独计算执行预算。正常结束后清理进度回调并归还只读池；未完成清理时发生错误、超时或取消，连接守卫会关闭该连接，避免旧回调进入池中。
- 结果类型通过 SQLx 官方 Type<Sqlite>::type_info() 比较，不依赖手写类型名称。SQL null 保持为 JSON null，整数与布尔存储值输出为 JSON 整数，实数和文本保留对应类型。
- 写入类工具与原有人工确认流程不变。

查询工具保留只读池、输入与输出大小限制以及执行预算，不维护独立的 SQL policy。业务写入工具与桌面端正常读写保持原有行为。

## 环境快照

`get_environment` 接收空对象：

```json
{}
```

返回：

- `time`：当前本地时间、UTC 时间、Unix 秒、UTC 偏移秒数。
- `system`：操作系统、系统版本、CPU 架构、当前进程可用逻辑核心数、物理内存总字节数、静态信息采集时间。
- `application`：Myrror 标识、Agent crate 版本、环境工具初始化后的运行秒数。
- `execution`：当前执行 ID、步数、已累计 token 用量和待确认调用数量。

系统信息在首次注册环境工具时采集一次，后续调用复用缓存。无法获取的可选字段返回 null。逻辑核心数表示当前进程可用并行度，不保证等于整机物理核心数。UTC 偏移不等同于 IANA 时区名称。

只使用系统接口、标准库和现成执行上下文。不会启动命令、扫描目录、枚举进程或磁盘、请求网络，也不等待 CPU 利用率采样。动态的剩余内存、CPU 使用率和 GPU 检测不在当前快照范围内。

环境信息使用 `sysinfo`，仅启用 `system` 功能。Store 的数据库连接与执行仅使用 `sqlx`，不再依赖 `rusqlite`。源库 SQLCipher 采集由独立 Python 工具环境负责。



## 分平台聊天资料

QQ 与微信各有用户、联系人备注、会话、群成员和消息五张表。查询需在所属平台内按 UUID 关联；owner_id 指出“我”，sender_id 指出作者。微信 wxid / wechat_id、QQ uid / uin 分别表示源库身份和展示账号，不能按昵称合并用户。

所有时间为 Unix 秒，未知消息时间为空。content_json 中保留内容和媒体引用。avatar 是图片 BLOB，查询其是否存在或 length(avatar) 即可，不直接通过 JSON 查询工具返回二进制。QQ 证据使用 chat_id+msg_id，微信证据使用 chat_id+server_id，分别放入 qq_evidence / wechat_evidence；数据库各有 *_evidence_json 字段。两张消息表没有独立消息 UUID。一次查询尽量取齐当前任务字段，查询权限和资源限制继续由既有只读池和配置管理。


## 写入参数与证据

save_observation 接收 text、qq_evidence、wechat_evidence；save_profile_fact 接收 person_key、fact 及这两组证据。QQ 项是 {chat_id,msg_id}，微信项是 {chat_id,server_id}。省略某组表示空数组，旧 evidence 参数被拒绝，不自动猜测平台。这两类工具都需人工确认；当前字段反序列化并不额外查询数据库验证每条证据是否存在，调用者应引用实际查询结果中的组合键。

MCP 工具不在默认四个内置入口之内；调用方需显式连接、注册并关闭服务。当前只实现 stdio 传输和 tools 适配，不自动发现或启动桌面端 MCP 服务，也未接入 resources/prompts。远程工具默认需要确认，完整 MCP 结果会成为工具输出；它不属于桌面 code-only 错误协议。


## 检索能力现状

Embedder 目前只是生成向量的接口，尚未选择本地/API 后端，也未自动索引个人材料。VectorIndex 只在内存中保存文本块与向量并按余弦相似度排序，校验维度和有限值，同分稳定、零向量相似度为零。RetrievalError 描述索引/查询向量错误，不是具体嵌入服务错误；Chunk 可序列化不表示已接入数据库持久化。
