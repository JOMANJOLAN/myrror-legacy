//! 微信 用户、联系人、会话、群成员和消息的事务写入。

use super::super::{IdMap, ImportStats, ImportTransaction, id, message_content, resolve};
use crate::{Store, StoreError};
use myrror_common::chat::WeChatImport;

pub(in crate::chats) async fn import(
    store: &Store,
    input: &WeChatImport,
) -> Result<ImportStats, StoreError> {
    let mut tx = store.pool.begin().await.map_err(StoreError::Sqlite)?;
    let users = users(&mut tx, input).await?;
    let owner = resolve(&users, &input.owner_wxid)?;
    contacts(&mut tx, input, &users, owner).await?;
    let chats = chats(&mut tx, input, owner).await?;
    members(&mut tx, input, &users, &chats).await?;
    let inserted_messages = messages(&mut tx, input, &users, &chats).await?;
    tx.commit().await.map_err(StoreError::Sqlite)?;

    tracing::debug!(inserted_messages, "wechat chats imported");

    Ok(ImportStats {
        inserted_messages,
        users: input.users.len(),
        chats: input.chats.len(),
    })
}

async fn users(tx: &mut ImportTransaction<'_>, input: &WeChatImport) -> Result<IdMap, StoreError> {
    let mut ids = IdMap::new();
    for user in &input.users {
        let user_id: String = sqlx::query_scalar(
            r"
            insert into wechat_users (id, wxid, wechat_id, nickname, avatar)
            values (?, ?, ?, ?, ?)
            on conflict(wxid) do update set
                wechat_id = coalesce(excluded.wechat_id, wechat_users.wechat_id),
                nickname = coalesce(excluded.nickname, wechat_users.nickname),
                avatar = coalesce(excluded.avatar, wechat_users.avatar)
            returning id
        ",
        )
        .bind(id())
        .bind(&user.wxid)
        .bind(&user.wechat_id)
        .bind(&user.nickname)
        .bind(&user.avatar)
        .fetch_one(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;

        ids.insert(user.wxid.clone(), user_id);
    }
    Ok(ids)
}

async fn contacts(
    tx: &mut ImportTransaction<'_>,
    input: &WeChatImport,
    users: &IdMap,
    owner: &str,
) -> Result<(), StoreError> {
    for contact in &input.contacts {
        sqlx::query(
            r"
            insert into wechat_contacts (owner_id, user_id, remark) values (?, ?, ?)
            on conflict(owner_id, user_id) do update set
                remark = coalesce(excluded.remark, wechat_contacts.remark)
        ",
        )
        .bind(owner)
        .bind(resolve(users, &contact.wxid)?)
        .bind(&contact.remark)
        .execute(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;
    }
    Ok(())
}

async fn chats(
    tx: &mut ImportTransaction<'_>,
    input: &WeChatImport,
    owner: &str,
) -> Result<IdMap, StoreError> {
    let mut ids = IdMap::new();
    for chat in &input.chats {
        let chat_id: String = sqlx::query_scalar(
            r"
            insert into wechat_chats (id, owner_id, talker_id, kind, name, avatar)
            values (?, ?, ?, ?, ?, ?)
            on conflict(owner_id, talker_id) do update set
                name = coalesce(excluded.name, wechat_chats.name),
                avatar = coalesce(excluded.avatar, wechat_chats.avatar)
            returning id
        ",
        )
        .bind(id())
        .bind(owner)
        .bind(&chat.talker_id)
        .bind(chat.kind.as_str())
        .bind(&chat.name)
        .bind(&chat.avatar)
        .fetch_one(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;

        ids.insert(chat.talker_id.clone(), chat_id);
    }
    Ok(ids)
}

async fn members(
    tx: &mut ImportTransaction<'_>,
    input: &WeChatImport,
    users: &IdMap,
    chats: &IdMap,
) -> Result<(), StoreError> {
    for member in &input.members {
        sqlx::query(
            r"
            insert into wechat_members (chat_id, user_id, display_name) values (?, ?, ?)
            on conflict(chat_id, user_id) do update set
                display_name = coalesce(excluded.display_name, wechat_members.display_name)
        ",
        )
        .bind(resolve(chats, &member.talker_id)?)
        .bind(resolve(users, &member.wxid)?)
        .bind(&member.display_name)
        .execute(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;
    }
    Ok(())
}

async fn messages(
    tx: &mut ImportTransaction<'_>,
    input: &WeChatImport,
    users: &IdMap,
    chats: &IdMap,
) -> Result<usize, StoreError> {
    let mut inserted = 0;
    for message in &input.messages {
        let sender = message
            .sender_wxid
            .as_deref()
            .map(|key| resolve(users, key))
            .transpose()?;
        let chat_id = resolve(chats, &message.talker_id)?;
        let stored: Option<String> = sqlx::query_scalar(
            "select content_json from wechat_messages where chat_id = ? and server_id = ?",
        )
        .bind(chat_id)
        .bind(&message.server_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;
        let content = message_content(&message.content, stored.as_deref())?;
        sqlx::query(r"
            insert into wechat_messages (
                chat_id, server_id, sender_id, sender_name, timestamp, seq, msg_type, text, content_json
            ) values (?, ?, ?, ?, ?, ?, ?, ?, ?)
            on conflict(chat_id, server_id) do update set
                sender_id = coalesce(excluded.sender_id, wechat_messages.sender_id),
                sender_name = coalesce(excluded.sender_name, wechat_messages.sender_name),
                timestamp = coalesce(excluded.timestamp, wechat_messages.timestamp),
                seq = coalesce(excluded.seq, wechat_messages.seq),
                msg_type = excluded.msg_type,
                text = coalesce(excluded.text, wechat_messages.text),
                content_json = excluded.content_json
        ")
        .bind(chat_id).bind(&message.server_id)
        .bind(sender).bind(&message.sender_name).bind(message.timestamp).bind(message.seq)
        .bind(message.msg_type).bind(&message.text).bind(content)
        .execute(&mut **tx).await.map_err(StoreError::Sqlite)?;

        // 事务已持有写锁，写入前不存在该组合键才计为新增。
        inserted += usize::from(stored.is_none());
    }
    Ok(inserted)
}
