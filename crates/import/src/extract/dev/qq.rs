//! QQ 结构化库提取。
//!
//! 输入是 `nt_msg_db_util` 的 `3.export.py` 生成的 `nt_msg_export.db`，其中已有两张
//! 扁平表：
//!
//! - `c2c_messages`：私聊，按 `peer_uid` 归属会话；
//! - `group_messages`：群聊，按 `group_id` 归属会话。
//!
//! 本模块按会话聚合成 [`QqChatExport`]，写入 [`Store`]，按 `(chat_key, msg_id)`
//! 去重。

use crate::extract::{ExtractStats, QqExtractor, error::ExtractError};
use myrror_common::{QqChatInfo, QqChatType, QqMessage, QqMessageContent, QqSender};
use myrror_store::Store;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// 一个 QQ 会话的提取结果。
#[derive(Debug, Clone)]
pub struct QqChatExport {
    /// 会话信息，必定存在。
    pub info: QqChatInfo,

    /// 按时间排序的消息。
    pub messages: Vec<QqMessage>,
}

impl QqChatExport {
    fn new(key: &str, chat_type: QqChatType) -> Self {
        Self {
            info: QqChatInfo {
                name: key.into(),
                chat_type,
                self_uid: None,
                self_uin: None,
                self_name: None,
                peer_uid: Some(key.into()),
                peer_uin: None,
                avatar: None,
                participant_count: None,
            },
            messages: Vec::new(),
        }
    }
}

/// 开发期的 QQ 提取器：读取 `nt_msg_export.db`。
pub struct DevQqExtractor {
    /// `nt_msg_db_util` 生成的结构化库。
    pub export_db: PathBuf,
}

impl DevQqExtractor {
    /// 创建提取器。
    pub fn new(export_db: impl Into<PathBuf>) -> Self {
        Self {
            export_db: export_db.into(),
        }
    }
}

#[async_trait::async_trait]
impl QqExtractor for DevQqExtractor {
    async fn extract(&self, store: &Store) -> Result<ExtractStats, ExtractError> {
        tracing::info!(
            export_db = %self.export_db.display(),
            "qq extraction start"
        );

        let chats = read_qq(&self.export_db)?;
        let mut inserted = 0;
        for chat in &chats {
            inserted += store
                .upsert_qq_chat(&chat.info, &chat.messages)
                .await
                .map_err(ExtractError::Store)?
                .inserted;
        }

        tracing::info!(chats = chats.len(), inserted, "qq extraction finished");

        Ok(ExtractStats {
            inserted,
            skipped_without_server_id: 0,
            chats: chats.len(),
        })
    }
}

fn read_qq(db_path: &Path) -> Result<Vec<QqChatExport>, ExtractError> {
    tracing::debug!(path = %db_path.display(), "reading qq export");

    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(ExtractError::Sqlite)?;
    let mut chats = BTreeMap::new();

    load_c2c(&conn, &mut chats)?;
    load_group(&conn, &mut chats)?;

    tracing::debug!(chats = chats.len(), "qq export loaded");

    Ok(chats.into_values().collect())
}

fn load_c2c(
    conn: &Connection,
    chats: &mut BTreeMap<String, QqChatExport>,
) -> Result<(), ExtractError> {
    let mut stmt = conn
        .prepare(
            r#"
            select msg_id, timestamp, sender_uid, sender_qq, peer_uid, msg_type, text, content
            from c2c_messages order by timestamp
            "#,
        )
        .map_err(ExtractError::Sqlite)?;

    let rows = stmt
        .query_map([], |row| {
            Ok(MessageRow {
                msg_id: row.get(0)?,
                timestamp: row.get(1)?,
                sender_uid: row.get(2)?,
                sender_qq: row.get(3)?,
                session_id: row.get(4)?,
                msg_type: row.get(5)?,
                text: row.get(6)?,
                content: row.get(7)?,
            })
        })
        .map_err(ExtractError::Sqlite)?;

    for row in rows {
        let row = row.map_err(ExtractError::Sqlite)?;

        let key = row
            .session_id
            .clone()
            .unwrap_or_else(|| "(unknown)".to_owned());

        let builder = chats
            .entry(key.clone())
            .or_insert_with(|| QqChatExport::new(&key, QqChatType::Private));

        builder.messages.push(row.into_message());
    }

    Ok(())
}

