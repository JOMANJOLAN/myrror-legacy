> 历史阶段记录：正文中的统一 chat_*、消息 UUID、混合引用或 import 直接写 Store 等内容，不代表当前接口。现行设计以 [平台资料](../../platform-chat-storage.md)、[crate 职责](../../crate-boundaries.md) 和 [数据库结构](../../database-schema.md) 为准；正文仅保留当时的决策与验证结果。

# Binary avatars and UUID v7 implementation plan

**Goal:** 所有用户/会话 avatar 使用真实图片字节和 SQLite BLOB；新记录 UUID v7；补齐消息类型与 text/content_json 说明。

**User authorization:** 调试数据允许重建并生成新 UUID；允许从 wx.qlogo.cn、wework.qpic.cn 下载现有头像链接，不上传聊天材料。

- [x] 添加头像 BLOB / UUID v7 回归测试并观察旧实现失败。
- [x] Rust avatar 改 Option<Vec<u8>>，新业务 UUID 使用 now_v7；消息类型按原始解析器区分 QQ 私聊/群聊及微信复合类型。
- [x] 提取脚本输出头像字节数组，本地缓存优先；授权后下载腾讯头像 URL。无需图片时不生成头像文件引用。
- [x] 新建调试库并从最新客户端快照重导，全部新 UUID 为 v7，原生消息键不变。
- [x] 检查数据库类型、头像图片字节、消息数量、幂等和 UUID 版本，运行相关测试、更新文档。

数据库重建前保留一份私有副本；现行运行代码不添加旧数据兼容分支。UUID 时间是 Myrror 创建记录的时间，消息顺序仍取 timestamp/seq。


## 执行记录

- 旧实现回归失败已观察：UUID 返回 v4、avatar 声明为 TEXT、本地头像输出文件路径、远程头像输出 URL。
- 改为 BLOB/字节数组及 now_v7 后，相关测试通过。临时文件/测试库名称保留 v4，持久记录统一 v7。
- Ruling: 用户明确授权调试库重建，因此归档旧库后替换初始化 SQL，从最新快照重导，不增加旧 URL/v4 兼容流程。
- Ruling: 未取得图片时为空；仅显式 --download-avatars 下载授权腾讯图片，头像二进制直存，消息媒体引用保持原方案。
- 独立复核发现重定向域名检查缺口，新增重定向回归测试并修复；复核通过。
- Rust：agent/store/import 共 73 个测试、desktop 17 个测试通过。三个相关包 all-targets 严格 Clippy 与 cargo fmt --check 通过。
- Python：准备脚本 7 个测试、SQLCipher/WAL 采集 2 个测试及虚构表结构检查通过。
- 首次重建 63,502 条，第二份新快照只新增 4 条至 63,506 条；63,502 条消息及 3,265 个用户 UUID 不变；2,354 个已存头像内容不变；UUID v7/BLOB/外键/完整性/迁移校验和通过。
