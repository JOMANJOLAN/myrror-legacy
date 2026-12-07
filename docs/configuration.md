# 应用配置与供应商设置

Myrror 独立保存自己的配置，供应商结构参考 cc-switch：一个供应商保存一套 URL 与 API Key，其下管理多个模型。旧 `models.json`、provider 数组和扁平模型映射已经弃用，不进行兼容读取或自动转换。

`app.json` 管理运行参数，`providers.json` 保存供应商、模型、路由与当前目标。缺少 `app.json` 时使用默认值；缺少供应商文件时仍可进入桌面设置添加供应商。非法字段和越界参数会报错。

## 文件位置与开发环境

文件位置只由一个环境变量 `MYRROR_HOME` 决定，表示 Myrror 的配置与数据主目录。变量缺失或为空时启动报错；相对目录以进程工作目录为基准，建议使用绝对路径。不自动搜索主目录，也不回退到 Tauri 应用目录。

| 相对于 MYRROR_HOME 的路径 | 用途 |
| --- | --- |
| `config/app.json` | 应用运行参数；不存在时使用默认值 |
| `config/providers.json` | 供应商、模型与路由；不存在时可在桌面设置创建 |
| `myrror.db` | 应用 SQLite 数据库 |
| `config/prompts/reflection.md` | 外部复盘提示词；不存在时使用内置提示词 |

提示词文件存在但无法读取时仍会报错，不掩盖权限或其他 IO 错误。内容修改后需重启或重新应用 Agent。

开发步骤：

1. 将根目录 `.env.example` 复制为 `.env`，把 `MYRROR_HOME` 设为主目录的绝对路径。沿用本仓库现有配置与数据库时，设置为仓库根目录即可。
2. 将 `config/providers.json.example` 复制到主目录下的 `config/providers.json`，填写模型设置，并在本机文件的 `apiKey` 中保存密钥；示例保持 `apiKey: null`，不含真实凭据。已有文件若含 `apiKeyEnv`，需手动删除该字段并填写 `apiKey`。
3. 可将 `config/app.json.example` 复制到主目录下的 `config/app.json`；文件不存在时使用默认值，设置保存时创建。
4. 启动 CLI 或桌面开发命令。开发构建通过 dotenvy 从工作目录向父目录寻找 `.env`，已设置的进程环境变量优先。

`.env` 与真实配置文件已被 Git 忽略，示例中不填写真实密钥。发布构建不自动读取 `.env`，在系统环境或启动脚本中设置 `MYRROR_HOME` 即可确定所有文件位置。改变主目录后需重启应用；设置界面不修改目录。

旧的 `MYRROR_ROOT`、`MYRROR_CONFIG`、`MYRROR_PROVIDERS`、`MYRROR_DB`、`MYRROR_INSTRUCTIONS` 均不再读取。迁移已有设置时，让 `MYRROR_HOME` 指向现有目录即可，程序不自动移动文件。应用仅使用 `MYRROR_HOME` 作为环境配置入口；`MYRROR_TARGET`、`RUST_LOG` 和模型密钥环境变量不再覆盖设置。模型目标以 `providers.json` 的 `currentTarget` 为准，日志使用 `app.json` 的 `logging.filter`；聊天示例也不接受命令行临时模型目标。JSON 中的旧 `agent.providers_file`、`agent.instructions_file`、`database.path` 字段也不再支持。

## 运行参数

| 配置项 | 默认值 | 用途 |
| --- | --- | --- |
| `ui.locale` | system | 界面语言：system、zh-CN、en；独立保存并实时生效，不要求对话空闲 |
| `agent.max_steps` | 10 | 每次执行的最大循环次数，允许 1–1000 |
| `agent.max_output_tokens` | null | 每次模型请求的输出 token 上限；null 使用服务端默认 |
| `database.write_pool.max_connections` | 5 | 业务连接池上限；内存测试库固定 1 个以保持数据 |
| `database.query_pool.max_connections` | 4 | 独立只读查询池上限 |
| `database.query_pool.acquire_timeout_ms` | 2000 | 等待查询连接的超时 |
| `database.query_pool.busy_timeout_ms` | 100 | SQLite 锁等待上限 |
| `database.query_pool.max_lifetime_ms` | null | 查询连接寿命；null 不设置 |
| `database.query_pool.idle_timeout_ms` | null | 查询连接空闲回收时间；null 不设置 |
| `database.journal_mode` | wal | wal 或 delete |
| `query.max_rows` | 200 | 返回行数上限 |
| `query.max_result_bytes` | 65536 | 结果 JSON 字节上限 |
| `query.max_sql_bytes` | 16384 | 输入 SQL 字节上限 |
| `query.max_parameters` | 128 | 参数数量上限 |
| `query.max_parameter_bytes` | 65536 | 参数 JSON 字节上限 |
| `query.max_columns` | 128 | 结果列数上限 |
| `query.max_vm_steps` | 1000000 | SQLite VM 指令预算，按 1000 条间隔检查 |
| `query.budget_ms` | 2000 | 获得连接后的执行预算，不含连接等待 |
| `logging.filter` | info | tracing 日志过滤表达式 |


参数在加载配置或打开 Store 时校验。旧 `query.max_nesting` 随 policy 移除，不再支持。Agent 查询使用只读池和资源预算，SQL 直接交给 SQLite，不维护表或函数白名单。结果大小上限不等于 SQLite 引擎的内存硬上限。

