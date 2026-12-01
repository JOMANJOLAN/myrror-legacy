# 导入字段与存储结构

`import` crate 现在只有**提取**一个阶段：提取器从解密后的本地数据库读取记录，直接
upsert 到 SQLite。没有 CSV/JSON 中间文件，也没有 `parse` 阶段。

模型字段以 `common` 源码为准，表结构以 `migrations/0001_init.sql` 为准。

## 微信

### 模型 `common::WeChatMessage`

| 字段 | 类型 | 必需 | 说明 |
|---|---|---|---|
| `local_id` | `u64` | 是 | 会话内自增 id |
| `server_id` | `u64` | 是，非 0 | 平台消息 ID；去重键 |
| `talker_id` | `String` | 是 | 会话 wxid / `@chatroom` |
| `msg_type` | `u32` | 是 | 归一化后的类型码 |
| `sub_type` | `u32` | 是 | 目前固定 0 |
| `is_sender` | `bool` | 是 | 是否本人发送 |
| `timestamp` | `i64` | 是 | unix 秒 |
| `str_content` | `String` | 是 | 文本，或非文本消息的 XML/摘要 |
| `status` | `Option<u64>` | 否 | 状态码 |
| `remark` | `Option<String>` | 否 | 备注名 |
| `nick_name` | `Option<String>` | 否 | 昵称 |
| `sender` | `Option<String>` | 否 | 群消息发送者 wxid；私聊为空 |

- 没有有效 `server_id` 的消息由 `DevWeChatExtractor` 跳过，数量记入
  `ExtractStats::skipped_without_server_id`。
- 去重键：`(talker_id, server_id)`。

### 存储表 `wechat_messages`

| 列 | SQLite 类型 | 约束 |
|---|---|---|
| `talker_id` | TEXT | NOT NULL |
| `server_id` | INTEGER | NOT NULL |
| `local_id` | INTEGER | NOT NULL |
| `msg_type` | INTEGER | NOT NULL |
| `sub_type` | INTEGER | NOT NULL |
| `is_sender` | INTEGER | NOT NULL（0/1） |
| `timestamp` | INTEGER | NOT NULL |
| `str_content` | TEXT | NOT NULL |
| `status` | INTEGER | NULL |
| `remark` | TEXT | NULL |
| `nick_name` | TEXT | NULL |
| `sender` | TEXT | NULL |

主键为 `(talker_id, server_id)`。插入使用 `insert or ignore`，重复导入幂等。

## QQ

### 模型

QQ 开发提取器按会话聚合 `QqChatInfo` 和 `Vec<QqMessage>`，通过 `Store::upsert_qq_chat(&info, &messages)` 写入。

`QqChatInfo`：

| 字段 | 类型 | 必需 |
|---|---|---|
| `name` | `String` | 是 |
| `chat_type` | `QqChatType`（group/private/temp/其他） | 是 |
| `self_uid` / `self_uin` / `self_name` | `Option<String>` | 否 |
| `peer_uid` / `peer_uin` | `Option<String>` | 否 |
| `avatar` | `Option<String>` | 否 |
| `participant_count` | `Option<u64>` | 否 |

`QqMessage`：

| 字段 | 类型 | 必需 |
|---|---|---|
| `id` | `String` | 是（去重键） |
| `seq` | `String` | 否 |
| `timestamp` | `i64` | 是（unix 秒） |
| `sender` | `QqSender` | 是 |
| `message_type` | `String` | 否 |
| `content` | `QqMessageContent` | 否 |
| `recalled` / `system` | `bool` | 否 |
| `raw_message` | `Option<Value>` | 否 |

`QqSender`：`uid`(必需)、`uin`、`name`(必需)、`nickname`、`group_card`、`remark`、`title`。
`QqMessageContent`：`text`、`html`、`elements[{type,data}]`、
`resources[{type,filename,size,url,local_path,width,height,duration}]`、
`mentions[{uid,name,mention_type}]`。

- **未建模**（有意省略）：`time`、`sender.avatar_base64`。
- 去重键：`(chat_key, msg_id)`；`chat_key` 优先 `peer_uid`，缺失时用会话名。

### 存储表

`qq_chats`：

| 列 | 类型 | 约束 |
|---|---|---|
| `chat_key` | TEXT | NOT NULL，PRIMARY KEY |
| `name` | TEXT | NOT NULL |
| `chat_type` | TEXT | NOT NULL |
| `self_uid` / `self_uin` / `self_name` | TEXT | NULL |
| `peer_uid` / `peer_uin` | TEXT | NULL |
| `avatar` | TEXT | NULL |
| `participant_count` | INTEGER | NULL |

`qq_messages`：

| 列 | 类型 | 约束 |
|---|---|---|
| `chat_key` | TEXT | NOT NULL，外键 → `qq_chats` |
| `msg_id` | TEXT | NOT NULL |
| `timestamp` | INTEGER | NOT NULL |
| `sender_uid` | TEXT | NOT NULL |
| `sender_uin` | TEXT | NULL |
| `sender_name` | TEXT | NOT NULL |
| `message_type` | TEXT | NOT NULL |
| `content_json` | TEXT | NOT NULL（`QqMessageContent` 的 JSON） |
| `raw_message` | TEXT | NULL（`raw_message` 的 JSON） |
| `recalled` / `system` | INTEGER | NOT NULL（0/1） |

主键：`(chat_key, msg_id)`；`qq_chats` 用 upsert 更新会话元信息，消息用
`insert or ignore`。

## Agent 存储表

`migrations/0001_init.sql` 同时包含运行时表：

| 表 | 主要列 |
|---|---|
| `conversations` | `id`, `created_at`, `updated_at` |
| `conversation_events` | `id`, `conversation_id`, `event_json`, `created_at` |
| `executions` | `id`, `conversation_id`, `status`, `payload_json`, `created_at`, `updated_at` |
| `observations` | `id`, `text`, `evidence_json`, `status`, `created_at`, `updated_at` |
| `actions` | `id`, `text`, `status`, `created_at`, `due_at`, `result` |
| `profile_facts` | `id`, `person_key`, `fact`, `evidence_json`, `created_at`, `updated_at` |

`evidence_json` 存 `Vec<MessageRef>` 的 JSON。所有表由 `store` 写入。`import` 解析源数据库，并调用 `Store` 写入聊天记录。
