//! SQLite 存储。
//!
//! 提取器把 `common` 模型直接 upsert 到这里。去重靠唯一键：
//!
//! - 微信：`(talker_id, server_id)`；
//! - QQ：`qq_chats(chat_key)` 与 `qq_messages(chat_key, msg_id)`。
//!
//! 重复导入是幂等的：已存在的消息不会再次写入。

use crate::extract::{ExtractError, QqChatExport};

use myrror_common::{QqChatInfo, WeChatMessage};

use rusqlite::{Connection, params};

use std::path::Path;

/// 一次 upsert 的统计。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpsertStats {
    /// 实际新插入的行数。
    pub inserted: usize,
}

/// SQLite 存储。同步、单连接，适合本地一次性导入。
pub struct SqliteStore {
    pub(crate) conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS wechat_messages (
    talker_id      TEXT    NOT NULL,
    server_id      INTEGER NOT NULL,
    local_id       INTEGER NOT NULL,
    msg_type       INTEGER NOT NULL,
    sub_type       INTEGER NOT NULL,
    is_sender      INTEGER NOT NULL,
    timestamp      INTEGER NOT NULL,
    str_content    TEXT    NOT NULL,
    status         INTEGER,
    remark         TEXT,
    nick_name      TEXT,
    sender         TEXT,
    PRIMARY KEY (talker_id, server_id)
);
CREATE INDEX IF NOT EXISTS idx_wechat_messages_ts ON wechat_messages(timestamp);

CREATE TABLE IF NOT EXISTS qq_chats (
    chat_key          TEXT PRIMARY KEY,
    name              TEXT NOT NULL,
    chat_type         TEXT NOT NULL,
    self_uid          TEXT,
    self_uin          TEXT,
    self_name         TEXT,
    peer_uid          TEXT,
    peer_uin          TEXT,
    avatar            TEXT,
    participant_count INTEGER
);

CREATE TABLE IF NOT EXISTS qq_messages (
    chat_key     TEXT    NOT NULL,
    msg_id       TEXT    NOT NULL,
    timestamp    INTEGER NOT NULL,
    sender_uid   TEXT    NOT NULL,
    sender_uin   TEXT,
    sender_name  TEXT    NOT NULL,
    message_type TEXT    NOT NULL,
    content_json TEXT    NOT NULL,
    raw_message  TEXT,
    recalled     INTEGER NOT NULL,
    system       INTEGER NOT NULL,
    PRIMARY KEY (chat_key, msg_id),
    FOREIGN KEY (chat_key) REFERENCES qq_chats(chat_key)
);
CREATE INDEX IF NOT EXISTS idx_qq_messages_ts ON qq_messages(timestamp);
";

impl SqliteStore {
    /// 打开（或创建）指定路径的 SQLite 库。
    pub fn open(path: impl AsRef<Path>) -> Result<Self, ExtractError> {
        let conn = Connection::open(path)?;
        let mut store = Self { conn };
        store.init()?;
        Ok(store)
    }

    /// 内存库，适合测试。
    pub fn in_memory() -> Result<Self, ExtractError> {
        let conn = Connection::open_in_memory()?;
        let mut store = Self { conn };
        store.init()?;
        Ok(store)
    }

    fn init(&mut self) -> Result<(), ExtractError> {
        self.conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        self.conn.execute_batch(SCHEMA)?;
        Ok(())
    }

    /// 写入微信消息，按 `(talker_id, server_id)` 去重。
    pub fn upsert_wechat(
        &mut self,
        messages: &[WeChatMessage],
    ) -> Result<UpsertStats, ExtractError> {
        let tx = self.conn.transaction()?;
        let mut inserted = 0;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT OR IGNORE INTO wechat_messages (
                    talker_id, server_id, local_id, msg_type, sub_type, is_sender,
                    timestamp, str_content, status, remark, nick_name, sender
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )?;
            for message in messages {
                stmt.execute(params![
                    message.talker_id,
                    message.server_id as i64,
                    message.local_id as i64,
                    message.msg_type as i64,
                    message.sub_type as i64,
                    message.is_sender as i64,
                    message.timestamp,
                    message.str_content,
                    message.status.map(|value| value as i64),
                    message.remark,
                    message.nick_name,
                    message.sender,
                ])?;
                inserted += tx.changes() as usize;
            }
        }
        tx.commit()?;
        Ok(UpsertStats { inserted })
    }