常规设置开放执行步数、输出上限、日志和查询/池的常用参数。Agent 参数可在空闲时应用；查询、连接池、日志保存后提示重启。未展示的高级字段保留原值；文件路径独立于 JSON 与界面设置。外部提示词固定从 `MYRROR_HOME/config/prompts/reflection.md` 读取；内容修改后需重启或重新应用 Agent。

## 供应商结构

```json
{
  "providers": {
    "supplier-id": {
      "id": "supplier-id",
      "name": "我的供应商",
      "providerType": "custom",
      "baseUrl": "https://api.example.com/v1",
      "apiKey": null,
      "protocol": "chat_completions",
      "models": [
        {"id": "model-id", "model": "actual-remote-model", "stream": false}
      ]
    }
  },
  "routes": {},
  "currentTarget": "model:supplier-id:model-id"
}
```

字段名采用 cc-switch 风格的 camelCase。供应商的 `id` 和各模型的 `id` 是稳定引用；供应商名称 `name`、实际模型名称 `model` 可以编辑，改名不会让路由指向其他配置。桌面新增时自动生成 ID；手动编写可使用不含冒号的固定名称。每个供应商还支持 `websiteUrl`、`notes`、`sortIndex`，模型支持 `extraBody`。

API Key 配在供应商层，所有下属模型共享，模型中不重复保存凭据。读取界面只返回 `hasApiKey`，不返回已保存密钥。留空保留、填写替换、勾选清除；新增供应商不会继承别的供应商密钥。修改 URL 的站点时需重新填写或明确清除旧密钥。Key 以明文保存在本机配置文件，没有接入系统钥匙串。

凭据仅从 `providers.json` 的 `apiKey` 读取，不读取密钥环境变量，也不继承 SDK 的 `OPENAI_API_KEY`、组织或项目默认值。`apiKey: null` 适用于无需认证的本地接口。旧 `apiKeyEnv` 字段会被拒绝；请在本机手动改为 `apiKey`，程序不读取环境中的密钥来自动迁移。

每个模型的 `extraBody` 使用实际客户端操作名分组：

```json
{
  "ChatCompletionClient::complete": {"thinking": {"type": "disabled"}},
  "ChatCompletionClient::stream": {"thinking": {"type": "disabled"}}
}
```

额外 JSON 会返回编辑器，不应把凭据放在这里。当前只实现 Chat Completions；供应商类型用于字段提示，不代表已实现 Anthropic、Responses 等其他接口。DeepSeek 的 Anthropic 地址需映射成其 Chat Completions 地址后使用，Claude 客户端的上下文标记不直接作为实际模型名称发送。

## 路由与当前目标

```json
{
  "routes": {
    "daily": {
      "name": "日常复盘",
      "targets": ["model:supplier-id:model-id", "model:backup-id:model-id"],
      "failover": true,
      "requestTimeoutMs": 60000,
      "streamIdleTimeoutMs": 120000,
      "failureThreshold": 3,
      "cooldownMs": 30000
    }
  },
  "currentTarget": "route:daily"
}
```

目标使用 `model:<供应商 ID>:<模型 ID>` 或 `route:<路由 ID>`。路由成员只能引用模型，不能引用其他路由，且不允许重复。界面可加入、移出、上移和下移目标。默认目标和输入框旁的切换器均支持供应商模型与命名路由。

关闭故障转移只构建并调用第一项；开启后按队列顺序尝试，每个成员每次调用最多尝试一次。连接错误、超时、HTTP 408/429/5xx 可切换；认证和参数等确定性错误直接返回。HTTP 错误在 SDK 中间件入口保留状态码并丢弃正文，避免上游响应进入日志或错误消息。

流式首块前可以切换；获得首块后不重放请求，后续错误或块间超时直接终止。路由可混用流式与非流式模型，后者转换成单个完整数据块。连续瞬时失败达到阈值后进入冷却，到期只允许一个恢复探测，取消或丢弃会释放探测名额。状态属于路由实例，重新应用或重启后重置。

路由位于 Myrror 的 Rust ChatModel 层，不另开 HTTP 代理端口，也不修改 cc-switch 或其他应用的配置。供应商、模型、路由与当前目标存于同一文件，通过临时文件和重命名原子替换。保存前校验并构建候选 Agent，忙碌、待确认和修订冲突时拒绝保存，保留对话历史。

## 验证配置与界面

在桌面“设置”中可查看供应商、路由与常规参数。按钮优先使用 Lucide 图标，保留悬停提示和无障碍名称；供应商、模型、路由等选项保留文字。浏览器预览可以编辑，但保存需要桌面环境。

`cargo run -p agent --example check_config` 只加载、校验供应商并构建客户端，不打开应用数据库，不调用模型，不打印密钥。

界面常量集中于 `apps/desktop/src/lib/config/ui.ts`；侧栏宽度和折叠状态保存在本机 WebView 的 localStorage。

源码参考与适配记录见 `docs/superpowers/specs/2026-12-03-settings-routing-design.md`。新测试使用虚构供应商和本地虚构 HTTP 服务，不依赖真实凭据。

## 界面语言

设置 → 常规 → 界面语言可选择跟随系统、简体中文、English。桌面端通过独立 ui_settings / save_ui_settings 命令读写 app.json 的 ui.locale，不初始化 Agent 或访问聊天库；配置保存复用现有互斥锁及单文件原子替换。语言修改不重建页面，已编辑表单保留；保存后只有版本匹配的设置草稿会跟进新 revision，避免掩盖外部修改冲突。浏览器预览使用本地缓存模拟偏好，桌面端以配置文件为准。
