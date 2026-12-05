# common、import 与 store 的职责

## common：稳定的数据契约

chat/qq 和 chat/wechat 分别定义规范化资料集合、用户/联系人、会话/群成员、消息/消息键，各自按 import、user、chat、message 文件组织。QqImport / WeChatImport 的名字表示 Store 可接收的整份资料，不绑定某个工具的 JSON、数据库版本、密钥格式或主机目录。

input 保存用户主动录入的日记/随笔等；records 保存观察、行动和人物事实及其状态。这些结构表达业务含义，Agent 与 Store 都会使用，放在 common。common 不依赖 import、store、SQLx 或工具运行环境。

## import：隔离不断变化的工具

导入方式不稳定是来源适配问题。QqExtractor 和 WeChatExtractor 分别定义“某个工具的材料 → 本平台 common 数据”，不提供跨平台统一消息类型。新增工具时新增适配器，负责字段映射、来源身份解释、内容转换和来源有效性处理。

当前 import::extract 定义两个 trait，import::extract::dev 提供 DevQqExtractor、DevWeChatExtractor，读取现有 Python 工具链生成的规范化 JSON；不是所有工具都必须先输出这种 JSON。其他实现可以读取自己的 JSON、SQLite 或其他材料，再构造同一平台数据。dev 是工具链定位，不是 cfg(debug_assertions)，发布构建也可以调用。

trait 当前同步返回 Result，因为现有实现是本地文件解析；调用者如在异步交互中处理大型文件，应放入阻塞任务。需要异步远程来源时再根据真实调用方式调整，不让此处隐式执行取密钥、重启客户端或联网探索。

import 的正常依赖中没有 store，ExtractError 不包含 Store 错误。提取器不接收 Store、不执行应用数据库写入，也不决定事务和幂等键。Store 仅作为 examples/tests 的开发依赖，由入口编排两个阶段。

## store：持久化和查询

Store 的 chats::qq 和 chats::wechat 各自拆成 import、read 两个模块。平台父模块仅组织与导出，不混合读取。Store 接收 common 中规范化数据，完成平台内身份关联、事务、组合主键去重、资料更新、原有头像/媒体保留以及消息和业务记录读取。它不知道资料来自哪种 QQ/微信工具。

ObservationRow / ProfileRow 等 SQL 行模型，以及带 FromRow 和 JOIN 派生展示作者的 QqMessageRecord / WeChatMessageRecord 属于查询投影，保留在 Store，不为了“被调用方用到”就全部搬进 common。若将来需要公开的独立业务展示 DTO，再按实际边界定义。

## 调用方向

```text
某工具的 QQ 输出 → QqExtractor → common::QqImport → Store::import_qq
某工具的微信输出 → WeChatExtractor → common::WeChatImport → Store::import_wechat
```

串联发生在 CLI/应用入口，不是 Extractor 内部。纯业务数据归 common，工具特有格式归 import 的具体适配器，SQL 和数据库生命周期归 store。此调整不改变数据库结构或现有资料。


## 导入输入的边界

每份资料须包含本次所引用的用户与会话；Store 在输入建立的映射中解析关联，不会因数据库已有同名来源身份就自动补齐缺失的输入关联。空的可选资料字段沿用已有值，不表示“清除”。

媒体保留仅针对 content 对象顶层 media 数组中具有字符串 path 的引用：更新内容时将旧本地路径补入新数组并按路径避免重复。不合并任意嵌套 JSON，也不替来源工具验证附件内容。来源原始行和未解析字段留在私有快照，不保证全部进入应用表。
