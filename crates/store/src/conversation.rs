//! 对话事件与待确认执行的持久化；连接生命周期由 store 模块管理。

use crate::{Store, StoreError};
use serde::{Deserialize, Serialize};

/// 对话事件分页游标；`rowid` 用来稳定区分同一秒内的事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationEventCursor {
    pub created_at: i64,
    pub row_id: i64,
}

/// 一页对话事件 JSON，按时间正序返回。
#[derive(Debug, PartialEq, Eq)]
pub struct ConversationEventsPage {
    pub events: Vec<String>,
    pub next_cursor: Option<ConversationEventCursor>,
    pub has_more: bool,
}

impl Store {
    /// 确保对话行存在。
    pub async fn ensure_conversation(&self, id: &str) -> Result<(), StoreError> {
        let now = chrono::Utc::now().timestamp();

        sqlx::query(
            "insert or ignore into conversations (id, created_at, updated_at) values (?, ?, ?)",
        )
        .bind(id)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(())
    }

    /// 追加已完成的事件；参数是 `(event_id, event_json)`。
    pub async fn append_conversation_events(
        &self,
        conversation_id: &str,
        events: &[(String, String)],
    ) -> Result<(), StoreError> {
        let now = chrono::Utc::now().timestamp();

        tracing::debug!(
            conversation_id,
            events = events.len(),
            "appending conversation events"
        );

        let mut tx = self.pool.begin().await.map_err(StoreError::Sqlite)?;

        for (id, json) in events {
            sqlx::query(
                "
                insert into conversation_events (id, conversation_id, event_json, created_at)
                values (?, ?, ?, ?)
                ",
            )
            .bind(id.as_str())
            .bind(conversation_id)
            .bind(json.as_str())
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(StoreError::Sqlite)?;
        }

        sqlx::query(
            "
            update conversations
            set updated_at = ?
            where id = ?
            ",
        )
        .bind(now)
        .bind(conversation_id)
        .execute(&mut *tx)
        .await
        .map_err(StoreError::Sqlite)?;

        tx.commit().await.map_err(StoreError::Sqlite)?;
        Ok(())
    }

