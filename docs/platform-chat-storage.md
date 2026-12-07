# QQ 与微信聊天资料

QQ、微信分别维护用户、联系人备注、会话、群成员和消息，共十张表；Agent 另有六张业务表。common::chat::qq / wechat 定义各自输入和消息键，Store 平台模块提供独立导入与读取，SQL 字段注释见 migrations/0001_init.sql。

| 内容 | QQ | 微信 |
| --- | --- | --- |
| 平台身份/昵称/头像 | qq_users | wechat_users |
| 本人对联系人的备注 | qq_contacts | wechat_contacts |
| 私聊和群聊 | qq_chats | wechat_chats |
| 群成员与群内名称 | qq_members | wechat_members |
| 消息 | qq_messages | wechat_messages |
| 文件导入入口 | DevQqExtractor::extract | DevWeChatExtractor::extract |
| Store 导入 | import_qq | import_wechat |
| 读取/上下文/文本搜索 | get_qq_message / get_qq_context / search_qq_messages | get_wechat_message / get_wechat_context / search_wechat_messages |
| 读取模型 | QqMessageRecord | WeChatMessageRecord |

## 身份和消息键

QQ uid 是平台关联身份，uin 是可取得的展示 QQ 号；微信 wxid 是源 username，wechat_id 是可取得的 alias。昵称不作为身份。联系人备注按 owner_id+user_id 保存；群名片/群昵称按 chat_id+user_id 保存。owner_id 表示这份资料属于哪个源账号，不是登录凭据，也不强制关联现实人物档案。

用户、会话及 Agent 业务记录使用 UUID v7。**两张消息表没有额外 UUID，也没有 id 列**，各自使用组合主键：

- QQ：(chat_id, msg_id)，QqMessageKey。
- 微信：(chat_id, server_id)，WeChatMessageKey。

原生消息 ID 不能脱离会话单独定位。两个平台相同的原生 ID 甚至相同的会话 UUID，不会被读取接口混为一条消息。chat_id 仍是本地会话 UUID，因此证据适用于本库内稳定引用；本方案不承诺整库重建后会话 UUID 仍不变。

## 消息与内容

各平台读模型分别保留原生消息 ID、会话、作者用户 UUID、原显示名、展示作者、timestamp、seq、原生 msg_type、text 和 content_json。不将类型转成 qq:1 / wechat:3 等混合字符串，不将未知文本/时间填成假值。

text 是用于检索/预览的纯文本投影，非完整消息，纯图片等可为空。content_json 保存已解析的文字段、富媒体、原协议内容和文件引用，由外层类型、子类型、实际 protobuf/XML 共同决定。QQ 普通消息类型 2 可以同时含“看这张图”的文字与图片，不能从一个类型整数推断全部结构。

QQ 原始 40011 的私聊/群聊映射不同：6 在私聊表示名片/分享，在群聊表示语音；9 在私聊表示回应，在群聊表示回复。映射来自项目附带逆向文档和当前解析器，不是官方稳定枚举；未知值保留。微信 local_type 可能使用 (子类型 << 32) | 基础类型，保存完整原值。详细已知映射见 Rust 和 SQL 注释。

timestamp 使用 Unix 秒，未知时为空；上下文按 timestamp、seq、原生消息 ID 稳定排序。发送者的展示名由所属平台的群内名称、本人备注、原显示名和平台昵称等取得。

头像为原始图片字节：Rust Option<Vec<u8>>、SQLite BLOB、导入 JSON 字节数组。优先本地缓存；显式开启 --download-avatars 才下载授权的腾讯头像 URL，失败为空。消息媒体继续位于 MYRROR_HOME/materials；重导保留已保存的本地媒体引用和非空头像。

## 证据与检索来源

删除统一 MessageRef 和 StoredMessage，不提供跨平台消息查询或自动 union。观察和人物资料分别保存：

```json
{
  "qq_evidence": [{"chat_id": "QQ_CHAT_UUID", "msg_id": "QQ_NATIVE_ID"}],
  "wechat_evidence": [{"chat_id": "WECHAT_CHAT_UUID", "server_id": "WECHAT_NATIVE_ID"}]
}
```

数据库对应 qq_evidence_json / wechat_evidence_json 两列；工具参数拒绝旧 evidence 字段，避免静默丢掉证据。ChunkSource 也分别使用 qq_messages / wechat_messages，不再保存混合 refs。分块和向量索引仍是内存中的文本算法，不因此新增落库流程。

通用 SQL 工具仍提供只读 SQL 执行；不替业务层自动合并两平台、猜测来源或转换为统一消息对象。

## 导入、幂等与调试库转换

两份输入各自包含本人原生身份、users、contacts、chats、members、messages；没有统一 ChatImport 包装，也没有 platform 自动分派字段。每个平台单独事务 upsert，所引用用户/会话须在本次输入中出现，缺失时回滚；不会从旧库补齐本次输入遗漏的关联。组合主键保证重导不重复，已有内容可更新，用户和会话 UUID 不变。

2026-12-05 严格分平台改造前已备份当前调试库。转换保留 QQ 48,779 条、微信 14,727 条消息及全部保留字段，头像与媒体内容逐字段核对，六张 Agent 业务表保持；旧消息 UUID 仅用于此次离线定位旧证据，不保留在新表或运行时兼容分支中。旧库和验证报告保存在本机 exports/strict-platforms-*。

本地获取、环境恢复、首次导入与刷新命令见 [提取接手手册](chat-record-acquisition.md)。历史快照数字是当时验证结果，不是后续固定期望值。


随后使用严格分平台的新流水线重新采集客户端快照并导入：QQ 仅新增 138 条至 48,917，微信仅新增 27 条至 14,754。验证原有消息组合键、会话与用户 UUID 保持，未生成重复消息；外键和完整性检查通过。本次没有联网下载头像，已有二进制头像继续保留。


可选字段为 null 时保留原值，不提供以 null 清空旧资料的语义。媒体保留限定为对象顶层 media 数组中的字符串 path 引用，不代表完整源载荷或所有嵌套字段的无损合并。

## 字段可存储与可取得的区别

表支持头像、昵称、备注，并不表示当前工具能全部取得。QQ 已取得群昵称、群名片、发送者身份和经配置校验的本人账号；私聊混合显示名保留在消息上，不猜测拆为用户昵称与好友备注。QQ 头像和独立好友备注仍缺可靠来源。微信联系人提供可得的昵称、备注、alias 和头像，群名片并非全部可得。具体来源与虚构测试边界见 [获取流程](chat-record-acquisition.md#qq-字段来源与验证边界2026-12-07)。
