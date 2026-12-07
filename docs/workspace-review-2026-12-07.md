# 工作区与最近两次提交复核（2026-12-07）

范围：开始复核时的 25 个已修改文件、b5225dc 和 4aa6208，以及旧 QQ 字段缺口建议。保留用户格式与模块安排，不提交、不推送。本轮没有读取真实配置、密钥或聊天资料，也没有重新采集客户端数据。

## 配置来源

按用户确认，仅 MYRROR_HOME 指定主目录。目标模型来自 providers.json 的 currentTarget，API Key 来自 apiKey，日志来自 app.json 的 logging.filter。移除 MYRROR_TARGET、RUST_LOG、apiKeyEnv 和 CLI 临时模型覆盖；DTO、表单、示例和文档同步。SDK 默认环境凭据仍显式清空。

旧 providers.json 如果含 apiKeyEnv，将因未知字段被拒绝；用户需要在本机手动删除该字段并填写 apiKey，或通过设置明确更换密钥。程序没有自动读取环境密钥迁移。配置固定布局下的重复路径检查已删除，单文件原子写入保留。

## 最近两次提交

保留历史分页、装饰导航及既有视觉设计，修复以下行为：

- 完全相同的问答产生重复 Svelte key；重复回合以出现次序区分，向前加载时保持原有回合的身份。
- 原始事件分页只有工具事件时没有可见消息，无法继续触发顶部滚动；继续越过空可见页。
- 旧分页响应晚于新快照返回，覆盖新游标并插入错误历史；用历史版本丢弃过期结果。
- 发送已成功但刷新失败时恢复已发送草稿；分离发送结果与刷新错误。
- 网络等待期间用户移动阅读位置，旧滚动锚点把位置倒退；在实际插入前采集锚点。
- 重叠刷新中的旧错误及 finally 覆盖新请求；刷新拥有自己的状态版本。
- 设置或资料页隐藏聊天时仍运行补页/滚动副作用；按实际页面激活状态控制。

导航条在长历史下的布局属于另一个待讨论的界面问题：固定大小图标可能超出可用高度。应选择独立滚动、缩放还是只展示附近回合；本轮没有擅自改变其展示方式。旧 chat_history 仍是内存视图，首次加载前可能为空；新桌面界面使用 chat_history_page，README 已区分两者。

## QQ 字段与导入

没有发现需要重做群昵称、群名片或本人账号映射的证据。这些字段已接入，新增虚构原始 SQLite 消息库覆盖相关列、跨群名片和账号校验。私聊显示名已保留，但来源可能混合昵称与备注，不能自动拆成不同语义的字段。独立好友备注、可靠 QQ 头像来源仍待验证。详见 [获取流程](chat-record-acquisition.md#qq-字段来源与验证边界2026-12-07)。

测试替换正文解码器，只证明身份映射，不证明任意客户端版本的解密/protobuf 兼容性。不为补齐字段引入猜测、跨平台对象或低质量消息兜底。

## 注释与既有检查

QQ/微信 msg_type 的已知映射改为 Markdown 表格；Store 配置字段、私有查询投影、事务导入顺序和原生键幂等规则补充说明。订正 query 错误文本拼写。用户的默认配置解构和 SQL 排版未发现字段错位，继续保留。

MCP 枚举区分启动、握手、发现、调用等阶段，source 保留底层错误链。后续按用户要求，将原 boxed 来源改为 anyhow::Error，保留阶段分类及底层错误链，并验证附加上下文后仍能追溯原始错误；启动失败仍使用具体 io::Error。

Clippy 原有会话锁警告通过局部 expect 说明串行执行理由：执行一轮和恢复确认期间必须保持会话状态独占。Tauri 生成上下文中的框架退出分支也仅在宏调用位置豁免，不放宽整个工作区规则。

## 验证

- cargo test -p agent -p store -p import -p desktop --offline --locked：100 项测试通过，文档测试通过。
- cargo clippy -p agent -p store -p import -p desktop --all-targets --offline --locked -- -D warnings：通过。
- cargo fmt --all --check、git diff --check：通过。
- python scripts/test-prepare-chats.py：9 项通过。
- npm --prefix apps/desktop run build：生产前端构建通过。
- npm --prefix apps/desktop run check：通过，Svelte 0 errors / 0 warnings；包括 8 个聊天状态回归、重复回合身份及隐藏状态边界检查。

前端回归运行真实状态模块；组件脚本使用合成 viewport 和 effect/tick 替身验证异步边界，不代表完成真实 WebView 的布局和滚动验收。未进行真实模型调用、私人资料验收、安装包构建或桌面手动交互验收。
