//! 聊天消息的读取与检索。

use crate::{error::StoreError, model::StoredMessage, store::Store};

use myrror_common::MessageRef;

use sqlx::{Row, sqlite::SqliteRow};
use tracing::debug;

impl Store {
    /// 按引用取一条消息。
    pub async fn get_message(
        &self,
        reference: &MessageRef,
    ) -> Result<Option<StoredMessage>, StoreError> {
        match reference {
            MessageRef::WeChat {
                talker_id,
                server_id,
            } => {
                let row = sqlx::query(
                    "select talker_id, server_id, msg_type, is_sender, timestamp,
                            str_content, remark, nick_name, sender
                     from wechat_messages where talker_id = ? and server_id = ?",
                )
                .bind(talker_id)
                .bind(*server_id as i64)
                .fetch_optional(&self.pool)
                .await?;
                row.map(|row| wechat_message(&row)).transpose()
            }
            MessageRef::Qq { chat_key, msg_id } => {
                let row = sqlx::query(
                    "select chat_key, msg_id, timestamp, sender_name,
                            message_type, content_json
                     from qq_messages where chat_key = ? and msg_id = ?",
                )
                .bind(chat_key)
                .bind(msg_id)
                .fetch_optional(&self.pool)
                .await?;
                row.map(|row| qq_message(&row)).transpose()
            }
        }
    }

    /// 取一条消息前后各 `before` / `after` 条。
    pub async fn get_context(
        &self,
        reference: &MessageRef,
        before: usize,
        after: usize,
    ) -> Result<Vec<StoredMessage>, StoreError> {
        let Some(anchor) = self.get_message(reference).await? else {
            return Ok(Vec::new());
        };
        let anchor_ts = anchor.timestamp;
        let mut messages = Vec::new();

        match reference {
            MessageRef::WeChat { talker_id, .. } => {
                let before_rows = sqlx::query(
                    "select talker_id, server_id, msg_type, is_sender, timestamp,
                            str_content, remark, nick_name, sender
                     from wechat_messages
                     where talker_id = ? and timestamp <= ?
                     order by timestamp desc limit ?",
                )
                .bind(talker_id)
                .bind(anchor_ts)
                .bind((before + 1) as i64)
                .fetch_all(&self.pool)
                .await?;
                let after_rows = sqlx::query(
                    "select talker_id, server_id, msg_type, is_sender, timestamp,
                            str_content, remark, nick_name, sender
                     from wechat_messages
                     where talker_id = ? and timestamp > ?
                     order by timestamp asc limit ?",
                )
                .bind(talker_id)
                .bind(anchor_ts)
                .bind(after as i64)
                .fetch_all(&self.pool)
                .await?;
                for row in before_rows.iter().chain(after_rows.iter()) {
                    messages.push(wechat_message(row)?);
                }
            }
            MessageRef::Qq { chat_key, .. } => {
                let before_rows = sqlx::query(
                    "select chat_key, msg_id, timestamp, sender_name,
                            message_type, content_json
                     from qq_messages
                     where chat_key = ? and timestamp <= ?
                     order by timestamp desc limit ?",
                )
                .bind(chat_key)
                .bind(anchor_ts)
                .bind((before + 1) as i64)
                .fetch_all(&self.pool)
                .await?;
                let after_rows = sqlx::query(
                    "select chat_key, msg_id, timestamp, sender_name,
                            message_type, content_json
                     from qq_messages
                     where chat_key = ? and timestamp > ?
                     order by timestamp asc limit ?",
                )
                .bind(chat_key)
                .bind(anchor_ts)
                .bind(after as i64)
                .fetch_all(&self.pool)
                .await?;
                for row in before_rows.iter().chain(after_rows.iter()) {
                    messages.push(qq_message(row)?);
                }
            }
        }

        messages.sort_by_key(|message| message.timestamp);
        Ok(messages)
    }

