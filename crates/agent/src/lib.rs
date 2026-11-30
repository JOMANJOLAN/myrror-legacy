//! Myrror 的 Agent。
//!
//! 只有一个对话，不包含会话管理。模块划分：
//!
//! - [`agent`]：执行循环、上下文、事件、人工确认；
//! - [`llm`]：模型协议（第一版 Chat Completions）；
//! - [`llm_router`]：模型配置与客户端选择；
//! - [`tools`]：工具定义、内置工具、MCP 工具；
//! - [`knowledge_base`]：检索（分块、embedding、向量检索）。
//!
//! 当前是骨架：基础结构和构造已实现，复杂逻辑以 `todo!()` 占位。

pub mod agent;
pub mod config;
pub mod error;
pub mod knowledge_base;
pub mod llm;
pub mod llm_router;
pub mod tools;

pub use agent::{
    AfterLlmCallback, AfterToolCallback, Agent, AgentOutcome, AgentResult, BeforeLlmCallback,
    BeforeToolCallback, ContentItem, Conversation, Event, ExecutionContext, PendingExecution,
    PendingToolCall, ToolConfirmation,
};
pub use error::AgentError;
