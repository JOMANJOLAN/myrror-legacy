//! 微信解密库提取。
//!
//! 输入是 WeChatMsg-4x（或兼容工具）解密后的 `db_storage` 目录：
//!
//! ```text
//! db_storage/
//! ├── contact/contact.db        // 联系人：username / remark / nick_name
//! ├── session/session.db        // SessionTable：每个聊天窗口一行
//! └── message/
//!     ├── message_N.db          // 每个会话一张 Msg_<md5(username)> 表
//!     └── biz_message_N.db      // 公众号/服务号，同样按会话分表
//! ```
//!
//! 正文可能是 ZSTD 压缩块，也可能带微信的短容器头；本模块按 4.x 规则解码后写入
//! [`Store`]。**没有有效 `server_id` 的消息会被跳过**，计入
//! [`ExtractStats::skipped_without_server_id`]。

use crate::extract::{ExtractStats, WeChatExtractor, error::ExtractError};
use myrror_common::WeChatMessage;
use myrror_store::Store;
use rusqlite::{Connection, OpenFlags, Row, types::Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

/// ZSTD 帧魔数。
const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

/// 4.x `local_type` 可能是 `(subtype << 32) | base_type` 的复合值。
const KNOWN_BASE_TYPES: &[u32] = &[
    1, 3, 34, 37, 42, 43, 47, 48, 49, 50, 51, 62, 66, 10000, 10002, 11000, 11001, 11002,
];

type ContactNames = (Option<String>, Option<String>);

/// 开发期的微信提取器：读取本地解密后的 `db_storage`。
pub struct DevWeChatExtractor {
    /// 解密后的 `db_storage` 目录。
    pub db_storage: PathBuf,

    /// 当前账号 wxid；为 `None` 时从目录名推断。
    pub self_wxid: Option<String>,
}

impl DevWeChatExtractor {
    /// 创建提取器。
    pub fn new(db_storage: impl Into<PathBuf>, self_wxid: Option<String>) -> Self {
        Self {
            db_storage: db_storage.into(),
            self_wxid,
        }
    }
}

#[async_trait::async_trait]
impl WeChatExtractor for DevWeChatExtractor {
    async fn extract(&self, store: &Store) -> Result<ExtractStats, ExtractError> {
        tracing::info!(
            db_storage = %self.db_storage.display(),
            "wechat extraction start"
        );

        let self_wxid = self
            .self_wxid
            .clone()
            .or_else(|| derive_self_wxid(&self.db_storage));

        let (messages, skipped_without_server_id) =
            read_wechat(&self.db_storage, self_wxid.as_deref())?;

        let upsert = store
            .upsert_wechat_messages(&messages)
            .await
            .map_err(ExtractError::Store)?;

        tracing::info!(
            messages = messages.len(),
            skipped_without_server_id,
            inserted = upsert.inserted,
            "wechat extraction finished"
        );

        Ok(ExtractStats {
            inserted: upsert.inserted,
            skipped_without_server_id,
            chats: 0,
        })
    }
}

/// 一个已打开的消息分片。
struct MessageDb {
    conn: Connection,
    tables: HashSet<String>,
    name2id: HashMap<i64, String>,
}

/// 读取全部消息；没有有效 `server_id` 的消息计入第二个返回值。
fn read_wechat(
    db_storage: &Path,
    self_wxid: Option<&str>,
) -> Result<(Vec<WeChatMessage>, usize), ExtractError> {
    let contacts = load_contacts(db_storage);
    let sessions = load_sessions(db_storage)?;
    let dbs = open_message_dbs(db_storage)?;

    tracing::debug!(
        sessions = sessions.len(),
        message_dbs = dbs.len(),
        "wechat sources loaded"
    );

    let mut messages = Vec::new();
    let mut skipped_without_server_id = 0;

    for session in &sessions {
        let table = msg_table_name(session);
        let is_group = session.ends_with("@chatroom");

        for db in &dbs {
            if !db.tables.contains(&table) {
                continue;
            }

            let sql = format!(
                r#"
                select
                    local_id, server_id, local_type, real_sender_id, create_time, status,
                    message_content, compress_content
                from "{}"
                order by sort_seq asc, local_id asc
                "#,
                table
            );
            let mut stmt = db.conn.prepare(&sql).map_err(ExtractError::Sqlite)?;
            let rows = stmt
                .query_map([], read_raw_row)
                .map_err(ExtractError::Sqlite)?;

            for raw in rows {
                let raw = raw.map_err(ExtractError::Sqlite)?;
                let Ok(local_id) = u64::try_from(raw.local_id) else {
                    continue;
                };

                // 没有平台消息 ID 的消息不进入模型。
                let Some(server_id) = raw
                    .server_id
                    .and_then(|value| u64::try_from(value).ok())
                    .filter(|value| *value > 0)
                else {
                    skipped_without_server_id += 1;
                    continue;
                };

                let sender = raw
                    .real_sender_id
                    .and_then(|id| db.name2id.get(&id).cloned())
                    .unwrap_or_default();

                let is_sender = self_wxid.is_some_and(|me| !sender.is_empty() && sender == me);
                let (remark, nick_name) = contact_names(&contacts, &sender, session, is_group);

                messages.push(WeChatMessage {
                    local_id,
                    server_id,
                    talker_id: session.clone(),
                    msg_type: normalize_local_type(raw.local_type),
                    sub_type: 0,
                    is_sender,
                    timestamp: raw.create_time.unwrap_or(0),
                    str_content: decode_content(raw.message_content, raw.compress_content),
                    status: raw.status.and_then(|value| u64::try_from(value).ok()),
                    remark,
                    nick_name,
                    sender: if is_group && !sender.is_empty() {
                        Some(sender)
                    } else {
                        None
                    },
                });
            }
        }
    }

    messages.sort_by_key(|message| (message.timestamp, message.local_id));
    Ok((messages, skipped_without_server_id))
}

struct RawRow {
    local_id: i64,
    server_id: Option<i64>,
    local_type: i64,
    real_sender_id: Option<i64>,
    create_time: Option<i64>,
    status: Option<i64>,
    message_content: Option<Value>,
    compress_content: Option<Value>,
}

fn read_raw_row(row: &Row<'_>) -> rusqlite::Result<RawRow> {
    Ok(RawRow {
        local_id: row.get(0)?,
        server_id: row.get(1)?,
        local_type: row.get(2)?,
        real_sender_id: row.get(3)?,
        create_time: row.get(4)?,
        status: row.get(5)?,
        message_content: row.get(6)?,
        compress_content: row.get(7)?,
    })
}

fn load_contacts(root: &Path) -> HashMap<String, ContactNames> {
    let path = root.join("contact").join("contact.db");
    let Ok(conn) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return HashMap::new();
    };

    let mut contacts = HashMap::new();
    let Ok(mut stmt) = conn.prepare("select username, remark, nick_name from contact") else {
        return contacts;
    };
    let Ok(rows) = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))) else {
        return contacts;
    };

    for row in rows.flatten() {
        contacts.insert(row.0, (row.1, row.2));
    }
    contacts
}

