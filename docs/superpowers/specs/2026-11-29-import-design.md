> 历史阶段记录：正文中的统一 chat_*、消息 UUID、混合引用或 import 直接写 Store 等内容，不代表当前接口。现行设计以 [平台资料](../../platform-chat-storage.md)、[crate 职责](../../crate-boundaries.md) 和 [数据库结构](../../database-schema.md) 为准；正文仅保留当时的决策与验证结果。

# 导入层实现设计（Import）

> 本文记录历史设计。现行接口见 [crate 职责](../../crate-boundaries.md) 与 [平台聊天资料](../../platform-chat-storage.md)。

> 历史演进：本文曾被 [提取 + 存储设计](2026-11-29-import-store-design.md) 取代，后者也已成为历史。当前提取器只返回本平台 common 数据，由入口交给 Store，不直接写库。

日期：2026-11-29

## 意图

在 `import` crate 中把主流提取工具的输出转成 `common` 的 Rust 结构体：微信（留痕/WeChatMsg 的 CSV）、QQ（qq-chat-exporter 的 JSON/JSONL）。同时为「填表格」录入的日记/笔记/线下经历提供 JSON Schema。

## 目标 / 非目标

- **目标**：微信 CSV、QQ JSON/JSONL 的解析；行级错误收集；表单模型可导出 JSON Schema。
- **非目标**：不做去重、不合并会话、不解析 `metadata`/`statistics`/`avatars`；不实现 QQ chunked 目录（`manifest.json`）导入——等有真实样本再做；不做 CLI。

## 关键事实（已从上游源码核实）

### QQ（qq-chat-exporter `types.rs` / `json_templates.rs`）

- 顶层：`{ metadata, chatInfo, statistics, messages: [], avatars?, exportOptions? }`。
- 消息、发送者、内容等结构均 `#[serde(rename_all = "camelCase")]`；消息类型键是 `type`，会话类型键也是 `type`。
- `CleanMessage.timestamp` 是**毫秒**；微信是秒。
- `content` 是对象：`{ text, html?, elements: [{type, data: Value}], resources: [...], mentions: [...] }`。
- JSONL：每行一条 `CleanMessage`；chunked 模式另有 `manifest.json` + `chunks/*.jsonl`（本设计不覆盖）。

### 微信（留痕 / WeChatMsg CSV）

- 表头：`localId, TalkerId, Type, SubType, IsSender, CreateTime, Status, StrContent, StrTime`；0.2.7 追加 `Remark, NickName, Sender`。
- UTF-8，可能带 BOM。
- 0.2.6 存在尾随多余字段（行比表头多一列），需 `flexible(true)`。

## 对 `common` 的改动

### QQ 模型对齐实际导出格式

- `QqMessage` 加 `#[serde(rename_all = "camelCase")]`；`message_type` 用 `#[serde(rename = "type")]`。
- `QqMessage.content: QqMessageContent`（对象），不再用枚举数组。
- 新增 `QqMessageContent { text, html, elements, resources, mentions }`、`QqMessageElement { element_type, data: Value }`、`QqMessageResource`、`QqMention`。
- 删除 `QqContentElement` / `QqContentKind`。
- `QqSender` 增加 `title`；`QqChatInfo` 增加 `self_name`、`avatar`；两者加 `rename_all = "camelCase"`，`chat_type` 用 `#[serde(rename = "type")]`。
- `timestamp` 语义保持「unix 秒」：QQ 的毫秒值由 `import` 在反序列化后除以 1000（导入层负责单位归一）。

### 表单 Schema

- 新增依赖 `schemars`；给 `DiaryEntry`、`Note`、`ManualEntry` 派生 `JsonSchema`（文档注释自动成为字段 `description`）。
- 不提供额外的 schema 包装模块：调用方直接 `schemars::schema_for!(Note)` 即可，包装函数只是多一层调用。
- 聊天消息模型不加 JsonSchema。

## `import` crate 结构（两个阶段）

一个 crate，内部按阶段分模块，靠文件衔接：

1. **`extract` 阶段**：读取**已解密**的本地库，写出 CSV / JSON；
2. **`parse` 阶段**：解析文件，产出 `common` 模型与 `ImportReport`。

提取阶段依赖 `sqlite` feature（默认启用）；关闭默认 feature 时不编译、不引入
`rusqlite` / `zstd` 等依赖。

