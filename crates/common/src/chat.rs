//! QQ 与微信的导入数据。平台身份和消息原生 ID 用字符串保存，时间使用 Unix 秒。
//!
//! 两个平台分别定义字段并分别落库。输入仅描述要导入的资料，不包含格式版本、
//! 导入批次或解析器版本；私聊和群聊共享各平台的消息表。

use serde::{Deserialize, Serialize};

pub mod qq;
pub mod wechat;

pub use qq::*;
pub use wechat::*;

/// 会话类型，和平台原生的私聊/群聊含义一致。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatKind {
    /// 本人与一个用户的私聊。
    Private,

    /// 多个用户参与的群聊。
    Group,
}

impl ChatKind {
    /// 数据库使用的小写类型名称。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Group => "group",
        }
    }
}
