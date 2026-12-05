//! QQ用户与联系人；与具体导出工具和数据库实现无关。

use serde::{Deserialize, Serialize};

/// QQ 用户资料，UID 负责关联，QQ 号用于展示。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QqUser {
    /// QQ NT 的用户 UID，是稳定的导入匹配键。
    pub uid: String,

    /// 人能识别的 QQ 号；未取得时为空。
    pub uin: Option<String>,

    /// 来源昵称，不以昵称确认身份。
    pub nickname: Option<String>,

    /// 头像图片的原始二进制内容；未取得时为空，JSON 导入时为字节数组。
    pub avatar: Option<Vec<u8>>,
}

/// 本人对一名联系人的备注。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QqContact {
    /// 联系人的 QQ UID，对应 users.uid。
    pub uid: String,

    /// 本人给该联系人的备注。
    pub remark: Option<String>,
}
