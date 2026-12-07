# QQ / 微信聊天记录提取与接手手册

核对日期：2026-12-05。目标：接手者无需翻阅聊天上下文，就能在本机重新采集、导入并验证。当前实测平台是 **Windows x64、NTQQ、微信 4.x（Weixin.exe）**；不把其他平台或任意客户端新版视作已适配。

## 先读这一段

完整流程是：**当前客户端加密库及 WAL → 新快照 → SQLCipher 解密 → 原工具解析 → QQ/微信各自 JSON → Rust 导入 → 按原生消息键验证**。

- 常规刷新复用已验证的密钥，客户端可以保持登录。先关闭 Myrror 桌面程序，避免其他写入干扰验收。
- 不用 OneBot，不调用模型，不把旧 tools 明文库当最新来源；源库只读复制，不运行精简、删表或回写客户端的脚本。
- `tools/`、`exports/`、私有密钥和数据库均被 Git 忽略。**只有 Git 仓库不包含全部提取依赖和用户配置。** 同机接手先检查已有文件；换机必须带上下面说明的工具和本机重新取得的密钥。
- `MYRROR_HOME` 是应用唯一目录环境变量；以下 `$repo`、`$run` 等只是 PowerShell 局部变量。不要使用 `$home`，它与 PowerShell 内置 `$HOME` 冲突。
- 命令均从 Myrror 根目录运行，除非某段显式切换目录。路径示例不含真实账号或密钥。

## 1. 文件、工具与职责

| 文件/目录 | 职责 | 是否随 Git 保存 |
| --- | --- | --- |
| scripts/capture-latest-chat-sources.py | 复制当前加密库/WAL，SQLCipher 校验和导出明文 | 是 |
| scripts/prepare-chats.py | 调用 QQ protobuf、微信 reader/media，生成分平台导入 JSON | 是 |
| scripts/verify-chat-refresh.py | 备份旧库、保存原生键/UUID，验证导入结果 | 是 |
| crates/import/examples/import_qq.rs | QQ 独立导入入口，显式接收 home 和 QQ JSON | 是 |
| crates/import/examples/import_wechat.rs | 微信独立导入入口，显式接收 home 和微信 JSON | 是 |
| docs/examples/chat-sources.json.example | 不含隐私的源配置模板 | 是 |
| docs/chat-extraction-toolchain.json | 已实测工具提交号、微信适配层文件摘要 | 是 |
| tools/qq-db/nt_msg_db_util | QQ 解析器、protobuf 定义、SQLCipher Python 环境 | 否 |
| tools/qq-db/qq-win-db-key | QQ 首次获取密钥的 Windows 调试脚本 | 否 |
| tools/wechatmsg-4x/WeChatMsg-4x/wx4 | 本地微信 4.x 适配层，包含 key、reader、media | 否 |
| exports/evidence-source-config.json | 本机真实源路径和本人原生身份 | 否 |
| tools/qq-db/decrypt_export.sql | QQ 私有密钥文本，capture 只读取其中 pragma key | 否 |
| tools/wechatmsg-4x/WeChatMsg-4x/wx4_keys.json | 微信各库的 enc_key / salt、实时 db_storage 目录 | 否 |
| MYRROR_HOME/myrror.db、materials/ | 应用库、消息媒体文件 | 否 |

其他旧 export_to_myrror.py、audit-import-sources.py、历史设计文档用于旧流程/审计，**不是这份手册的执行入口**。

### QQ 工具恢复和环境

已实测两个目录没有本地修改，提交号见 manifest。仅在目录缺失时执行，不覆盖已有目录：

```powershell
git clone https://github.com/QQBackup/nt_msg_db_util.git tools/qq-db/nt_msg_db_util
git -C tools/qq-db/nt_msg_db_util checkout 4b9d436a8a39529b5f9f34234fe8400c16c7a5d7
git clone https://github.com/QQBackup/qq-win-db-key.git tools/qq-db/qq-win-db-key
git -C tools/qq-db/qq-win-db-key checkout 5c643c39bdc65a7ce3ecc414052fdfd93d5f9107
uv sync --project tools/qq-db/nt_msg_db_util --locked
```

