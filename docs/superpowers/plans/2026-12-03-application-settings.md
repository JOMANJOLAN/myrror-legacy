# Application Settings Implementation Plan

> **For agentic workers:** Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox syntax for tracking.

**Goal:** 将运行参数接入 JSON 配置，并提供可保存、可应用的大模型设置界面。
**Architecture:** Store 拥有数据库/查询选项，agent 配置层负责文件发现、默认值和 Agent 参数，desktop 负责无密钥回传的设置接口与运行态更新。前端继续使用现有组件。
**Tech Stack:** Rust、serde、serde_json、SQLx、tracing-subscriber、Svelte 5、现有 Bits UI。
**Spec:** docs/superpowers/specs/2026-12-03-application-settings-design.md

## Global Constraints
- 保留 main 和已有未提交改动，不提交推送。
- SQL 小写，长文本使用 concat! 与原始字符串，遵守现有空行风格。
- 只读/人工确认等业务约束保留为代码规则，默认查询池上限 4。
- 不回传已保存的 API key，不记录请求密钥。

## Tasks
- [x] 1. crates/store/src/config.rs：默认配置、校验、配置化连接池和 QueryConfig；测试非默认查询限制与池大小。
- [x] 2. crates/agent/src/config.rs 与 config/：AppConfig/路径/提示词/日志；接入 Agent 执行和 CLI；测试默认、覆盖和非法配置。
- [x] 3. desktop settings.rs/session.rs/commands.rs：模型 DTO、密钥合并、保存与生效、首次启动和忙碌保护；测试密钥及保存失败行为。
- [x] 4. ModelSettings.svelte、API/types/page：模型列表、编辑、保存反馈、诊断；集中 UI 常量和持久化侧栏偏好。
- [x] 5. 运行 Rust 测试、Clippy、desktop check、npm check/build，并验证界面；补充使用说明。

## Review Focus
- 没有 models.json 时仍能配置首个模型。
- 空白密钥不会覆盖已有密钥，原始密钥不会出现在读取 DTO。
- 保存失败不改变运行 Agent，待确认调用不会被丢弃。
- 相对路径不依赖启动目录，环境变量覆盖可见。
- 工具描述与执行限制使用同一份 QueryConfig。

## 执行与复查记录

- 保留 main 和已有改动，不提交推送；未读取或改写用户的实际模型凭据。
- 配置文件使用现有 JSON 生态；保留模型文件兼容读取，桌面保存为规范映射。
- 只读查询的连接等待与执行预算分开计算，工具描述从实际 QueryConfig 生成。
- 复查修正：新建同名模型不继承已移除配置的密钥；旧 MYRROR_MODELS 的默认数据库位置保持兼容；未初始化会话也检查持久化待确认任务。三项均先复现失败再验证修复。
- 临时 Store 显式关闭共享池后再清理，避免 Windows 文件占用。
- 异步设置锁有意覆盖候选构建、保存和应用过程；局部注明 Clippy 例外，确保对话不会看到部分更新。
- 浏览器验证：663px 窗口中打开设置、新增、改名与默认选择联动、移除、取消返回；保存通过 Rust 接口测试验证，未使用真实服务端密钥或发送模型请求。
- 额外请求 JSON 仍按既有操作分组格式编辑；运行参数修改需重启，模型设置可在空闲时应用。

## 验证结果

- `cargo test -p agent -p store -p desktop --offline`：48 项测试通过。
- `cargo clippy -p agent -p store -p desktop --all-targets --offline`：成功，保留已有 needless_question_mark、命令处理会话锁和 Tauri 宏警告。
- `npm --prefix apps/desktop run check`：0 errors / 0 warnings。
- `npm --prefix apps/desktop run build`：静态生产构建通过。
- `git diff --check`：通过。
- 浏览器预览操作验证通过；未做真实模型 API 调用或原生窗口内的端到端发送验证。
