# 聊天资料设计索引

当前已按用户确认改为 QQ / 微信分开存放，保留接近原应用的五类关系，并删除通用 EvidenceBundle 版本、批次、来源历史与资源表。

现行设计见 [平台聊天资料](platform-chat-storage.md)，字段见 migrations/0001_init.sql 和 common::chat 的 Rust 注释，获取流程见 [聊天记录获取](chat-record-acquisition.md)。原来的通用证据模型属于已替代的开发阶段实现，其私有资料已备份后完成转换。
