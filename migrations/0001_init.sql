-- Myrror 初始化结构：Agent 业务资料与严格分开的 QQ、微信聊天资料。

create table conversations (
    id         text not null primary key, -- 该业务记录的内部 UUID。
    created_at integer not null, -- 创建时间，Unix 秒。
    updated_at integer not null  -- 最近修改时间，Unix 秒。
);

create table conversation_events (
    id              text not null primary key, -- 该业务记录的内部 UUID。
    conversation_id text not null,   -- 所属 Agent 对话的 UUID，不是 QQ 或微信会话。
    event_json      text not null,   -- 序列化的 Agent 对话事件。
    created_at      integer not null -- 创建时间，Unix 秒。
);

create index idx_conversation_events_conv on conversation_events(conversation_id, created_at);

create table executions (
    id              text not null primary key, -- 该业务记录的内部 UUID。
    conversation_id text not null, -- 所属 Agent 对话的 UUID，不是 QQ 或微信会话。
    status          text not null, -- 该记录的业务状态。
    payload_json    text not null, -- 可恢复执行所需的序列化数据。
    created_at      integer not null, -- 创建时间，Unix 秒。
    updated_at      integer not null  -- 最近修改时间，Unix 秒。
);

create table observations (
    id            text not null primary key, -- 该业务记录的内部 UUID。
    text          text not null, -- 用户记录或观察、行动的文本。
    qq_evidence_json text not null, -- QQ 证据数组，每项为 chat_id + msg_id。
    wechat_evidence_json text not null, -- 微信证据数组，每项为 chat_id + server_id。
    status        text not null, -- 该记录的业务状态。
    created_at    integer not null, -- 创建时间，Unix 秒。
    updated_at    integer not null  -- 最近修改时间，Unix 秒。
);

create table actions (
    id         text not null primary key, -- 该业务记录的内部 UUID。
    text       text not null,    -- 用户记录或观察、行动的文本。
    status     text not null,    -- 该记录的业务状态。
    created_at integer not null, -- 创建时间，Unix 秒。
    due_at     integer, -- 计划完成时间，Unix 秒；未设置时为空。
    result     text     -- 行动完成结果；尚未填写时为空。
);

create table profile_facts (
    id            text not null primary key, -- 该业务记录的内部 UUID。
    person_key    text not null, -- 现实人物档案的标识，与聊天平台用户 ID 分开。
    fact          text not null, -- 关于该人物的事实或观察。
    qq_evidence_json text not null, -- QQ 证据数组，每项为 chat_id + msg_id。
    wechat_evidence_json text not null, -- 微信证据数组，每项为 chat_id + server_id。
    created_at    integer not null, -- 创建时间，Unix 秒。
    updated_at    integer not null  -- 最近修改时间，Unix 秒。
);

create index idx_profile_facts_person on profile_facts(person_key);

-- QQ 平台用户，包含本人、好友和群聊发送者。
create table qq_users (
    id text primary key not null, -- Myrror 用户 UUID；重导时复用。
    uid text not null unique,     -- QQ NT 的用户 UID；源库没有 QQ 号时仍可凭它确认身份。
    uin text unique,              -- 人能识别的 QQ 号，按字符串保存；未取得时为空。
    nickname text,                -- 来源中的昵称。
    avatar blob                   -- 头像图片原始二进制内容；未取得时为空。
);

-- 好友备注属于“我对这个人”的记录，避免不同源账号的备注互相覆盖。
create table qq_contacts (
    owner_id text not null references qq_users(id), -- 本人对应的用户 UUID。
    user_id text not null references qq_users(id),  -- 联系人对应的用户 UUID。
    remark text,                                    -- 本人给该联系人的备注。
    primary key (owner_id, user_id)
);

-- QQ 私聊和群聊会话；两种原生 ID 分列，含义直接可见。
create table qq_chats (
    id text primary key not null,                   -- Myrror 会话 UUID。
    owner_id text not null references qq_users(id), -- 资料所属的本人用户 UUID。
    kind text not null,                             -- private 或 group。
    peer_uid text,                                  -- 私聊对象的 QQ UID；群聊为空。
    group_id text,                                  -- QQ 群号；私聊为空。
    name text,                                      -- 会话展示名或群名。
    avatar blob,                                    -- 会话头像图片原始二进制内容；未取得时为空。
    unique (owner_id, peer_uid),
    unique (owner_id, group_id)
);

-- 群内身份与全局用户资料分离：同一人在不同群可以有不同群名片。
create table qq_members (
    chat_id text not null references qq_chats(id),  -- 所属群聊 UUID。
    user_id text not null references qq_users(id),  -- 群成员用户 UUID。
    card text,                                      -- 该用户在这个群中的群名片。
    primary key (chat_id, user_id)
);

