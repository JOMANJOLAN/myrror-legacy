# 导入：提取 + 存储设计

日期：2026-11-29

## 意图

`import` crate 只保留**提取**一个阶段：从已解密的本地数据库读取聊天记录，直接写入
SQLite。不再产出 CSV/JSON 中间文件，也不再保留 `parse` 阶段。

数据来源通过 trait 抽象，当前只有两个开发期实现：

- `DevWeChatExtractor`：读微信 `db_storage`；
- `DevQqExtractor`：读 QQ `nt_msg_export.db`。

以后要支持官方 JSON、其他工具或远端来源，新增 trait 实现即可；存储和模型不变。

## 结构

```
crates/import/src/
├── lib.rs
├── extract.rs          // trait + stats + QqChatExport
├── extract/
│   ├── error.rs        // ExtractError
│   ├── dev.rs          // 开发期实现：汇总 + re-export
│   └── dev/
│       ├── wechat.rs   // WeChatExtractor + DevWeChatExtractor
│       └── qq.rs       // QqExtractor + DevQqExtractor
└── store.rs            // SqliteStore
```

trait 和 `ExtractStats` 留在 `extract` 根；`Dev*` 实现放在 `extract::dev`，与未来的
正式实现区分。`Dev*` 同时在 `extract` 根 re-export。

## 接口

```rust
pub trait WeChatExtractor {
    fn extract(&self, store: &mut SqliteStore) -> Result<ExtractStats, ExtractError>;
}
pub trait QqExtractor {
    fn extract(&self, store: &mut SqliteStore) -> Result<ExtractStats, ExtractError>;
}

pub struct DevWeChatExtractor { pub db_storage: PathBuf, pub self_wxid: Option<String> }
pub struct DevQqExtractor { pub export_db: PathBuf }

pub struct ExtractStats {
    pub inserted: usize,
    pub skipped_without_server_id: usize,
    pub chats: usize,
}
```

- 同步执行；存储是单个 SQLite 连接。
- 提取器只依赖 `SqliteStore`，不依赖具体 SQL；存储细节集中在 `store.rs`。

## 存储

`SqliteStore::open(path)` 或 `in_memory()` 创建；表结构见
[导入字段与存储结构](../../import-export-fields.md)。

- 微信：`wechat_messages`，主键 `(talker_id, server_id)`，`INSERT OR IGNORE`；
- QQ：`qq_chats`（主键 `chat_key`，upsert 元信息）与 `qq_messages`
  （主键 `(chat_key, msg_id)`，`INSERT OR IGNORE`）。
- 重复导入幂等；`ExtractStats::inserted` 是实际新增的行数。
- 微信没有有效 `server_id` 的消息会被跳过并计数；QQ 没有对应问题（`msg_id` 必有）。

## 删除的内容

- `parse` 阶段、CSV/JSON 解析、`ImportReport`、`RowError`；
- CSV/JSON 文件写出（`write_wechat_csv`、`write_qq_json`）；
- `sqlite` feature（导入层现在始终需要 SQLite）。

## 非目标

- 取密钥、解密：仍由外部工具完成；
- 二进制入口：本 crate 只提供库；
- 增量提取：目前全量扫描，依赖存储去重保证幂等。

## 测试

- `SqliteStore` 用内存库，测试 upsert 幂等；
- `DevWeChatExtractor` / `DevQqExtractor` 用临时 SQLite 构造最小数据源，断言
  `ExtractStats` 与存储行数，并验证第二次提取 `inserted == 0`。

字段与表结构的唯一来源：[docs/import-export-fields.md](../../import-export-fields.md)。
