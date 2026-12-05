//! 向量检索。
//!
//! 使用 Embedder 产生的向量，不绑定具体嵌入模型或外部向量数据库。
//! add 保留同步写入接口；search 统一检查维度和有限数值后按余弦相似度排序。

use super::chunk::Chunk;
use crate::error::{AgentError, RetrievalError};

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
    pub fn add(&mut self, chunk: Chunk, embedding: Vec<f32>) {
        self.entries.push((chunk, embedding));
    }

    /// 按查询向量检索。维度不一致或包含 NaN / infinity 时返回错误。
    /// 相同分数保留插入顺序；零向量的相似度定义为 0。
    pub async fn search(&self, query: &[f32], top_k: usize) -> Result<Vec<SearchHit>, AgentError> {
        if query.is_empty() || query.iter().any(|value| !value.is_finite()) {
            return Err(AgentError::Retrieval(RetrievalError::InvalidQueryVector));
        }

        if self.entries.iter().any(|(_, vector)| {
            vector.len() != query.len() || vector.iter().any(|value| !value.is_finite())
        }) {
            return Err(AgentError::Retrieval(RetrievalError::IncompatibleIndex));
        }

        if top_k == 0 {
            return Ok(Vec::new());
        }

        let mut ranked = self
            .entries
            .iter()
            .map(|(chunk, vector)| (chunk, cosine_similarity(query, vector)))
            .collect::<Vec<_>>();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

        Ok(ranked
            .into_iter()
            .take(top_k)
            .map(|(chunk, score)| SearchHit {
                chunk: chunk.clone(),
                score,
            })
            .collect())
    }
}

/// 余弦相似度。空向量、不同维度和非有限数值返回 0。
/// 用 f64 累加，避免有限 f32 数值在乘法时溢出。
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() || a.iter().chain(b).any(|value| !value.is_finite()) {
        return 0.0;
    }

    let dot: f64 = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| f64::from(x) * f64::from(y))
        .sum();

    let norm_a = a.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>().sqrt();
    let norm_b = b.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        (dot / (norm_a * norm_b)).clamp(-1.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn ranks_matches_and_limits_results() {
        let mut index = VectorIndex::new();
        index.add(Chunk::new("opposite", "a"), vec![-1.0, 0.0]);
        index.add(Chunk::new("orthogonal", "b"), vec![0.0, 1.0]);
        index.add(Chunk::new("same", "c"), vec![1.0, 0.0]);

        assert_eq!(index.len(), 3);

        let hits = index.search(&[2.0, 0.0], 2).await.unwrap();
        assert_eq!(
            hits.iter()
                .map(|hit| hit.chunk.id.as_str())
                .collect::<Vec<_>>(),
            ["same", "orthogonal"]
        );
        assert!((hits[0].score - 1.0).abs() < 1e-6);
        assert!(index.search(&[1.0, 0.0], 0).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn rejects_incompatible_or_non_finite_vectors() {
        let mut index = VectorIndex::new();
        index.add(Chunk::new("one", "text"), vec![1.0, 0.0]);

        assert!(matches!(
            index.search(&[1.0], 1).await,
            Err(AgentError::Retrieval(RetrievalError::IncompatibleIndex))
        ));
        assert!(index.search(&[f32::NAN, 0.0], 1).await.is_err());
        assert!(matches!(
            index.search(&[], 1).await,
            Err(AgentError::Retrieval(RetrievalError::InvalidQueryVector))
        ));

        index.add(Chunk::new("bad", "text"), vec![f32::INFINITY, 0.0]);
        assert!(index.search(&[1.0, 0.0], 2).await.is_err());
    }

    #[tokio::test]
    async fn preserves_ties_and_handles_zero_vectors() {
        let mut index = VectorIndex::new();
        assert!(index.search(&[1.0], 2).await.unwrap().is_empty());

        index.add(Chunk::new("first", "a"), vec![0.0]);
        index.add(Chunk::new("second", "b"), vec![0.0]);

        let hits = index.search(&[0.0], 2).await.unwrap();

        assert_eq!(hits[0].chunk.id, "first");
        assert_eq!(hits[1].chunk.id, "second");
        assert_eq!(hits[0].score, 0.0);
        assert!((cosine_similarity(&[f32::MAX], &[f32::MAX]) - 1.0).abs() < 1e-6);
    }
}
