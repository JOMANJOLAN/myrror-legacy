//! Myrror 的 Agent。
//!
//! Agent 不持有对话列表；调用方持有并传入 Conversation。模块划分：
//!
//! - [`agent`]：执行循环、上下文、事件、人工确认；
//! - [`llm`]：模型协议（第一版 Chat Completions）；
//! - [`llm_router`]：模型配置与客户端选择；
//! - [`tools`]：工具定义、内置工具、MCP 工具；
//! - [`knowledge_base`]：检索（分块、embedding、向量检索）。
//!
//! 已提供执行循环、确认恢复、模型路由、内置工具、stdio MCP 客户端与内存向量检索。
//! 嵌入模型后端尚未接入；MCP 服务配置与桌面自动注册仍待确定。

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