fn load_sessions(root: &Path) -> Result<Vec<String>, ExtractError> {
    let path = root.join("session").join("session.db");
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(ExtractError::Sqlite)?;

    let mut stmt = conn
        .prepare("select username from sessiontable order by sort_timestamp desc")
        .map_err(ExtractError::Sqlite)?;

    let rows = stmt
        .query_map([], |row| row.get(0))
        .map_err(ExtractError::Sqlite)?;

    Ok(rows.flatten().collect())
}

fn open_message_dbs(root: &Path) -> Result<Vec<MessageDb>, ExtractError> {
    let mut paths: Vec<PathBuf> = Vec::new();
    collect_message_dbs(root, &mut paths)?;
    paths.sort();

    let mut dbs = Vec::new();
    for path in paths {
        let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(ExtractError::Sqlite)?;
        let tables = load_tables(&conn)?;
        let name2id = load_name2id(&conn);

        dbs.push(MessageDb {
            conn,
            tables,
            name2id,
        });
    }

    Ok(dbs)
}

fn collect_message_dbs(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), ExtractError> {
    for entry in fs::read_dir(dir).map_err(ExtractError::Io)? {
        let path = entry.map_err(ExtractError::Io)?.path();

        if path.is_dir() {
            collect_message_dbs(&path, out)?;
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_message_db_name)
        {
            out.push(path);
        }
    }
    Ok(())
}

