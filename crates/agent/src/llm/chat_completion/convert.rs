use crate::{
    agent::{ToolCall, context::TokenUsage},
    error::{AgentError, LlmError},
    llm::{ChatDelta, ChatMessage, Role, ToolCallDelta},
    tools::tool::ToolSpec,
};
use async_openai::types::chat::{
    ChatCompletionMessageToolCall, ChatCompletionMessageToolCallChunk,
    ChatCompletionMessageToolCalls, ChatCompletionRequestAssistantMessageArgs,
    ChatCompletionRequestMessage, ChatCompletionRequestSystemMessageArgs,
    ChatCompletionRequestToolMessageArgs, ChatCompletionRequestUserMessageArgs, ChatCompletionTool,
    ChatCompletionTools, CreateChatCompletionStreamResponse, FunctionCall, FunctionObjectArgs,
};

fn to_tool_call_delta(
    ChatCompletionMessageToolCallChunk {
        index,
        id,
        r#type: _,
        function,
    }: ChatCompletionMessageToolCallChunk,
) -> ToolCallDelta {
    ToolCallDelta {
        index,
        id,
        name: function.as_ref().and_then(|function| function.name.clone()),
        arguments: function
            .as_ref()
            .and_then(|function| function.arguments.clone()),
    }
}

pub fn to_chat_delta(response: CreateChatCompletionStreamResponse) -> ChatDelta {
    let usage = response.usage.map(TokenUsage::from);

    let delta = response
        .choices
        .into_iter()
        .next()
        .map(|choice| choice.delta);

    let content = delta.as_ref().and_then(|delta| delta.content.clone());

    let tool_calls = delta
        .and_then(|delta| delta.tool_calls)
        .unwrap_or_default()
        .into_iter()
        .map(to_tool_call_delta)
        .collect();

    ChatDelta {
        content,
        tool_calls,
        usage,
    }
}

pub fn to_chat_completion_message(
    message: ChatMessage,
) -> Result<ChatCompletionRequestMessage, AgentError> {
    match message.role {
        Role::System => Ok(ChatCompletionRequestSystemMessageArgs::default()
            .content(message.content.unwrap_or_default())
            .build()
            .map_err(LlmError::OpenAIError)
            .map_err(AgentError::Llm)?
            .into()),

        Role::User => Ok(ChatCompletionRequestUserMessageArgs::default()
            .content(message.content.unwrap_or_default())
            .build()
            .map_err(LlmError::OpenAIError)
            .map_err(AgentError::Llm)?
            .into()),

        Role::Assistant => {
            let tool_calls = message
                .tool_calls
                .iter()
                .map(to_chat_completion_tool_call)
                .collect::<Vec<_>>();

            let mut builder = ChatCompletionRequestAssistantMessageArgs::default();

            if let Some(content) = message.content {
                builder.content(content);
            }

            if !tool_calls.is_empty() {
                builder.tool_calls(tool_calls);
            }

            Ok(builder
                .build()
                .map_err(LlmError::OpenAIError)
                .map_err(AgentError::Llm)?
                .into())
        }

        Role::Tool => {
            let tool_call_id = message
                .tool_call_id
                .ok_or_else(|| AgentError::Run("tool message missing tool_call_id".into()))?;

            Ok(ChatCompletionRequestToolMessageArgs::default()
                .tool_call_id(tool_call_id)
                .content(message.content.unwrap_or_default())
                .build()
                .map_err(LlmError::OpenAIError)
                .map_err(AgentError::Llm)?
                .into())
        }
    }
}

fn to_chat_completion_tool_call(
    ToolCall {
        tool_call_id,
        name,
        arguments,
    }: &ToolCall,
) -> ChatCompletionMessageToolCalls {
    ChatCompletionMessageToolCalls::Function(ChatCompletionMessageToolCall {
        id: tool_call_id.clone(),
        function: FunctionCall {
            name: name.clone(),
            arguments: arguments.to_string(),
        },
    })
}

pub fn to_chat_completion_tool_definition(
    spec: &ToolSpec,
) -> Result<ChatCompletionTools, AgentError> {
    let function = FunctionObjectArgs::default()
        .name(&spec.name)
        .description(&spec.description)
        .parameters(spec.parameters.clone())
        .build()
        .map_err(|err| AgentError::Tool(err.to_string()))?;

    Ok(ChatCompletionTools::Function(ChatCompletionTool {
        function,
    }))
}
