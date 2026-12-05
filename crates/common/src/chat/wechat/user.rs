//! 微信用户与联系人；与具体导出工具和数据库实现无关。

use serde::{Deserialize, Serialize};

/// 微信用户资料，区分源库身份和展示微信号。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeChatUser {
    /// 源库 username / wxid，用于稳定关联和重复导入匹配。
    pub wxid: String,

    /// 人能识别的微信号，来源为 alias；未取得时为空。
    pub wechat_id: Option<String>,

    /// 来源昵称。
    pub nickname: Option<String>,

    /// 头像图片的原始二进制内容；未取得时为空，JSON 导入时为字节数组。
    pub avatar: Option<Vec<u8>>,
}

/// 本人对一名微信联系人的备注。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeChatContact {
    /// 联系人的源库 wxid，对应 users.wxid。
    pub wxid: String,

    /// 本人给该联系人的备注。
    pub remark: Option<String>,
}
