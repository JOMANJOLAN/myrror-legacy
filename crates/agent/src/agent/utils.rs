//! 执行事件与模型消息之间的转换；保持调用及结果之间的关联 ID。

use crate::{
    agent::{
        context::ExecutionContext,
        event::{ContentItem, Event, ToolCall, ToolResultStatus},
    },
    llm::{ChatMessage, Role},
};

/// 每个工具结果生成独立事件，并保留 execution_id 与 tool_call_id 以关联执行和原调用。
pub fn tool_result_event(
    context: &ExecutionContext,
    call: &ToolCall,
    status: ToolResultStatus,
    content: String,
) -> Event {
    Event::new(
        context.execution_id.clone(),
        call.name.clone(),
        vec![ContentItem::ToolResult {
            tool_call_id: call.tool_call_id.clone(),
            name: call.name.clone(),
            status,
            content,
        }],
    )
}

/// 按事件顺序追加中性模型消息；同一模型响应的助手文本与工具调用合并为一条消息。
/// 工具结果单独输出，确保模型可通过 tool_call_id 匹配原调用；此处不做供应商协议编码。
pub fn append_events(events: &[Event], messages: &mut Vec<ChatMessage>) {
    for event in events {
        let mut assistant_content = None;
        let mut tool_calls = Vec::new();
        let mut others = Vec::new();

        for item in &event.content {
            match item {
                ContentItem::Message { role, content } => {
                    if role == "assistant" {
                        assistant_content = Some(content.clone());
                    } else {
                        others.push(ChatMessage {
                            role: Role::from(role),
                            content: Some(content.clone()),
                            tool_calls: Vec::new(),
                            tool_call_id: None,
                        });
                    }
                }
                ContentItem::ToolCall(call) => tool_calls.push(call.clone()),
                ContentItem::ToolResult {
                    tool_call_id,
                    content,
                    ..
                } => others.push(ChatMessage::tool(tool_call_id.clone(), content.clone())),
            }
        }

        if !tool_calls.is_empty() {
            messages.push(ChatMessage::assistant(assistant_content, tool_calls));
        } else if let Some(content) = assistant_content {
            messages.push(ChatMessage::assistant(Some(content), Vec::new()));
        }

        messages.extend(others);
    }
}
