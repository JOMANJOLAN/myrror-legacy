> 历史阶段记录：正文中的统一 chat_*、消息 UUID、混合引用或 import 直接写 Store 等内容，不代表当前接口。现行设计以 [平台资料](../../platform-chat-storage.md)、[crate 职责](../../crate-boundaries.md) 和 [数据库结构](../../database-schema.md) 为准；正文仅保留当时的决策与验证结果。

# Input Data Models Implementation Plan

> 本文保留为历史实施计划。现行接口见 [crate 职责](../../crate-boundaries.md) 与 [平台聊天资料](../../platform-chat-storage.md)。

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在 `common` crate 中建立 Myrror 输入层数据模型（QQ/微信聊天记录、日记、笔记、线下经历），带 serde 序列化与文件级文档注释。

**Architecture:** 每种数据形式一个独立文件一个 struct；统一 derive `Serialize, Deserialize, Clone, Debug, PartialEq`（无 JsonSchema）；时间 `i64` unix 秒，类型码/ID 无符号化；QQ 内容元素用 `#[serde(tag = "type")]` 枚举 + `#[serde(other)]` 兜底。

**Tech Stack:** Rust 2024 edition，`serde`（derive）+ `serde_json`（均通过 workspace 依赖继承）。

**Spec:** [docs/superpowers/specs/2026-11-28-input-data-models-design.md](../specs/2026-11-28-input-data-models-design.md)

## Global Constraints

- 每个 struct 统一 derive：`#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]`（**不加** `JsonSchema`）。
- 时间戳字段一律 `i64`（unix 秒）；非负类型码/ID 用 `u32`/`u64`；`is_sender` 用 `bool`。
- 依赖仅 `serde`（`workspace = true`，derive feature 已由 workspace 声明）+ `serde_json`（`workspace = true`）。
- 每个 model 一个文件，统一放在 `crates/common/src/input/` 子模块下；文件级 `//!` 讲建模意图、数据来源与消费者约定，struct/字段级 `///` 承载具体语义。
- `Thought`（零散感想）并入 `Note`；`ManualEntry` 代表线下经历/手动补充。
- crate 名保持 `common`，不改名。

## Verification

- 不写单元测试：纯数据结构，serde 往返正确性由 serde 库保证；真实解析正确性由后续 `import` crate 验证。
- 每个任务用 `cargo check -p common` 验证编译通过（derive 宏在编译期展开，`cargo check` 即验证 `Serialize/Deserialize/Clone/Debug/PartialEq`、`#[serde(tag = "type")]`、`#[serde(other)]` 等属性组合合法）。

---

### Task 1: crate 依赖 + input 子模块 + WeChatMessage

**Files:**
- Modify: `crates/common/Cargo.toml`
- Modify: `crates/common/src/lib.rs`
- Create: `crates/common/src/input/mod.rs`
- Create: `crates/common/src/input/wechat_message.rs`

- [ ] **Step 1: 加依赖** `crates/common/Cargo.toml` 的 `[dependencies]`：
  ```toml
  serde = { workspace = true }
  serde_json = { workspace = true }
  ```
- [ ] **Step 2: 实现 `WeChatMessage`**（`crates/common/src/input/wechat_message.rs`，含 `//!` 模块注释与 `///` 字段注释）。字段：`local_id: u64`, `talker_id: String`, `msg_type: u32`, `sub_type: u32`, `is_sender: bool`, `timestamp: i64`, `str_content: String`, `status: Option<u64>`, `remark: Option<String>`, `nick_name: Option<String>`, `sender: Option<String>`。
- [ ] **Step 3: 改 lib.rs 与 input/mod.rs** 删样板 `add`；`lib.rs` 加 crate 级 `//!`、`pub mod input;`、re-export；`input/mod.rs` 加输入层 `//!` 说明、模块声明与 re-export。
- [ ] **Step 4: 验证** `cargo check -p common` 通过。

---

### Task 2: QQ 模型（QqMessage + QqSender + QqChatInfo + QqContentElement）

**Files:**
- Create: `crates/common/src/input/qq_message.rs`
- Modify: `crates/common/src/input/mod.rs`

- [ ] **Step 1: 实现四个类型**（`input/qq_message.rs`，含 `//!` 与 `///` 注释）：
  - `QqContentElement`：`#[serde(tag = "type", rename_all = "snake_case")]` 枚举，变体 `Text { text: String }`、`Image { file: Option<String>, url: Option<String>, sub_type: Option<u32> }`、`Face { id: Option<String>, name: Option<String> }`、`File { file: Option<String>, name: Option<String>, size: Option<u64> }`、`Record { file: Option<String>, url: Option<String>, time: Option<u32> }`、`Video { file: Option<String>, url: Option<String> }`、`#[serde(other)] Other`（单元变体——serde 的 `#[serde(other)]` 只支持单元变体）。
  - `QqSender`：`uid: String`, `uin: Option<String>`, `name: String`, `nickname: Option<String>`, `group_card: Option<String>`, `remark: Option<String>`。
  - `QqChatInfo`：`name: String`, `chat_type: String`, `self_uid: Option<String>`, `self_uin: Option<String>`, `peer_uid: Option<String>`, `peer_uin: Option<String>`, `participant_count: Option<u64>`。
  - `QqMessage`：`id: String`, `seq: String`, `timestamp: i64`, `sender: QqSender`, `message_type: String`, `content: Vec<QqContentElement>`, `recalled: bool`, `system: bool`, `raw_message: Option<serde_json::Value>`。
- [ ] **Step 2: 改 input/mod.rs** `pub mod qq_message;` + `pub use qq_message::{QqMessage, QqSender, QqChatInfo, QqContentElement};`。
- [ ] **Step 3: 验证** `cargo check -p common` 通过（重点：`#[serde(other)]` 单元变体与 `raw_message: Option<serde_json::Value>` 编译合法）。

---

### Task 3: DiaryEntry + Note + ManualEntry

**Files:**
- Create: `crates/common/src/input/diary_entry.rs`
- Create: `crates/common/src/input/note.rs`
- Create: `crates/common/src/input/manual_entry.rs`
- Modify: `crates/common/src/input/mod.rs`

- [ ] **Step 1: 实现三个 struct**（各含 `//!` 与 `///` 注释）：
  - `DiaryEntry`：`written_at: i64`, `title: Option<String>`, `content: String`, `tags: Vec<String>`。
  - `Note`：`created_at: i64`, `content: String`, `tags: Vec<String>`。
  - `ManualEntry`：`happened_at: i64`, `title: Option<String>`, `content: String`, `people: Vec<String>`, `tags: Vec<String>`。
- [ ] **Step 2: 改 input/mod.rs** `pub mod diary_entry; pub mod note; pub mod manual_entry;` + 对应 `pub use`。
- [ ] **Step 3: 验证** `cargo check -p common` 通过。
