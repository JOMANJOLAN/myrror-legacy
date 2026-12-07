//! QQ 用户、联系人、会话、群成员和消息的事务写入。

use super::super::{IdMap, ImportStats, ImportTransaction, id, message_content, resolve};
use crate::{Store, StoreError};
use myrror_common::chat::{ChatKind, QqImport};

pub(in crate::chats) async fn import(
    store: &Store,
    input: &QqImport,
) -> Result<ImportStats, StoreError> {
    // 整份输入共用事务；任一步骤返回错误都会放弃本次未提交的写入。
    let mut tx = store.pool.begin().await.map_err(StoreError::Sqlite)?;

    // 先按平台原生用户身份更新资料，并建立“原生身份 → 本地用户 UUID”映射。
    let users = users(&mut tx, input).await?;

    // 本人也必须出现在输入用户集合中，后续联系人备注与会话都归这个账号所有。
    let owner = resolve(&users, &input.owner_uid)?;

    // 写入本账号对联系人的备注；不把别人的备注覆盖到本人名下。
    contacts(&mut tx, input, &users, owner).await?;

    // 按本人账号和平台会话身份合并会话，建立输入会话键到本地 UUID 的映射。
    let chats = chats(&mut tx, input, owner).await?;

    // 用户和会话都已确定后，保存群成员及该群内的显示名称。
    members(&mut tx, input, &users, &chats).await?;

    // 按本平台消息组合键写入/更新消息；返回首次出现的消息数量。
    let inserted_messages = messages(&mut tx, input, &users, &chats).await?;

    // 所有关联和内容均成功后才提交，避免留下半份输入。
    tx.commit().await.map_err(StoreError::Sqlite)?;

    tracing::debug!(inserted_messages, "qq chats imported");

    Ok(ImportStats {
        inserted_messages,
        users: input.users.len(),
        chats: input.chats.len(),
    })
}

