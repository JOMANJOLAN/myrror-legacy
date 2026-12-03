//! 内置工具：统一只读查询、环境快照与需要确认的业务写入。

use crate::{error::AgentError, tools::tool::Tool};
use myrror_store::Store;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::Arc;

pub mod get_environment;
pub mod query_database;
pub mod save_observation;
pub mod save_profile_fact;

pub use get_environment::GetEnvironmentTool;
pub use query_database::QueryDatabaseTool;
pub use save_observation::SaveObservationTool;
pub use save_profile_fact::SaveProfileFactTool;

fn parse_args<T>(arguments: &Value) -> Result<T, AgentError>
where
    T: DeserializeOwned,
{
    serde_json::from_value::<T>(arguments.clone()).map_err(|err| AgentError::Tool(err.to_string()))
}

/// 当前可用工具；只读数据访问统一经 query_database。
pub fn builtin_tools(store: Arc<Store>) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(QueryDatabaseTool::new(Arc::clone(&store))),
        Box::new(GetEnvironmentTool::new()),
        Box::new(SaveObservationTool::new(Arc::clone(&store))),
        Box::new(SaveProfileFactTool::new(store)),
    ]
}
