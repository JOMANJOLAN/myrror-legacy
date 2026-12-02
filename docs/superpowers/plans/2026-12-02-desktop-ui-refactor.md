# Myrror 桌面端 UI 改造方案

> 执行时使用 superpowers:executing-plans，按任务逐项实现与验证。

**目标**
形成适合长期阅读和个人复盘的桌面界面，统一组件与样式，并使聊天状态、审批和流式展示有清楚的职责边界。

**架构**
保留 Svelte 5、SvelteKit 和 Tauri 的现有组织。使用 Tailwind 管理样式规则，按需引入 shadcn-svelte 基础组件。页面负责组装，页面级聊天控制器管理异步状态，Tauri 接口模块负责通信，Rust 会话层管理真实执行状态。

**依赖方向**
优先采用文档充分、持续维护且适配现有框架的方案。Tailwind 与 shadcn-svelte 是提议的组合。组件库需要的底层依赖随具体组件纳入锁文件。

**方案状态**
这是待执行的改造方案。设计方向、布局尺寸和阶段范围属于本方案的建议，后续根据视觉预览与实际窗口验证调整。

## 一、当前代码与主要问题

本方案基于 2026-12-02 查阅的源码。当前尚未启动桌面窗口核验实际视觉效果。

- `apps/desktop/src/routes/+page.svelte` 同时负责布局、Tauri 调用、聊天状态、乐观消息、错误恢复和审批。
- `ChatThread.svelte` 同时处理消息列表、Markdown 和审批。
- `Sidebar.svelte` 同时处理资料导航、分组动画、拖拽宽度及折叠。
- 宽度、颜色、边框和按钮样式散落在多个组件中。
- Agent 已提供 `run_turn_stream` 与 `resume_stream`，桌面会话层仍使用整轮返回入口。
- 前端审批将一个决定应用给整批调用，后端已能接受逐项决定。
- `ChatMessage` 缺少稳定 ID，消息列表缺少跟随最新内容的滚动策略。
- 默认窗口为 800×600，侧栏展开宽度为 248px，需要核验主内容区域的可用宽度。

## 二、分阶段交付

### 阶段 A，视觉规范和组件边界

完成设计预览、Tailwind 接入、基础控件、页面状态抽离、侧栏与聊天排版。沿用现有服务命令验证聊天和审批行为。

### 阶段 B，聊天体验与前后端契约

接入文本增量、稳定消息 ID、逐项审批及执行状态。这个阶段涉及 Rust 会话和前端通信，独立验证完成与失败路径。

阶段 A 的视觉样式可以独立评审和回退。阶段 B 需要用模拟模型或测试数据验证，避免为界面验收调用真实私密材料。

## 三、依赖与组件选型

| 方案 | 使用位置 | 引入时的检查 |
| --- | --- | --- |
| Tailwind CSS 4 与对应 Vite 插件 | 布局、间距、状态样式、主题映射 | 与当前 Vite/SvelteKit 兼容，实际 Tauri WebView 支持所用 CSS 特性 |
| shadcn-svelte | Button、Textarea、Accordion、Tooltip、Dialog/Sheet，以及必要的分隔面板 | 按当前官方安装方式生成源码，记录具体新增包和许可证 |
| 现有 marked 与 DOMPurify | 助手 Markdown | 保持解析后净化，核验长文本与链接行为 |
| Vitest，阶段 B 需要时引入 | 聊天状态转换、过期事件处理等回归测试 | 与当前 Vite 版本匹配，只为确有回归风险的逻辑增加测试 |

shadcn-svelte 的采用理由是 Svelte 兼容性、可维护的组件源码和官方文档。React 版的使用规模不能直接当作 Svelte 版的使用规模。

基础组件采用库的交互与结构，主题通过项目变量覆盖。现有简单布局继续用 Svelte/CSS 实现。Resizable 组件如引入专用底层包，应记录其必要性、维护状态及替代成本，再决定采用。

## 四、UI 设计和 UI 配色使用的 skill

当前会话可用的技能中，没有独立的 `frontend-design` 或“UI 配色”技能。下列技能用于不同环节，最终样式仍需在真实应用中验收。