fn load_group(
    conn: &Connection,
    chats: &mut BTreeMap<String, QqChatExport>,
) -> Result<(), ExtractError> {
    let mut stmt = conn
        .prepare(
            r#"
            select msg_id, timestamp, sender_uid, sender_qq, group_id, msg_type, text, content
            from group_messages order by timestamp
            "#,
        )
        .map_err(ExtractError::Sqlite)?;

    let rows = stmt
        .query_map([], |row| {
            Ok(MessageRow {
                msg_id: row.get(0)?,
                timestamp: row.get(1)?,
                sender_uid: row.get(2)?,
                sender_qq: row.get(3)?,
                session_id: row.get(4)?,
                msg_type: row.get(5)?,
                text: row.get(6)?,
                content: row.get(7)?,
            })
        })
        .map_err(ExtractError::Sqlite)?;

    for row in rows {
        let row = row.map_err(ExtractError::Sqlite)?;

        let key = row
            .session_id
            .clone()
            .unwrap_or_else(|| "(unknown)".to_owned());

        let builder = chats
            .entry(key.clone())
            .or_insert_with(|| QqChatExport::new(&key, QqChatType::Group));

        builder.messages.push(row.into_message());
    }

    Ok(())
}

struct MessageRow {
    msg_id: i64,
    timestamp: Option<i64>,
    sender_uid: Option<String>,
    sender_qq: Option<i64>,
    session_id: Option<String>,
    msg_type: Option<i64>,
    text: Option<String>,
    content: Option<String>,
}

impl MessageRow {
    fn into_message(self) -> QqMessage {
        let sender_uin = self.sender_qq.as_ref().map(i64::to_string);
        let raw_message = self
            .content
            .as_deref()
            .and_then(|content| serde_json::from_str(content).ok());

        QqMessage {
            id: self.msg_id.to_string(),
            seq: String::new(),
            timestamp: self.timestamp.unwrap_or(0),
            sender: QqSender {
                uid: self.sender_uid.unwrap_or_default(),
                uin: sender_uin.clone(),
                name: sender_uin.unwrap_or_default(),
                nickname: None,
                group_card: None,
                remark: None,
                title: None,
            },
            message_type: format!("type_{}", self.msg_type.unwrap_or(0)),
            content: QqMessageContent {
                text: extract_text(self.text.as_deref(), self.content.as_deref()),
                ..QqMessageContent::default()
            },
            recalled: false,
            system: false,
            raw_message,
        }
    }
}

fn extract_text(text: Option<&str>, content: Option<&str>) -> String {
    if let Some(text) = text.filter(|text| !text.is_empty()) {
        return text.into();
    }

    let Some(content) = content else {
        return String::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(content) else {
        return String::new();
    };

    if let Some(text) = value.get("text").and_then(Value::as_str) {
        return text.into();
    }

    if let Some(segments) = value.get("segments").and_then(Value::as_array) {
        let joined = segments
            .iter()
            .filter_map(|segment| segment.get("text").and_then(Value::as_str))
            .collect::<String>();
        if !joined.is_empty() {
            return joined;
        }
    }

    if value.get("type").and_then(Value::as_str) == Some("contact") {
        return value
            .get("remark")
            .and_then(Value::as_str)
            .or_else(|| value.get("nickname").and_then(Value::as_str))
            .unwrap_or("")
            .to_owned();
    }

    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(path: &Path) {
        let conn = Connection::open(path).unwrap();

        conn.execute_batch(
            "
            create table c2c_messages(
                msg_id integer, timestamp integer, sender_uid text, sender_qq integer,
                peer_uid text, msg_type integer, text text, content text
            );
            create table group_messages(
                msg_id integer, timestamp integer, sender_uid text, sender_qq integer,
                group_id text, msg_type integer, text text, content text
            );
            ",
        )
        .unwrap();

        conn.execute(
            r#"
            insert into c2c_messages
            values (1, 1700000000, 'u1', 123, 'peer1', 1, 'hi', '{"type":"text","text":"hi"}')
            "#,
            [],
        )
        .unwrap();

        conn.execute(
            r#"
            insert into group_messages
            values (2, 1700000001, 'u2', 456, 'group1', 2, null, '{"type":"msg_body","segments":[{"text":"yo"}]}')
            "#,
            [],
        )
        .unwrap();
    }

    #[tokio::test]
    async fn extracts_into_store_and_is_idempotent() {
        let path = std::env::temp_dir().join(format!("myrror-qq-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        setup(&path);

        let store = Store::in_memory().await.unwrap();
        let extractor = DevQqExtractor::new(&path);

        let stats = extractor.extract(&store).await.unwrap();
        assert_eq!(stats.chats, 2);
        assert_eq!(stats.inserted, 2);
        assert_eq!(store.qq_chat_count().await.unwrap(), 2);
        assert_eq!(store.qq_message_count().await.unwrap(), 2);

        let again = extractor.extract(&store).await.unwrap();
        assert_eq!(again.inserted, 0);
        assert_eq!(store.qq_message_count().await.unwrap(), 2);

        let _ = std::fs::remove_file(&path);
    }
}
