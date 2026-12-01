//! Myrror 的内置工具：检索、上下文、观察、人物档案。

use crate::{error::AgentError, tools::tool::Tool};
use myrror_store::Store;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::Arc;

pub mod get_context;
pub mod list_observations;
pub mod list_profile_facts;
pub mod save_observation;
pub mod save_profile_fact;
pub mod search_messages;

pub use get_context::GetContextTool;
pub use list_observations::ListObservationsTool;
pub use list_profile_facts::ListProfileFactsTool;
pub use save_observation::SaveObservationTool;
pub use save_profile_fact::SaveProfileFactTool;
pub use search_messages::SearchMessagesTool;

fn parse_args<T>(arguments: &Value) -> Result<T, AgentError>
where
    T: DeserializeOwned,
{
    serde_json::from_value::<T>(arguments.clone()).map_err(|err| AgentError::Tool(err.to_string()))
}

/// 当前可用的内置工具。
pub fn builtin_tools(store: Arc<Store>) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(SearchMessagesTool::new(Arc::clone(&store))),
        Box::new(GetContextTool::new(Arc::clone(&store))),
        Box::new(SaveObservationTool::new(Arc::clone(&store))),
        Box::new(ListObservationsTool::new(Arc::clone(&store))),
        Box::new(SaveProfileFactTool::new(Arc::clone(&store))),
        Box::new(ListProfileFactsTool::new(store)),
    ]
}
