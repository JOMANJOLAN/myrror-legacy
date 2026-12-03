# 设置与路由实施计划

Spec: docs/superpowers/specs/2026-12-03-settings-routing-design.md

- [x] 1. 先写路由行为测试；重写供应商结构、稳定模型目标与路由 ChatModel，拒绝旧格式，CLI/desktop 接入。
- [x] 2. 接通供应商设置 DTO、单文件原子保存和常规设置读写；覆盖保存、修订冲突与重启提示。
- [x] 3. 图标操作组件；替换首页、编辑器、确认区及设置等操作按钮，保留内容选项文字。
- [x] 4. 设置页供应商、多模型、路由队列与常规三个区域，接通模型切换器路由目标。
- [x] 5. Rust 测试/格式/Clippy、前端 check/build、浏览器验证及完整改动复查。

约束：main、保留现有未提交改动、不提交推送、不读取实际密钥、不发送真实模型请求；保持 SQLx 和现有 UI 依赖。

执行记录与取舍在完成各项后补充。

## 决策与执行记录

- 用户明确否定旧格式兼容，最终采用 cc-switch 供应商中心结构并独立保存；旧模型 DTO、命令、示例及环境变量均已移除。
- 用户授权本机 DeepSeek 读取；只读取得供应商和实际模型并写入忽略的独立私有配置，未输出密钥或调用模型。check_config 已成功校验并构建真实导入配置的客户端。
- 全分支复查发现并修正 SSE 错误分类、并发熔断计数、已开始流式响应重放、旧密钥跨来源继承、SDK 错误状态丢失等问题；使用失败后再通过的回归测试验证。
- 用户更换结构后重新复查供应商方案，补充 URL、环境变量密钥和配置文件冲突回归。
- 前端 check：0 errors / 0 warnings；生产 build 通过。
- 浏览器验证了首页图标、设置入口、供应商新增、同供应商多个模型及路由参数分区。队列下方控件操作时浏览器 CDP 连接超时，未声称完整原生或浏览器端到端通过。

## 最终验证

- cargo test -p agent -p store -p desktop --offline：56 项通过。
- cargo clippy -p agent -p desktop --all-targets --offline：成功；剩余既有命令会话锁和 Tauri 宏警告。
- npm --prefix apps/desktop run check：0 errors / 0 warnings。
- npm --prefix apps/desktop run build：成功。
- check_config：导入配置包含 1 个供应商、1 个模型，加载与客户端构建成功，无模型请求、无数据库打开、无凭据输出。
- 主分支与未提交改动保留；未提交推送。
