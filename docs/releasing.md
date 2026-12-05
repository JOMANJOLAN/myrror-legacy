# 跨平台检查与发布

所有开发继续使用 main。工作流放在 `.github/workflows/`。

## 本地发布构建

在仓库根目录执行：

```powershell
npm --prefix apps/desktop ci
npm --prefix apps/desktop run tauri -- build --no-bundle -- --locked
```

第二条命令同时构建生产前端和 Rust 发布程序，不生成安装包，适合先对比开发版与发布版的使用体验。Windows 可执行文件位于 `target/release/desktop.exe`。

需要生成安装包时，将第二条命令替换为：

```powershell
npm --prefix apps/desktop run tauri -- build -- --locked
```

安装包位于 `target/release/bundle/`。本地命令仅构建当前平台；跨平台安装包通过下文的 GitHub Actions 生成。

工作区根目录的 `[profile.release]` 使用 `opt-level = 3`、thin LTO 和单个代码生成单元，优先优化运行性能，代价是发布编译时间增加；不生成调试信息，并移除依赖可能携带的调试信息，保留符号用于排查问题。保留默认的 panic 展开行为。

这些设置不会直接优化 WebView 内的布局与动画。生产前端由 Tauri 的 `beforeBuildCommand` 调用 `npm run build` 生成。

发布程序不自动读取 `.env`。直接运行程序前，需按文末说明设置用于定位配置和数据库的 MYRROR_HOME 环境变量。

### 构建并运行发布版

脚本使用带 BOM 的 UTF-8 编码，以兼容中文 Windows PowerShell 5.1；编辑时请保留 BOM，避免中文注释被按系统编码误读。若执行策略阻止本地脚本，可使用 powershell.exe -NoProfile -ExecutionPolicy Bypass -File ./scripts/run-release.ps1，只对这次启动生效。

Windows 下，在仓库根目录执行：

```powershell
# 首次使用时先安装前端依赖：
npm --prefix apps/desktop ci

./scripts/run-release.ps1
```

脚本开头只设置 `MYRROR_HOME`，默认指向仓库根目录；配置、数据库与提示词按固定布局读取。需要其他主目录时修改脚本开头。不自动读取 `.env`；供应商引用的 API key 等环境变量仍由当前会话或系统环境提供，不在脚本中保存密钥。

脚本调用 Tauri 的 `build --no-bundle`，构建生产前端和优化后的 Rust 程序，成功后自动运行并等待退出；构建失败时不会启动旧产物。它显式选择本机 Rust 目标，并通过 Cargo metadata 获取实际输出目录，支持 `CARGO_TARGET_DIR`。程序路径为 `<target_directory>/<本机目标>/release/desktop.exe`（其他系统没有 `.exe` 后缀）。

该流程适合检查发布版的页面缩放、滚动与动画表现，不启动前端开发服务器，也不生成安装包。安装路径、快捷方式和安装依赖仍需通过实际安装包验证。程序继承当前环境并使用原有数据库，启动后产生的数据改动会正常保存。

## 检查

`ci.yml` 在推送 main、向 main 提交 PR 或手动触发时运行。发布流程也会复用它，检查待发布标签对应的准确提交。

Windows x64、Linux x64、macOS Apple Silicon、macOS Intel 分别运行：

- 版本一致性脚本及其测试。
- `cargo fmt --all --check`。
- `npm ci`、`npm run check`、`npm run build`。
- `cargo clippy --workspace --all-targets --locked`。
- `cargo test --workspace --all-targets --locked`。

Clippy 暂不将警告提升为错误，因为项目有已知警告。测试使用虚构数据和模拟模型，不需要 DeepSeek 密钥。

共用的 `.github/actions/setup-desktop/action.yml` 安装 Node 24、Rust stable、Linux 系统依赖，并缓存 npm/Cargo 依赖。

## 发布

`release.yml` 由 `v*` 标签触发，也能在 Actions 页输入已有标签重跑。标签必须与 Desktop 的所有版本字段一致，且对应提交已包含在 main 中。

完整检查通过、四个平台全部打包成功后，才创建或更新草稿 Release，附带 SHA256SUMS：

| 平台 | 安装包 |
| --- | --- |
| Windows x64 | NSIS `*-setup.exe` |
| Linux x64 | `.deb`、`.AppImage` |
| macOS Apple Silicon | ARM64 `.dmg` |
| macOS Intel | x64 `.dmg` |

macOS 使用对应架构的原生 runner。Linux 使用 Ubuntu 22.04 构建，运行目标仍需满足 Tauri/WebKitGTK 的系统依赖。

安装包也会保存在 Actions artifacts，保留 14 天。重跑可以替换草稿附件，不会覆盖已公开的 Release。草稿下载安装测试通过后，在 Releases 页面点击 Publish release。

## 首次启用

1. 将工作流和项目源码提交、推送到 GitHub。本次配置不会自动提交或推送。
2. Settings → Actions → General 中允许使用工作流引用的 Actions；默认允许时不必修改。
3. 普通检查只申请 contents: read；最后的发布 job 申请 contents: write。若组织策略禁止该权限，需要管理员允许发布工作流写入 Releases。

不需要个人访问令牌：GitHub 自动提供 GITHUB_TOKEN。不上传本机配置、数据库或聊天记录。

当前不接入 Windows 开发者证书和 Apple Developer 签名、公证；macOS 仅使用 ad-hoc 临时签名，不认证发行者身份。正式分发仍可能出现系统验证提示。以后接入证书时，将私钥和凭据放在 GitHub Secrets 中。

## 发布版本

同步更新以下文件的 Desktop 版本：

- `apps/desktop/src-tauri/tauri.conf.json`
- `apps/desktop/src-tauri/Cargo.toml`
- `apps/desktop/package.json`
- `apps/desktop/package-lock.json`（顶层 version 和 packages[""].version）
- `Cargo.lock` 中 desktop 包的版本

修改 Desktop 的 Cargo.toml 版本后，可在仓库根目录运行 `cargo check -p desktop` 更新 Cargo.lock，并将锁文件一起提交。CI 使用 --locked，不会悄悄改动锁文件。

在仓库根目录验证，例如当前版本：

```powershell
node .github/scripts/check-version.mjs v0.1.0
```

提交、推送 main 后，为对应提交创建同版本标签并推送：

```powershell
git tag v0.1.0
git push origin v0.1.0
```

下一版使用新版本和新标签。`v0.2.0-rc.1` 会被标记为 prerelease，但仍先生成草稿。

在 Actions → Release 查看各平台结果。环境或网络失败可重跑原标签；代码修改则提交并使用新版本标签。

这套工作流负责检查、打包和上传。应用内自动更新尚未接入。

参考：[Tauri GitHub Actions](https://v2.tauri.app/distribute/pipelines/github/)、[macOS 签名](https://v2.tauri.app/distribute/sign/macos/)。

## 安装后的运行环境

发布构建不自动加载开发 `.env`。运行前在系统环境或启动脚本中设置 `MYRROR_HOME` 主目录的绝对路径，目录内文件布局见 [应用配置](configuration.md)。安装包与 GitHub Actions 不需要也不包含本机 `.env`、供应商凭据或个人数据库。详细说明见 [应用配置](configuration.md)。
