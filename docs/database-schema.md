# 数据库结构

唯一初始化迁移是 migrations/0001_init.sql。QQ 和微信各有五张表，另有六张 Agent 业务表，总计十六张应用表。每个字段均有 SQL 注释，Rust 字段说明见 common::chat 的对应平台模块。

现用设计、字段和幂等规则见 [平台聊天资料](platform-chat-storage.md)。不再使用通用 chat_* 用户、消息、批次、来源历史或资源表。

## 调试库重建

2026-12-05 按用户授权重新采集客户端快照并重建调试库。当前基线使用 BLOB 头像和 UUID v7；不是向旧库叠加第二份建表 SQL。旧调试库已先备份、归档，早期保留 UUID v4 与 URL 头像的单次转换 example 已移出项目。

用户、会话和 Agent 业务记录使用 UUID v7；消息没有独立 UUID，QQ 主键是 (chat_id,msg_id)，微信主键是 (chat_id,server_id)。重导保持会话/用户 UUID，历史消息排序使用 timestamp、seq 和原生消息 ID。

开发中变更初始化 SQL 后，需要重建调试库；正式发布有用户数据之后应新增迁移，不能直接改写已应用迁移。SQLx 的 _sqlx_migrations 仍记录版本和校验和，与导入资料的格式版本无关。

store/build.rs 监听 migrations 目录，确保 SQL 更新后 migrate! 宏重新编译，避免构建缓存嵌入旧表结构。


## 严格分平台基线

2026-12-05 删除消息 UUID 后，观察、人物资料的混合 evidence_json 已拆成 qq_evidence_json / wechat_evidence_json。当前本机调试库通过备份、离线新库转换、逐字段比对后与对应初始化 SQL 一起切换；未清空聊天记录。运行时不兼容旧 MessageRef 或旧表列。