系统需具备 Git、Rust 工作区要求的工具链、uv，以及可运行的 Python。QQ 工具 pyproject 要求 Python >=3.14；本机采集解释器为其 `.venv/Scripts/python.exe`。准备消息时另用 Python 3.12，避免旧微信依赖与 QQ 工具环境互相牵制。

`sqlcipher3` 必须是真的带 SQLCipher 的实现，标准库 sqlite3 只能读明文，不能替代。若新机器无法安装对应 wheel，应先解决该解释器的 SQLCipher 构建/安装，再执行采集，不能跳过解密校验。

### 微信适配层恢复：不要只下载一个同名项目

本机 wx4 来自本地提供的 WeChatMsg-4x 目录，没有可核实的上游 Git 提交。其 `__version__` 不是可复现来源标识。随便下载一个旧版 WeChatMsg 不保证包含这里的 4.x 适配。

已单独保存 **仅 11 个 Python 源文件** 的私有备份：`exports/toolchain/wx4-adapter-source.zip`，不含密钥、聊天库、导出或缓存。manifest 记录压缩包及每个源码文件的 SHA-256。同机已有 wx4 时无需恢复；换机应携带此归档与 manifest。缺少归档/原适配层时，需先向资料持有人取得它，不能声称仅靠 Git clone 就能完整复现。

恢复前核对压缩包摘要；目标目录不存在时再解压，包内顶层目录是 wx4：

```powershell
$manifest = Get-Content docs/chat-extraction-toolchain.json -Raw | ConvertFrom-Json
$archive = 'exports/toolchain/wx4-adapter-source.zip'
if ((Get-FileHash $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $manifest.wechat_adapter.archive_sha256) {
    throw 'WeChat adapter archive checksum mismatch.'
}
# 仅当 wx4 缺失时执行；不要覆盖另一份有改动的适配层。
Expand-Archive -LiteralPath $archive -DestinationPath tools/wechatmsg-4x/WeChatMsg-4x
```

已实测 Python 3.12.15、protobuf 7.36.2、zstandard 0.26.0、pycryptodomex 3.24.2；下文 uv 命令固定三个包版本，Python 选择 3.12 系列。常规准备通过这些依赖完成；不必安装第三方完整 GUI 的 PyQt/PyAudio 等全部依赖。首次取微信密钥的 wx4 CLI 也通过这套 Python 环境运行。

## 2. 定位当前账号与私有配置

先复制模板到被忽略的文件，已存在时直接检查，不覆盖：

```powershell
New-Item -ItemType Directory -Force exports | Out-Null
if (-not (Test-Path exports/evidence-source-config.json)) {
    Copy-Item docs/examples/chat-sources.json.example exports/evidence-source-config.json
}
```

在本地编辑所有占位值，建议 JSON 路径用正斜杠和绝对路径，数字账号也写成字符串。不要把编辑后的文件提交、粘贴到公共日志。

| 配置字段 | 填什么、如何确认 |
| --- | --- |
| qq.live_db | 当前 QQ 账号正在更新的 nt_db/nt_msg.db；在 QQ 数据保存目录中定位，常见于 Documents/Tencent Files 下，不能任选同名文件 |
| qq.tool_dir | nt_msg_db_util 根目录，必须含 3.export.py、msgdb/proto |
| qq.owner_uid | 本人 QQ NT UID，不是 QQ 号；从新解密库的方向证据确认，见下文 |
| qq.owner_uin | 本人 QQ 号，字符串，与当前登录账号核对 |
| wechat.tool_dir | 含 wx4/ 的父目录，不是 wx4 目录本身 |
| wechat.account_dir | 当前 xwechat_files/<wxid>_<4位后缀> 目录，含 db_storage 和 msg；不是 db_storage 本身 |
| wechat.owner_uid | 源 username/wxid，不是 alias 展示微信号；与 account_dir 前缀和登录账号核对 |

微信真实数据根目录由私有 wx4_keys.json 的 `_db_storage` 决定。Windows 配置线索为 `%APPDATA%/Tencent/xwechat/config/*.ini`，Documents 可能被 OneDrive/用户设置重定向。`wx4/paths.py` 实现了这些定位规则。本地 `python -m wx4 info` 会显示账号/目录，输出属于私有资料。

