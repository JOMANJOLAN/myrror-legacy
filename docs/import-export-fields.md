# 聊天导入字段

QQ 输入为 common::chat::qq::QqImport，微信输入为 common::chat::wechat::WeChatImport；各字段均有 Rust 注释，SQL 字段含义见 migrations/0001_init.sql。当前只使用分平台资料结构，不携带格式版本、解析器版本或导入批次。

| 资料 | 输入字段 | 数据库存放 |
| --- | --- | --- |
| 本人 | owner_uid / owner_wxid | 所属平台用户，以及 chats.owner_id |
| 用户 | users | qq_users / wechat_users |
| 联系人备注 | contacts | qq_contacts / wechat_contacts |
| 私聊、群聊 | chats | qq_chats / wechat_chats |
| 群成员、群内名称 | members | qq_members / wechat_members |
| 作者、时间、文字、富媒体 | messages | qq_messages / wechat_messages |

QQ 同时保留 UID 与可取得的 QQ 号；微信同时保留 wxid 与可取得的 alias 微信号。头像保存原始图片字节（Rust Vec<u8>、SQLite BLOB、导入 JSON 字节数组）；消息媒体仍保留 URL 或本地文件引用，不需要独立资源表。

流水线：当前客户端加密库和 WAL → capture-latest-chat-sources.py → 新明文快照 → prepare-chats.py → 分平台 JSON → DevQqExtractor / DevWeChatExtractor 的 extract → Store 对应平台事务 upsert。

缺少有效平台会话或消息 ID 的源行不进入正式消息表，数量记入 preparation-report.json；不生成替代 ID。消息时间为 Unix 秒，未知时间为空。详细说明见 [平台聊天资料](platform-chat-storage.md) 与 [获取实操](chat-record-acquisition.md)。


消息不再有内部 UUID。QQ 以 chat_id+msg_id、微信以 chat_id+server_id 为主键；用户和会话仍保留 UUID。输入根对象不含 platform 分派字段，调用者选择对应的独立导入入口。证据分别使用 qq_evidence / wechat_evidence，存入各自 *_evidence_json；读取和上下文不会合并平台结果。


import 定义工具适配 trait，返回 common 规范化资料，不持有 Store；调用方再分别调用 Store::import_qq / import_wechat。dev 当前读取脚本准备的 JSON。未来新增工具应实现对应平台 trait，不能要求 Store 理解该工具格式。详见 [crate 职责](crate-boundaries.md)。
