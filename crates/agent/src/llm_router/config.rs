//! 模型配置。
//!
//! 兼容现有 `my-ai-agent` 的 `config/models.json` 格式：一个数组，每项描述一个
//! provider，包含多个模型 id、base URL、API key 与 extra body。也兼容
//! `{ "models": { id: {...} } }` 的映射形式。

use crate::error::AgentError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, path::Path};

/// 模型协议。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    /// OpenAI 风格的 Chat Completions。
    #[default]
    ChatCompletions,
}

/// 一个模型 id 对应的配置。
#[derive(Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    /// 实际模型 id。
    pub model: String,

    /// 协议。
    #[serde(default)]
    pub protocol: Protocol,

    /// 自定义 base URL。
    #[serde(default)]
    pub base_url: Option<String>,

    /// 直接的 API key（本地配置，文件不应提交）。
    #[serde(default)]
    pub api_key: Option<String>,

    /// 保存 API key 的环境变量名；优先于 `api_key`。
    #[serde(default)]
    pub api_key_env: Option<String>,

    /// 额外请求字段；按操作名存放，例如 `Agent::run`。
    #[serde(default)]
    pub extra_body: Option<Value>,

    /// 是否使用流式；`None` 视为 `false`（验证阶段默认非流式），显式设 `true` 才启用。
    #[serde(default)]
    pub stream: Option<bool>,
}

/// 配置文件中的一个 provider 条目。
#[derive(Deserialize)]
struct ProviderEntry {
    models: Vec<String>,

    #[serde(default)]
    protocol: Protocol,

    #[serde(default)]
    base_url: Option<String>,

    #[serde(default)]
    api_key: Option<String>,

    #[serde(default)]
    api_key_env: Option<String>,

    #[serde(default)]
    extra_body: Option<Value>,

    #[serde(default)]
    stream: Option<bool>,
}

/// 模型注册表：模型 id → 配置。
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct ModelRegistry {
    /// 全部模型配置。
    #[serde(default)]
    pub models: HashMap<String, ModelConfig>,
}

impl ModelRegistry {
    /// 从 JSON 文件读取。
    ///
    /// 支持两种外形：
    ///
    /// - provider 数组：`[{ "models": ["a","b"], "base_url": ..., "api_key": ... }]`；
    /// - 映射：`{ "models": { "a": { ... } } }` 或直接 `{ "a": { ... } }`。
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, AgentError> {
        let text = std::fs::read_to_string(path).map_err(AgentError::Io)?;
        let value = serde_json::from_str(&text).map_err(AgentError::Json)?;

        let models = match value {
            Value::Array(items) => {
                let entries = serde_json::from_value::<Vec<ProviderEntry>>(Value::Array(items))
                    .map_err(AgentError::Json)?;

                let mut models = HashMap::new();

                for entry in entries {
                    for id in entry.models {
                        models.insert(
                            id.clone(),
                            ModelConfig {
                                model: id,
                                protocol: entry.protocol,
                                base_url: entry.base_url.clone(),
                                api_key: entry.api_key.clone(),
                                api_key_env: entry.api_key_env.clone(),
                                extra_body: entry.extra_body.clone(),
                                stream: entry.stream,
                            },
                        );
                    }
                }
                models
            }
            Value::Object(mut object) => {
                let mapping = match object.remove("models") {
                    Some(Value::Object(mapping)) => mapping,
                    Some(_) => {
                        return Err(AgentError::Config(
                            "models field must be a model mapping".into(),
                        ));
                    }
                    None => object,
                };
                serde_json::from_value(Value::Object(mapping)).map_err(AgentError::Json)?
            }
            _ => {
                return Err(AgentError::Config(
                    "model config must be an array or object".into(),
                ));
            }
        };

        Ok(Self { models })
    }

    /// 按模型 id 查找配置。
    pub fn get(&self, id: &str) -> Option<&ModelConfig> {
        self.models.get(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_temp(name: &str, content: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("myrror-{name}-{}.json", std::process::id()));
        std::fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn reads_provider_array() {
        let path = write_temp(
            "models-array",
            r#"[
                {
                    "models": ["m1", "m2"],
                    "base_url": "https://example.test",
                    "api_key": "k",
                    "extra_body": { "thinking": { "type": "disabled" } }
                }
            ]"#,
        );

        let registry = ModelRegistry::from_file(&path).unwrap();
        let m1 = registry.get("m1").unwrap();

        assert_eq!(m1.model, "m1");
        assert_eq!(m1.base_url.as_deref(), Some("https://example.test"));
        assert_eq!(m1.api_key.as_deref(), Some("k"));
        assert!(registry.get("m2").is_some());

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn reads_model_mapping() {
        let path = write_temp(
            "models-map",
            r#"{"models":{"m":{"model":"gpt-test","protocol":"chat_completions"}}}"#,
        );

        let registry = ModelRegistry::from_file(&path).unwrap();
        assert_eq!(registry.get("m").unwrap().model, "gpt-test");

        let _ = std::fs::remove_file(&path);
    }
}