/// 是否为消息库：`message[_N].db` 或 `biz_message[_N].db`。
///
/// 排除 `message_fts.db`、`message_resource.db`、`media_N.db` 等辅助库；并容忍
/// `message_0 (1).db` 这类带时间戳副本后缀的文件名。
fn is_message_db_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".db") else {
        return false;
    };
    let stem = stem.split(" (").next().unwrap_or(stem).trim();
    matches_prefix(stem, "message") || matches_prefix(stem, "biz_message")
}

fn matches_prefix(stem: &str, prefix: &str) -> bool {
    if stem == prefix {
        return true;
    }
    match stem
        .strip_prefix(prefix)
        .and_then(|rest| rest.strip_prefix('_'))
    {
        Some(rest) => !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit()),
        None => false,
    }
}

fn load_tables(conn: &Connection) -> Result<HashSet<String>, ExtractError> {
    let mut stmt = conn
        .prepare("select name from sqlite_master where type = 'table'")
        .map_err(ExtractError::Sqlite)?;

    let rows = stmt
        .query_map([], |row| row.get(0))
        .map_err(ExtractError::Sqlite)?;

    Ok(rows
        .flatten()
        .map(|name: String| name.to_lowercase())
        .collect::<HashSet<String>>())
}

fn load_name2id(conn: &Connection) -> HashMap<i64, String> {
    let mut names = HashMap::new();
    let Ok(mut stmt) = conn.prepare("select rowid, user_name from name2id") else {
        return names;
    };
    let Ok(rows) = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?))) else {
        return names;
    };
    for (id, name) in rows.flatten() {
        names.insert(id, name);
    }
    names
}

/// 微信 4.x 按会话分表，表名是 `Msg_` + username 的 MD5。
fn msg_table_name(username: &str) -> String {
    format!("msg_{:x}", md5::compute(username.as_bytes()))
}

fn contact_names(
    contacts: &HashMap<String, ContactNames>,
    sender: &str,
    session: &str,
    is_group: bool,
) -> ContactNames {
    // 群聊取发送者的备注/昵称；私聊取会话对象。
    let key = if is_group && !sender.is_empty() {
        sender
    } else {
        session
    };
    contacts.get(key).cloned().unwrap_or((None, None))
}

/// 从 `.../wxid_xxx_4450/db_storage` 的父目录名推断账号 wxid。
fn derive_self_wxid(db_storage: &Path) -> Option<String> {
    let name = db_storage.parent()?.file_name()?.to_str()?;
    match name.rsplit_once('_') {
        Some((base, suffix))
            if !base.is_empty() && suffix.chars().all(|ch| ch.is_ascii_digit()) =>
        {
            Some(base.to_owned())
        }
        _ => Some(name.to_owned()),
    }
}

fn normalize_local_type(raw: i64) -> u32 {
    let value = raw.max(0) as u64;
    if value <= 0xFFFF {
        return value as u32;
    }
    let base = (value & 0xFFFF_FFFF) as u32;
    if is_known_base(base) {
        base
    } else {
        base & 0xFF
    }
}

fn is_known_base(base: u32) -> bool {
    KNOWN_BASE_TYPES.contains(&base) || (1..100).contains(&base)
}

fn decode_content(message_content: Option<Value>, compress_content: Option<Value>) -> String {
    let message_content = value_bytes(message_content);
    let compress_content = value_bytes(compress_content);

    for blob in [&message_content, &compress_content].into_iter().flatten() {
        if !blob.starts_with(&ZSTD_MAGIC) {
            continue;
        }
        let Ok(data) = zstd::stream::decode_all(blob.as_slice()) else {
            continue;
        };
        let text = String::from_utf8_lossy(&data);
        if !text.is_empty() {
            return html_escape::decode_html_entities(&text).into_owned();
        }
    }

    for blob in [&compress_content, &message_content].into_iter().flatten() {
        let text = to_text(blob);
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return html_escape::decode_html_entities(trimmed).into_owned();
        }
    }

    String::new()
}

/// 去掉 4.x 的短容器头与 `\x01\x00` 尾巴。
fn to_text(blob: &[u8]) -> String {
    let mut text = String::from_utf8_lossy(blob).into_owned();
    if let Some(start) = text.find('<').filter(|start| (1..=24).contains(start)) {
        text = text[start..].to_owned();
    }
    if let Some(end) = text.find("\u{1}\u{0}") {
        text.truncate(end);
    }
    text
}

