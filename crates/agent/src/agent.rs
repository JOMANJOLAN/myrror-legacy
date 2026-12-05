//! Agent 执行循环、上下文、事件与确认。

mod utils;

pub mod callback;
pub mod confirmation;
pub mod context;
pub mod conversation;
pub mod event;
pub mod runtime;

pub use callback::{AfterLlmCallback, AfterToolCallback, BeforeLlmCallback, BeforeToolCallback};
pub use confirmation::{PendingToolCall, ToolConfirmation};
pub use context::ExecutionContext;
pub use conversation::Conversation;
pub use event::{ContentItem, Event, ToolCall, ToolResultStatus};
pub use runtime::{Agent, AgentOutcome, AgentResult, PendingExecution};
