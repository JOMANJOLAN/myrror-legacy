# Agent 内置工具

当前工具箱只包含四个入口：

| 工具 | 用途 | 人工确认 |
| --- | --- | --- |
| `query_database` | 对公开资料表执行一条只读 SQLite 查询 | 无需 |
| `get_environment` | 读取当前时间、缓存的系统参数和当前执行状态 | 无需 |
| `save_observation` | 保存观察与证据引用 | 需要 |
| `save_profile_fact` | 保存人物档案条目与证据引用 | 需要 |

## 统一查询

`query_database` 接收 `sql` 与可省略的 `parameters` 数组，参数绑定采用 `?` 占位符。参数支持 null、布尔值、有符号 64 位整数、浮点数和字符串，不支持对象与数组值。

```json
{
  "sql": "select person_key, fact, evidence_json from profile_facts where person_key = ? order by updated_at desc limit 20",
  "parameters": ["Alice"]
}
```

返回 `columns`、`rows`、`truncated`。行以数组形式返回，列名即使重复也不会丢失。BLOB 结果需要显式转换为文本，例如 `hex(...)`。如果结果被截断，模型应缩小时间范围、增加过滤或改为聚合，不能把当前结果当成全集。

模型每次请求都能从工具描述看到应用表结构，定义直接使用现有迁移文件。常用资料表包括：

- `wechat_messages`
- `qq_chats`
- `qq_messages`
- `observations`
- `actions`
- `profile_facts`

时间戳使用 Unix 秒。QQ 消息与会话按 `chat_key` 关联，微信按 `talker_id` 区分会话。QQ 消息内容存储在 `content_json`；证据引用存储在 `evidence_json`。模型可使用 SQLite JSON 标量函数读取 JSON 内容。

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

环境信息使用 `sysinfo`，仅启用 `system` 功能。Store 的数据库连接与执行仅使用 `sqlx`，不再依赖 `rusqlite`。项目导入模块原有的 rusqlite 不受影响。
