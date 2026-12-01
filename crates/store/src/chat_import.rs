//! 聊天记录的导入写入。
//!
//! 提取器只负责读源数据库，写入统一走 [`Store`]；去重键：
//!
//! - 微信：`(talker_id, server_id)`；
//! - QQ：`qq_chats(chat_key)` 与 `qq_messages(chat_key, msg_id)`。

use crate::{error::StoreError, store::Store};
use myrror_common::{QqChatInfo, QqMessage, WeChatMessage};

/// 一次 upsert 的统计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UpsertStats {
    /// 实际新插入的行数。
    pub inserted: usize,
}

/// QQ 会话的稳定键：优先 `peer_uid`，缺失时退回会话名。
pub fn chat_key(info: &QqChatInfo) -> String {
    info.peer_uid
        .clone()
        .filter(|key| !key.is_empty())
        .unwrap_or_else(|| info.name.clone())
}

impl Store {
    /// 写入微信消息，按 `(talker_id, server_id)` 去重。
    pub async fn upsert_wechat_messages(
        &self,
        messages: &[WeChatMessage],
    ) -> Result<UpsertStats, StoreError> {
        let mut tx = self.pool.begin().await.map_err(StoreError::Sqlite)?;
        let mut inserted = 0;
        for message in messages {
            let result = sqlx::query(
                "
                insert or ignore into wechat_messages (
                    talker_id, server_id, local_id, msg_type, sub_type, is_sender,
                    timestamp, str_content, status, remark, nick_name, sender
                ) values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                ",
            )
            .bind(message.talker_id.as_str())
            .bind(message.server_id as i64)
            .bind(message.local_id as i64)
            .bind(message.msg_type as i64)
            .bind(message.sub_type as i64)
            .bind(message.is_sender as i64)
            .bind(message.timestamp)
            .bind(message.str_content.as_str())
            .bind(message.status.map(|value| value as i64))
            .bind(message.remark.as_deref())
            .bind(message.nick_name.as_deref())
            .bind(message.sender.as_deref())
            .execute(&mut *tx)
            .await
            .map_err(StoreError::Sqlite)?;
            inserted += result.rows_affected() as usize;
        }
        tx.commit().await.map_err(StoreError::Sqlite)?;
        tracing::debug!(
            messages = messages.len(),
            inserted,
            "wechat messages upserted"
        );
        Ok(UpsertStats { inserted })
    }

    /// 写入一个 QQ 会话及其消息，按 `chat_key` / `(chat_key, msg_id)` 去重。
    pub async fn upsert_qq_chat(
        &self,
        info: &QqChatInfo,
        messages: &[QqMessage],
    ) -> Result<UpsertStats, StoreError> {
        let chat_key = chat_key(info);
        let mut tx = self.pool.begin().await.map_err(StoreError::Sqlite)?;

        sqlx::query(
            "
            insert into qq_chats (
                chat_key, name, chat_type, self_uid, self_uin, self_name,
                peer_uid, peer_uin, avatar, participant_count
            ) values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            on conflict(chat_key) do update set
                name = excluded.name,
                chat_type = excluded.chat_type,
                self_uid = excluded.self_uid,
                self_uin = excluded.self_uin,
                self_name = excluded.self_name,
                peer_uid = excluded.peer_uid,
                peer_uin = excluded.peer_uin,
                avatar = excluded.avatar,
                participant_count = excluded.participant_count
            ",
        )
        .bind(chat_key.as_str())
        .bind(info.name.as_str())
        .bind(String::from(info.chat_type.clone()))
        .bind(info.self_uid.as_deref())
        .bind(info.self_uin.as_deref())
        .bind(info.self_name.as_deref())
        .bind(info.peer_uid.as_deref())
        .bind(info.peer_uin.as_deref())
        .bind(info.avatar.as_deref())
        .bind(info.participant_count.map(|value| value as i64))
        .execute(&mut *tx)
        .await
        .map_err(StoreError::Sqlite)?;

        let mut inserted = 0;
        for message in messages {
            let content_json = serde_json::to_string(&message.content).map_err(StoreError::Json)?;
            let raw_message = message
                .raw_message
                .as_ref()
                .map(serde_json::to_string)
                .transpose()
                .map_err(StoreError::Json)?;
            let result = sqlx::query(
                "
                insert or ignore into qq_messages (
                    chat_key, msg_id, timestamp, sender_uid, sender_uin, sender_name,
                    message_type, content_json, raw_message, recalled, system
                ) values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ",
            )
            .bind(chat_key.as_str())
            .bind(message.id.as_str())
            .bind(message.timestamp)
            .bind(message.sender.uid.as_str())
            .bind(message.sender.uin.as_deref())
            .bind(message.sender.name.as_str())
            .bind(message.message_type.as_str())
            .bind(content_json)
            .bind(raw_message)
            .bind(message.recalled as i64)
            .bind(message.system as i64)
            .execute(&mut *tx)
            .await
            .map_err(StoreError::Sqlite)?;
            inserted += result.rows_affected() as usize;
        }
        tx.commit().await.map_err(StoreError::Sqlite)?;
        tracing::debug!(
            chat_key = %chat_key,
            messages = messages.len(),
            inserted,
            "qq chat upserted"
        );
        Ok(UpsertStats { inserted })
    }

    /// 微信消息总数。
    pub async fn wechat_message_count(&self) -> Result<usize, StoreError> {
        let count = sqlx::query_scalar::<_, i64>("select count(*) from wechat_messages")
            .fetch_one(&self.pool)
            .await
            .map_err(StoreError::Sqlite)?;
        Ok(count as usize)
    }

    /// QQ 会话总数。
    pub async fn qq_chat_count(&self) -> Result<usize, StoreError> {
        let count = sqlx::query_scalar::<_, i64>("select count(*) from qq_chats")
            .fetch_one(&self.pool)
            .await
            .map_err(StoreError::Sqlite)?;
        Ok(count as usize)
    }

    /// QQ 消息总数。
    pub async fn qq_message_count(&self) -> Result<usize, StoreError> {
        let count = sqlx::query_scalar::<_, i64>("select count(*) from qq_messages")
            .fetch_one(&self.pool)
            .await
            .map_err(StoreError::Sqlite)?;
        Ok(count as usize)
    }
}