capture 成功后会在 `$run/sources.json` 内补写 qq.plain_db 和 wechat.db_storage，均指向**本轮新解密快照**。输入模板不需要这两个派生字段；旧的 qq.export_db 不再使用。不要手工改成历史明文目录。

### 首次确认 QQ 本人 UID

capture 只用 live_db 和密钥就能解密，不使用 owner_uid/owner_uin 解析消息；所以首次可先采集，再在本地新快照查询：

```sql
select distinct "40020", "40033"
from c2c_msg_table
where "40013" in (1, 2, 3) and "40020" is not null and "40033" > 0;
```

这是当前解析器用于确认本人身份的方向证据，结果应与本人 QQ 号匹配，且只有一对 UID/UIN。仅本地检查结果，正确填写私有配置；已完成采集时，还要同步更新本轮 sources.json 的本人字段，或修正配置后重新采集。若无结果或出现多对，不用昵称猜测，应核对账号和当前 QQ 源格式。prepare 会再次验证，不匹配就停止。

## 3. 密钥：已有则验证复用，失效再获取

### QQ

capture 从 `tools/qq-db/decrypt_export.sql` 解析如下语句；这是文件格式示意，真实密钥只在本机填写：

```sql
pragma key = 'REPLACE_WITH_LOCALLY_OBTAINED_QQ_KEY';
```

可保留其他 SQL，但 capture 不执行它们，也不依赖里面的旧输入路径。单引号按 SQL 规则写成两个单引号；不要把密钥作为命令行参数。

