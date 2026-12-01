//! 微信聊天消息模型。
//!
//! 由 `extract` 阶段的 `DevWeChatExtractor` 从解密后的 `db_storage` 读取，再写入
//! `store::Store`。**只接受有平台消息 ID 的消息**：`server_id` 必需且非 0，没有它的
//! 消息会被跳过。
//!
//! 消费者注意：`talker_id` 不是稳定标识——同一联系人在不同备份版本中可能对应不同的
//! wxid，不要拿它当跨版本主键。去重键固定为 `(talker_id, server_id)`。

use serde::{Deserialize, Serialize};

/// 单条微信聊天消息。
///
/// 文本消息的正文在 `str_content`；图片、语音、链接等非文本消息的 `str_content` 是携带
/// 元数据的 XML，并不是可读文本。`sender` 只在群消息中有值，私聊为 `None`。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WeChatMessage {
    /// 本地消息 id。
    pub local_id: u64,

    /// 平台消息 ID（数据库的 `server_id`），**必需且非 0**。
    ///
    /// 去重键是 `(talker_id, server_id)`；没有它的消息不会进入模型。
    pub server_id: u64,

    /// 对方/群的 wxid（对应 `TalkerId`，跨备份版本不稳定）。
    pub talker_id: String,

    /// 消息类型码（对应 `Type`，与 `sub_type` 合起来才是完整类型）。
    pub msg_type: u32,

    /// 消息子类型码（对应 `SubType`）。
    pub sub_type: u32,

    /// 是否由「我」发送（CSV 的 `0`/`1` 在导入时转为 `bool`）。
    pub is_sender: bool,

    /// 发送时间，unix 秒（对应 `CreateTime`；`StrTime` 只是冗余的格式化表示，不保留）。
    pub timestamp: i64,

    /// 文本正文或非文本消息的元数据 XML。
    pub str_content: String,

    /// 状态码，导出时常为空。
    pub status: Option<u64>,

    /// 备注名。
    pub remark: Option<String>,

    /// 昵称。
    pub nick_name: Option<String>,

    /// 群消息中真正发送者的 wxid，私聊为 `None`。
    pub sender: Option<String>,
}
