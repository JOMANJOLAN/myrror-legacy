> 历史阶段记录：正文中的统一 chat_*、消息 UUID、混合引用或 import 直接写 Store 等内容，不代表当前接口。现行设计以 [平台资料](../../platform-chat-storage.md)、[crate 职责](../../crate-boundaries.md) 和 [数据库结构](../../database-schema.md) 为准；正文仅保留当时的决策与验证结果。

# 输入数据模型设计（Input Data Models）

> 本文记录历史设计。现行接口见 [crate 职责](../../crate-boundaries.md) 与 [平台聊天资料](../../platform-chat-storage.md)。

日期：2026-11-28

## 意图

在 `myrror-common`（`crates/common`）中建立 Myrror 的**输入层**数据模型：QQ/微信聊天记录、日记、笔记、零散感想等一手材料的 Rust 结构，供 `import` crate 反序列化各提取工具的输出、`agent` crate 后续使用。

## 目标 / 非目标

- **目标**：每种数据形式一个 struct，忠实对齐主流提取工具的输出；数值类型尽量无符号化以保证类型安全；可 serde 序列化/反序列化。
- **非目标**：不做分析层（Observation / Action / 修订记录）；不做存储层规范化（时间保持原始 `i64`，不转 `DateTime`）；不引入 JsonSchema（输入层不是 LLM 的输出，JsonSchema 留到分析层再上）。

## 约束

- 时间统一用 `i64` unix 秒（生态约定，chrono/`SystemTime` 都用 `i64`）。
- 类型码/自增 ID 等非负值用 `u32`/`u64`。
- 统一 derive：`Serialize, Deserialize, Clone, Debug, PartialEq`（**无 JsonSchema**）。
- 依赖仅 `serde`（derive feature）+ `serde_json`。

## 方案

曾考虑「统一 `Material` + `Source` 枚举」与「按来源拆分 struct」，最终选定**每种数据形式一个 struct**（用户拍板）：日记/笔记/感想是"一个人的记录"，没有 sender/session/is_group 等消息语义，硬塞进一个带 `Source` 枚举的消息结构不合理。

## 模型清单

每个 model 一个文件，统一放在输入层子模块 `input` 下：

```
crates/common/src/
├── lib.rs               // crate 文档 + `pub mod input;` + re-export
└── input/
    ├── mod.rs           // 输入层说明、约定、模块声明与 re-export
    ├── wechat_message.rs    // WeChatMessage
    ├── qq_message.rs        // QqMessage + QqSender + QqChatInfo + QqContentElement
    ├── diary_entry.rs       // DiaryEntry
    ├── note.rs              // Note（含零散感想 Thought）
    └── manual_entry.rs      // ManualEntry（线下经历/手动补充）
```

### WeChatMessage（对齐留痕 / WeChatMsg 的 CSV 列）

字段（CSV 列：`localId, TalkerId, Type, SubType, IsSender, CreateTime, Status, StrContent, StrTime, Remark, NickName, Sender`）：

| 字段 | 类型 | 说明 |
|---|---|---|
| `local_id` | `u64` | 本地消息 id |
| `server_id` | `u64` | 平台消息 ID（`server_id`），必需且非 0；去重键为 `(talker_id, server_id)` |
| `talker_id` | `String` | 对方/群的 wxid（同一人不同备份版本可能不同） |
| `msg_type` | `u32` | Type 码 |
| `sub_type` | `u32` | SubType 码（两者合起来才是消息类型） |
| `is_sender` | `bool` | `1` = 我发的（导入时 0/1 → bool） |
| `timestamp` | `i64` | CreateTime，unix 秒 |
| `str_content` | `String` | 文本，或图片/语音/链接的 XML |
| `status` | `Option<u64>` | 状态码，常为空 |
| `remark` | `Option<String>` | 备注名 |
| `nick_name` | `Option<String>` | 昵称 |
| `sender` | `Option<String>` | 群消息里真正发送者的 wxid，私聊为 `None` |

### QqMessage（对齐 qq-chat-exporter 的 JSON）

