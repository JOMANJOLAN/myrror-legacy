# 提取层设计（Extract）

> 本文记录历史设计。现行接口见 [导入设计](2026-11-29-import-store-design.md) 与 [Store 设计](2026-11-30-store-design.md)。

> **已被 [提取 + 存储设计](2026-11-29-import-store-design.md) 取代**：提取器现在通过
> `WeChatExtractor` / `QqExtractor` trait 直接写入 `SqliteStore`，不再输出 CSV/JSON 文件。
> 本文保留作历史记录。

日期：2026-11-29

## 意图

把原先放在 `tools/` 下的两个 Python 适配脚本（`export_myrror.py`、`export_to_myrror.py`）
改为 Rust 实现。该实现已合并进 `import` crate 的 **`extract` 阶段**（另一个阶段是
`parse`），不再单独成 crate。它读取**已解密**的微信/QQ 本地数据库，输出 `parse` 阶段
认识的文件格式。

## 目标 / 非目标

- **目标**：微信 `db_storage` → 留痕 0.2.x CSV；QQ `nt_msg_export.db` → 按会话的
  qq-chat-exporter 风格 JSON；通过 `import extract` 子命令调用。
- **非目标**：取密钥、解密、修改原始数据库。这些仍由外部工具完成（微信：WeChatMsg-4x；
  QQ：`qq-win-db-key` + SQLCipher + `nt_msg_db_util`）。

## 微信

输入目录结构：

```
db_storage/
├── contact/contact.db        // contact(username, remark, nick_name)
├── session/session.db        // SessionTable(username, sort_timestamp, …)
└── message/
    ├── message_N.db          // 每个会话一张 Msg_<md5(username)> 表
    └── biz_message_N.db      // 公众号/服务号，同样按会话分表
```

实现要点：

- **消息库识别**：只接受 `message[_N].db` 与 `biz_message[_N].db`，排除
  `message_fts.db`、`message_resource.db`、`media_N.db`；容忍 `message_0 (1).db`
  这类时间戳副本后缀。
- **会话表名**：`Msg_` + username 的 MD5。
- **发送者**：`real_sender_id` 通过消息库内的 `Name2Id(rowid, user_name)` 映射。
- **正文**：`message_content` / `compress_content` 可能是 ZSTD 帧；解压后按 4.x 规则
  去掉短容器头和 `\x01\x00` 尾巴，再做 HTML 实体反转义。
- **类型**：`local_type` 可能是 `(subtype << 32) | base_type`；取低 32 位，未知基类型
  再取低 8 位。
- **字段映射**：`is_sender` 由发送者是否等于当前账号 wxid 判断；私聊取会话对象的
  备注/昵称，群聊取发送者的；`Sender` 仅群聊有值。
- **平台消息 ID**：消息库的 `server_id` 一并导出，CSV 末尾追加 `ServerId` 列，用于稳定
  去重。**没有有效 `server_id` 的消息会被跳过**，数量记录在
  `WeChatExport::skipped_without_server_id`；不提供旧 CSV 兼容或回退键。
- **输出**：留痕 0.2.x 表头 + `ServerId`，`import::parse::wechat` 可直接消费。

## QQ

输入是 `nt_msg_db_util` 生成的 `nt_msg_export.db`：

- `c2c_messages(msg_id, timestamp, sender_uid, sender_qq, peer_uid, msg_type, text, content)`
- `group_messages(…, group_id, …)`

实现要点：

- 按 `peer_uid`（私聊）/ `group_id`（群）聚合，得到 `QqChatExport { info, messages }`。
- `info` 必定存在：私聊 `QqChatType::Private`，群聊 `QqChatType::Group`。
- 正文优先取 `text`；为空时从 `content` JSON 的 `text` / `segments[].text` 提取，
  名片消息取备注或昵称。
- `rawMessage` 保留 `content` 的完整 JSON。
- **输出**：每个会话一个 JSON 文件，结构与 qq-chat-exporter 一致（`chatInfo` + `messages`），
  `import::parse::qq` 可直接消费。

## 调用方式

本 crate 只提供库函数，不提供二进制入口；CLI 或 agent 后续单独实现：

```rust
// 微信：解密库 → CSV
let messages = import::export_wechat(db_storage)?;
import::write_wechat_csv(&messages, csv_path)?;

// QQ：结构化库 → 每会话 JSON
let chats = import::export_qq(nt_msg_export_db)?;
import::write_qq_json(&chats, out_dir)?;
```

## 依赖

workspace 统一声明；在 `import` crate 中作为 `sqlite` feature 的可选依赖（默认启用）：

- `rusqlite`（bundled SQLite）：读取解密库；
- `zstd`：解压微信正文；
- `md5`：计算会话表名；
- `html-escape`：正文实体反转义；
- `csv`、`serde_json`、`thiserror`、`myrror-common`（解析阶段也共用）。

关闭默认 feature（`--no-default-features`）时，提取阶段不编译，也不会引入上述重依赖。

## 验证

用真实数据跑通，并与原 Python 适配器的结果逐项对齐：

| 来源 | Rust 提取 | `import` 结果 |
|---|---|---|
| 微信 | 13,287 条 | 13,287 条，0 错误 |
| QQ | 54 个会话、42,806 条 | 54 个会话、42,806 条，0 错误 |

微信侧发现并修正过一个选库差异：公众号/服务号消息在 `biz_message_N.db`，最初的实现只扫
`message_N.db`，会漏掉 66 个会话、2,466 条消息；修正后与 Python 结果一致。

## 限制

- 解密与密钥提取仍依赖外部工具；本阶段只处理解密后的库。
- 微信非文本消息保留原始 XML/摘要，不做富媒体解析。
- 微信会话显示名在联系人库缺失时退回 username。
- QQ 的结构化依赖 `nt_msg_db_util` 的 protobuf 解析；本阶段不直接解析 `40800` 列。
