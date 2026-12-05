# MYRROR_HOME 单一主目录配置

目标：仅由 MYRROR_HOME 决定配置和数据位置，保留当前布局，不迁移数据库。

设计：ConfigPaths::from_env 绝对化主目录，派生 config/app.json、config/providers.json、myrror.db、config/prompts/reflection.md。旧路径变量不再读取。提示词文件缺失使用内置内容，其他读取错误仍报错。dotenvy 仅用于开发入口；发布脚本只设置主目录。

实施步骤：
1. 为缺失/空主目录、相对路径、dotenv 优先级、旧变量无效和提示词回退更新集成测试，先确认旧实现失败。
2. 修改 config/files.rs 与 config.rs，业务模块继续接收解析好的 ConfigPaths。
3. 同步 .env、.env.example、发布脚本、CLI 注释和文档，旧方案标为已替代。
4. 运行相关 Rust 测试、桌面检查、格式检查和引用扫描；不构建安装包、不提交、不调用模型。

验证结果：
- 修改前，五项环境路径测试及提示词缺失回退测试失败，确认覆盖行为差异。
- 修改后，environment/configuration 集成测试共 15 项通过；Agent 与桌面端库测试共 32 项通过。
- 本机 .env 已收敛为 MYRROR_HOME；现有供应商文件、数据库和外部提示词仍可定位，app.json 缺失时继续使用默认值。
- 发布脚本语法和主目录赋值检查通过；保留 UTF-8 BOM，未运行实际发布构建。
