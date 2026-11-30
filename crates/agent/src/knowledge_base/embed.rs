//! embedding。
//!
//! 先只定义接口；用 API 还是本地模型留待决定。

use crate::error::AgentError;
use async_trait::async_trait;

/// 把文本转成向量。
#[async_trait]
pub trait Embedder: Send + Sync {
    /// 对一组文本做 embedding。
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, AgentError>;
}

/// embedding 模型配置。
#[derive(Debug, Clone)]
pub struct EmbedderConfig {
    /// 模型名。
    pub model: String,
    /// 向量维度。
    pub dimension: usize,
}
