//! 执行前后的回调钩子。
//!
//! 工具钩子用于检查调用或替换结果，模型钩子用于调整请求或观察响应。
//! 模型钩子接收中性 ChatRequest / ChatResponse，不依赖 Chat Completions 等具体协议。

use crate::{
    agent::{ExecutionContext, ToolResultStatus},
    llm::{ChatRequest, ChatResponse},
};
use serde_json::Value;

/// 工具调用的只读视图。
#[derive(Debug, Clone, Copy)]
pub struct ToolCallView<'a> {
    /// 调用 id。
    pub tool_call_id: &'a str,

    /// 工具名。
    pub name: &'a str,

    /// 参数。
    pub arguments: &'a Value,
}

/// 工具结果的只读视图。
#[derive(Debug, Clone, Copy)]
pub struct ToolResultView<'a> {
    /// 调用 id。
    pub tool_call_id: &'a str,

    /// 工具名。
    pub name: &'a str,

    /// 结果状态。
    pub status: ToolResultStatus,

    /// 结果内容。
    pub content: &'a str,
}

/// 工具调用前：返回 `Some` 表示阻止执行，内容会作为工具结果回填。
#[async_trait::async_trait]
pub trait BeforeToolCallback: Send + Sync {
    /// 执行回调。
    async fn call(&self, context: &ExecutionContext, tool_call: ToolCallView<'_>)
    -> Option<String>;
}

/// 工具调用后：可以替换结果状态与内容。
#[async_trait::async_trait]
pub trait AfterToolCallback: Send + Sync {
    /// 执行回调。
    async fn call(
        &self,
        context: &ExecutionContext,
        tool_result: ToolResultView<'_>,
    ) -> Option<(ToolResultStatus, String)>;
}

/// 模型请求前：可以修改请求（如裁剪历史）。
#[async_trait::async_trait]
pub trait BeforeLlmCallback: Send + Sync {
    /// 执行回调。
    async fn call(&self, context: &ExecutionContext, request: &mut ChatRequest);
}

/// 模型调用后：可以观察响应（记录、投递后台任务）。
#[async_trait::async_trait]
pub trait AfterLlmCallback: Send + Sync {
    /// 执行回调。
    async fn call(&self, context: &ExecutionContext, response: &ChatResponse);
}
