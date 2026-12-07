//! 观察、行动、人物档案的读写。

use crate::{error::StoreError, store::Store};
use chrono::Utc;
use myrror_common::chat::{QqMessageKey, WeChatMessageKey};
use myrror_common::records::{
    ActionItem, ActionStatus, Observation, ObservationStatus, ProfileFact,
};
use sqlx::FromRow;
use std::str::FromStr;
use uuid::Uuid;

#[derive(FromRow)]
struct ObservationRow {
    /// 该业务记录的内部 UUID，不是聊天消息 ID。
    id: String,

    /// 观察或行动的正文，保留用户/模型提交的原始内容。
    text: String,

    /// QQ 证据数组的 JSON，每项包含 chat_id 和原生 msg_id。
    qq_evidence_json: String,

    /// 微信证据数组的 JSON，每项包含 chat_id 和原生 server_id。
    wechat_evidence_json: String,

    /// 数据库中的状态字符串，读取后转为对应业务枚举。
    status: String,

    /// 创建时间，Unix 秒。
    created_at: i64,

    /// 最近修改时间，Unix 秒。
    updated_at: i64,
}

#[derive(FromRow)]
struct ActionRow {
    /// 该业务记录的内部 UUID，不是聊天消息 ID。
    id: String,

    /// 观察或行动的正文，保留用户/模型提交的原始内容。
    text: String,

    /// 数据库中的状态字符串，读取后转为对应业务枚举。
    status: String,

    /// 创建时间，Unix 秒。
    created_at: i64,

    /// 计划回访/完成时间，Unix 秒；None 表示未设置。
    due_at: Option<i64>,

    /// 行动结果或回访记录；None 表示尚未记录。
    result: Option<String>,
}

#[derive(FromRow)]
struct ProfileRow {
    /// 该业务记录的内部 UUID，不是聊天消息 ID。
    id: String,

    /// 由调用方提供的人物业务标识，不自动关联平台账号。
    person_key: String,

    /// 关于人物的事实或观察正文。
    fact: String,

    /// QQ 证据数组的 JSON，每项包含 chat_id 和原生 msg_id。
    qq_evidence_json: String,

    /// 微信证据数组的 JSON，每项包含 chat_id 和原生 server_id。
    wechat_evidence_json: String,

    /// 创建时间，Unix 秒。
    created_at: i64,

    /// 最近修改时间，Unix 秒。
    updated_at: i64,
}

impl Store {
    /// 保存一条观察。
    pub async fn save_observation(
        &self,
        text: &str,
        qq_evidence: &[QqMessageKey],
        wechat_evidence: &[WeChatMessageKey],
    ) -> Result<Observation, StoreError> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().timestamp();
        let qq_evidence_json = serde_json::to_string(qq_evidence).map_err(StoreError::Json)?;
        let wechat_evidence_json =
            serde_json::to_string(wechat_evidence).map_err(StoreError::Json)?;

        tracing::debug!(
            observation_id = %id,
            qq_evidence = qq_evidence.len(),
            wechat_evidence = wechat_evidence.len(),
            "saving observation"
        );

