//! 当前本地脚本工具链的 WeChat 适配器。
//!
//! scripts/prepare-chats.py 已把本机非标工具输出转为本平台规范化 JSON。
//! 当前适配器读取这个中间产物；未来其他工具格式应新增实现，不修改 common 或 Store，
//! 也不要把外部取密钥、路径探测或工具特有字段塞进这份稳定数据契约。

use crate::{ExtractError, WeChatExtractor};
use myrror_common::chat::WeChatImport;
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

/// 当前开发工具链生成的 wechat.json 的读取适配器，不负责持久化。
pub struct DevWeChatExtractor {
    path: PathBuf,
}

impl DevWeChatExtractor {
    /// 指定现有工具链的输出文件；构造时不读取文件或访问客户端。
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_owned(),
        }
    }
}

impl WeChatExtractor for DevWeChatExtractor {
    fn extract(&self) -> Result<WeChatImport, ExtractError> {
        let file = File::open(&self.path).map_err(ExtractError::Io)?;
        serde_json::from_reader(BufReader::new(file)).map_err(ExtractError::Json)
    }
}
