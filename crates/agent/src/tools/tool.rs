//! 工具 trait 与工具箱。
//!
//! 工具只暴露中性的 `name / description / parameters`，不直接依赖某个模型 SDK；
//! 由 `llm` 层负责转换成具体协议需要的格式。

use crate::{agent::ExecutionContext, error::AgentError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// 工具的对外描述。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSpec {
    /// 工具名。
    pub name: String,

    /// 描述。
    pub description: String,

    /// 参数的 JSON Schema。
    pub parameters: Value,
}

/// 一个可被模型调用的工具。
#[async_trait::async_trait]
pub trait Tool: Send + Sync {
    /// 工具名。
    fn name(&self) -> &str;

    /// 工具描述。
    fn description(&self) -> &str;

    /// 参数的 JSON Schema。
    fn parameters(&self) -> Value;

    /// 执行工具。
    async fn execute(
        &self,
        arguments: &Value,
        context: &ExecutionContext,
    ) -> Result<String, AgentError>;

    /// 是否需要人工确认。
    fn requires_confirmation(&self) -> bool {
        false
    }

    /// 给用户看的确认文案。
    fn confirmation_message(&self, arguments: &Value) -> String {
        format!(
            "tool {} will run with arguments: {}. continue?",
            self.name(),
            arguments
        )
    }

    /// 对外描述。
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: self.name().into(),
            description: self.description().into(),
            parameters: self.parameters(),
        }
    }
}

/// 工具集合：工具名 → 实现。
pub type ToolBox = HashMap<String, Box<dyn Tool>>;

/// 把一组工具组装成工具箱；工具名重复会返回错误。
pub fn into_toolbox(tools: Vec<Box<dyn Tool>>) -> Result<ToolBox, AgentError> {
    let mut toolbox = ToolBox::new();

    for tool in tools {
        use std::collections::hash_map::Entry;

        match toolbox.entry(tool.name().into()) {
            Entry::Occupied(o) => {
                return Err(AgentError::Tool(format!(
                    "duplicate tool name: {}",
                    o.key()
                )));
            }
            Entry::Vacant(v) => {
                v.insert(tool);
            }
        }
    }

    Ok(toolbox)
}
