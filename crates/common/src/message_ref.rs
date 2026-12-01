//! 指向一条原始消息的稳定引用。

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 跨层使用的消息引用。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum MessageRef {
    /// 微信：会话 + 平台消息 ID。
    WeChat {
        /// 会话 wxid / `@chatroom`。
        talker_id: String,
        /// 平台消息 ID。
        server_id: u64,
    },
    /// QQ：会话 + 平台消息 ID。
    Qq {
        /// 会话键。
        chat_key: String,
        /// 平台消息 ID。
        msg_id: String,
    },
}
