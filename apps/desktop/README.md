# Myrror 桌面端

桌面端使用 Tauri 2 和 SvelteKit / TypeScript，是仓库中第一个真正调用 Agent 的图形入口。页面围绕一次具体经历对话；模型需要保存观察或人物档案时，会在页面内暂停并要求确认。

先复制根目录 `.env.example` 为 `.env`，设置 `MYRROR_HOME` 本机绝对路径，再在 `apps/desktop` 下启动桌面端，然后通过侧栏底部“设置 → 供应商”添加模型；也可以提前准备 `config/providers.json`（格式见 `config/providers.json.example`）。开发命令：

```sh
npm ci
npm run tauri dev
```

`npm run check` 检查前端类型，`npm run build` 将静态页面构建到 `build/`。Windows 开发需要 Rust MSVC 工具链、Visual Studio C++ 构建工具和 WebView2。 [Tauri 环境要求](https://v2.tauri.app/start/prerequisites/)

## 配置与数据

- 应用运行配置为 `app.json`，管理 Agent 步数、输出上限、数据库连接池、查询预算与日志。完整位置规则、默认值和文件配置规则见 [应用配置与模型设置](../../docs/configuration.md)。
- 模型页面支持新增、移除、编辑、默认模型与密钥管理；空白保留已有密钥，保存后在空闲会话中应用。运行中或有待确认任务时拒绝保存；不会清空对话历史。
- 所有文件位置由 `MYRROR_HOME` 主目录确定，目录布局见配置文档。开发构建由 dotenvy 加载 `.env`，发布构建只读取进程环境变量。路径变量就绪后，没有供应商文件仍可打开设置添加模型。当前目标和 API Key 只从 `providers.json` 读取，日志只从 `app.json` 读取；不接受进程环境或命令行的临时模型覆盖。
- 桌面端复用命令行示例的单对话（id 为 `main`）：会话初始化恢复待确认执行；历史区通过分页命令从 Store 读取已完成事件，发送或确认前才把完整历史载入 Agent 会话，每轮执行结束后再写回。页面重载或应用重启后，待确认项仍可继续决定。
- 模型请求只发生在用户发送消息或确认工具之后；保存类工具必须经过确认才会执行。批准时先把执行记录从 `pending` 领取为 `running`，再执行工具；确认失败会终止并清理该执行，界面同时清空确认区并重新拉取状态，需要重新发送消息。

## Rust 命令

桌面端注册十二个命令（`src-tauri/src/commands.rs`）：

| 命令 | 用途 |
| --- | --- |
| `ui_settings` | 读取界面语言，不初始化 Agent |
| `save_ui_settings` | 独立保存界面语言，允许对话运行中修改 |
| `app_status` | 当前模型、数据库路径和待确认数量 |
| `chat_history` | 返回内存中已加载的历史与待确认消息；完整历史尚未加载时不会主动读取 Store |
| `chat_history_page` | 从 Store 分页读取用户与助手历史，首页附带待确认消息 |
| `pending_confirmations` | 恢复页面重载后仍待决定的工具调用 |
| `chat_send` | 开始一轮执行，返回最终回答或待确认项 |
| `chat_confirm` | 带着用户的批准/拒绝决定继续执行 |
| `provider_settings` | 读取供应商配置，不返回已保存密钥 |
| `save_provider_settings` | 校验、保存并应用模型连接与路由配置 |
| `general_settings` | 读取常规设置与重启提示 |
| `save_general_settings` | 保存常规设置，空闲应用 Agent 参数 |

工具调用与检查结果不属于对话消息，只在确认区展示。确认决定按工具调用 id 匹配；遗漏的确认会被后端默认拒绝，避免误写入。

## 当前边界

- 没有聊天记录导入界面，导入仍由 `crates/import` 的提取器完成。
- 文本增量没有接到 Tauri 事件上，回答在整轮结束后一次显示。
- 确认区支持整体批准或拒绝，暂不支持修改工具参数。
- 历史区只显示用户与助手消息，工具调用细节不回放到对话中。
- 已领取（`running`）的执行如果中途退出不会自动恢复，需要重新发送消息；这是为了避免重复执行写入工具。

验证命令：在 `apps/desktop` 下执行 `npm run check`、`npm run build`，在仓库根目录执行 `cargo check -p desktop`。

## 国际化

使用 svelte-i18n 管理离线中英文词典，统一通过 lib/i18n/catalog.svelte.ts 的 t 入口渲染。设置 → 常规可实时切换，不重载页面。FormatJS 格式化器按语言与文案缓存，规避依赖库格式化缓存未包含语言的问题。用户输入、模型回答、昵称与备注不自动翻译。npm run check:i18n 检查词典键、参数、复数和跨语言规则；check 与 build 已包含该检查。脚本使用 Node 24，与 CI 一致。


### 国际化与错误协议维护

`npm run check:i18n` 同时执行词典检查与前后端错误码协议检查；`check` 和 `build` 会先运行它。检查可发现词典键/参数声明不一致，但不能证明每个组件调用都传齐了 ICU 参数，仍需核对真实调用分支。

桌面命令错误仅传 `{code}`，前端按当前语言显示；旧字符串、JS Error、额外 message 字段和未知错误码不属于可显示的旧协议。语言偏好通过独立 UI 设置命令保存，不初始化 Agent，也不要求聊天空闲；启动时先使用缓存/系统语言，再异步读取 Rust 偏好。详见 [协议与国际化](../../docs/desktop-i18n-protocol-design.md)。
