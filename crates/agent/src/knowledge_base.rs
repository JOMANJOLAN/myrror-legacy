//! 检索：分块、embedding、向量搜索。

pub mod chunk;
pub mod embed;
pub mod search;

pub use chunk::{Chunk, ChunkSource};
pub use embed::{Embedder, EmbedderConfig};
pub use search::{SearchHit, VectorIndex, cosine_similarity};