    /// 关键词检索（目前是大小写不敏感的 `LIKE`，中文可直接匹配子串）。
    pub async fn search_messages(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<StoredMessage>, StoreError> {
        let pattern = format!("%{}%", escape_like(query));
        debug!(
            query_chars = query.chars().count(),
            limit, "searching messages"
        );
        let wechat_rows = sqlx::query(
            r#"select talker_id, server_id, msg_type, is_sender, timestamp,
                      str_content, remark, nick_name, sender
               from wechat_messages
               where str_content like ? escape '\'
               order by timestamp desc limit ?"#,
        )
        .bind(&pattern)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        let qq_rows = sqlx::query(
            r#"select chat_key, msg_id, timestamp, sender_name,
                      message_type, content_json
               from qq_messages
               where content_json like ? escape '\'
               order by timestamp desc limit ?"#,
        )
        .bind(&pattern)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;

        let mut messages = Vec::new();
        for row in &wechat_rows {
            messages.push(wechat_message(row)?);
        }
        for row in &qq_rows {
            messages.push(qq_message(row)?);
        }
        messages.sort_by_key(|message| std::cmp::Reverse(message.timestamp));
        messages.truncate(limit);
        debug!(hits = messages.len(), "search finished");
        Ok(messages)
    }
}

fn wechat_message(row: &SqliteRow) -> Result<StoredMessage, StoreError> {
    let talker_id: String = row.try_get("talker_id")?;
    let server_id: i64 = row.try_get("server_id")?;
    let is_sender: i64 = row.try_get("is_sender")?;
    let sender: Option<String> = row.try_get("sender")?;
    let remark: Option<String> = row.try_get("remark")?;
    let nick_name: Option<String> = row.try_get("nick_name")?;
    let display = if is_sender != 0 {
        "me".to_owned()
    } else {
        sender
            .or(remark)
            .or(nick_name)
            .unwrap_or_else(|| talker_id.clone())
    };
    Ok(StoredMessage {
        reference: MessageRef::WeChat {
            talker_id: talker_id.clone(),
            server_id: server_id as u64,
        },
        session_key: talker_id,
        sender: display,
        timestamp: row.try_get("timestamp")?,
        text: row.try_get("str_content")?,
        message_type: format!("type_{}", row.try_get::<i64, _>("msg_type")?),
    })
}

fn qq_message(row: &SqliteRow) -> Result<StoredMessage, StoreError> {
    let chat_key: String = row.try_get("chat_key")?;
    let msg_id: String = row.try_get("msg_id")?;
    let content_json: String = row.try_get("content_json")?;
    Ok(StoredMessage {
        reference: MessageRef::Qq {
            chat_key: chat_key.clone(),
            msg_id,
        },
        session_key: chat_key,
        sender: row.try_get("sender_name")?,
        timestamp: row.try_get("timestamp")?,
        text: extract_text(&content_json),
        message_type: row.try_get("message_type")?,
    })
}

fn extract_text(content_json: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(content_json) else {
        return String::new();
    };
    if let Some(text) = value.get("text").and_then(serde_json::Value::as_str) {
        return text.to_owned();
    }
    if let Some(segments) = value.get("segments").and_then(serde_json::Value::as_array) {
        let joined = segments
            .iter()
            .filter_map(|segment| segment.get("text").and_then(serde_json::Value::as_str))
            .collect::<String>();
        if !joined.is_empty() {
            return joined;
        }
    }
    String::new()
}

fn escape_like(query: &str) -> String {
    query
        .replace('\\', r"\\")
        .replace('%', r"\%")
        .replace('_', r"\_")
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn seed(store: &Store) {
        sqlx::query(
            r#"insert into wechat_messages
       (talker_id, server_id, local_id, msg_type, sub_type, is_sender,
        timestamp, str_content, status, remark, nick_name, sender)
       values ('wxid_a', 1, 1, 1, 0, 0, 100, '我有点不安', null, 'a', 'a', null),
              ('wxid_a', 2, 2, 1, 0, 1, 200, '我明白', null, 'a', 'a', null)"#,
        )
        .execute(&store.pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into qq_chats (chat_key, name, chat_type) values ('group1', 'group', 'group')",
        )
        .execute(&store.pool)
        .await
        .unwrap();
        sqlx::query(
            r#"insert into qq_messages
       (chat_key, msg_id, timestamp, sender_uid, sender_uin, sender_name,
        message_type, content_json, raw_message, recalled, system)
       values ('group1', 'm1', 150, 'u1', null, 'b', 'type_1',
               '{"text":"需要安慰"}', null, 0, 0)"#,
        )
        .execute(&store.pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn reads_by_reference_and_context() {
        let store = Store::in_memory().await.unwrap();
        seed(&store).await;

        let reference = MessageRef::WeChat {
            talker_id: "wxid_a".to_owned(),
            server_id: 1,
        };
        let message = store.get_message(&reference).await.unwrap().unwrap();
        assert_eq!(message.text, "我有点不安");
        assert_eq!(message.sender, "a");

        let context = store.get_context(&reference, 1, 1).await.unwrap();
        assert_eq!(context.len(), 2);
        assert_eq!(context[0].timestamp, 100);
        assert_eq!(context[1].timestamp, 200);
    }

    #[tokio::test]
    async fn searches_both_sources() {
        let store = Store::in_memory().await.unwrap();
        seed(&store).await;
        let hits = store.search_messages("安慰", 10).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].text, "需要安慰");
    }

    #[tokio::test]
    async fn reads_messages_written_by_import() {
        let path = std::env::temp_dir().join(format!("myrror-shared-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let mut writer = import::SqliteStore::open(&path).unwrap();
            let message = myrror_common::WeChatMessage {
                local_id: 1,
                server_id: 42,
                talker_id: "wxid_a".to_owned(),
                msg_type: 1,
                sub_type: 0,
                is_sender: false,
                timestamp: 100,
                str_content: "跨驱动读写".to_owned(),
                status: None,
                remark: None,
                nick_name: None,
                sender: None,
            };
            writer.upsert_wechat(&[message]).unwrap();
        }

        let reader = Store::open(&path).await.unwrap();
        let found = reader
            .get_message(&MessageRef::WeChat {
                talker_id: "wxid_a".to_owned(),
                server_id: 42,
            })
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.text, "跨驱动读写");
        let hits = reader.search_messages("跨驱动", 5).await.unwrap();
        assert_eq!(hits.len(), 1);

        let _ = std::fs::remove_file(&path);
    }
}
