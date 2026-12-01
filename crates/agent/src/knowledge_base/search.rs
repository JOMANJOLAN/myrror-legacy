//! 向量检索。

use super::chunk::Chunk;
use crate::error::AgentError;

/// 一条检索结果。
#[derive(Debug, Clone)]
pub struct SearchHit {
    /// 命中的文本块。
    pub chunk: Chunk,

    /// 相似度。
    pub score: f32,
}

/// 内存向量索引。
#[derive(Debug, Default)]
pub struct VectorIndex {
    entries: Vec<(Chunk, Vec<f32>)>,
}

impl VectorIndex {
    /// 创建空索引。
    pub fn new() -> Self {
        Self::default()
    }

    /// 已索引的块数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 加入一个块及其向量。
    pub fn add(&mut self, _chunk: Chunk, _embedding: Vec<f32>) {
        todo!("VectorIndex::add is not implemented")
    }

    /// 按查询向量检索。
    pub async fn search(
        &self,
        _query: &[f32],
        _top_k: usize,
    ) -> Result<Vec<SearchHit>, AgentError> {
        todo!("VectorIndex::search is not implemented")
    }
}

/// 余弦相似度。
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();

    let norm_a = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot / (norm_a * norm_b)
    }
}
