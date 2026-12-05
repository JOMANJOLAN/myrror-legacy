> 历史阶段记录：正文中的统一 chat_*、消息 UUID、混合引用或 import 直接写 Store 等内容，不代表当前接口。现行设计以 [平台资料](../../platform-chat-storage.md)、[crate 职责](../../crate-boundaries.md) 和 [数据库结构](../../database-schema.md) 为准；正文仅保留当时的决策与验证结果。

# Platform chat storage implementation plan

**Goal:** QQ、微信分表，保留用户、联系人、会话、群成员、消息五类关系；删除通用证据包版本、批次、载荷历史和资源表。

**Approved spec:** 用户确认的分平台 SQL 草案；实施后的单一来源为 migrations/0001_init.sql，说明见 docs/platform-chat-storage.md。

**Architecture:** common::chat 定义 QQ/微信的原生字段输入；import 只读取输入并调用 Store；Store 分平台事务 upsert，读取时临时合并查询结果。保留消息 UUID 的 Chat 引用。唯一初始化 SQL 包含两套平台表及六张既有 Agent 业务表。

## Decisions

- 现有 919 个 QQ 用户全部有 UID，33 个没有 QQ 号；uid 用于关联，uin 可空。微信同时保存 wxid 和能提取到的展示微信号。
- 现有 92 条消息没有来源时间，保留 null；全部已知时间均为整秒，转换为 Unix 秒不丢精度。
- 为容纳已有数据，草案补充消息 seq、sender_name 及会话 avatar；保留 UUID、名称、备注、群名片和媒体引用。
- 原始源库/旧业务库保留在私有备份；新业务表不再维护解析器版本和源载荷历史。
- 保留主键、唯一约束、外键、事务和缺失关联错误；不新增格式版本、摘要、资源路径/文件摘要验证层。

## Tasks

- [x] 在新 schema 草案中补充字段注释，验证真实数据映射条件和基础幂等约束。
- [x] 编写按新平台 API 的回归测试；拆分 common 输入、Store 写入与查询，简化 import。
- [x] 调整现用提取脚本输出，使未来导入也使用新结构；同步查询工具和文档。
- [x] 在私有目录按新 SQL 创建新库、转换全部资料并逐字段核对，随后切换匹配的数据库/迁移。
- [x] 检查实际库并验证跨快照重新导入不会重复；完成相关 Rust/脚本检查。

验收：旧 63,363 条消息与 3,262 个用户 UUID 保持；新客户端快照只新增 QQ 11 条、微信 0 条。媒体引用丢失回归先失败后通过，只读复核确认修复；未知时间保留 null。
