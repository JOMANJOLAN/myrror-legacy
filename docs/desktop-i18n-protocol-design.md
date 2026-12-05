# Desktop 国际化与前后端协议设计草案

状态：结构化错误与桌面中英文国际化已接入；DTO 类型生成仍待评审。前半部分保留初始提案，包含当时尚未确定或后来取消的兼容方案，不是现行实施要求。当前行为与下方“已实施的错误试行”和“接入时需要调整的边界”一致。目标是在保持现有界面和行为的前提下，减少前后端字段不一致，并让界面与错误提示可以切换语言。

## 初始调研与候选方案（历史记录）

前端 apps/desktop/src/lib/api/desktop.ts 使用 Tauri invoke 调用命令，类型主要在 src/lib/types.ts。Rust 命令边界在 src-tauri/src/commands.rs，设置等 DTO 分布在对应模块。TypeScript 的 invoke<T> 只提供编译期类型提示，不会验证 Rust 返回的 JSON，双方手写类型可能逐渐不一致。

CommandError 内部保留 anyhow 错误链，序列化时仅返回稳定 code。前端通过统一词典显示说明，不传递内部错误正文。聊天记录、用户笔记、模型原文与界面文案必须区分。

Codex 的 app-server-protocol 具有集中协议定义及 TypeScript / JSON Schema 导出入口，可以借鉴“单一协议来源 + 自动生成 + 检查差异”。Myrror 当前走 Tauri IPC，没有必要复制其 app-server 进程、完整 JSON-RPC 协议或版本体系。

## 协议边界建议

仅对桌面公开 DTO 和事件生成 TS 类型，不导出数据库实体、运行时对象或带原始 API key 的内部 Provider。编辑供应商时继续保持留空保留、明确替换和明确清除三种语义；已保存密钥不回传前端。

命令参数、返回值、可序列化枚举和未来事件先集中梳理；为每个命令记录字段命名、可空值、默认值和错误。数据库类型变化不应自动变成前端协议变化。若以后添加流式事件，还需定义 conversation_id、execution_id、增量顺序和结束状态。

候选方案：

- ts-rs 导出 DTO 类型：改动范围较小，但 invoke 命令名与参数包装仍需要额外约束。
- Tauri Specta：同时约束命令和类型，适合当前 IPC，需先验证与 Tauri 2、泛型、现有 Serde 表示的兼容性。

两者只选一种，先用聊天结果、待确认工具和供应商编辑 DTO 做小范围验证，再决定是否采用；不同时维护两套生成链。生成产物不手改，CI 重新生成并检查差异。现有命令名称和 JSON 形状先保持稳定。

## 国际化建议

前端用稳定键组织界面文案，如 settings.provider.save、chat.confirmation.deny。中文作为初始语言；是否同时交付英文及使用哪个常见 Svelte 国际化库待确认。用户材料和模型回答保留原文，不自动翻译。

Rust 业务错误与显示文案分离。建议未来公开错误形状为 code + 可选的、经过筛选的 params，前端按 code 翻译；底层错误链留在本机诊断中。参数不得包含 API key、个人正文或未经筛选的服务器响应。工具执行失败仍需给模型足够上下文，不直接把所有模型侧错误替换成界面翻译键。

过渡期前端同时接受旧字符串和新结构，未知 code 显示通用错误，避免一次修改所有命令。错误映射按具体失败分支实施，不能根据中文字符串猜测 code。确认拒绝等可持久化事件将来可以保存语义状态，而不是依靠显示文案判断。

语言偏好建议放在应用设置，与供应商配置分离；日期、数字按 locale 格式化。底层协议时间戳继续使用 Unix 秒，翻译不得修改证据引用、状态枚举和模型标识。语言切换是否实时生效及系统语言跟随规则待定。

## 分步落地与验收

1. 先选协议生成方式，用最小 DTO 验证命名、可空值、枚举和错误包装；确认不会导出凭据。
2. 引入生成检查，迁移 invoke 包装；浏览器预览继续使用现有 mock 接口。
3. 确认语言范围与国际化库，抽取界面文案；检查 tooltip、图标按钮 aria-label、确认框和错误状态。
4. 分批迁移结构化错误，保留过渡兼容；再考虑流式事件的生成与版本规则。

验收应覆盖 DTO 序列化与生成类型一致、密钥不回传、缺失翻译回退、图标按钮无障碍名称、格式化规则，以及语言切换不丢失对话和编辑状态。结构化错误与前端国际化已实现；公共协议不提供旧格式兼容。