| Skill | 使用环节 | 产出 | 使用条件 |
| --- | --- | --- | --- |
| `superpowers:brainstorming` | 明确界面任务、视觉方向和取舍 | 设计边界、待确认的视觉决策 | 改变界面结构和交互前使用 |
| `visualize:visualize` | 比较布局、颜色与组件状态 | 含真实文字长度的交互预览，可切换候选方案 | 优先用于配色与布局比较 |
| `imagegen` | 探索整体视觉气质 | 可参考的界面概念图 | 存在明确视觉探索需求时使用 |
| `superpowers:writing-plans` | 将选定方案转成实现任务 | 文件职责、依赖顺序、验收步骤 | 本方案编写使用 |
| `superpowers:verification-before-completion` | 检查最终实现 | 构建、行为与视觉验证记录 | 报告完成前使用 |
| `skill-creator` | 固化后续可复用的 Myrror 设计约定 | 包含配色、排版、组件及验收规则的项目专用 skill | 设计方向稳定且用户要求创建时使用 |

`sites:sites` 适合网站与独立网页原型。本次已有 Tauri/Svelte 仓库的改造，可以直接在项目中实现设计。

执行某个技能前读取其 SKILL.md，并向用户说明用途。概念图和色板预览可用于选方向，颜色对比度、焦点可见性及缩放效果在实际渲染后检查。ImageGen 产物不能作为像素尺寸或对比度的测量依据。

## 五、视觉设计提案

### 方向与配色

以当前暖中性色和绿色强调色为起点，准备两份内容完全一致的对照预览。

1. 暖白背景、深灰正文、低饱和绿色强调，延续当前风格。
2. 中性浅灰背景、深灰正文、蓝绿色强调，比较长时间阅读的观感。

每份预览同时包含空会话、长回答、证据引用、审批和错误状态。最终选择一套，具体色值以验证后的主题变量为准。

### 语义变量

在 `src/app.css` 定义与 shadcn-svelte 兼容的主题，并映射到 Tailwind。

- 页面与面板使用 background、foreground、card、card-foreground。
- 操作使用 primary、primary-foreground、secondary、secondary-foreground。
- 次要内容使用 muted、muted-foreground。
- 边界和焦点使用 border、input、ring。
- 错误操作使用 destructive 及对应前景色。
- 待确认信息使用独立的 warning 语义，避免与普通强调混用。

颜色用 OKLCH 表达或按当前组件主题格式映射。正文对比度以 4.5:1 为验收目标，大字号文本与必要控件边界按适用的 3:1 目标核验。状态通过文字和图标一起表达。

### 字体、空间与层次

- 优先系统字体，中文回退保持完整，减少外部字体加载。
- 正文初始采用 15–16px 与约 1.65 行高，通过真实中文长文检查。
- 间距主要使用 4/8/12/16/24/32px，统一基础控件圆角和焦点环。
- 用户消息保留气泡，助手长回答采用正文排版，统一标题、列表、表格和引用。
- 数据库路径放入诊断详情。模型信息保留为紧凑的可读状态。
- 工具确认使用动作名称和拟保存内容，原始参数可以展开。
- 主内容区初始最大宽度采用 860px，在窄窗口中随可用空间收缩。
- 提议在 900px 以下默认收起资料侧栏，使用可访问的展开入口。在 800×600 与放大字体条件下检查后调整。
- 拖拽和折叠动画尊重减少动态效果设置。

## 六、文件与组件职责

以下路径相对 `apps/desktop`。

