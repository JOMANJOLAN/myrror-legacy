//! Myrror 的内置工具：检索、上下文、观察、人物档案。

use crate::{agent::ExecutionContext, error::AgentError, tools::tool::Tool};

use myrror_common::MessageRef;
use myrror_store::Store;

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::sync::Arc;

fn parse_args<T: DeserializeOwned>(arguments: &Value) -> Result<T, AgentError> {
    serde_json::from_value::<T>(arguments.clone()).map_err(|err| AgentError::Tool(err.to_string()))
}

/// 在聊天记录中检索。
pub struct SearchMessagesTool {
    store: Arc<Store>,
}

impl SearchMessagesTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize)]
struct SearchArgs {
    query: String,
    #[serde(default)]
    limit: Option<u64>,
}

#[async_trait::async_trait]
impl Tool for SearchMessagesTool {
    fn name(&self) -> &str {
        "search_messages"
    }

    fn description(&self) -> &str {
        "Search local chat messages by keyword"
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "keyword" },
                "limit": { "type": "integer", "description": "maximum number of results", "default": 10 }
            },
            "required": ["query"]
        })
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: SearchArgs = parse_args(arguments)?;
        let hits = self
            .store
            .search_messages(&args.query, args.limit.unwrap_or(10) as usize)
            .await?;
        Ok(serde_json::to_string(&hits)?)
    }
}

/// 取某条消息前后的上下文。
pub struct GetContextTool {
    store: Arc<Store>,
}

impl GetContextTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize)]
struct ContextArgs {
    reference: MessageRef,
    #[serde(default)]
    before: Option<u64>,
    #[serde(default)]
    after: Option<u64>,
}

#[async_trait::async_trait]
impl Tool for GetContextTool {
    fn name(&self) -> &str {
        "get_context"
    }

    fn description(&self) -> &str {
        "Fetch surrounding messages for context"
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "reference": { "type": "object", "description": "message reference (MessageRef)" },
                "before": { "type": "integer", "default": 3 },
                "after": { "type": "integer", "default": 3 }
            },
            "required": ["reference"]
        })
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: ContextArgs = parse_args(arguments)?;
        let messages = self
            .store
            .get_context(
                &args.reference,
                args.before.unwrap_or(3) as usize,
                args.after.unwrap_or(3) as usize,
            )
            .await?;
        Ok(serde_json::to_string(&messages)?)
    }
}

/// 保存一条观察（需要人工确认）。
pub struct SaveObservationTool {
    store: Arc<Store>,
}

impl SaveObservationTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize)]
struct SaveObservationArgs {
    text: String,
    #[serde(default)]
    evidence: Vec<MessageRef>,
}

#[async_trait::async_trait]
impl Tool for SaveObservationTool {
    fn name(&self) -> &str {
        "save_observation"
    }

    fn description(&self) -> &str {
        "Save a revisable observation linked to source messages"
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "text": { "type": "string", "description": "observation text" },
                "evidence": {
                    "type": "array",
                    "items": { "type": "object" },
                    "description": "message references supporting the observation"
                }
            },
            "required": ["text"]
        })
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: SaveObservationArgs = parse_args(arguments)?;
        let observation = self
            .store
            .save_observation(&args.text, &args.evidence)
            .await?;
        Ok(serde_json::to_string(&observation)?)
    }

    fn requires_confirmation(&self) -> bool {
        true
    }
}

/// 列出最近的观察。
pub struct ListObservationsTool {
    store: Arc<Store>,
}

impl ListObservationsTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize)]
struct ListArgs {
    #[serde(default)]
    limit: Option<u64>,
}

#[async_trait::async_trait]
impl Tool for ListObservationsTool {
    fn name(&self) -> &str {
        "list_observations"
    }

    fn description(&self) -> &str {
        "List recent observations"
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "limit": { "type": "integer", "default": 10 }
            }
        })
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: ListArgs = parse_args(arguments)?;
        let observations = self
            .store
            .list_observations(args.limit.unwrap_or(10) as usize)
            .await?;
        Ok(serde_json::to_string(&observations)?)
    }
}

/// 保存一条人物档案事实（需要人工确认）。
pub struct SaveProfileFactTool {
    store: Arc<Store>,
}

impl SaveProfileFactTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize)]
struct SaveProfileArgs {
    person_key: String,
    fact: String,
    #[serde(default)]
    evidence: Vec<MessageRef>,
}

#[async_trait::async_trait]
impl Tool for SaveProfileFactTool {
    fn name(&self) -> &str {
        "save_profile_fact"
    }

    fn description(&self) -> &str {
        "Save a fact about a person to their profile"
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "person_key": { "type": "string", "description": "session key or name" },
                "fact": { "type": "string", "description": "fact to record" },
                "evidence": {
                    "type": "array",
                    "items": { "type": "object" },
                    "description": "supporting evidence"
                }
            },
            "required": ["person_key", "fact"]
        })
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: SaveProfileArgs = parse_args(arguments)?;
        let fact = self
            .store
            .save_profile_fact(&args.person_key, &args.fact, &args.evidence)
            .await?;
        Ok(serde_json::to_string(&fact)?)
    }

    fn requires_confirmation(&self) -> bool {
        true
    }
}

/// 列出人物档案。
pub struct ListProfileFactsTool {
    store: Arc<Store>,
}

impl ListProfileFactsTool {
    /// 创建工具。
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

#[derive(Deserialize)]
struct ListProfileArgs {
    #[serde(default)]
    person_key: Option<String>,
    #[serde(default)]
    limit: Option<u64>,
}

#[async_trait::async_trait]
impl Tool for ListProfileFactsTool {
    fn name(&self) -> &str {
        "list_profile_facts"
    }

    fn description(&self) -> &str {
        "List facts recorded in person profiles"
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "person_key": { "type": "string", "description": "person key; omit to list all" },
                "limit": { "type": "integer", "default": 20 }
            }
        })
    }

    async fn execute(
        &self,
        arguments: &Value,
        _context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        let args: ListProfileArgs = parse_args(arguments)?;
        let facts = self
            .store
            .list_profile_facts(
                args.person_key.as_deref(),
                args.limit.unwrap_or(20) as usize,
            )
            .await?;
        Ok(serde_json::to_string(&facts)?)
    }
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