## 初期待确认项（历史记录）

- ts-rs 还是 Tauri Specta；是否需要浏览器侧运行时 schema 校验。
- 首期中文还是中英文，以及语言偏好默认规则。
- 错误协议的迁移节奏，是否有桌面端以外的调用方需要兼容。

## 2026-12-04 方案细化

### 已实施的错误试行

桌面当前只返回 `{code}`。busy、pending_confirmation、configuration_changed、shutting_down、no_pending_execution、invalid_input 在具体分支显式标记；model、configuration、mcp、retrieval、tool、execution、storage、io、serialization 从现有具体错误类型映射。无法分类时是 internal，不匹配错误句子猜类型。

前端 api/errors.ts 提供统一显示入口，error-protocol.ts 严格校验仅有 code 的对象。旧字符串、JS Error、message 字段和未知错误码均作为协议错误拒绝，不显示原始 message。已分类的 internal 同样使用词典。前端自身的校验提示继续用 UI 描述对象，不属于旧 IPC 错误协议。

### app-server 与类型生成分别解决什么

Codex app-server 将 Agent 能力暴露为进程间请求、响应和通知，客户端可以管理会话、启动轮次、接收增量并回应批准请求。本机源码包含 stdio 与 WebSocket 等传输。app-server-protocol 定义跨边界的 JSON 结构并通过 ts-rs 及导出逻辑生成 TS。

Myrror 已通过 Tauri IPC 连接 WebView 与 Rust，当前无需独立 app-server。借鉴类型生成即可；ts-rs 负责生成类型，不负责启动服务、传输消息或进行浏览器运行时验证。DTO 生成候选仍需单独验证，不与国际化库绑定。

### 国际化方法建议与替代方案

建议当前 SPA 桌面端使用 svelte-i18n：JSON 词典、Svelte store 驱动实时更新，支持 ICU 参数/复数及日期数字格式化；其 peerDependencies 包含 Svelte 5。适合切换语言时不重载页面、不重建聊天与编辑状态的需求。

替代方案 Paraglide JS 提供编译期消息函数和参数类型，是 Svelte CLI 提供的集成。它引入生成流程，标准客户端切换涉及文档导航或重载，不能直接照搬带 URL/SSR 路由的网页模板。若选择它，先验证桌面无重载切换与状态保留，再实施全局迁移。

已按用户确认接入 svelte-i18n，词典和语言状态只有一套。额外显式依赖其底层 intl-messageformat，以语言+文案作为缓存键；已复现 svelte-i18n 内部 monadicMemoize 忽略 locale 参数导致英文单数错误，修复入口集中在 i18n/formatter.ts，不修改 node_modules。

### 接入时需要调整的边界

1. 词典：建立中文和英文词典，用 settings、chat、sidebar、errors、confirmation 等语义键；同步打包，离线可用。不以中文原句作为键，不拼接句子。
2. 入口：客户端布局先按本地缓存/系统语言同步初始化，再在 onMount 后异步读取 Rust 保存的偏好，后者可能在首次显示后生效；明确选择优先，其次系统语言，最后中文。更新 html.lang；不使用 URL 语言前缀，不引入 SSR 服务。
3. 偏好：建议 app.json 新增独立 ui.locale，允许 system、zh-CN、en。语言保存采用轻量 UI 设置命令并沿用配置保存锁，不初始化 Agent，也不要求对话空闲。不塞进供应商配置；仍由 MYRROR_HOME 定位配置。
4. 状态：聊天状态保留 steps、token 数、错误 code/params 等原始值，渲染时翻译。不能把已经翻译好的 meta/error 字符串永久存进状态，否则切换语言后旧提示不会更新。切换时不刷新页面、不用 key 重建整个应用。
5. 组件：替换标题、按钮、placeholder、tooltip、aria-label、确认框、空状态与验证提示；JSON 词典是维护源文件；若生成键类型，生成产物不手改。图标按钮同样需要本地化名称。
6. 错误：由前端 code 映射词典；Rust 与 Store 不依赖翻译库。未知 code 属于协议错误，不增加兜底，不把上游响应作为翻译参数。message 兼容层已删除。
7. 用户内容：聊天、日记、昵称、备注、模型回答和引用保留原文。界面语言与模型回答语言独立。确认状态保存语义，用户自写的拒绝理由仍是原文。
8. 格式和校验：Unix 秒与协议枚举不变，显示时使用 locale 格式化；CI 检查词典键与插值参数一致，组件检查保证无障碍名称。对话进行中、待确认、表单未保存时切换语言也应保持状态。