没有可用密钥时，原工具 `scripts/windows/ntqq/windows_ntqq_get_key.ps1` 通过 wrapper.node 的 nt_sqlite3_key_v2 定位和启动调试取得密钥。它会启动 QQ，可能需要重新登录；**这不属于每次刷新步骤**。先协调客户端操作。以下输出含密钥，重定向至私有文件，不在 AI 工具输出中展开：

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/qq-db/qq-win-db-key/scripts/windows/ntqq/windows_ntqq_get_key.ps1 *> exports/qq-key-private.log
```

自动定位 wrapper.node 失败时按该脚本参数指定 `-WrapperNodePath`，不能使用另一版 QQ 的文件。`-NoDebugForKey` 只分析地址，不会取得密钥。将已确认的密钥在本地写入上述 SQL 文件，后续 capture 成功读取当前库才算验证有效。

### 微信 4.x

私有 wx4_keys.json 由适配层生成，结构要点如下；不要自己猜值：

```json
{
  "_db_storage": "C:/ABSOLUTE/PATH/xwechat_files/ACCOUNT/db_storage",
  "contact/contact.db": {
    "enc_key": "64_HEX_CHARACTERS_FROM_THE_TOOL",
    "salt": "DATABASE_SALT_FROM_THE_TOOL"
  }
}
```

每个所需库/分片有自己的条目，enc_key 是 32 字节派生密钥的 64 位十六进制表示，不能把一个库的密钥套给所有库。换机/换号不能直接复用另一账号的文件。

需要补取时保持微信登录，在工具父目录执行；相对的 key-file 以该目录为基准。使用新文件，验证后再替换现用 wx4_keys.json：

```powershell
$repo = (Get-Location).Path
Push-Location tools/wechatmsg-4x/WeChatMsg-4x
try {
    uv run --python 3.12 --with protobuf==7.36.2 --with zstandard==0.26.0 --with pycryptodomex==3.24.2 --no-project python -m wx4 --key-file wx4_keys.new.json key *> (Join-Path $repo 'exports/wechat-key-private.log')
    if ($LASTEXITCODE -ne 0) { throw 'WeChat key acquisition failed.' }
} finally { Pop-Location }
```

多账号时使用 CLI 全局参数 `--wxid` 或 `--db-storage` 指定目标，再跟 `key` 子命令。权限不足按工具提示使用管理员终端；版本不支持则先处理适配问题。新分片缺密钥时补取，而不是改用旧明文库凑数。

取得新文件后，先在本机核对其 _db_storage 与所选账号目录对应，再从仓库根目录用新密钥执行一次只采集验证。它不导入业务库；成功标准是退出码为零，capture-report.json 中必需库均成功并通过完整性检查。成功后备份现用文件并切换：

```powershell
$newKey = 'tools/wechatmsg-4x/WeChatMsg-4x/wx4_keys.new.json'
$currentKey = 'tools/wechatmsg-4x/WeChatMsg-4x/wx4_keys.json'
$keyProbe = Join-Path 'exports' ('key-check-' + [guid]::NewGuid().ToString('N'))
& tools/qq-db/nt_msg_db_util/.venv/Scripts/python.exe scripts/capture-latest-chat-sources.py --sources exports/evidence-source-config.json --qq-key-file tools/qq-db/decrypt_export.sql --wechat-key-file $newKey --out $keyProbe
if ($LASTEXITCODE -ne 0) { throw 'New key validation failed; retain the current key file.' }
if (Test-Path $currentKey) {
    Copy-Item -LiteralPath $currentKey -Destination (Join-Path $keyProbe 'previous-wx4-keys.json')
}
Copy-Item -LiteralPath $newKey -Destination $currentKey
```

第一次准备也依照此步骤生成 wx4_keys.json；验证失败不切换旧文件。keyProbe 仅用于密钥验证，正式第 5 节仍创建新的采集目录，不拿探测快照冒充后续最新记录。


## 4. 同机操作前检查

关闭 Myrror；QQ/微信完成本机同步。本手册的“最新”仅指已同步至本机的记录。先运行无私人数据的测试和帮助命令：

```powershell
& tools/qq-db/nt_msg_db_util/.venv/Scripts/python.exe -c 'import sqlcipher3.dbapi2 as c; print(c.connect(":memory:").execute("pragma cipher_version").fetchone())'
& tools/qq-db/nt_msg_db_util/.venv/Scripts/python.exe scripts/test-capture-chat-sources.py
& tools/qq-db/nt_msg_db_util/.venv/Scripts/python.exe scripts/capture-latest-chat-sources.py --help
uv run --python 3.12 --with protobuf==7.36.2 --with zstandard==0.26.0 --with pycryptodomex==3.24.2 --no-project python scripts/prepare-chats.py --help
uv run --python 3.12 --with protobuf==7.36.2 --with zstandard==0.26.0 --with pycryptodomex==3.24.2 --no-project python scripts/test-prepare-chats.py
uv run --python 3.12 --no-project python scripts/verify-chat-refresh.py --help
```

上述 SQLCipher 版本查询必须返回非空版本。准备过程需要足够的临时磁盘和内存；头像 JSON 使用字节数组，体积可能数百 MB，不能根据聊天文本大小估算资源。

确认 live_db、tool_dir、account_dir 和密钥文件存在，账号对应正确。MYRROR_HOME 应是实际应用资料目录；它与私有源配置的路径是两回事。

## 5. 正式采集、导入和验证命令

从 Myrror 根目录运行。默认只用本地头像；已有明确网络授权且需要远程头像时，将 `$avatarArgs` 改为 `@('--download-avatars')`。此开关**只属于 prepare-chats.py**，不能传给 verify-chat-refresh.py。

```powershell
$repo = (Get-Location).Path
# 本机调试资料在仓库根目录；若实际使用另一目录，在此填实际目录。
$env:MYRROR_HOME = $repo
New-Item -ItemType Directory -Force $env:MYRROR_HOME | Out-Null
$run = Join-Path $repo ('exports/latest-capture-' + [guid]::NewGuid().ToString('N'))
$avatarArgs = @()

& tools/qq-db/nt_msg_db_util/.venv/Scripts/python.exe scripts/capture-latest-chat-sources.py --sources exports/evidence-source-config.json --qq-key-file tools/qq-db/decrypt_export.sql --wechat-key-file tools/wechatmsg-4x/WeChatMsg-4x/wx4_keys.json --out $run
if ($LASTEXITCODE -ne 0) { throw 'Capture failed; do not prepare or import.' }

uv run --python 3.12 --with protobuf==7.36.2 --with zstandard==0.26.0 --with pycryptodomex==3.24.2 --no-project python scripts/prepare-chats.py --sources (Join-Path $run 'sources.json') --out (Join-Path $run 'prepared') --home $env:MYRROR_HOME @avatarArgs
if ($LASTEXITCODE -ne 0) { throw 'Preparation failed; do not import.' }

