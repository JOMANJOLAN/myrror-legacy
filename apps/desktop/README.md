# Myrror 桌面端

桌面端使用 Tauri 2 和 SvelteKit / TypeScript，是仓库中第一个真正调用 Agent 的图形入口。页面围绕一次具体经历对话；模型需要保存观察或人物档案时，会在页面内暂停并要求确认。

在仓库根目录准备好 `config/models.json`（格式见 `config/models.json.example`），然后在 `apps/desktop` 下执行：

```sh
npm ci
npm run tauri dev
```

`npm run check` 检查前端类型，`npm run build` 将静态页面构建到 `build/`。Windows 开发需要 Rust MSVC 工具链、Visual Studio C++ 构建工具和 WebView2。 [Tauri 环境要求](https://v2.tauri.app/start/prerequisites/)

## 配置与数据

- 模型配置默认从当前目录向上查找 `config/models.json`；也可用 `MYRROR_MODELS` 指定绝对路径。选择哪个模型由 `MYRROR_MODEL` 决定，未设置时按模型 id 排序取第一个，重启后保持一致。
- 应用数据写在本地 SQLite，默认路径为 `config/models.json` 所在项目根目录下的 `myrror.db`，CLI 与桌面端共用这套解析逻辑，可用 `MYRROR_DB` 覆盖。如果 `MYRROR_MODELS` 指向其他目录布局，默认库会按该配置文件的上两级推导，此时应显式设置 `MYRROR_DB`。数据库文件含个人材料，已由根目录 `.gitignore` 排除。
- 桌面端复用命令行示例的单对话（id 为 `main`）：启动时从 Store 恢复已完成的事件和待确认执行，每轮执行结束后再写回。页面重载或应用重启后，待确认项仍可继续决定。
- 模型请求只发生在用户发送消息或确认工具之后；保存类工具必须经过确认才会执行。批准时先把执行记录从 `pending` 领取为 `running`，再执行工具；确认失败会终止并清理该执行，界面同时清空确认区并重新拉取状态，需要重新发送消息。

## Rust 命令

前端调用五个命令（`src-tauri/src/commands.rs`）：

| 命令 | 用途 |
| --- | --- |
| `app_status` | 当前模型、数据库路径和待确认数量 |
| `chat_history` | 恢复用户与助手的历史消息 |
| `pending_confirmations` | 恢复页面重载后仍待决定的工具调用 |
| `chat_send` | 开始一轮执行，返回最终回答或待确认项 |
| `chat_confirm` | 带着用户的批准/拒绝决定继续执行 |

工具调用与检查结果不属于对话消息，只在确认区展示。确认决定按工具调用 id 匹配；遗漏的确认会被后端默认拒绝，避免误写入。

## 当前边界

- 没有聊天记录导入界面，导入仍由 `crates/import` 的提取器完成。
- 文本增量没有接到 Tauri 事件上，回答在整轮结束后一次显示。
- 确认区支持整体批准或拒绝，暂不支持修改工具参数。
- 历史区只显示用户与助手消息，工具调用细节不回放到对话中。
- 已领取（`running`）的执行如果中途退出不会自动恢复，需要重新发送消息；这是为了避免重复执行写入工具。

验证命令：在 `apps/desktop` 下执行 `npm run check`、`npm run build`，在仓库根目录执行 `cargo check -p desktop`。