    /// 读取某个对话的全部事件 JSON，按写入顺序。
    pub async fn load_conversation_events(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<String>, StoreError> {
        let rows = sqlx::query_as(
            "
            select event_json
            from conversation_events
            where conversation_id = ?
            order by created_at, rowid
            ",
        )
        .bind(conversation_id)
        .fetch_all(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(rows.into_iter().map(|(json,)| json).collect())
    }

    /// 倒序取一页事件，再反转为写入顺序；游标为空时返回最新一页。
    pub async fn load_conversation_events_page(
        &self,
        conversation_id: &str,
        before: Option<ConversationEventCursor>,
        limit: usize,
    ) -> Result<ConversationEventsPage, StoreError> {
        let fetch_limit = (limit + 1) as i64;
        let rows = if let Some(cursor) = before {
            sqlx::query_as::<_, (i64, i64, String)>(
                "
                select rowid, created_at, event_json
                from conversation_events
                where conversation_id = ?
                  and (created_at < ? or (created_at = ? and rowid < ?))
                order by created_at desc, rowid desc
                limit ?
                ",
            )
            .bind(conversation_id)
            .bind(cursor.created_at)
            .bind(cursor.created_at)
            .bind(cursor.row_id)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(StoreError::Sqlite)?
        } else {
            sqlx::query_as::<_, (i64, i64, String)>(
                "
                select rowid, created_at, event_json
                from conversation_events
                where conversation_id = ?
                order by created_at desc, rowid desc
                limit ?
                ",
            )
            .bind(conversation_id)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(StoreError::Sqlite)?
        };

        let has_more = rows.len() > limit;
        let page = if has_more { &rows[..limit] } else { &rows[..] };
        let next_cursor = page
            .last()
            .map(|(row_id, created_at, _)| ConversationEventCursor {
                created_at: *created_at,
                row_id: *row_id,
            });

        let mut events = page
            .iter()
            .map(|(_, _, json)| json.clone())
            .collect::<Vec<_>>();
        events.reverse();

        Ok(ConversationEventsPage {
            events,
            next_cursor,
            has_more,
        })
    }

    /// 保存（或覆盖）一次未完成的执行。
    pub async fn save_execution(
        &self,
        execution_id: &str,
        conversation_id: &str,
        status: &str,
        payload_json: &str,
    ) -> Result<(), StoreError> {
        let now = chrono::Utc::now().timestamp();

        tracing::debug!(execution_id, conversation_id, status, "saving execution");

        sqlx::query(
            "
            insert into executions (id, conversation_id, status, payload_json, created_at, updated_at)
            values (?, ?, ?, ?, ?, ?)
            on conflict(id) do update set
                status = excluded.status,
                payload_json = excluded.payload_json,
                updated_at = excluded.updated_at
            "
        )
        .bind(execution_id)
        .bind(conversation_id)
        .bind(status)
        .bind(payload_json)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(())
    }

    /// 读取一次未完成的执行：`(conversation_id, payload_json)`。
    pub async fn load_execution(
        &self,
        execution_id: &str,
    ) -> Result<Option<(String, String)>, StoreError> {
        let row = sqlx::query_as(
            "
            select conversation_id, payload_json
            from executions
            where id = ?
            ",
        )
        .bind(execution_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(row)
    }

    /// 读取某个对话最近一次待确认执行：`(execution_id, payload_json)`。
    pub async fn load_pending_execution(
        &self,
        conversation_id: &str,
    ) -> Result<Option<(String, String)>, StoreError> {
        let row = sqlx::query_as(
            "
            select id, payload_json
            from executions
            where conversation_id = ? and status = 'pending'
            order by updated_at desc
            limit 1
            ",
        )
        .bind(conversation_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(row)
    }

    /// 领取一次待确认执行：只在记录仍为 pending 时把它标记为 running。
    /// 返回是否领取成功，避免两个会话或重启后重复执行已批准的写入。
    pub async fn claim_pending_execution(&self, execution_id: &str) -> Result<bool, StoreError> {
        let now = chrono::Utc::now().timestamp();

        let result = sqlx::query(
            "
            update executions
            set status = 'running', updated_at = ?
            where id = ? and status = 'pending'
            ",
        )
        .bind(now)
        .bind(execution_id)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(result.rows_affected() == 1)
    }

    /// 删除一次执行。
    pub async fn delete_execution(&self, execution_id: &str) -> Result<(), StoreError> {
        tracing::debug!(execution_id, "deleting execution");

        sqlx::query("delete from executions where id = ?")
            .bind(execution_id)
            .execute(&self.pool)
            .await
            .map_err(StoreError::Sqlite)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn conversation_events_round_trip() {
        let store = Store::in_memory().await.unwrap();
        store.ensure_conversation("c1").await.unwrap();
        store
            .append_conversation_events(
                "c1",
                &[
                    ("e1".into(), r#"{"id":"e1"}"#.into()),
                    ("e2".into(), r#"{"id":"e2"}"#.into()),
                ],
            )
            .await
            .unwrap();

        let events = store.load_conversation_events("c1").await.unwrap();
        assert_eq!(events.len(), 2);
    }

    #[tokio::test]
    async fn conversation_events_page_keeps_rowid_order() {
        let store = Store::in_memory().await.unwrap();
        store.ensure_conversation("c1").await.unwrap();
        store
            .append_conversation_events(
                "c1",
                &["e1", "e2", "e3", "e4", "e5"]
                    .into_iter()
                    .map(|id| (id.to_owned(), format!(r#"{{"id":"{id}"}}"#)))
                    .collect::<Vec<_>>(),
            )
            .await
            .unwrap();

        let first = store
            .load_conversation_events_page("c1", None, 2)
            .await
            .unwrap();
        assert_eq!(first.events, vec![r#"{"id":"e4"}"#, r#"{"id":"e5"}"#]);
        assert!(first.has_more);

        let second = store
            .load_conversation_events_page("c1", first.next_cursor, 2)
            .await
            .unwrap();
        assert_eq!(second.events, vec![r#"{"id":"e2"}"#, r#"{"id":"e3"}"#]);
        assert!(second.has_more);

        let third = store
            .load_conversation_events_page("c1", second.next_cursor, 2)
            .await
            .unwrap();
        assert_eq!(third.events, vec![r#"{"id":"e1"}"#]);
        assert!(!third.has_more);
    }

    #[tokio::test]
    async fn execution_round_trip() {
        let store = Store::in_memory().await.unwrap();
        store
            .save_execution("x1", "c1", "pending", r#"{"step":1}"#)
            .await
            .unwrap();

        let loaded = store.load_execution("x1").await.unwrap().unwrap();
        assert_eq!(loaded.0, "c1");
        assert_eq!(loaded.1, r#"{"step":1}"#);

        store.delete_execution("x1").await.unwrap();
        assert!(store.load_execution("x1").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn claiming_pending_execution_prevents_restore() {
        let store = Store::in_memory().await.unwrap();
        store
            .save_execution("x2", "c1", "pending", r#"{"step":1}"#)
            .await
            .unwrap();

        assert!(store.claim_pending_execution("x2").await.unwrap());
        assert!(!store.claim_pending_execution("x2").await.unwrap());
        assert!(store.load_pending_execution("c1").await.unwrap().is_none());
        assert!(store.load_execution("x2").await.unwrap().is_some());
    }
}
