//! QQ 消息、上下文和文本检索；查询范围始终是本平台。
//! 这里的读模型含 SQLx 行映射与 JOIN 派生的展示作者，是存储查询投影，
//! 因此保留在 Store；它不同于 common 中供工具适配器输出的规范化源资料。

use crate::{Store, StoreError};
use myrror_common::chat::QqMessageKey;
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;

/// 从 QQ 消息表读取的完整消息及展示作者，不与其他平台消息互转。
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct QqMessageRecord {
    /// 本平台会话 UUID。
    pub chat_id: String,

    /// 原生消息 ID，与 chat_id 共同确定消息。
    pub msg_id: String,

    /// 本平台用户 UUID；无法确认作者时为空。
    pub sender_id: Option<String>,

    /// 来源消息的显示名快照。
    pub sender_name: Option<String>,

    /// 结合本平台群内名称、联系人备注及昵称得到的展示作者。
    pub sender: String,

    /// Unix 秒；未知时间为空。
    pub timestamp: Option<i64>,

    /// 来源顺序号；与原生消息 ID 一起用于稳定排序。
    pub seq: Option<i64>,

    /// 本平台原生类型，不添加其他平台的类型前缀。
    pub msg_type: i64,

    /// 提取的纯文本投影，非文本消息可为空。
    pub text: Option<String>,

    /// 完整的已解析消息 JSON，包含富媒体内容与文件引用。
    pub content_json: String,
}

const MESSAGE_ROWS: &str = r"
select
    m.chat_id,
    m.msg_id,
    m.sender_id, m.sender_name,
    coalesce(member.card, contact.remark, m.sender_name, u.nickname, u.uin, u.uid, '') as sender,
    m.timestamp,
    m.seq,
    m.msg_type,
    m.text,
    m.content_json
from qq_messages m
join qq_chats c on c.id = m.chat_id
left join qq_users u on u.id = m.sender_id
left join qq_contacts contact on contact.owner_id = c.owner_id and contact.user_id = u.id
left join qq_members member on member.chat_id = c.id and member.user_id = u.id
";

impl Store {
    /// 以本平台会话和原生消息 ID 读取一条 QQ 消息。
    pub async fn get_qq_message(
        &self,
        key: &QqMessageKey,
    ) -> Result<Option<QqMessageRecord>, StoreError> {
        let sql = format!(
            "with messages as ({MESSAGE_ROWS}) select * from messages where chat_id = ? and msg_id = ?"
        );

        sqlx::query_as(AssertSqlSafe(sql.as_str()))
            .bind(&key.chat_id)
            .bind(&key.msg_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(StoreError::Sqlite)
    }

    /// 读取同一 QQ 会话中锚点前后的消息；不存在的锚点返回空列表。
    pub async fn get_qq_context(
        &self,
        key: &QqMessageKey,
        before: usize,
        after: usize,
    ) -> Result<Vec<QqMessageRecord>, StoreError> {
        let sql = format!(
            r"
            with messages as ({MESSAGE_ROWS}),
            timeline as (
                select *, row_number() over (order by timestamp, seq, msg_id) as n
                from messages where chat_id = ?
            ),
            position as (select n from timeline where msg_id = ?)
            select t.* from timeline t cross join position p
            where t.n between p.n - ? and p.n + ? order by t.n
            "
        );

        sqlx::query_as(AssertSqlSafe(sql.as_str()))
            .bind(&key.chat_id)
            .bind(&key.msg_id)
            .bind(before as i64)
            .bind(after as i64)
            .fetch_all(&self.pool)
            .await
            .map_err(StoreError::Sqlite)
    }

    /// 只搜索 QQ 消息的纯文本，按时间、顺序号及组合键稳定排序。
    pub async fn search_qq_messages(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<QqMessageRecord>, StoreError> {
        let pattern = format!(
            "%{}%",
            query
                .replace('\\', r"\\")
                .replace('%', r"\%")
                .replace('_', r"\_")
        );

        let sql = format!(
            r"
            with messages as ({MESSAGE_ROWS})
            select * from messages where text like ? escape '\'
            order by timestamp desc, seq desc, chat_id desc, msg_id desc limit ?
           "
        );

        sqlx::query_as(AssertSqlSafe(sql.as_str()))
            .bind(pattern)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await
            .map_err(StoreError::Sqlite)
    }
}