-- QQ 消息；私聊双方和群聊成员均由 sender_id 明确指出作者。
create table qq_messages (
    chat_id text not null references qq_chats(id),  -- 消息所属会话 UUID。
    msg_id text not null,                           -- QQ 原生消息 ID，幂等键的一部分。
    sender_id text references qq_users(id),         -- 发送者用户 UUID；来源无法确认时为空。
    sender_name text,                               -- 该消息原有的发送者显示名快照。
    timestamp integer,                              -- Unix 秒；来源缺失时间时为空。
    seq integer,                                    -- 平台顺序号，用于同一秒内稳定排序。
    -- QQ NT 源库 40011 外层类型，以下为当前解析器已知映射，并非统一的媒体枚举。
    -- 私聊：0 无效/删除，1 特殊协议，2 普通消息（文字/图片/表情/语音等），
    -- 3 文件，5 回复/名片/系统特殊消息，6 名片/分享，7 视频，8 旧转发，
    -- 9 回应，10 音视频流记录，11 合并转发，17 状态/系统通知，19 通话通知。
    -- 群聊：1 空白/特殊，2 普通消息（可混排），3 群文件，5 系统/灰字，
    -- 6 语音，7 视频，8 旧转发，9 回复，10 红包，11 合并转发，17 原创表情，19 通话通知。
    -- 其他或尚未确认的类型保留原值；具体内容仍需解析内部段和子类型。
    msg_type integer not null,                      -- 保留原生外层类型，群聊与私聊映射不同。
    text text,                                      -- 提取的纯文本投影，用于检索/预览；纯图片等可为空。
    content_json text not null,                     -- 解析后的文字段、富媒体和文件引用；由外层类型、子类型及实际协议共同决定。
    primary key (chat_id, msg_id)
);

create index qq_messages_chat_time on qq_messages(chat_id, timestamp);

-- 微信平台用户：wxid 用于稳定关联，wechat_id 用于展示微信号。
create table wechat_users (
    id text primary key not null, -- Myrror 用户 UUID；重导时复用。
    wxid text not null unique,    -- 源库 username / wxid，作为稳定的平台身份。
    wechat_id text,               -- 人能识别的微信号，取源库 alias；取不到时为空。
    nickname text,                -- 来源中的昵称。
    avatar blob                   -- 头像图片原始二进制内容；未取得时为空。
);

-- 微信好友备注同样按资料所属的本人区分。
create table wechat_contacts (
    owner_id text not null references wechat_users(id), -- 本人用户 UUID。
    user_id text not null references wechat_users(id),  -- 联系人用户 UUID。
    remark text,                                        -- 本人给该联系人的备注。
    primary key (owner_id, user_id)
);

-- 微信的 talker_id 本身就是私聊对象 username 或群 username。
create table wechat_chats (
    id text primary key not null,                        -- Myrror 会话 UUID。
    owner_id text not null references wechat_users(id),  -- 资料所属的本人用户 UUID。
    talker_id text not null,                             -- 私聊对象 wxid 或以 @chatroom 结尾的群 ID。
    kind text not null,                                  -- private 或 group。
    name text,                                           -- 会话展示名或群名。
    avatar blob,                                         -- 会话头像图片原始二进制内容；未取得时为空。
    unique (owner_id, talker_id)
);

-- 微信群成员与群内显示名。
create table wechat_members (
    chat_id text not null references wechat_chats(id),  -- 所属群聊 UUID。
    user_id text not null references wechat_users(id),  -- 群成员用户 UUID。
    display_name text,                                  -- 该群中的群昵称；无法提取时为空。
    primary key (chat_id, user_id)
);

-- 微信消息独立存放，使用 server_id 去重。
create table wechat_messages (
    chat_id text not null references wechat_chats(id),  -- 消息所属会话 UUID。
    server_id text not null,                            -- 微信原生 server_id，按字符串保存。
    sender_id text references wechat_users(id),         -- 作者用户 UUID，不把会话对象当成所有消息的作者。
    sender_name text,                                   -- 该消息原有的发送者显示名快照。
    timestamp integer,                                  -- Unix 秒；来源缺失时间时为空。
    seq integer,                                        -- 平台顺序号，用于同一秒内稳定排序。
    -- 微信原生 local_type；基础类型：1 文本，3 图片，34 语音，37 好友请求，
    -- 42 名片，43 视频，47 表情，48 位置，49 应用消息，50 音视频通话，
    -- 51 状态，62 短视频，66 连线，10000/10002 系统消息；
    -- 当前读取器还识别 11000 表情、11001 引用、11002 文件。
    -- 4.x 可使用 (子类型 << 32) | 基础类型，保存完整原值，不截断为基础类型。
    -- 基础类型 49 的子类型：5 链接，6 文件，19 合并转发，33/36 小程序，
    -- 57 引用，2000 转账，2001/2003 红包；未知值仍保留，由内部 XML/协议决定内容。
    msg_type integer not null,                          -- 原始 local_type，含复合类型的高位子类型。
    text text,                                          -- 提取的纯文本投影，用于检索/预览；纯图片等可为空。
    content_json text not null,                         -- 解析后的文字段、富媒体和文件引用；由外层类型、子类型及实际协议共同决定。
    primary key (chat_id, server_id)
);

create index wechat_messages_chat_time on wechat_messages(chat_id, timestamp);