fn value_bytes(value: Option<Value>) -> Option<Vec<u8>> {
    match value {
        Some(Value::Blob(bytes)) => Some(bytes),
        Some(Value::Text(text)) => Some(text.into_bytes()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SELF: &str = "wxid_self";
    const OTHER: &str = "wxid_other";

    fn setup(root: &Path) {
        fs::create_dir_all(root.join("session")).unwrap();
        fs::create_dir_all(root.join("message")).unwrap();
        fs::create_dir_all(root.join("contact")).unwrap();

        let session = Connection::open(root.join("session").join("session.db")).unwrap();
        session
            .execute_batch("create table sessiontable(username text, sort_timestamp integer);")
            .unwrap();
        session
            .execute("insert into sessiontable values (?1, 1)", [OTHER])
            .unwrap();

        let contact = Connection::open(root.join("contact").join("contact.db")).unwrap();
        contact
            .execute_batch("create table contact(username text, remark text, nick_name text);")
            .unwrap();
        contact
            .execute("insert into contact values (?1, 'remark', 'nick')", [OTHER])
            .unwrap();

        let message = Connection::open(root.join("message").join("message_0.db")).unwrap();
        message
            .execute_batch("create table name2id(user_name text);")
            .unwrap();
        message
            .execute("insert into name2id(user_name) values (?1)", [SELF])
            .unwrap();
        message
            .execute("insert into name2id(user_name) values (?1)", [OTHER])
            .unwrap();

        message
            .execute_batch(&format!(
                r#"
                create table "{}"(
                    local_id integer,
                    server_id integer,
                    local_type integer,
                    sort_seq integer,
                    real_sender_id integer,
                    create_time integer,
                    status integer,
                    message_content blob, compress_content blob
                );
                "#,
                msg_table_name(OTHER)
            ))
            .unwrap();

        message
            .execute(
                &format!(
                    r#"insert into "{}" values (1, 1001, 1, 1, 1, 1700000000, 0, ?1, null)"#,
                    msg_table_name(OTHER)
                ),
                [b"hello".as_slice()],
            )
            .unwrap();

        let compressed = zstd::encode_all(b"compressed hi".as_slice(), 0).unwrap();

        message
            .execute(
                &format!(
                    r#"insert into "{}" values (2, 1002, 1, 2, 2, 1700000001, 0, null, ?1)"#,
                    msg_table_name(OTHER)
                ),
                [compressed],
            )
            .unwrap();

        // 没有 server_id 的消息，应被跳过。
        message
            .execute(
                &format!(
                    r#"insert into "{}" values (3, 0, 1, 3, 2, 1700000002, 0, ?1, null)"#,
                    msg_table_name(OTHER)
                ),
                [b"no server id".as_slice()],
            )
            .unwrap();
    }

    #[test]
    fn message_db_names() {
        for name in [
            "message.db",
            "message_0.db",
            "message_12.db",
            "biz_message.db",
            "biz_message_3.db",
            "message_0 (1).db",
        ] {
            assert!(is_message_db_name(name), "should be a message db: {name}");
        }
        for name in [
            "message_fts.db",
            "message_resource.db",
            "media_0.db",
            "weclaw.db",
            "Msg_abc.db",
        ] {
            assert!(
                !is_message_db_name(name),
                "should not be a message db: {name}"
            );
        }
    }

    #[tokio::test]
    async fn extracts_into_store_and_is_idempotent() {
        let root = std::env::temp_dir().join(format!("myrror-wx-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        setup(&root);

        let store = Store::in_memory().await.unwrap();
        let extractor = DevWeChatExtractor {
            db_storage: root.clone(),
            self_wxid: Some(SELF.to_owned()),
        };

        let stats = extractor.extract(&store).await.unwrap();
        assert_eq!(stats.inserted, 2);
        assert_eq!(stats.skipped_without_server_id, 1);
        assert_eq!(store.wechat_message_count().await.unwrap(), 2);

        let again = extractor.extract(&store).await.unwrap();
        assert_eq!(again.inserted, 0);
        assert_eq!(again.skipped_without_server_id, 1);
        assert_eq!(store.wechat_message_count().await.unwrap(), 2);

        let _ = fs::remove_dir_all(&root);
    }
}