```
crates/import/src/
├── lib.rs            // 模块说明；末尾 pub mod / pub use
├── error.rs          // ImportError（解析阶段）、RowError
├── report.rs         // ImportReport<T> { records, errors }
├── parse.rs          // 解析阶段汇总：pub mod qq / wechat
├── parse/
│   ├── wechat.rs     // 微信 CSV 解析（BOM、flexible、import_wechat_csv / dir）
│   ├── qq.rs         // QQ 入口：时间戳归一 + pub mod json/jsonl
│   ├── qq/json.rs    // import_qq_json
│   └── qq/jsonl.rs   // import_qq_jsonl
├── extract.rs        // 提取阶段汇总（#[cfg(feature = "sqlite")]）
├── extract/
│   ├── error.rs      // ExtractError
│   ├── wechat.rs     // db_storage → 留痕 CSV
│   └── qq.rs         // nt_msg_export.db → 每会话 JSON
```

两个阶段互不调用：`extract` 写文件，`parse` 读文件。错误类型也分开——
`ImportError` 表示“输入文件坏了”，`ExtractError` 表示“本地库读不了”。

### API

```rust
pub fn import_wechat_csv<R: Read>(reader: R) -> Result<ImportReport<WeChatMessage>, ImportError>;
pub fn import_wechat_dir(path: impl AsRef<Path>) -> Result<ImportReport<WeChatMessage>, ImportError>;

pub struct QqChat {
    pub info: Option<QqChatInfo>,
    pub messages: Vec<QqMessage>,
    pub errors: Vec<RowError>,
}
pub fn import_qq_json<R: Read>(reader: R) -> Result<QqChat, ImportError>;
pub fn import_qq_jsonl<R: BufRead>(reader: R) -> Result<QqChat, ImportError>;
pub fn import_qq_dir(path: impl AsRef<Path>) -> Result<ImportReport<QqChat>, ImportError>;
```

- `ImportReport<T>`：`records` + `errors`，坏行/坏消息进 `errors`（带文件、行号或消息下标），不中断整批。
- `import_qq_json` 接受裸数组或带 `messages` 的对象；顶层解析失败才是致命错误（`ImportError`）。
- **QQ 以会话为单位**：一个文件对应一个聊天窗口；`chatInfo` 保留在 `QqChat::info` 中。
  `chatInfo` 缺省或显式为 `null` 时 `info` 为 `None`（裸数组、JSONL 等输入本来就没有会话
  信息）；**存在但格式非法**时返回 `ImportError::InvalidChatInfo`，不会静默退化成 `None`。
- `import_qq_dir` 逐个导入目录下的 `.json` / `.jsonl`，每个文件一个 `QqChat`；文件级错误带文件名记入 `ImportReport::errors`。

### 错误

```rust
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("I/O 错误: {0}")] Io(#[from] std::io::Error),
    #[error("CSV 错误: {0}")] Csv(#[from] csv::Error),
    #[error("JSON 错误: {0}")] Json(#[from] serde_json::Error),
}

pub struct RowError { pub file: Option<String>, pub row: u64, pub message: String }
```

### 微信解析要点

- 私有 `WeChatCsvRow`（serde rename 对表头），再转 `WeChatMessage`；不把 CSV 命名污染进 `common`。
- 剥 UTF-8 BOM；`flexible(true)`；`Remark/NickName/Sender` 加 `#[serde(default)]`。
- `IsSender` 的 `0`/`1` → `bool`；空 `Status` → `None`；`StrTime` 丢弃。
- `ServerId` **必需且非 0**：缺少该列或值为 0 的行记为错误，不进入模型。
- `import_wechat_dir` 遍历目录下 `*.csv`，逐个解析并聚合。

完整的字段清单见 [导入导出字段清单](../../import-export-fields.md)。

### 依赖

- workspace 增加 `thiserror = "2.0"`；`csv`、`serde_json` 已有。
- `common` 增加 `schemars`。
- `import` 依赖 `csv`、`serde`、`serde_json`、`thiserror`、`myrror-common`。

## 测试

模型 round-trip 不测（serde 保证）。但解析逻辑（BOM、0/1 转换、尾随列、QQ 毫秒转换、未知元素透传）不是库保证的，为它写少量针对性测试：每个解析器 2–3 个用例，用内联字符串而非外部样本文件。

## 留给实现者的决定

- 微信 CSV 若出现非 UTF-8 编码（GBK），本版不处理；遇到时再加 `encoding_rs`。
- QQ `sender.avatarBase64` 不建模（体积大，`raw_message` 可兜底）。
- `metadata`/`statistics`/`avatars`/`exportOptions` 忽略。
