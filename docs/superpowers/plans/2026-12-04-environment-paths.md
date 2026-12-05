> 历史方案：文件路径部分已由 [MYRROR_HOME 单一主目录配置](2026-12-04-single-home.md) 替代。

# Environment Paths Implementation Plan

> **For agentic workers:** Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** 文件位置只由环境变量指定，开发构建使用 dotenvy，补全供应商配置示例。

**Architecture:** ConfigPaths 在启动时读取三个必需文件路径及可选提示词路径。去掉目录发现、JSON 路径字段及配置文件之间的位置推导。运行参数和供应商配置仍存 JSON，保留原有保存流程。

**Tech Stack:** Rust、dotenvy、现有 Serde / Tauri。

**Spec:** 本次用户要求及附件 config/files.rs；明确要求简化为环境变量、开发 .env、忽略私有文件并扩展示例。

## Constraints and Review Focus

- 不修改或输出真实凭据，不迁移数据库；本机 .env 显式保留原有路径。
- 环境变量优先于开发 .env；发布构建不自动加载 .env。
- 缺失或空路径直接报错；不猜测默认位置。
- 设置保存不能把运行参数写进供应商文件或数据库；保留简单的重复路径检查。
- 测试通过子进程隔离环境，不在并行测试中修改进程环境。

## Tasks

- [x] 为缺失路径及配置示例补充失败测试，验证现有实现不满足新要求。
- [x] 实现 ConfigPaths::from_env 与开发环境加载，更新桌面、CLI、测试及 JSON 字段。
- [x] 创建 .env / .env.example，补全 providers.json.example，更新配置文档与旧说明。
- [x] 运行相关 Rust 测试、格式与差异检查，验证 .env 被忽略且示例可校验；不提交。

## Verification

- 修改前的三个新增契约测试失败，分别对应路径缺失未报错、供应商路径推导 app.json、示例缺少 extraBody。
- cargo test --workspace --offline：85 个测试通过，文档测试通过。
- cargo run -p agent --example check_config --offline：本机 .env 与供应商配置校验通过，不打开数据库、不发送模型请求。
- cargo fmt --all --check、git diff --check 通过；.env 被忽略且未跟踪，.env.example 可提交。
- 独立只读复核未发现明确问题。Clippy 的桌面 commands.rs 持锁、Tauri 宏调用进程退出警告属于已有代码，不在本次改造范围。
- Ruling: 环境变量仅决定路径，运行参数与供应商仍使用 JSON — 对应用户附件的路径模块，并保留现有设置保存功能。
- Ruling: 保留唯一外部提示词入口 MYRROR_INSTRUCTIONS；未设置使用内置提示词，空值和读取失败不回退。