| 文件 | 职责 |
| --- | --- |
| `src/routes/+page.svelte` | 创建页面级聊天控制器，连接界面和用户操作 |
| `src/routes/+layout.svelte` | 引入全局主题 CSS |
| `src/app.css` | Tailwind 入口、语义颜色、排版和公共规则 |
| `src/lib/api/desktop.ts` | Tauri invoke 和增量通道适配 |
| `src/lib/chat/chat.svelte.ts` | 消息、草稿、加载、发送、审批和错误恢复 |
| `src/lib/types.ts` | 桌面展示契约入口，阶段 B 可转为导出生成类型 |
| `src/lib/components/ui/` | 按需引入的基础组件源码 |
| `src/lib/components/AppShell.svelte` | 左右布局、侧栏尺寸与窄窗口行为 |
| `src/lib/components/Sidebar.svelte` | 资料分组和导航内容 |
| `src/lib/components/ChatThread.svelte` | 消息列表、滚动位置和回到最新 |
| `src/lib/components/MessageItem.svelte` | 单条消息的角色、内容和状态 |
| `src/lib/components/MarkdownContent.svelte` | Markdown 解析、净化和排版 |
| `src/lib/components/ConfirmationPanel.svelte` | 逐项审批、内容预览和提交 |
| `src/lib/components/Composer.svelte` | 草稿、自适应高度、发送和输入反馈 |
| `src-tauri/src/commands.rs` | 校验桌面请求并连接执行与增量通道 |
| `src-tauri/src/session.rs` | 桌面会话、持久化审批与状态快照 |

现有 Rust DTO 可以随字段增加先集中到 `src-tauri/src/dto.rs`。仅在确有前后端契约维护需求时加入类型生成，生成器采用执行时核验兼容的 ts-rs。类型生成不承担运行时业务校验。

## 七、执行任务

### 任务 1，完成视觉基线预览

- [ ] 记录当前 800×600、1280×800 的真实桌面截图和键盘操作。
- [ ] 使用 visualize:visualize 制作两份相同内容的主题预览。
- [ ] 如需概念图，使用 imagegen，并明确它是设计参考。
- [ ] 预览包含长中文、表格、代码块、错误、禁用按钮和审批卡片。
- [ ] 确认一套方向，形成 `docs/ui-design.md`，记录语义颜色、字号、间距与组件状态。

验收时可以逐项说明颜色和布局的用途，并能看清焦点、错误与待审批状态。

### 任务 2，接入样式基础

涉及 `package.json`、包管理锁文件、`vite.config.js`、`src/app.css`、`src/routes/+layout.svelte`，及组件生成配置。

- [ ] 用现有包管理器核验版本与 peer dependencies，锁定本次新增依赖。
- [ ] 接入 Tailwind Vite 插件，并引入全局主题。
- [ ] 按需生成 Button、Textarea、Accordion 和 Tooltip，实际用到再增加 Dialog/Sheet。
- [ ] 用语义变量替换现有重复颜色，统一按钮状态和内容宽度。
- [ ] 执行 `npm run check` 和 `npm run build`，验证 Tauri WebView 中的焦点、字体和 CSS 特性。

### 任务 3，抽离聊天状态和通信

涉及 `+page.svelte`、`api/desktop.ts` 和 `chat/chat.svelte.ts`。

- [ ] 封装 `app_status`、`chat_history`、`pending_confirmations`、`chat_send` 和 `chat_confirm`。
- [ ] 页面创建一个聊天控制器实例，将 refresh、send、confirm 和输入回滚放入控制器。
- [ ] 使用明确的请求阶段区分 initializing、idle、sending 和 confirming。
- [ ] 初始化时先收齐状态、历史和审批结果，再一起更新页面，避免部分赋值。
- [ ] 通过可替换的桌面 API 适配器验证发送失败、输入恢复、审批失败重载及重复点击。
- [ ] 保持处理期间用户新输入的草稿，错误恢复时尊重已编辑内容。

控制器实例与页面生命周期绑定，避免跨页面误共享会话。组件通过 props 和回调连接。

### 任务 4，拆分并统一展示组件

涉及 AppShell、Sidebar、ChatThread、MessageItem、MarkdownContent、ConfirmationPanel 和 Composer。

- [ ] 将侧栏宽度与折叠移到 AppShell，资料分组使用 Accordion。
- [ ] 核验 Resizable 所需底层依赖，采用后验证拖拽、键盘、窗口缩放和最小尺寸。
- [ ] 将 Markdown 净化和排版移到 MarkdownContent，长链接和表格不会撑开主区域。
- [ ] Composer 提供明确的发送快捷键提示，兼容中文输入法 composition，保留多行编辑方式。
- [ ] 消息区接近底部时跟随新增内容，回看历史时保留滚动位置。
- [ ] 将审批卡片独立展示，先保留阶段 A 已有命令行为。
- [ ] 删除被新组件替代的重复样式与拖拽代码。
- [ ] 在真实窗口检查 800×600、1280×800 和 200% 缩放，验证键盘 Tab、焦点、减少动态效果。

