//! embedding。
//!
//! 定义文本批量嵌入接口与模型名称、维度配置，供检索层独立于具体推理后端使用。
//! TODO(embedding-backend，待讨论)：选择 API 或本地实现，并确定配置保存、维度校验及
//! 模型变更时的索引重建方式；当前不提供默认嵌入模型或实际向量生成。

use crate::error::AgentError;

/// 把文本转成向量。
#[async_trait::async_trait]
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
