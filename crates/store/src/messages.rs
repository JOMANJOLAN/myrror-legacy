//! 聊天消息的读取与检索。

use crate::{error::StoreError, model::StoredMessage, store::Store};
use myrror_common::MessageRef;
use serde_json::Value;

#[derive(sqlx::FromRow)]
struct WeChatRow {
    talker_id: String,
    server_id: i64,
    msg_type: i64,
    is_sender: i64,
    timestamp: i64,
    str_content: String,
    remark: Option<String>,
    nick_name: Option<String>,
    sender: Option<String>,
}

#[derive(sqlx::FromRow)]
struct QqRow {
    chat_key: String,
    msg_id: String,
    timestamp: i64,
    sender_name: String,
    message_type: String,
    content_json: String,
}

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
                let row = sqlx::query_as(
                    "
                    select talker_id, server_id, msg_type, is_sender, timestamp,
                        str_content, remark, nick_name, sender
                    from wechat_messages
                    where talker_id = ? and server_id = ?
                    ",
                )
                .bind(talker_id.as_str())
                .bind(*server_id as i64)
                .fetch_optional(&self.pool)
                .await
                .map_err(StoreError::Sqlite)?;

                Ok(row.map(wechat_message))
            }
            MessageRef::Qq { chat_key, msg_id } => {
                let row = sqlx::query_as(
                    "
                    select chat_key, msg_id, timestamp, sender_name,
                        message_type, content_json
                    from qq_messages
                    where chat_key = ? and msg_id = ?
                    ",
                )
                .bind(chat_key.as_str())
                .bind(msg_id.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(StoreError::Sqlite)?;

                Ok(row.map(qq_message))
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
                let before_rows = sqlx::query_as(
                    "
                    select talker_id, server_id, msg_type, is_sender, timestamp,
                        str_content, remark, nick_name, sender
                    from wechat_messages
                    where talker_id = ? and timestamp <= ?
                    order by timestamp desc
                    limit ?
                    ",
                )
                .bind(talker_id.as_str())
                .bind(anchor_ts)
                .bind((before + 1) as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(StoreError::Sqlite)?;

                let after_rows = sqlx::query_as(
                    "
                    select talker_id, server_id, msg_type, is_sender, timestamp,
                        str_content, remark, nick_name, sender
                    from wechat_messages
                    where talker_id = ? and timestamp > ?
                    order by timestamp asc
                    limit ?
                    ",
                )
                .bind(talker_id.as_str())
                .bind(anchor_ts)
                .bind(after as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(StoreError::Sqlite)?;

                for row in before_rows.into_iter().chain(after_rows) {
                    messages.push(wechat_message(row));
                }
            }
            MessageRef::Qq { chat_key, .. } => {
                let before_rows = sqlx::query_as(
                    "
                    select chat_key, msg_id, timestamp, sender_name,
                        message_type, content_json
                    from qq_messages
                    where chat_key = ? and timestamp <= ?
                    order by timestamp desc
                    limit ?
                    ",
                )
                .bind(chat_key.as_str())
                .bind(anchor_ts)
                .bind((before + 1) as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(StoreError::Sqlite)?;

                let after_rows = sqlx::query_as(
                    "
                    select chat_key, msg_id, timestamp, sender_name,
                        message_type, content_json
                    from qq_messages
                    where chat_key = ? and timestamp > ?
                    order by timestamp asc
                    limit ?
                    ",
                )
                .bind(chat_key.as_str())
                .bind(anchor_ts)
                .bind(after as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(StoreError::Sqlite)?;

                for row in before_rows.into_iter().chain(after_rows) {
                    messages.push(qq_message(row));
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

        tracing::debug!(
            query_chars = query.chars().count(),
            limit,
            "searching messages"
        );

        let wechat_rows = sqlx::query_as(
            r#"
            select talker_id, server_id, msg_type, is_sender, timestamp,
                str_content, remark, nick_name, sender
            from wechat_messages
            where str_content like ? escape '\'
            order by timestamp desc
            limit ?
            "#,
        )
        .bind(pattern.as_str())
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        let qq_rows = sqlx::query_as(
            r#"
            select chat_key, msg_id, timestamp, sender_name,
                message_type, content_json
            from qq_messages
            where content_json like ? escape '\'
            order by timestamp desc
            limit ?
            "#,
        )
        .bind(pattern.as_str())
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        let mut messages = Vec::new();
        for row in wechat_rows {
            messages.push(wechat_message(row));
        }
        for row in qq_rows {
            messages.push(qq_message(row));
        }

        messages.sort_by_key(|message| std::cmp::Reverse(message.timestamp));
        messages.truncate(limit);

        tracing::debug!(hits = messages.len(), "search finished");

        Ok(messages)
    }
}

fn wechat_message(row: WeChatRow) -> StoredMessage {
    let display = if row.is_sender != 0 {
        "me".to_owned()
    } else {
        row.sender
            .or(row.remark)
            .or(row.nick_name)
            .unwrap_or_else(|| row.talker_id.clone())
    };

    StoredMessage {
        reference: MessageRef::WeChat {
            talker_id: row.talker_id.clone(),
            server_id: row.server_id as u64,
        },
        session_key: row.talker_id,
        sender: display,
        timestamp: row.timestamp,
        text: row.str_content,
        message_type: format!("type_{}", row.msg_type),
    }
}

fn qq_message(row: QqRow) -> StoredMessage {
    StoredMessage {
        reference: MessageRef::Qq {
            chat_key: row.chat_key.clone(),
            msg_id: row.msg_id,
        },
        session_key: row.chat_key,
        sender: row.sender_name,
        timestamp: row.timestamp,
        text: extract_text(&row.content_json),
        message_type: row.message_type,
    }
}

fn extract_text(content_json: &str) -> String {
    let Ok(value) = serde_json::from_str::<Value>(content_json) else {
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
            r#"
            insert into wechat_messages (
                talker_id, server_id, local_id, msg_type, sub_type, is_sender,
                timestamp, str_content, status, remark, nick_name, sender
            ) values
                ('wxid_a', 1, 1, 1, 0, 0, 100, '我有点不安', null, 'a', 'a', null),
                ('wxid_a', 2, 2, 1, 0, 1, 200, '我明白', null, 'a', 'a', null)
            "#,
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
            r#"
            insert into qq_messages (
                chat_key, msg_id, timestamp, sender_uid, sender_uin, sender_name,
                message_type, content_json, raw_message, recalled, system
            ) values
                ('group1', 'm1', 150, 'u1', null, 'b', 'type_1', '{"text":"需要安慰"}', null, 0, 0)
            "#,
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
    async fn reads_messages_written_by_store() {
        let path = std::env::temp_dir().join(format!("myrror-shared-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Store::open(&path).await.unwrap();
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
        store.upsert_wechat_messages(&[message]).await.unwrap();

        let found = store
            .get_message(&MessageRef::WeChat {
                talker_id: "wxid_a".to_owned(),
                server_id: 42,
            })
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.text, "跨驱动读写");
        let hits = store.search_messages("跨驱动", 5).await.unwrap();
        assert_eq!(hits.len(), 1);

        let _ = std::fs::remove_file(&path);
    }
}