参考：
- https://github.com/kaisermann/svelte-i18n/blob/main/docs/Getting%20Started.md
- https://github.com/kaisermann/svelte-i18n/blob/main/docs/Formatting.md
- https://github.com/kaisermann/svelte-i18n/blob/main/package.json
- https://svelte.dev/docs/cli/paraglide
- https://paraglidejs.com/strategy

## 当前接入结果

- `ui.locale` 支持 system、zh-CN、en；独立的 ui_settings/save_ui_settings 不初始化模型或访问资料库，保存不受 Agent 忙碌/待确认状态限制。
- 前端首次读取独立 UI 偏好，本地缓存只减少启动闪烁；迟到的启动读取不能覆盖用户刚选的语言。跟随系统监听 languagechange，切换更新 html.lang。
- 常规设置新增语言下拉框。240 条首轮词典消息及后续补齐的供应商错误使用同一个 t 入口；覆盖正文、aria-label、tooltip、placeholder、确认框和动态提示。已保存的用户材料保持原文。
- 对话统计与错误保留语义数据，显示时翻译；设置通知存键而非已翻译句子。供应商/路由编辑的未保存值不会因语言切换重建。
- UI 保存返回 previousRevision/revision，只有仍基于 previousRevision 的表单草稿更新版本。外部配置已变化的草稿继续保留冲突检测，不能借语言保存绕过。
- 词典检查使用真实 ICU 格式化，验证相同键、插值变量与跨语言复数缓存。生产预览已验证切换时数值 37 与侧栏展开状态保留、刷新后语言恢复、日志档位保留等宽字体，控制台无错误或警告。
- 新增依赖 svelte-i18n、显式 intl-messageformat。svelte-i18n 带入的旧 esbuild 开发服务器漏洞通过局部 override 到 0.25.x 修复，transformSync 兼容性检查通过；不强制升级已有 SvelteKit 等依赖。npm audit 仍有原依赖链的 5 low / 1 high，尚未作跨大版本升级。
- 结构化错误已覆盖常用业务分支及供应商凭据校验。公共错误不再包含 message；前后端均有严格协议回归检查，内部 anyhow 来源链仍保留用于诊断。

### IPC、类型生成、复用 API 的关系

Tauri IPC 负责把调用送到 Rust 再把结果送回 WebView；Serde 定义 JSON 表示；ts-rs 生成与 Rust DTO 对应的 TS 声明。三者职责不同，可以同时使用。`invoke<T>` 中手写 T 不会自动验证 Rust 的真实响应。

Codex 的共享应用 API 使多个客户端复用同一套会话、轮次、事件与确认语义，app-server 提供请求/响应/通知及连接生命周期；类型生成让不同语言客户端更容易遵守该 API。Myrror 当前仍使用 Tauri IPC，没有新增 app-server 或类型生成依赖。

### MCP 与“模型直接连接”

MCP 是协议。Myrror 的 McpTool 是把 MCP tools 接到既有执行循环的一种适配，不是协议唯一用途。Claude Messages API 的 MCP connector、OpenAI Responses 的远端 MCP 能由服务商代为连接；从应用调用方看不需要自建 MCP client，但仍是服务系统在处理网络和工具执行，而非模型权重自己维护连接。MCP server 也可以把模型调用封装成工具，或通过 sampling 请求宿主使用模型。当前 Myrror 的 Chat Completions 适配没有实现托管 MCP 连接。

参考：
- https://platform.claude.com/docs/en/agents-and-tools/mcp-connector
- https://developers.openai.com/api/docs/guides/tools-connectors-mcp
- https://py.sdk.modelcontextprotocol.io/get-started/first-steps/


## 2026-12-05 当前维护约定

- 当前已提供 zh-CN / en，ui.locale 默认为 system；英文系统使用英文，其余系统回落中文。用户可显式切换语言，界面状态保留，语言偏好独立于供应商配置。
- svelte-i18n 管理词典和响应式语言状态，intl-messageformat 的封装负责按 locale 缓存 ICU 格式化器；新增带占位符的词条必须在每个调用点传齐参数，字典键检查不能代替交互分支验证。
- IPC 只接受已知 code 的单字段对象；不提供旧 message、字符串或 JS Error 显示兼容。传输错误属于前端协议处理问题，不应将原始异常文本显示给用户。
- 公共 DTO 仍由两端手写，ts-rs/Specta 尚未接入；检查脚本当前核对翻译键/参数字典一致性和错误码列表，不是完整的命令参数/返回值运行时验证。
