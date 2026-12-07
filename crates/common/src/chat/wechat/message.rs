//! 微信消息与组合键；与具体导出工具和数据库实现无关。

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 微信原生消息；群聊与私聊均记录实际作者。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeChatMessage {
    /// 所属会话的源库标识，对应 chats.talker_id。
    pub talker_id: String,

    /// 微信原生消息 ID，和会话一起构成幂等键。
    pub server_id: String,

    /// 实际发送者 wxid；来源无法确认时为空。
    pub sender_wxid: Option<String>,

    /// 该条消息中的发送者显示名快照。
    pub sender_name: Option<String>,

    /// 消息发送时间，Unix 秒；来源缺失时为空。
    pub timestamp: Option<i64>,

    /// 源库排序号，用于同一秒内排序。
    pub seq: Option<i64>,

    /// 微信原生 local_type，保留完整复合类型值。
    ///
    /// | 基础类型 | 含义 |
    /// | --- | --- |
    /// | 1 | 文本 |
    /// | 3 | 图片 |
    /// | 34 | 语音 |
    /// | 37 | 好友请求 |
    /// | 42 | 名片 |
    /// | 43 | 视频 |
    /// | 47 | 表情 |
    /// | 48 | 位置 |
    /// | 49 | 应用消息，须继续解析子类型 |
    /// | 50 | 音视频通话 |
    /// | 51 | 状态 |
    /// | 62 | 短视频 |
    /// | 66 | 连线 |
    /// | 10000 / 10002 | 系统消息 |
    /// | 11000 / 11001 / 11002 | 当前读取器识别的表情 / 引用 / 文件 |
    ///
    /// 4.x 可用 `(子类型 << 32) | 基础类型` 编码，不截断高位。基础类型 49 的已知子类型：
    ///
    /// | 子类型 | 含义 |
    /// | --- | --- |
    /// | 5 | 链接 |
    /// | 6 | 文件 |
    /// | 19 | 合并转发 |
    /// | 33 / 36 | 小程序 |
    /// | 57 | 引用 |
    /// | 2000 | 转账 |
    /// | 2001 / 2003 | 红包 |
    ///
    /// 未知类型仍保留；实际内容由内部 XML/协议决定。
    pub msg_type: i64,

    /// 从消息内容提取的纯文本投影，用于检索和预览；纯图片等可为空，不代表完整消息。
    pub text: Option<String>,

    /// 解析后的结构化内容，含文字段、富媒体及文件引用；由 local_type、子类型和实际 XML/协议共同决定。
    pub content: Value,
}

/// 微信 消息的原生组合键；只在该平台内定位消息。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WeChatMessageKey {
    /// Myrror 中该平台会话的 UUID；不是消息 UUID。
    pub chat_id: String,

    /// 平台原生消息 ID，与 chat_id 共同确定一条消息。
    pub server_id: String,
}