/// 以稳定QQ UID 匹配用户，非空新字段更新旧值；昵称不参与身份匹配。
async fn users(tx: &mut ImportTransaction<'_>, input: &QqImport) -> Result<IdMap, StoreError> {
    let mut ids = IdMap::new();

    for user in &input.users {
        let user_id: String = sqlx::query_scalar(
            r"
            insert into qq_users (id, uid, uin, nickname, avatar)
            values (?, ?, ?, ?, ?)
            on conflict(uid) do update set
                uin = coalesce(excluded.uin, qq_users.uin),
                nickname = coalesce(excluded.nickname, qq_users.nickname),
                avatar = coalesce(excluded.avatar, qq_users.avatar)
            returning id
            ",
        )
        // 候选 UUID 只在新建时采用；冲突更新会返回已有记录的 UUID。
        .bind(id())
        .bind(&user.uid)
        .bind(&user.uin)
        .bind(&user.nickname)
        .bind(&user.avatar)
        .fetch_one(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;

        // 保存本次输入的关联映射，后续不依赖昵称猜测作者或会话。
        ids.insert(user.uid.clone(), user_id);
    }

    Ok(ids)
}

/// 按 owner_id + user_id 保存备注，来源为空时保留原有备注。
async fn contacts(
    tx: &mut ImportTransaction<'_>,
    input: &QqImport,
    users: &IdMap,
    owner: &str,
) -> Result<(), StoreError> {
    for contact in &input.contacts {
        sqlx::query(
            r"
            insert into qq_contacts (owner_id, user_id, remark) values (?, ?, ?)
            on conflict(owner_id, user_id) do update set
                remark = coalesce(excluded.remark, qq_contacts.remark)
        ",
        )
        .bind(owner)
        .bind(resolve(users, &contact.uid)?)
        .bind(&contact.remark)
        .execute(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;
    }

    Ok(())
}

/// 以源账号和平台会话身份去重，不以会话展示名匹配。
async fn chats(
    tx: &mut ImportTransaction<'_>,
    input: &QqImport,
    owner: &str,
) -> Result<IdMap, StoreError> {
    let mut ids = IdMap::new();

    for chat in &input.chats {
        // 会话的原生身份由私聊对象 UID 或群号给出，不以展示名去重。
        let missing = || StoreError::Data("QQ chat needs its peer UID or group number".into());

        let (peer_uid, group_id) = match chat.kind {
            ChatKind::Private => (Some(chat.peer_uid.as_deref().ok_or_else(missing)?), None),
            ChatKind::Group => (None, Some(chat.group_id.as_deref().ok_or_else(missing)?)),
        };

        let chat_id: String = sqlx::query_scalar(
            r"
            insert into qq_chats (id, owner_id, kind, peer_uid, group_id, name, avatar)
            values (?, ?, ?, ?, ?, ?, ?)
            on conflict do update set
                name = coalesce(excluded.name, qq_chats.name),
                avatar = coalesce(excluded.avatar, qq_chats.avatar)
            returning id
            ",
        )
        // 候选 UUID 只在新建时采用；冲突更新会返回已有记录的 UUID。
        .bind(id())
        .bind(owner)
        .bind(chat.kind.as_str())
        .bind(peer_uid)
        .bind(group_id)
        .bind(&chat.name)
        .bind(&chat.avatar)
        .fetch_one(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;

        // 保存本次输入的关联映射，后续不依赖昵称猜测作者或会话。
        ids.insert(chat.key.clone(), chat_id);
    }

    Ok(ids)
}

/// 保存特定群中的成员关系和群内名称，不修改用户的平台昵称。
async fn members(
    tx: &mut ImportTransaction<'_>,
    input: &QqImport,
    users: &IdMap,
    chats: &IdMap,
) -> Result<(), StoreError> {
    for member in &input.members {
        sqlx::query(
            r"
            insert into qq_members (chat_id, user_id, card) values (?, ?, ?)
            on conflict(chat_id, user_id) do update set
                card = coalesce(excluded.card, qq_members.card)
        ",
        )
        .bind(resolve(chats, &member.chat_key)?)
        .bind(resolve(users, &member.uid)?)
        .bind(&member.card)
        .execute(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;
    }

    Ok(())
}

/// 解析输入关联并 upsert 消息，重导时更新内容但不增加重复记录。
async fn messages(
    tx: &mut ImportTransaction<'_>,
    input: &QqImport,
    users: &IdMap,
    chats: &IdMap,
) -> Result<usize, StoreError> {
    let mut inserted = 0;

    for message in &input.messages {
        let sender = message
            .sender_uid
            .as_deref()
            .map(|key| resolve(users, key))
            .transpose()?;

        let chat_id = resolve(chats, &message.chat_key)?;

        // 读取旧内容，一方面判断是否新增，另一方面保留客户端已清理的本地媒体路径。
        let stored: Option<String> = sqlx::query_scalar(
            "select content_json from qq_messages where chat_id = ? and msg_id = ?",
        )
        .bind(chat_id)
        .bind(&message.msg_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(StoreError::Sqlite)?;

        // 只合并顶层 media 数组中的旧本地 path 引用，其他内容以新解析结果为准。
        let content = message_content(&message.content, stored.as_deref())?;

        sqlx::query(r"
            insert into qq_messages (
                chat_id, msg_id, sender_id, sender_name, timestamp, seq, msg_type, text, content_json
            ) values (?, ?, ?, ?, ?, ?, ?, ?, ?)
            on conflict(chat_id, msg_id) do update set
                sender_id = coalesce(excluded.sender_id, qq_messages.sender_id),
                sender_name = coalesce(excluded.sender_name, qq_messages.sender_name),
                timestamp = coalesce(excluded.timestamp, qq_messages.timestamp),
                seq = coalesce(excluded.seq, qq_messages.seq),
                msg_type = excluded.msg_type,
                text = coalesce(excluded.text, qq_messages.text),
                content_json = excluded.content_json
        ")
        .bind(chat_id).bind(&message.msg_id)
        .bind(sender).bind(&message.sender_name).bind(message.timestamp).bind(message.seq)
        .bind(message.msg_type).bind(&message.text).bind(content)
        .execute(&mut **tx).await.map_err(StoreError::Sqlite)?;

        // 事务已持有写锁，写入前不存在该组合键才计为新增。
        inserted += usize::from(stored.is_none());
    }

    Ok(inserted)
}