    /// 写入一个 QQ 会话及其消息，按 `chat_key` / `(chat_key, msg_id)` 去重。
    pub fn upsert_qq_chat(&mut self, chat: &QqChatExport) -> Result<UpsertStats, ExtractError> {
        let info = &chat.info;
        let chat_key = chat_key(info);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO qq_chats (
                chat_key, name, chat_type, self_uid, self_uin, self_name,
                peer_uid, peer_uin, avatar, participant_count
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(chat_key) DO UPDATE SET
                name = excluded.name,
                chat_type = excluded.chat_type,
                self_uid = excluded.self_uid,
                self_uin = excluded.self_uin,
                self_name = excluded.self_name,
                peer_uid = excluded.peer_uid,
                peer_uin = excluded.peer_uin,
                avatar = excluded.avatar,
                participant_count = excluded.participant_count",
            params![
                &chat_key,
                info.name,
                String::from(info.chat_type.clone()),
                info.self_uid,
                info.self_uin,
                info.self_name,
                info.peer_uid,
                info.peer_uin,
                info.avatar,
                info.participant_count.map(|value| value as i64),
            ],
        )?;

        let mut inserted = 0;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT OR IGNORE INTO qq_messages (
                    chat_key, msg_id, timestamp, sender_uid, sender_uin, sender_name,
                    message_type, content_json, raw_message, recalled, system
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for message in &chat.messages {
                let content_json = serde_json::to_string(&message.content)?;
                let raw_message = match &message.raw_message {
                    Some(value) => Some(serde_json::to_string(value)?),
                    None => None,
                };
                stmt.execute(params![
                    &chat_key,
                    message.id,
                    message.timestamp,
                    message.sender.uid,
                    message.sender.uin,
                    message.sender.name,
                    message.message_type,
                    content_json,
                    raw_message,
                    message.recalled as i64,
                    message.system as i64,
                ])?;
                inserted += tx.changes() as usize;
            }
        }
        tx.commit()?;
        Ok(UpsertStats { inserted })
    }

    /// 微信消息总数。
    pub fn wechat_count(&self) -> Result<usize, ExtractError> {
        count(&self.conn, "wechat_messages")
    }

    /// QQ 会话总数。
    pub fn qq_chat_count(&self) -> Result<usize, ExtractError> {
        count(&self.conn, "qq_chats")
    }

    /// QQ 消息总数。
    pub fn qq_message_count(&self) -> Result<usize, ExtractError> {
        count(&self.conn, "qq_messages")
    }
}

/// QQ 会话的稳定键：优先 `peer_uid`，缺失时退回会话名。
pub fn chat_key(info: &QqChatInfo) -> String {
    info.peer_uid
        .clone()
        .filter(|key| !key.is_empty())
        .unwrap_or_else(|| info.name.clone())
}

fn count(conn: &Connection, table: &str) -> Result<usize, ExtractError> {
    let count: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
        row.get(0)
    })?;
    Ok(count as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use myrror_common::{QqChatType, QqMessage, QqMessageContent, QqSender};

    fn wechat_message(server_id: u64) -> WeChatMessage {
        WeChatMessage {
            local_id: 1,
            server_id,
            talker_id: "wxid_a".to_owned(),
            msg_type: 1,
            sub_type: 0,
            is_sender: true,
            timestamp: 1_700_000_000,
            str_content: "hi".to_owned(),
            status: None,
            remark: None,
            nick_name: None,
            sender: None,
        }
    }

    #[test]
    fn wechat_upsert_is_idempotent() {
        let mut store = SqliteStore::in_memory().unwrap();
        let messages = vec![wechat_message(1), wechat_message(2)];
        assert_eq!(store.upsert_wechat(&messages).unwrap().inserted, 2);
        assert_eq!(store.upsert_wechat(&messages).unwrap().inserted, 0);
        assert_eq!(store.wechat_count().unwrap(), 2);
    }

    #[test]
    fn qq_upsert_is_idempotent() {
        let mut store = SqliteStore::in_memory().unwrap();
        let chat = QqChatExport {
            info: QqChatInfo {
                name: "群".to_owned(),
                chat_type: QqChatType::Group,
                self_uid: None,
                self_uin: None,
                self_name: None,
                peer_uid: Some("group1".to_owned()),
                peer_uin: None,
                avatar: None,
                participant_count: None,
            },
            messages: vec![QqMessage {
                id: "1".to_owned(),
                seq: String::new(),
                timestamp: 1_700_000_000,
                sender: QqSender {
                    uid: "u1".to_owned(),
                    uin: None,
                    name: "n".to_owned(),
                    nickname: None,
                    group_card: None,
                    remark: None,
                    title: None,
                },
                message_type: "type_1".to_owned(),
                content: QqMessageContent::default(),
                recalled: false,
                system: false,
                raw_message: None,
            }],
        };
        assert_eq!(store.upsert_qq_chat(&chat).unwrap().inserted, 1);
        assert_eq!(store.upsert_qq_chat(&chat).unwrap().inserted, 0);
        assert_eq!(store.qq_chat_count().unwrap(), 1);
        assert_eq!(store.qq_message_count().unwrap(), 1);
    }
}
