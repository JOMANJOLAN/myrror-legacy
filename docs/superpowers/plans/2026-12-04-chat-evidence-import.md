> 历史阶段记录：正文中的统一 chat_*、消息 UUID、混合引用或 import 直接写 Store 等内容，不代表当前接口。现行设计以 [平台资料](../../platform-chat-storage.md)、[crate 职责](../../crate-boundaries.md) 和 [数据库结构](../../database-schema.md) 为准；正文仅保留当时的决策与验证结果。

# Chat evidence import implementation plan

**Goal:** 沿用 QQ/微信本地解密库提取流程，实现规范化证据表与真实资料导入；删除错误 message 兼容协议。

**Architecture:** 原 Python protobuf/微信解码器负责解释源库，新的只读快照准备脚本保留完整源行并输出版本化材料包；Rust import 读取材料包，Store 使用 SQLx 事务维护 UUID、幂等键、来源和资源。源文件不修改，真实目标库先备份。

**Spec:** docs/import-evidence-schema-design.md

## Constraints

- 不接 OneBot；不通过昵称去重，不把未知作者设为同一用户。
- 不把个人材料、账号或密钥写入日志、提交、测试样例。
- 新证据表与旧业务资料并存，旧引用保持可读；新导入不再写旧消息表。
- 消息时间使用毫秒；原始整数/BLOB 使用带类型的无损 JSON。
- 公共错误仅有 code；不接受字符串、Error 或 message 旧协议。

## Tasks

- [x] 添加错误协议回归测试，确认旧实现失败，再删除 message 和前端兼容分支。
- [x] 加入正式迁移、共享材料包 DTO、SQLx 事务导入，测试幂等/更新/人工覆盖/身份冲突/回滚。
- [x] 复用原始本地提取代码，核对全部微信消息表并延续 SessionTable/有效 server_id 过滤，保留 QQ 原始行、用户/备注/头像、富媒体；缺 ID 消息不进入正式表。
- [x] 新增 UUID 证据读取，更新 SQL 工具 schema 与字段说明。
- [x] 备份真实库，执行两次 QQ/微信导入并核对行数、身份覆盖、原始载荷、媒体和外键。
- [x] 运行相关 Rust/前端/提取测试，更新文档记录结果和实际限制。

用户补充约束：不得为额外 15 条记录放宽校验或补造 ID；保留原始快照并统计排除原因。

2026-12-05 用户补充：重新获取 QQ/微信当前数据库验证跨快照幂等，不再以旧材料包重复导入验收；整理获取实操文档。

验收：新快照 QQ 新增 5,864、微信新增 1,439；旧 UUID 保持、原生键并集一致、完整性 ok、外键零错误。详细结果见 docs/chat-record-acquisition.md。
