//! QQ 与微信分别落库；各自提供导入与读取入口，共同部分只复用事务、计数和文件内容处理。

use crate::{Store, StoreError};
use myrror_common::chat::{QqImport, WeChatImport};
use serde::Serialize;
use sqlx::{Sqlite, Transaction};
use std::collections::HashMap;

#[cfg(test)]
mod tests;

pub mod qq;
pub mod wechat;

/// 本次导入的统计，不记录批次或格式版本。
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct ImportStats {
    /// 此前不存在、这次实际新增的消息数量。
    pub inserted_messages: usize,
    /// 本次输入的用户数量。
    pub users: usize,
    /// 本次输入的会话数量。
    pub chats: usize,
}

type ImportTransaction<'a> = Transaction<'a, Sqlite>;
type IdMap = HashMap<String, String>;

fn id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// 将来源标识转成该平台表中已取得的 UUID；缺失关联时回滚，不猜测作者或会话。
fn resolve<'a>(ids: &'a IdMap, key: &str) -> Result<&'a str, StoreError> {
    ids.get(key).map(String::as_str).ok_or_else(|| {
        StoreError::Data("chat import refers to a missing user or conversation".into())
    })
}

/// 新采集内容更新文字和协议字段；客户端缓存消失时，保留已经保存的本地媒体引用。
fn message_content(
    incoming: &serde_json::Value,
    stored: Option<&str>,
) -> Result<String, StoreError> {
    use serde_json::Value;

    let mut content = incoming.clone();

    if let (Some(stored), Some(fields)) = (stored, content.as_object_mut()) {
        let previous: Value = serde_json::from_str(stored).map_err(StoreError::Json)?;

        if let Some(previous_media) = previous.get("media").and_then(Value::as_array) {
            let media = fields
                .entry("media")
                .or_insert_with(|| Value::Array(Vec::new()));

            if let Some(media) = media.as_array_mut() {
                for reference in previous_media {
                    let Some(path) = reference.get("path").and_then(Value::as_str) else {
                        continue;
                    };

                    let already_present = media
                        .iter()
                        .any(|item| item.get("path").and_then(Value::as_str) == Some(path));

                    if !already_present {
                        media.push(reference.clone());
                    }
                }
            }
        }
    }

    serde_json::to_string(&content).map_err(StoreError::Json)
}

impl Store {
    /// 只将 QQ 资料写入 qq_* 表；整份输入在一个事务中完成。
    pub async fn import_qq(&self, input: &QqImport) -> Result<ImportStats, StoreError> {
        qq::import(self, input).await
    }

    /// 只将微信资料写入 wechat_* 表；整份输入在一个事务中完成。
    pub async fn import_wechat(&self, input: &WeChatImport) -> Result<ImportStats, StoreError> {
        wechat::import(self, input).await
    }
}
