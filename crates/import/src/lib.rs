//! 外部聊天工具到 Myrror 规范化资料的适配边界。
//!
//! QQ、微信的导出/解密工具随版本与主机环境变化，工具格式不应渗入 common 或 Store。
//! 为每种来源实现对应平台的 Extractor，将其输出转换为 common 的 QqImport / WeChatImport；
//! 未来换工具只更换适配器，持久化接口和上层业务无需跟着变化。
//!
//! 本 crate 不拥有 Store、不执行 SQL 写入，也不负责消息去重；调用方在提取成功后
//! 显式交给 Store。dev 是当前本地脚本工具链的适配器，不是永久的唯一来源，
//! 也不是仅在 debug 编译时可用。密钥获取、客户端操作和解密仍由现有外部流程完成。

pub mod error;
pub mod extract;

pub use error::ExtractError;
pub use extract::{
    QqExtractor, WeChatExtractor,
    dev::{DevQqExtractor, DevWeChatExtractor},
};
