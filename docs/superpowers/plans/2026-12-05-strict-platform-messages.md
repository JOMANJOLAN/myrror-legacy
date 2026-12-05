# Strict QQ and WeChat separation implementation plan

> **For agentic workers:** Use superpowers:executing-plans to implement sequentially; final independent review.

**Goal:** 删除 MessageRef、StoredMessage、ChatImport 和跨平台消息查询；按平台保留原生消息键，所有证据分成 QQ 与微信两个字段。
**Architecture:** common 分别定义 QqMessageKey(chat_id,msg_id) 与 WeChatMessageKey(chat_id,server_id)。Store 分平台导入与读模型；观察/人物档案和 Chunk 来源分别保存两个证据列表。消息表不再生成 UUID；用户、会话和 Agent 业务 UUID 保留。
**Tech Stack:** Rust/SQLx/SQLite、现有 Python 源提取脚本；不新增依赖。
**Spec:** 用户已批准的本次对话方案，用户明确要求现在实施，不重新询问设计批准。

## Constraints and rulings

- main 原地工作，保留已有修改，不提交推送；SQL 小写，原始长字符串和适当空行。
- 通用 SQL 执行器、数学向量算法和事务/媒体技术辅助可复用；不得隐式合并两平台消息。
- 当前仅初始化迁移，延续单基线：暂存新 schema，复制当前库到新库并迁移证据，校验后配套替换 SQL/数据库；旧库备份保留，不重采或丢弃调试消息。运行时不加入旧接口兼容分支。
- 旧业务证据由消息 UUID 查回所属平台和组合键，不能解析的引用停止转换，不静默丢失；历史 Agent 事件 JSON 保留原样作为历史，不用于新接口兼容。

## Review focus

- 不同平台使用相同 chat_id/原生消息 ID 时，读取、上下文和搜索必须隔离。
- 同一平台不同会话相同消息 ID 可同时存在；同一组合键重导更新不重复。
- 未知作者、时间和非文本消息的空值/内容保持；头像 BLOB 和已有媒体路径不丢失。
- 保存工具拒绝旧 evidence 字段，避免旧格式被静默忽略；两类证据各自序列化。
- 迁移保持消息及六张 Agent 业务表数据，迁移校验和匹配，采集手册命令同步变更。

## Tasks

- [x] 写平台隔离、组合主键和两字段证据回归测试，确认旧实现失败。
- [x] 更新 common/Store 数据模型、导入/读取和证据保存；删除统一消息模块。
- [x] 更新 Agent 工具参数、Chunk 来源和关联测试。
- [x] 更新分平台文件导入例子、Python 准备/验证脚本、虚构测试和获取手册。
- [x] 验证新结构并安全转换现有数据库，逐字段核对、外键/完整性/幂等性检查。
- [x] 运行相关 Rust/Python/desktop 检查，独立代码复核并更新执行记录。


## Execution results

- 旧消息主键回归先失败（存在 id 列）；改造后组合主键回归通过。另以失败测试确认准备脚本通用 Collector/message 包装存在，再拆分为平台专属实现。
- 删除统一模型、自动导入分派和 union 读取；观察/人物资料两字段证据、Chunk 两字段来源、工具 schema 和文档同步。共享辅助仅处理事务、文件、头像和数学集合，不混装平台消息。
- 当前调试库先备份，再离线转换并逐字段比较保留列；消息及六张 Agent 表保持，头像为 BLOB，原生组合键/外键/完整性/SQLx 校验和核对通过。旧消息 UUID 到平台组合键的证据转换也已验证。
- 新客户端快照实际端到端：QQ 48,779 条已有 + 138 条新增 = 48,917；微信 14,727 条已有 + 27 条新增 = 14,754。既有会话/用户 UUID 及消息键保持。
- Rust：agent 53、store 26、import 1、desktop 17，合计 97 个测试通过。相关三个包 all-targets 严格 Clippy 和最终 fmt --check 通过。
- Python：准备 8、独立验证 2、SQLCipher/WAL 2 个测试通过，虚构表结构检查通过；无头像网络请求、无模型调用。
- 独立复核先指出准备脚本内部通用消息包装的范围缺口，已拆除并复核通过。
