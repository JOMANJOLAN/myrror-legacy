//! Agent 配置。

use std::path::PathBuf;

/// 创建 Agent 时的基础配置。
#[derive(Debug, Clone)]
pub struct AgentConfig {
    /// 模型 id，对应 `llm_router` 里的配置。
    pub model: String,

    /// 模型配置文件路径。
    pub models_file: PathBuf,

    /// 单次执行的最大步数。
    pub max_steps: u32,

    /// 系统提示词。
    pub instructions: Option<String>,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            model: "default".to_owned(),
            models_file: PathBuf::from("config/models.json"),
            max_steps: 10,
            instructions: None,
        }
    }
}
