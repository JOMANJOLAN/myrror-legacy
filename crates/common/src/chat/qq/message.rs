//! QQ消息与组合键；与具体导出工具和数据库实现无关。

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// QQ 原生消息；发送者始终通过 UID 关联。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QqMessage {
    /// 所属会话在 chats 中的 key。
    pub chat_key: String,

    /// QQ 原生消息 ID，和会话一起构成幂等键。
    pub msg_id: String,

    /// 发送者 QQ UID；源记录无法确认作者时为空。
    pub sender_uid: Option<String>,

    /// 该条消息保留的发送者显示名快照。
    pub sender_name: Option<String>,

    /// 消息发送时间，Unix 秒；来源缺失时为空。
    pub timestamp: Option<i64>,

    /// QQ 消息顺序号，用于同一秒内排序。
    pub seq: Option<i64>,

    /// QQ NT 源库 40011 外层类型；当前解析器已知映射如下。
    ///
    /// | 值 | 私聊 | 群聊 |
    /// | --- | --- | --- |
    /// | 0 | 无效/删除 | 未确认 |
    /// | 1 | 特殊协议 | 空白/特殊 |
    /// | 2 | 普通文字/图片/表情/语音等 | 普通消息，可混排 |
    /// | 3 | 文件 | 群文件 |
    /// | 5 | 回复/名片/系统特殊消息 | 系统/灰字 |
    /// | 6 | 名片/分享 | 语音 |
    /// | 7 | 视频 | 视频 |
    /// | 8 | 旧转发 | 旧转发 |
    /// | 9 | 回应 | 回复 |
    /// | 10 | 音视频流记录 | 红包 |
    /// | 11 | 合并转发 | 合并转发 |
    /// | 17 | 状态/系统通知 | 原创表情 |
    /// | 19 | 通话通知 | 通话通知 |
    ///
    /// 并非统一或官方稳定媒体枚举；未知值保留原值，实际内容仍须解析内部段和子类型。
    pub msg_type: i64,

    /// 从消息内容提取的纯文本投影，用于检索和预览；纯图片等可为空，不代表完整消息。
    pub text: Option<String>,

    /// 解析后的结构化内容，含文字段、富媒体及文件引用；由外层类型、子类型和实际协议共同决定。
    pub content: Value,
}

/// QQ 消息的原生组合键；只在该平台内定位消息。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QqMessageKey {
    /// Myrror 中该平台会话的 UUID；不是消息 UUID。
    pub chat_id: String,

    /// 平台原生消息 ID，与 chat_id 共同确定一条消息。
    pub msg_id: String,
}
