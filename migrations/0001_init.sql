-- Myrror 的 SQLite 结构。
-- 同时被 import 的 rusqlite 写入与 store 的 sqlx 读取使用。

create table if not exists wechat_messages (
    talker_id      text    not null,
    server_id      integer not null,
    local_id       integer not null,
    msg_type       integer not null,
    sub_type       integer not null,
    is_sender      integer not null,
    timestamp      integer not null,
    str_content    text    not null,
    status         integer,
    remark         text,
    nick_name      text,
    sender         text,
    primary key (talker_id, server_id)
);
create index if not exists idx_wechat_messages_ts on wechat_messages(timestamp);

create table if not exists qq_chats (
    chat_key          text not null primary key,
    name              text not null,
    chat_type         text not null,
    self_uid          text,
    self_uin          text,
    self_name         text,
    peer_uid          text,
    peer_uin          text,
    avatar            text,
    participant_count integer
);

create table if not exists qq_messages (
    chat_key     text    not null,
    msg_id       text    not null,
    timestamp    integer not null,
    sender_uid   text    not null,
    sender_uin   text,
    sender_name  text    not null,
    message_type text    not null,
    content_json text    not null,
    raw_message  text,
    recalled     integer not null,
    system       integer not null,
    primary key (chat_key, msg_id),
    foreign key (chat_key) references qq_chats(chat_key)
);
create index if not exists idx_qq_messages_ts on qq_messages(timestamp);

create table if not exists conversations (
    id         text not null primary key,
    created_at integer not null,
    updated_at integer not null
);

create table if not exists conversation_events (
    id              text not null primary key,
    conversation_id text not null,
    event_json      text not null,
    created_at      integer not null
);
create index if not exists idx_conversation_events_conv
    on conversation_events(conversation_id, created_at);

create table if not exists executions (
    id              text not null primary key,
    conversation_id text not null,
    status          text not null,
    payload_json    text not null,
    created_at      integer not null,
    updated_at      integer not null
);

create table if not exists observations (
    id            text not null primary key,
    text          text not null,
    evidence_json text not null,
    status        text not null,
    created_at    integer not null,
    updated_at    integer not null
);

create table if not exists actions (
    id         text not null primary key,
    text       text not null,
    status     text not null,
    created_at integer not null,
    due_at     integer,
    result     text
);

create table if not exists profile_facts (
    id            text not null primary key,
    person_key    text not null,
    fact          text not null,
    evidence_json text not null,
    created_at    integer not null,
    updated_at    integer not null
);
create index if not exists idx_profile_facts_person
    on profile_facts(person_key);