if (Test-Path (Join-Path $env:MYRROR_HOME 'myrror.db')) {
    uv run --python 3.12 --no-project python scripts/verify-chat-refresh.py baseline --home $env:MYRROR_HOME --before (Join-Path $run 'before-refresh.json')
    if ($LASTEXITCODE -ne 0) { throw 'Baseline or backup failed; do not import.' }
} else {
    # 首次建库：之前没有任何消息，生成空基线；没有旧库可备份。
    $emptyBaseline = '{"qq":{"messages":[],"user_ids":[]},"wechat":{"messages":[],"user_ids":[]}}'
    [System.IO.File]::WriteAllText((Join-Path $run 'before-refresh.json'), $emptyBaseline, [System.Text.UTF8Encoding]::new($false))
}

cargo run -p import --example import_qq --locked -- $env:MYRROR_HOME (Join-Path $run 'prepared/qq.json')
if ($LASTEXITCODE -ne 0) { throw 'QQ import failed.' }
cargo run -p import --example import_wechat --locked -- $env:MYRROR_HOME (Join-Path $run 'prepared/wechat.json')
if ($LASTEXITCODE -ne 0) { throw 'WeChat import failed; QQ may already have committed.' }

uv run --python 3.12 --no-project python scripts/verify-chat-refresh.py verify --home $env:MYRROR_HOME --before (Join-Path $run 'before-refresh.json') --qq-input (Join-Path $run 'prepared/qq.json') --wechat-input (Join-Path $run 'prepared/wechat.json') --out (Join-Path $run 'verification.json')
if ($LASTEXITCODE -ne 0) { throw 'Verification failed; do not report success.' }
```

`$run` 和其 prepared 必须是本轮全新路径；脚本拒绝复用已存在的输出目录。不要把这里的 MYRROR_HOME 赋值误当作自动发现路径。import example 直接接收此目录并使用默认 Store 配置，不需要供应商/API key，也不读取 app.json 来决定数据库路径。

每个平台导入各自一个事务，不是 QQ+微信跨平台单事务。QQ 成功、微信失败时，QQ 可能已提交；查明原因后幂等重试，不直接删库。现有数据库必须匹配当前迁移；出现校验和不匹配先检查版本，不删 _sqlx_migrations，也不自动清空资料。

## 6. 每一步究竟做了什么

### 采集和解密

1. 同时复制源主库和存在的 `-wal`，复制前后检查文件大小与纳秒修改时间；变化时最多重试三次。源库只读，恢复发生在副本。
2. QQ 仅对副本剥去 1024 字节 NTQQ 头。设置顺序是 cipher_page_size=4096、key、kdf_iter=4000、cipher_hmac_algorithm=HMAC_SHA1、cipher_kdf_algorithm=PBKDF2_HMAC_SHA512，首次读表前完成。
3. 微信以对应库的 raw enc_key 打开副本。SQLCipher 读取 WAL 已提交视图，使用 sqlcipher_export 生成明文；不手工拼接 WAL 页、不复制源 SHM。
4. 加密视图和明文均检查 integrity_check。只选择聊天需要的 contact/contact.db、session/session.db、message/message_N.db、message/biz_message_N.db、message/media_N.db、message/message_resource.db、head_image/head_image.db、hardlink/hardlink.db。
5. 对实时目录发现的新所需分片检查密钥覆盖，不只处理 message_0；缺密钥或校验失败就停止。不同库逐个采集，不宣称整个账号同一时刻的全局快照。

### 内容准备和入库

QQ 与微信使用独立 Collector、消息构造函数、Rust JSON 入口和 Store 方法；不再输出 platform 字段用于自动分派。QQ JSON 必须交给 import_qq，微信 JSON 必须交给 import_wechat；根字段和原生消息字段不可互换。

- QQ：原 3.export.py 解析 c2c_msg_table/group_msg_table 的 protobuf；准备脚本从原表取得原生身份、方向、发送时间、群名片等，补充 40900 转发缓存。它会遍历源消息，不只遍历原导出器留下的结果。
- 微信：wx4.reader 读取会话、联系人、各消息分片和 Name2Id，wx4.media 处理媒体。联系人保存 wxid、可得的 alias、昵称、备注，群消息关联实际作者；未知作者/时间留空。
- QQ 缺真实会话身份/msg_id 的记录排除；微信会话必须在 SessionTable 且 server_id 为正整数。不造替代 ID；排除数量写入 preparation-report.json。历史缺 server_id 的五条仍被排除。
- 四个 avatar 字段输出 JSON 字节数组，Rust Option<Vec<u8>> → SQLite BLOB；优先本地 head_image，显式下载只允许 wx.qlogo.cn/wework.qpic.cn，跳转也限制在这些 HTTPS 域名。取不到图片为空，重导时不清空已存头像。
- 消息媒体另存 MYRROR_HOME/materials/blobs，以摘要复用；content_json 保留内容和文件引用，text 只是可检索文字。并非所有图片都可解密：微信 V2 DAT 可能只能保留加密文件和引用，QQ 源库可能只有资源引用；不保证每个附件都有可播放的文件。
- 用户分别按 QQ uid / 微信 wxid 匹配。QQ 消息以 (chat_id, msg_id) 为主键，微信消息以 (chat_id, server_id) 为主键，两张消息表没有额外 id/UUID。用户、会话和 Agent 业务记录仍使用 UUID v7；重导保留会话/用户 UUID，历史发送时间仍取 timestamp/seq。

字段和表说明见 [平台聊天资料](platform-chat-storage.md)、[导入字段](import-export-fields.md)、[数据库结构](database-schema.md)。

## 7. 验收和产物定位

| 本轮文件 | 用途 |
| --- | --- |
| capture-report.json | 采集时间、WAL 字节数、所需库导出及完整性结果 |
| sources.json | 指向本轮明文库的私有配置，不能提交 |
| encrypted/、plain/ | 原始加密快照与新解密库，供本地核对 |
| prepared/qq.json、wechat.json | 本轮平台导入材料，含私人内容和头像字节 |
| prepared/preparation-report.json | 各资料数量、excluded 排除数；开启下载时另有 avatars 数量 |
| before-refresh.json、before-refresh.db | 分平台原生键及会话/用户 UUID 基线及旧库 SQLite backup；首次建库没有旧库备份 |
| verification.json | 预期新增、实际新增、保留 UUID 数、外键和完整性验证结果 |

验收不是要求“新增必须等于零”，而是新增恰好等于新快照的原生键差集，原生消息组合键、会话 UUID 和用户 UUID 不变，最终消息键集合等于本平台旧/新并集；外键错误为零、integrity_check 为 ok。

第一次从空库成功，只证明首次导入。验证跨快照幂等时，再完整运行第 5 节，重新获取当前客户端快照，生成另一个 run。不要仅重放同一个旧 JSON 充当本轮验收。

历史实测（删除消息 UUID 之前）：首次 v7 重建 63,502 条，第二份最新快照 QQ 新增 3、微信新增 1，总计 63,506 条；已有 63,502 条消息、3,265 个用户 UUID 保持。微信有 2,169 个用户和 185 个会话的 BLOB 头像；1,870 个远程链接成功 1,787、失败 83。数字是历史基线，不是后续执行的固定期望值。

## 8. 常见失败与处理

| 现象 | 检查和处理 |
| --- | --- |
| ModuleNotFoundError: sqlcipher3 | 使用 QQ 工具的 .venv 解释器，先完成 uv sync；不要换成普通 sqlite3 |
| No module named wx4 / msgdb | 核对 tool_dir 的父目录层级、适配层恢复和 QQ 提交；不要指向历史导出目录 |
| QQ owner does not match | 对照本轮新明文库的方向证据和当前账号，修正私有源配置 |
| WeChat owner does not match | 核对 account_dir 前缀、owner_uid、wx4_keys.json 的 _db_storage 是否同一账号 |
| capture_failed / new_database_requires_source_key_refresh | 私下检查目录和密钥；补取新分片密钥，不回退旧库。capture 顶层故意只输出异常类别 |
| source_changed_during_capture | 客户端仍在大量写入，待同步稳定后换新 run 重采；不要提高过滤宽容度 |
| invalid_server_id / missing_conversation_id | 属于当前有效性排除；检查数量是否异常，不补造身份/消息键 |
| 头像缺失 | 查看本地缓存、下载开关及 avatars 统计；不能以 URL 字符串字节冒充图片 |
| 输出目录已存在 | 换新 run；不要删除不确定来源的旧快照 |
| PowerShell 禁止执行 .ps1 | 仅对取 QQ 密钥那次 powershell.exe 使用 -ExecutionPolicy Bypass，不必改系统全局策略 |
| 迁移校验和不匹配 | 先备份、核对应用代码/库版本；调试重建需另获清库授权，正式用户库应走迁移 |

## 9. 给下一位 AI 的操作约定

先读本页和 manifest，核对依赖及私有文件是否齐全；已有环境优先复用。只输出聚合数量和验证结果，不回显配置、密钥、账号、昵称、聊天正文或远程头像 URL。key 脚本日志也属于私有材料。

普通刷新不需要重新登录、调试进程、重建库或联网下载头像；只有相应步骤必要时才执行。客户端升级后先做小范围兼容核对，不能把 2026-12-05 的实测等同于永久支持。完成时报告本轮 run 的本地位置、两平台新增数、本平台原生键与会话/用户 UUID 是否保持和验证结果；任何失败都写清停在哪一步。


## 严格分平台后的接口与证据

当前命令使用 import_qq / import_wechat 两个 example，验证脚本要求 --qq-input / --wechat-input。旧 import_chats 和 --input 自动分派不再存在。本机当前开发库已备份并转换到新基线，聊天内容、头像、媒体和其他业务记录保留；其他旧开发库不能直接套用新 SQL，应先备份并显式转换。

证据分别存入 qq_evidence_json 和 wechat_evidence_json，分别包含 {"chat_id":"...","msg_id":"..."} 与 {"chat_id":"...","server_id":"..."}，不得交换或只引用一个无来源的消息 UUID。Chunk 来源的 qq_messages / wechat_messages 同样分开。数据准备和验证过程中，只复用文件、头像、集合比较等技术辅助，不建立统一聊天消息对象。


## import 适配边界

两个 CLI 的名称和参数保持不变，但内部已明确分为两步：DevQqExtractor / DevWeChatExtractor 读取本工具链准备的 JSON，返回 common 中各自的规范化资料；入口随后调用 Store::import_qq / import_wechat。import 本身不连接或写入应用数据库，也不负责去重。

现有工具链的 protobuf/XML 解析仍由 Python 与原工具完成；恢复 trait 不意味着已重新实现一套 Rust SQLCipher/源库解析。dev 表示当前工具来源约定，不是 debug 编译开关。其他工具即使输出格式不同，也应在自己的 Extractor 中完成转换，对外仍返回本平台 common 数据。职责见 [crate 边界](crate-boundaries.md)。

## QQ 字段来源与验证边界（2026-12-07）

| 字段 | 当前来源及保留方式 | 限制 |
| --- | --- | --- |
| 发送者 UID / QQ 号 | 40020 / 40033 | QQ 号只能保留源库提供的值 |
| 私聊对象 | 40021 / 40030 | 与当前消息发送者分开处理 |
| 群昵称 | group_msg_table.40093 → qq_users.nickname | 消息快照中的名称，不代表当前实时资料 |
| 群名片 | group_msg_table.40090 → qq_chat_members.card | 按群和成员保存，不跨群覆盖 |
| 私聊显示名 | c2c_msg_table.40093 → 消息 sender_name | 源工具说明为昵称/备注，不能可靠区分；不直接写入用户 nickname 或联系人 remark |
| 好友备注 | 模型与表支持，当前准备脚本没有独立可靠来源 | 不能用群名片或私聊混合显示名猜测补齐 |
| 本人 UID / QQ 号 | 私有源配置 owner_uid / owner_uin | 使用发出消息方向证据校验；不是自动发现账号 |
| 头像 | 模型与表支持二进制 | 当前 QQ 消息库流程不提供可靠头像来源 |

来源依据是仓库附带工具的 c2c_msg_table/summary.md、group_msg_table/40090.md、40093.md 与 prepare-chats.py。逆向工具的字段结论有版本边界；尤其私聊 40093 的混合语义不等于“可分别提取昵称和备注”。

`python scripts/test-prepare-chats.py` 的虚构源库用例调用真实准备入口，覆盖本人身份校验、群昵称、同一成员在不同群的名片及备注缺失边界。测试替换正文解码器，不需要真实聊天资料、密钥、QQ 客户端或 protobuf 工具环境；它验证身份映射，不能替代真实版本的解密与正文兼容验收。本轮未重新获取私人聊天记录。