        sqlx::query(
            r"
            insert into observations (
                id,
                text,
                qq_evidence_json,
                wechat_evidence_json,
                status,
                created_at,
                updated_at
            ) values (?, ?, ?, ?, 'active', ?, ?)
            ",
        )
        .bind(&id)
        .bind(text)
        .bind(qq_evidence_json)
        .bind(wechat_evidence_json)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(Observation {
            id,
            text: text.into(),
            qq_evidence: qq_evidence.into(),
            wechat_evidence: wechat_evidence.into(),
            status: ObservationStatus::Active,
            created_at: now,
            updated_at: now,
        })
    }

    /// 最近的观察。
    pub async fn list_observations(&self, limit: usize) -> Result<Vec<Observation>, StoreError> {
        let rows = sqlx::query_as(
            r"
            select
                id,
                text,
                qq_evidence_json,
                wechat_evidence_json,
                status,
                created_at,
                updated_at
            from observations
            order by created_at desc
            limit ?
            ",
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        rows.into_iter().map(observation_from_row).collect()
    }

    /// 修改观察内容。
    pub async fn revise_observation(&self, id: &str, text: &str) -> Result<(), StoreError> {
        tracing::debug!(
            observation_id = id,
            text_chars = text.chars().count(),
            "revising observation"
        );

        let now = Utc::now().timestamp();

        sqlx::query(
            "
            update observations
            set text = ?, updated_at = ?
            where id = ?
            ",
        )
        .bind(text)
        .bind(now)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(())
    }

    /// 撤回观察。
    pub async fn retract_observation(&self, id: &str) -> Result<(), StoreError> {
        tracing::debug!(observation_id = id, "retracting observation");
        let now = Utc::now().timestamp();

        sqlx::query(
            r"
            update observations
            set status = 'retracted', updated_at = ?
            where id = ?
            ",
        )
        .bind(now)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(())
    }

    /// 新建一个行动。
    pub async fn save_action(
        &self,
        text: &str,
        due_at: Option<i64>,
    ) -> Result<ActionItem, StoreError> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().timestamp();

        sqlx::query(
            r"
            insert into actions (
                id,
                text,
                status,
                created_at,
                due_at,
                result
            ) values (?, ?, 'open', ?, ?, null)
            ",
        )
        .bind(&id)
        .bind(text)
        .bind(now)
        .bind(due_at)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(ActionItem {
            id,
            text: text.into(),
            status: ActionStatus::Open,
            created_at: now,
            due_at,
            result: None,
        })
    }

    /// 最近的行动。
    pub async fn list_actions(&self, limit: usize) -> Result<Vec<ActionItem>, StoreError> {
        let rows = sqlx::query_as(
            r"
            select
                id,
                text,
                status,
                created_at,
                due_at,
                result
            from actions
            order by created_at desc
            limit ?
            ",
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        rows.into_iter().map(action_from_row).collect()
    }

    /// 标记行动完成。
    pub async fn complete_action(&self, id: &str, result: &str) -> Result<(), StoreError> {
        sqlx::query(
            r"
            update actions
            set status = 'done', result = ?
            where id = ?
            ",
        )
        .bind(result)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(())
    }

    /// 保存一条人物档案事实。
    pub async fn save_profile_fact(
        &self,
        person_key: &str,
        fact: &str,
        qq_evidence: &[QqMessageKey],
        wechat_evidence: &[WeChatMessageKey],
    ) -> Result<ProfileFact, StoreError> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().timestamp();
        let qq_evidence_json = serde_json::to_string(qq_evidence).map_err(StoreError::Json)?;
        let wechat_evidence_json =
            serde_json::to_string(wechat_evidence).map_err(StoreError::Json)?;

        tracing::debug!(
            profile_id = %id,
            person_key,
            qq_evidence = qq_evidence.len(),
            wechat_evidence = wechat_evidence.len(),
            "saving profile fact"
        );

        sqlx::query(
            r"
            insert into profile_facts (
                id,
                person_key,
                fact,
                qq_evidence_json,
                wechat_evidence_json,
                created_at,
                updated_at
            ) values (?, ?, ?, ?, ?, ?, ?)
            ",
        )
        .bind(&id)
        .bind(person_key)
        .bind(fact)
        .bind(qq_evidence_json)
        .bind(wechat_evidence_json)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(StoreError::Sqlite)?;

        Ok(ProfileFact {
            id,
            person_key: person_key.into(),
            fact: fact.into(),
            qq_evidence: qq_evidence.into(),
            wechat_evidence: wechat_evidence.into(),
            created_at: now,
            updated_at: now,
        })
    }

    /// 人物档案；`person_key` 为 `None` 时返回全部。
    pub async fn list_profile_facts(
        &self,
        person_key: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ProfileFact>, StoreError> {
        let rows = match person_key {
            Some(person_key) => sqlx::query_as(
                r"
                    select
                        id,
                        person_key,
                        fact,
                        qq_evidence_json,
                        wechat_evidence_json,
                        created_at,
                        updated_at
                    from profile_facts
                    where person_key = ?
                    order by updated_at desc
                    limit ?
                    ",
            )
            .bind(person_key)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await
            .map_err(StoreError::Sqlite)?,

            None => sqlx::query_as(
                r"
                    select
                        id,
                        person_key,
                        fact,
                        qq_evidence_json,
                        wechat_evidence_json,
                        created_at,
                        updated_at
                    from profile_facts
                    order by updated_at desc
                    limit ?
                    ",
            )
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await
            .map_err(StoreError::Sqlite)?,
        };

        rows.into_iter().map(profile_from_row).collect()
    }
}