| 类型 | 字段 |
|---|---|
| `QqMessage` | `id: String`, `seq: String`, `timestamp: i64`, `sender: QqSender`, `message_type: String`, `content: Vec<QqContentElement>`, `recalled: bool`, `system: bool`, `raw_message: Option<serde_json::Value>` |
| `QqSender` | `uid: String`, `uin: Option<String>`(QQ 号), `name: String`, `nickname: Option<String>`, `group_card: Option<String>`(群名片), `remark: Option<String>` |
| `QqChatInfo` | `name: String`, `chat_type: QqChatType`, `self_uid: Option<String>`, `self_uin: Option<String>`, `peer_uid: Option<String>`, `peer_uin: Option<String>`, `participant_count: Option<u64>` |
| `QqChatType` | 枚举 `Group` / `Private` / `Temp` / `Other(String)`，经 `#[serde(from = "String", into = "String")]` 与字符串互转 |
| `QqContentElement` | 见下 |
| `QqContentKind` | 见下 |

`QqContentElement`：`#[serde(untagged)]` 包装枚举——`Known(QqContentKind)` 承载已识别元素，`Unknown(serde_json::Value)` 原样保留未识别元素。不用 `#[serde(other)]`：它只支持单元变体、带不了内容。

`QqContentKind`：`#[serde(tag = "type")]` 内部标记枚举，变体 `Text / Image / Face / File / Record / Video`。

取舍：已知 `type` 但字段形状不符时也会落到 `Unknown`（而不是报错），这是为「导入宁可保留原始数据、不因局部结构变化丢整条记录」而做的选择。`message_type` 的取值集合未见文档，保留为 `String`。

### DiaryEntry（日记）

| 字段 | 类型 |
|---|---|
| `written_at` | `i64`（unix 秒） |
| `title` | `Option<String>` |
| `content` | `String` |
| `tags` | `Vec<String>` |

### Note（笔记 + 零散感想 Thought 合并）

| 字段 | 类型 |
|---|---|
| `created_at` | `i64`（unix 秒） |
| `content` | `String` |
| `tags` | `Vec<String>` |

### ManualEntry（线下经历 / 手动补充）

| 字段 | 类型 |
|---|---|
| `happened_at` | `i64`（unix 秒） |
| `title` | `Option<String>` |
| `content` | `String` |
| `people` | `Vec<String>` |
| `tags` | `Vec<String>` |

## 约定

- **注释分层**：文件级 `//!` 讲这一层的建模意图、数据来源与消费者约定（如某个 id 不稳定、
  哪些字段只在特定场景有值、导入时做了哪些转换）；struct 与字段的 `///` 注释承载具体语义。
  字段级的细节不堆在文件头。
- 时间戳统一 `i64`（unix 秒）；`Thought` 并入 `Note`；`ManualEntry` 为线下经历/手动补充这一独立输入形式。

## 代码风格

- **模块布局**：`input.rs` + `input/` 目录，不使用 `mod.rs`。由 workspace 级 clippy lint
  `mod_module_files` 强制。lint 级别只能写在根 `Cargo.toml` 的 `[workspace.lints.clippy]`
  （各 crate 以 `[lints] workspace = true` 接入）——`clippy.toml` 只配置 lint 的**参数**
  （阈值、MSRV、`disallowed-methods` 等），不能设置 lint 级别。
- **`use` 位置**：全部置于文件顶部；按 `crate::` → 外部 crate → `std::` → 子模块分组，组间空行，
  子模块组以 `// sub mod` 注释隔开。模块文件内引用兄弟模块须写 `use self::submod::…`。
- **`pub mod` / `pub use`**：置于文件末尾，先全部 `pub mod`，再全部 `pub use`，同样分组建式。
- **格式化**：`cargo fmt` 默认 `group_imports = "Preserve"`，会原样保留手写分组，也不会移动
  末尾的模块声明。同一 crate 的 import 合并成 `use std::{fs::{…}, io::{…}}` 需运行
  `cargo fmt -- --config imports_granularity=Crate`。该配置项写入 `rustfmt.toml` 在 stable
  工具链上会被忽略并告警（stable 也没有 `--unstable-features` 开关），只有经命令行传入才生效；
  因此仓库不保留 `rustfmt.toml`，若将来引入 nightly，可改为配置文件 + `cargo +nightly fmt`。
- **工具能力边界**：`mod.rs` 禁用与 import 合并可机器检查；「`use` 置顶」「`pub mod`/`pub use`
  末尾」rustfmt 不会移动、也无对应 lint，只能靠约定与 review 保证。

## 留给实现者的决定

- `QqContentKind` 各变体内部字段名（如 `subType` 的驼峰、`file`/`url` 等）以实现时对导出工具真实输出的样本为准；未覆盖类型由 `QqContentElement::Unknown` 原样保留。
- 若 `content` 实际是 `{ elements: [...] }` 而非裸数组，包装一层即可。
