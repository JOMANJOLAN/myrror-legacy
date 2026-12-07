# 供应商设置、模型路由与图标操作

## 用户要求与最终方案

操作按钮尽量使用图标，保留悬停提示和无障碍名称；供应商、模型和路由等内容选项仍显示名称。设置覆盖供应商、模型、路由和常规参数。

用户明确要求完全弃用旧模型配置，采用 cc-switch 的供应商结构，并确认由 Myrror 独立保存。实现不读取旧 models.json，不兼容 provider 数组或扁平模型映射，也不读取 cc-switch 作为运行时数据源。用户随后授权读取本机 cc-switch 的 DeepSeek 记录，用于初始化独立配置。

## 源码参考

参考仓库 https://github.com/farion1231/cc-switch ，读取提交 64482a7d6869f0544caf9e62dc6428602e9cfa6e，MIT。源码位于 myrror-vendor/cc-switch。

- src/types.ts 与 src-tauri/src/provider.rs：供应商身份、名称、类型、URL、API Key、模型配置和附加资料。
- src/components/universal/UniversalProviderFormModal.tsx：供应商表单与下属模型。
- src/components/providers/forms/BasicFormFields.tsx 与 ApiKeyInput.tsx：基础字段、网站、备注及新输入密钥的显示切换。
- src-tauri/src/proxy/provider_router.rs：一致快照、顺序备用队列及冷却连接跳过。
- src-tauri/src/proxy/circuit_breaker.rs：失败计数、冷却和单个恢复探测许可；取消释放许可。

借鉴其供应商中心管理方式并独立适配。cc-switch 的应用同步、OAuth、外部客户端接管和协议转换不属于 Myrror 当前范围。

## 架构选择

采用进程内 ChatModel 路由，CLI 与桌面共用。直接照搬 HTTP 本地代理会引入额外端口和协议转发，而 Myrror 已掌握完整模型调用链，因此不采用。前端沿用 Svelte、Bits UI 和 Lucide。

providers.json 同时保存 providers、routes、currentTarget，字段采用 camelCase。供应商保存共享 URL、apiKey、协议及模型列表；模型仅保存稳定 ID、实际模型名称、流式开关及额外请求参数。供应商名称和实际模型名称与稳定 ID 分离，编辑显示名称不改路由引用。

目标使用 model:<供应商 ID>:<模型 ID> 或 route:<路由 ID>。路由成员只能是模型目标。新示例位于 config/providers.json.example。app.json 管理运行参数；2026-12-04 起文件路径只来自环境变量，见 docs/configuration.md。应用仅保留 MYRROR_HOME 环境配置入口；模型目标和密钥只读 providers.json，日志只读 app.json，不再接受 MYRROR_TARGET、RUST_LOG、密钥环境变量或示例的命令行临时目标。

## 设置与交互

设置页包含图标分类栏及供应商、路由、常规三个区域。供应商下可以添加多个模型，供应商自身只存一份凭据。API Key 不回传，只提供 hasApiKey。空白保留、填写替换、明确清除；跨站点更换 URL 时不能继承原有存储密钥或环境变量绑定。新增稳定 ID 不继承其他供应商凭据。

所有候选模型仅使用所属供应商明确配置的凭据，不隐式继承默认 OpenAI Key、组织或项目。保存前校验并构建候选客户端；配置锁、修订号、忙碌与待确认保护保留。供应商、模型、路由和目标在同一个文件原子保存，成功后更新空闲 Agent，保留对话历史。应用配置、供应商配置及数据库文件不能指向同一文件。

常规设置修改 Agent 步数、输出上限和常用查询/池/日志参数。Agent 参数可在空闲时应用，Store 与日志参数保存后提示重启；未展示字段和路径保留。两个设置快照只在修订号一致时载入，避免授权陈旧草稿覆盖外部修改。

首页入口、保存、丢弃、返回、重载、确认等使用图标。编辑器仍保留用户要求的原型行为：保存和添加引用可占位，返回立即退出，丢弃需确认。

## 路由语义

第一项为主目标；关闭故障转移仅构建并调用第一项。启用后按队列顺序尝试，每个目标每次调用最多尝试一次。连接错误、超时、HTTP 408/429/5xx 和 SSE 传输断开可作为瞬时失败；认证和参数错误直接返回。

流式首块前允许切换。获得首块后，后续断流或块间超时直接终止，不切换或重放。非流式目标转换为完整单块响应。工具不在路由层执行。

连续瞬时失败达到阈值进入冷却，到期放行一个恢复探测，取消释放许可。状态仅属于路由实例，重新应用或重启后重置。正常并发成功不会让随后返回的失败记录失效。

HTTP 执行使用 async-openai 的 Tower 中间件入口，保存状态码并在 SDK 读取错误正文前返回经过处理的错误。不会把上游正文、密钥或请求材料写入路由日志。基础地址尾斜杠规范化，拒绝嵌入凭据、query 或 fragment 的基础地址。

## 本机 DeepSeek 初始化

只读读取用户授权的本机 cc-switch 记录，将该供应商与实际模型写入已忽略的 config/providers.json。源记录用于 Claude 的 Anthropic 接口，映射为 DeepSeek 的 Chat Completions 地址；模型名去除 Claude 客户端上下文后缀。为当前工具调用协议设置非思考模式。源库未写入，密钥不输出，没有发送真实模型请求。

check_config 示例只加载和校验配置并创建客户端，不打开应用数据库、不发送请求、不输出密钥。

## 验证范围

测试使用新结构虚构供应商和本地虚构 HTTP 服务；旧格式被拒绝。覆盖稳定引用、凭据归属与清除、修订冲突、会话历史、忙碌/待确认、队列、超时、冷却、取消、流式不重放、HTTP 状态保留、尾斜杠与文件配置边界。前端 check/build，浏览器检查分区、新供应商和多个模型。完整原生端到端请求需要另外执行。
