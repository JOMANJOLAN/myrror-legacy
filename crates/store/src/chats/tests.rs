use super::*;
use myrror_common::chat::*;
use serde_json::json;

fn qq() -> QqImport {
    QqImport {
        owner_uid: "owner".into(),
        users: vec![
            QqUser {
                uid: "owner".into(),
                uin: Some("10001".into()),
                nickname: Some("same name".into()),
                avatar: None,
            },
            QqUser {
                uid: "peer".into(),
                uin: None,
                nickname: Some("same name".into()),
                avatar: Some(vec![137, 80, 78, 71, 13, 10, 26, 10]),
            },
        ],
        contacts: vec![QqContact {
            uid: "peer".into(),
            remark: Some("friend remark".into()),
        }],
        chats: vec![QqChat {
            key: "group:20001".into(),
            kind: ChatKind::Group,
            peer_uid: None,
            group_id: Some("20001".into()),
            name: Some("group".into()),
            avatar: None,
        }],
        members: vec![QqMember {
            chat_key: "group:20001".into(),
            uid: "peer".into(),
            card: Some("group card".into()),
        }],
        messages: (0..2)
            .map(|index| QqMessage {
                chat_key: "group:20001".into(),
                msg_id: (index + 1).to_string(),
                sender_uid: Some("peer".into()),
                sender_name: Some("snapshot name".into()),
                timestamp: Some(100),
                seq: Some(index),
                msg_type: 1,
                text: Some(format!("hello {index}")),
                content: json!({"parts":[{"type":"image","path":"materials/example.jpg"}]}),
            })
            .collect(),
    }
}

fn wechat() -> WeChatImport {
    WeChatImport {
        owner_wxid: "owner".into(),
        users: vec![
            WeChatUser {
                wxid: "owner".into(),
                wechat_id: None,
                nickname: Some("owner".into()),
                avatar: None,
            },
            WeChatUser {
                wxid: "peer".into(),
                wechat_id: Some("display-id".into()),
                nickname: Some("peer".into()),
                avatar: None,
            },
        ],
        contacts: vec![WeChatContact {
            wxid: "peer".into(),
            remark: Some("wx remark".into()),
        }],
        chats: vec![WeChatChat {
            talker_id: "peer".into(),
            kind: ChatKind::Private,
            name: None,
            avatar: None,
        }],
        members: vec![],
        messages: vec![WeChatMessage {
            talker_id: "peer".into(),
            server_id: "1".into(),
            sender_wxid: Some("peer".into()),
            sender_name: None,
            timestamp: Some(100),
            seq: Some(1),
            msg_type: 1,
            text: Some("hello wechat".into()),
            content: json!({"parts":[]}),
        }],
    }
}