fn observation_from_row(row: ObservationRow) -> Result<Observation, StoreError> {
    let status = ObservationStatus::from_str(&row.status)
        .inspect_err(|_| {
            tracing::error!(
                observation.status = row.status,
                "unexpected observation row status"
            );
        })
        .map_err(StoreError::Data)?;

    let observation = Observation {
        id: row.id,
        text: row.text,
        qq_evidence: serde_json::from_str(&row.qq_evidence_json).map_err(StoreError::Json)?,
        wechat_evidence: serde_json::from_str(&row.wechat_evidence_json)
            .map_err(StoreError::Json)?,
        status,
        created_at: row.created_at,
        updated_at: row.updated_at,
    };

    Ok(observation)
}

fn action_from_row(row: ActionRow) -> Result<ActionItem, StoreError> {
    let status = ActionStatus::from_str(&row.status)
        .inspect_err(|_| {
            tracing::error!(action.status = row.status, "unexpected action row status");
        })
        .map_err(StoreError::Data)?;

    let item = ActionItem {
        id: row.id,
        text: row.text,
        status,
        created_at: row.created_at,
        due_at: row.due_at,
        result: row.result,
    };

    Ok(item)
}

fn profile_from_row(row: ProfileRow) -> Result<ProfileFact, StoreError> {
    Ok(ProfileFact {
        id: row.id,
        person_key: row.person_key,
        fact: row.fact,
        qq_evidence: serde_json::from_str(&row.qq_evidence_json).map_err(StoreError::Json)?,
        wechat_evidence: serde_json::from_str(&row.wechat_evidence_json)
            .map_err(StoreError::Json)?,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn observations_round_trip() {
        let store = Store::in_memory().await.unwrap();
        let qq_evidence = vec![QqMessageKey {
            chat_id: "qq-chat".into(),
            msg_id: "123".into(),
        }];
        let wechat_evidence = vec![WeChatMessageKey {
            chat_id: "wechat-chat".into(),
            server_id: "123".into(),
        }];
        let saved = store
            .save_observation("I keep seeking reassurance", &qq_evidence, &wechat_evidence)
            .await
            .unwrap();
        let listed = store.list_observations(10).await.unwrap();

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, saved.id);
        assert_eq!(listed[0].qq_evidence, qq_evidence);
        assert_eq!(listed[0].wechat_evidence, wechat_evidence);

        store
            .revise_observation(&saved.id, "revised observation")
            .await
            .unwrap();
        store.retract_observation(&saved.id).await.unwrap();

        let listed = store.list_observations(10).await.unwrap();

        assert_eq!(listed[0].text, "revised observation");
        assert_eq!(listed[0].status, ObservationStatus::Retracted);
    }

    #[tokio::test]
    async fn profile_evidence_round_trips_without_combining_platforms() {
        let store = Store::in_memory().await.unwrap();
        let qq = vec![QqMessageKey {
            chat_id: "same-chat".into(),
            msg_id: "1".into(),
        }];
        let wechat = vec![WeChatMessageKey {
            chat_id: "same-chat".into(),
            server_id: "1".into(),
        }];
        store
            .save_profile_fact("person", "fact", &qq, &wechat)
            .await
            .unwrap();
        let listed = store.list_profile_facts(Some("person"), 10).await.unwrap();
        assert_eq!(listed[0].qq_evidence, qq);
        assert_eq!(listed[0].wechat_evidence, wechat);
        let all = store.list_profile_facts(None, 10).await.unwrap();
        assert_eq!(all[0].qq_evidence, qq);
        assert_eq!(all[0].wechat_evidence, wechat);
    }

    #[tokio::test]
    async fn profile_facts_round_trip() {
        let store = Store::in_memory().await.unwrap();
        store
            .save_profile_fact("wxid_a", "cares about boundaries", &[], &[])
            .await
            .unwrap();

        let listed = store.list_profile_facts(Some("wxid_a"), 10).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].fact, "cares about boundaries");
        assert!(
            store
                .list_profile_facts(Some("wxid_b"), 10)
                .await
                .unwrap()
                .is_empty()
        );
    }
}