### 任务 5，连接流式反馈

涉及 commands.rs、session.rs、桌面 API、聊天控制器和消息 DTO。

- [ ] 桌面发送与恢复调用接入 Agent 已有的流式入口。
- [ ] 建立单次执行的 Tauri Channel，携带 execution_id、message_id、序号和文本增量。
- [ ] DTO 提供稳定消息 ID，历史消息从持久化事件和内容位置生成稳定标识。
- [ ] 控制器按执行 ID 和消息 ID 应用增量，丢弃过期执行和重复片段。
- [ ] 完整返回结果用于结束状态和历史校准，避免重复追加完整回答。
- [ ] 明确增量后的失败状态。已执行工具可能产生影响时，界面应展示失败并重新同步状态。
- [ ] 用模拟模型验证分片、中文、失败、历史校准和过期消息，前端异步逻辑需要时使用 Vitest。

停止执行需要一条可独立于长时间会话锁访问的取消通道，并涉及核心运行时。该能力在独立任务中设计和验证，界面有可工作的取消接口后再展示停止按钮。

### 任务 6，完善逐项审批

涉及 ConfirmationPanel、types、桌面 DTO、commands.rs 和 session.rs。

- [ ] 将 `onDecide(boolean)` 改为提交每项 tool_call_id 对应的决定。
- [ ] DTO 包含拟执行动作和经过适当转换的参数预览，保存观察时展示正文和证据引用。
- [ ] 每项可选择批准或拒绝，提供一并提交入口，未决定时显示清楚的提示。
- [ ] 审批请求携带 execution_id，后端先校验调用归属、重复 ID 和覆盖范围，再领取待执行记录。
- [ ] 保持数据库领取机制，验证重复提交与重启恢复不会重复执行已经领取的写入。
- [ ] 用模拟模型验证混合批准、拒绝、无效 ID、缺失决定、数据库失败和恢复重试。
- [ ] 本次先支持内容预览与逐项批准，参数编辑单独定义校验规则后实现。

## 八、验收与交付

- [ ] 主题、控件和状态反馈一致，长回答与证据容易阅读。
- [ ] 普通消息发送、等待、失败恢复和草稿行为符合预期。
- [ ] 阶段 B 完成后，增量可见、审批逐项有效、状态与后端一致。
- [ ] 现有模型调用、消息持久化和审批恢复的测试通过。
- [ ] 在 `apps/desktop` 执行 `npm run check` 与 `npm run build`。
- [ ] 在 `apps/desktop/src-tauri` 检查实际包名后执行相应 Cargo 测试和检查。
- [ ] 运行真实 Tauri 应用，保存默认窗口、宽窗口、长内容、审批、错误和键盘焦点截图。
- [ ] 交付记录写明新增依赖、已验证平台和仍待验证的行为。

## 九、参考文档

- Tailwind 的 SvelteKit 接入支持 Vite 插件方案。[官方接入文档](https://tailwindcss.com/docs/installation/framework-guides/sveltekit)
- Tailwind 提供主题变量和 OKLCH 色板，可用于统一设计变量。[主题变量](https://tailwindcss.com/docs/theme)、[颜色](https://tailwindcss.com/docs/colors)
- 实际 WebView 兼容性按所用 Tailwind 版本检查。[兼容性](https://tailwindcss.com/docs/compatibility)
- shadcn-svelte 提供 SvelteKit 安装与主题配置。[安装](https://shadcn-svelte.com/docs/installation/sveltekit)、[主题](https://shadcn-svelte.com/docs/theming)
- Resizable 的底层依赖与接口在采用前核验。[组件文档](https://shadcn-svelte.com/docs/components/resizable)
- Svelte 的 .svelte.ts 支持可复用响应式逻辑。[Svelte 官方文档](https://svelte.dev/docs/svelte/svelte-js-files)