#[tokio::test]
async fn platforms_are_separate_and_reimports_preserve_native_keys_and_media() {
    let store = Store::in_memory().await.unwrap();
    let mut qq = qq();
    assert_eq!(
        store
            .import_qq(&qq.clone())
            .await
            .unwrap()
            .inserted_messages,
        2
    );
    assert_eq!(
        store
            .import_wechat(&wechat())
            .await
            .unwrap()
            .inserted_messages,
        1
    );
    let before: Vec<(String, String)> =
        sqlx::query_as("select msg_id, content_json from qq_messages order by msg_id")
            .fetch_all(&store.pool)
            .await
            .unwrap();
    assert_eq!(
        store
            .import_qq(&qq.clone())
            .await
            .unwrap()
            .inserted_messages,
        0
    );
    assert_eq!(
        before,
        sqlx::query_as::<_, (String, String)>(
            "select msg_id, content_json from qq_messages order by msg_id"
        )
        .fetch_all(&store.pool)
        .await
        .unwrap()
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from qq_users")
            .fetch_one(&store.pool)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from wechat_users")
            .fetch_one(&store.pool)
            .await
            .unwrap(),
        2
    );

    let chat_id: String = sqlx::query_scalar("select id from qq_chats")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    let key = QqMessageKey {
        chat_id,
        msg_id: before[0].0.clone(),
    };
    let message = store.get_qq_message(&key).await.unwrap().unwrap();
    assert_eq!(message.sender, "group card");
    assert_eq!(message.timestamp, Some(100));
    assert_eq!(store.get_qq_context(&key, 1, 1).await.unwrap().len(), 2);
    assert_eq!(
        store.search_qq_messages("hello", 10).await.unwrap().len(),
        2
    );

    qq.messages[0].text = Some("100% real".into());
    qq.users[1].nickname = Some("new nickname".into());
    assert_eq!(store.import_qq(&qq).await.unwrap().inserted_messages, 0);
    assert_eq!(
        store.get_qq_message(&key).await.unwrap().unwrap().text,
        Some("100% real".into())
    );
    assert_eq!(store.search_qq_messages("%", 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn group_names_and_owner_remarks_have_their_own_scope() {
    let store = Store::in_memory().await.unwrap();
    let mut input = qq();
    let mut second = input.chats[0].clone();
    second.key = "group:20002".into();
    second.group_id = Some("20002".into());
    input.chats.push(second);
    input.members.push(QqMember {
        chat_key: "group:20002".into(),
        uid: "peer".into(),
        card: Some("other card".into()),
    });
    store.import_qq(&input.clone()).await.unwrap();
    let peer_id: String = sqlx::query_scalar("select id from qq_users where uid = 'peer'")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from qq_members where user_id = ?")
            .bind(&peer_id)
            .fetch_one(&store.pool)
            .await
            .unwrap(),
        2
    );
    input.owner_uid = "peer".into();
    input.contacts[0].uid = "owner".into();
    input.contacts[0].remark = Some("reverse remark".into());
    store.import_qq(&input).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from qq_contacts")
            .fetch_one(&store.pool)
            .await
            .unwrap(),
        2
    );
}

#[tokio::test]
async fn unknown_time_and_author_remain_empty_and_missing_references_roll_back() {
    let store = Store::in_memory().await.unwrap();
    let mut input = wechat();
    input.messages[0].timestamp = None;
    input.messages[0].sender_wxid = None;
    input.messages[0].sender_name = Some("unknown sender snapshot".into());
    store.import_wechat(&input.clone()).await.unwrap();
    let chat_id: String = sqlx::query_scalar("select chat_id from wechat_messages")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    let message = store
        .get_wechat_message(&WeChatMessageKey {
            chat_id,
            server_id: "1".into(),
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(message.timestamp, None);
    assert_eq!(message.sender, "unknown sender snapshot");
    input.messages[0].sender_wxid = Some("missing-user".into());
    input.users[1].nickname = Some("should roll back".into());
    assert!(store.import_wechat(&input).await.is_err());
    assert_eq!(
        sqlx::query_scalar::<_, String>("select nickname from wechat_users where wxid = 'peer'")
            .fetch_one(&store.pool)
            .await
            .unwrap(),
        "peer"
    );
}

#[tokio::test]
async fn changing_display_wechat_id_does_not_change_identity() {
    let store = Store::in_memory().await.unwrap();
    let mut input = wechat();
    store.import_wechat(&input.clone()).await.unwrap();
    let before: String = sqlx::query_scalar("select id from wechat_users where wxid = 'peer'")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    input.users[1].wechat_id = Some("new-display-id".into());
    assert_eq!(
        store.import_wechat(&input).await.unwrap().inserted_messages,
        0
    );
    assert_eq!(
        before,
        sqlx::query_scalar::<_, String>("select id from wechat_users where wxid = 'peer'")
            .fetch_one(&store.pool)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn reimport_without_client_cache_keeps_saved_media_paths() {
    let store = Store::in_memory().await.unwrap();
    let mut qq = qq();
    let mut wechat = wechat();
    let original = json!({"parts":[], "media":[{"part_index":0,"variant":"original","path":"materials/blobs/fictional"}]});
    qq.messages[0].content = original.clone();
    wechat.messages[0].content = original;
    store.import_qq(&qq.clone()).await.unwrap();
    store.import_wechat(&wechat.clone()).await.unwrap();
    qq.messages[0].content = json!({"parts":[{"text":"new content"}],"media":[]});
    wechat.messages[0].content = json!({"parts":[{"text":"new content"}],"media":[{"part_index":0,"variant":"original","path":null}]});
    for _ in 0..2 {
        assert_eq!(
            store
                .import_qq(&qq.clone())
                .await
                .unwrap()
                .inserted_messages,
            0
        );
        assert_eq!(
            store
                .import_wechat(&wechat.clone())
                .await
                .unwrap()
                .inserted_messages,
            0
        );
    }
    for sql in [
        "select content_json from qq_messages where msg_id = '1'",
        "select content_json from wechat_messages where server_id = '1'",
    ] {
        let raw: String = sqlx::query_scalar(sql)
            .fetch_one(&store.pool)
            .await
            .unwrap();
        let content: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(content["parts"][0]["text"], "new content");
        let media = content["media"].as_array().unwrap();
        assert_eq!(
            media
                .iter()
                .filter(|item| item["path"] == "materials/blobs/fictional")
                .count(),
            1
        );
    }
}

#[test]
fn new_chat_ids_use_uuid_v7() {
    assert_eq!(uuid::Uuid::parse_str(&id()).unwrap().get_version_num(), 7);
}

#[tokio::test]
async fn all_avatar_columns_are_declared_as_blobs() {
    let store = Store::in_memory().await.unwrap();
    for sql in [
        "select type from pragma_table_info('qq_users') where name = 'avatar'",
        "select type from pragma_table_info('qq_chats') where name = 'avatar'",
        "select type from pragma_table_info('wechat_users') where name = 'avatar'",
        "select type from pragma_table_info('wechat_chats') where name = 'avatar'",
    ] {
        let kind: String = sqlx::query_scalar(sql)
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert!(kind.eq_ignore_ascii_case("blob"), "avatar type is {kind}");
    }
}

#[tokio::test]
async fn avatar_bytes_round_trip_and_missing_avatars_do_not_erase_images() {
    let store = Store::in_memory().await.unwrap();
    let image = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut qq = qq();
    let mut wechat = wechat();
    qq.users[1].avatar = Some(image.clone());
    qq.chats[0].avatar = Some(image.clone());
    wechat.users[1].avatar = Some(image.clone());
    wechat.chats[0].avatar = Some(image.clone());
    // JSON uses byte arrays at the import boundary, SQLx must bind actual BLOB values.
    let qq: QqImport = serde_json::from_value(serde_json::to_value(qq).unwrap()).unwrap();
    let wechat: WeChatImport =
        serde_json::from_value(serde_json::to_value(wechat).unwrap()).unwrap();
    store.import_qq(&qq.clone()).await.unwrap();
    store.import_wechat(&wechat.clone()).await.unwrap();
    let mut qq = qq;
    let mut wechat = wechat;
    qq.users[1].avatar = None;
    qq.chats[0].avatar = None;
    wechat.users[1].avatar = None;
    wechat.chats[0].avatar = None;
    assert_eq!(store.import_qq(&qq).await.unwrap().inserted_messages, 0);
    assert_eq!(
        store
            .import_wechat(&wechat)
            .await
            .unwrap()
            .inserted_messages,
        0
    );
    for sql in [
        "select id, typeof(avatar), avatar from qq_users where uid = 'peer'",
        "select id, typeof(avatar), avatar from qq_chats",
        "select id, typeof(avatar), avatar from wechat_users where wxid = 'peer'",
        "select id, typeof(avatar), avatar from wechat_chats",
    ] {
        let (id, kind, bytes): (String, String, Vec<u8>) =
            sqlx::query_as(sql).fetch_one(&store.pool).await.unwrap();
        assert_eq!(kind, "blob");
        assert_eq!(bytes, image);
        assert_eq!(uuid::Uuid::parse_str(&id).unwrap().get_version_num(), 7);
    }
    store.close().await;
}

#[tokio::test]
async fn message_tables_use_native_composite_primary_keys() {
    let store = Store::in_memory().await.unwrap();
    for (table, native) in [("qq_messages", "msg_id"), ("wechat_messages", "server_id")] {
        let sql = format!("select name, pk from pragma_table_info('{table}')");
        let columns: Vec<(String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(sql.as_str()))
            .fetch_all(&store.pool)
            .await
            .unwrap();
        assert!(!columns.iter().any(|(name, _)| name == "id"));
        assert!(columns.contains(&("chat_id".into(), 1)));
        assert!(columns.contains(&(native.into(), 2)));
    }
}

#[tokio::test]
async fn same_native_ids_are_scoped_to_platform_and_conversation() {
    let store = Store::in_memory().await.unwrap();
    let mut qq = qq();
    let mut other = qq.chats[0].clone();
    other.key = "group:20002".into();
    other.group_id = Some("20002".into());
    qq.chats.push(other);
    let mut other_message = qq.messages[0].clone();
    other_message.chat_key = "group:20002".into();
    other_message.text = Some("second QQ conversation".into());
    qq.messages.push(other_message);
    assert_eq!(store.import_qq(&qq).await.unwrap().inserted_messages, 3);
    store.import_wechat(&wechat()).await.unwrap();
    let qq_chat: String = sqlx::query_scalar("select id from qq_chats where group_id = '20001'")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    let wx_chat: String = sqlx::query_scalar("select id from wechat_chats")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    // 不同平台的外键不可互借，原生消息 ID 相同也不会越界读取。
    let q = QqMessageKey {
        chat_id: qq_chat,
        msg_id: "1".into(),
    };
    let w = WeChatMessageKey {
        chat_id: wx_chat,
        server_id: "1".into(),
    };
    assert_eq!(
        store.get_qq_message(&q).await.unwrap().unwrap().text,
        Some("hello 0".into())
    );
    assert_eq!(
        store.get_wechat_message(&w).await.unwrap().unwrap().text,
        Some("hello wechat".into())
    );
    assert_eq!(store.get_qq_context(&q, 20, 20).await.unwrap().len(), 2);
    assert_eq!(store.get_wechat_context(&w, 20, 20).await.unwrap().len(), 1);
    assert_eq!(
        store.search_qq_messages("hello", 20).await.unwrap().len(),
        2
    );
    assert_eq!(
        store
            .search_wechat_messages("hello", 20)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        store
            .get_wechat_message(&WeChatMessageKey {
                chat_id: q.chat_id.clone(),
                server_id: "1".into()
            })
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(store.import_qq(&qq).await.unwrap().inserted_messages, 0);
}

#[tokio::test]
async fn identical_chat_and_native_ids_do_not_mix_platform_messages() {
    let store = Store::in_memory().await.unwrap();
    store.import_qq(&qq()).await.unwrap();
    store.import_wechat(&wechat()).await.unwrap();
    let chat_id: String = sqlx::query_scalar("select id from qq_chats")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    sqlx::query("insert into wechat_chats (id, owner_id, talker_id, kind) select ?, owner_id, 'isolated-peer', 'private' from wechat_chats limit 1")
        .bind(&chat_id).execute(&store.pool).await.unwrap();
    sqlx::query("insert into wechat_messages (chat_id, server_id, sender_id, timestamp, seq, msg_type, text, content_json) select ?, server_id, sender_id, timestamp, seq, msg_type, text, content_json from wechat_messages limit 1")
        .bind(&chat_id).execute(&store.pool).await.unwrap();
    let qq = QqMessageKey {
        chat_id: chat_id.clone(),
        msg_id: "1".into(),
    };
    let wechat = WeChatMessageKey {
        chat_id,
        server_id: "1".into(),
    };
    assert_eq!(
        store.get_qq_message(&qq).await.unwrap().unwrap().text,
        Some("hello 0".into())
    );
    assert_eq!(
        store
            .get_wechat_message(&wechat)
            .await
            .unwrap()
            .unwrap()
            .text,
        Some("hello wechat".into())
    );
    assert_eq!(store.get_qq_context(&qq, 10, 10).await.unwrap().len(), 2);
    assert_eq!(
        store
            .get_wechat_context(&wechat, 10, 10)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        store
            .get_qq_context(
                &QqMessageKey {
                    chat_id: qq.chat_id,
                    msg_id: "missing".into()
                },
                10,
                10
            )
            .await
            .unwrap()
            .is_empty()
    );
}
