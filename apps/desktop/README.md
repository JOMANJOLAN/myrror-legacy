# Myrror 桌面端

桌面端使用 Tauri 2 和 SvelteKit / TypeScript，是仓库中第一个真正调用 Agent 的图形入口。页面围绕一次具体经历对话；模型需要保存观察或人物档案时，会在页面内暂停并要求确认。

在 `apps/desktop` 下启动桌面端，然后通过侧栏底部“设置 → 供应商”添加模型；也可以提前准备 `config/providers.json`（格式见 `config/providers.json.example`）。开发命令：

```sh
npm ci
npm run tauri dev
```

`npm run check` 检查前端类型，`npm run build` 将静态页面构建到 `build/`。Windows 开发需要 Rust MSVC 工具链、Visual Studio C++ 构建工具和 WebView2。 [Tauri 环境要求](https://v2.tauri.app/start/prerequisites/)

## 配置与数据

- 应用运行配置为 `app.json`，管理 Agent 步数、输出上限、数据库连接池、查询预算、提示词与日志。完整位置规则、默认值和环境变量覆盖见 [应用配置与模型设置](../../docs/configuration.md)。
- 模型页面支持新增、移除、编辑、默认模型与密钥管理；空白保留已有密钥，保存后在空闲会话中应用。运行中或有待确认任务时拒绝保存；不会清空对话历史。
- `MYRROR_TARGET`、`MYRROR_PROVIDERS`、`MYRROR_DB` 继续覆盖模型选择、模型文件、数据库位置。桌面安装版可以在没有模型文件时打开设置，使用 Tauri 应用配置目录。
- 桌面端复用命令行示例的单对话（id 为 `main`）：启动时从 Store 恢复已完成的事件和待确认执行，每轮执行结束后再写回。页面重载或应用重启后，待确认项仍可继续决定。
- 模型请求只发生在用户发送消息或确认工具之后；保存类工具必须经过确认才会执行。批准时先把执行记录从 `pending` 领取为 `running`，再执行工具；确认失败会终止并清理该执行，界面同时清空确认区并重新拉取状态，需要重新发送消息。

## Rust 命令

前端调用九个命令（`src-tauri/src/commands.rs`）：

| 命令 | 用途 |
| --- | --- |
| `app_status` | 当前模型、数据库路径和待确认数量 |
| `chat_history` | 恢复用户与助手的历史消息 |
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
