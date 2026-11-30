//! Chat Completions 实现。

use super::{
    ChatDelta, ChatMessage, ChatModel, ChatRequest, ChatResponse, ChatStream, Role, ToolCallDelta,
};
use crate::{error::AgentError, llm_router::ModelConfig, tools::tool::ToolSpec};

use async_openai::{
    Client,
    config::OpenAIConfig,
    types::chat::{
        ChatCompletionMessageToolCall, ChatCompletionMessageToolCalls,
        ChatCompletionRequestAssistantMessageArgs, ChatCompletionRequestMessage,
        ChatCompletionRequestSystemMessageArgs, ChatCompletionRequestToolMessageArgs,
        ChatCompletionRequestUserMessageArgs, ChatCompletionStreamOptions, ChatCompletionTool,
        ChatCompletionTools, CreateChatCompletionRequest, CreateChatCompletionRequestArgs,
        CreateChatCompletionResponse, CreateChatCompletionStreamResponse, FunctionCall,
        FunctionObjectArgs,
    },
};
use serde::Serialize;
use serde_json::Value;

use futures::StreamExt;

/// 带 `extra_body` 的请求包装。
#[derive(Serialize)]
struct RequestByot {
    #[serde(flatten)]
    request: CreateChatCompletionRequest,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    extra_body: Option<Value>,
}

/// 基于 Chat Completions 的模型客户端。
pub struct ChatCompletionClient {
    client: Client<OpenAIConfig>,
    model: String,
    extra_body: Option<Value>,
    streaming: bool,
}

impl ChatCompletionClient {
    /// 根据模型配置创建客户端。API key 优先取 `api_key_env` 指定的环境变量，
    /// 其次取 `api_key`，都没有时使用 async-openai 的默认环境变量。
    pub fn new(config: &ModelConfig) -> Result<Self, AgentError> {
        let mut openai = OpenAIConfig::new();
        if let Some(base_url) = &config.base_url {
            openai = openai.with_api_base(base_url);
        }
        if let Some(env) = &config.api_key_env {
            let key = std::env::var(env).map_err(|_| {
                AgentError::Config(format!("environment variable {env} is not set"))
            })?;
            openai = openai.with_api_key(key);
        } else if let Some(key) = &config.api_key {
            openai = openai.with_api_key(key);
        }
        let extra_body = config
            .extra_body
            .as_ref()
            .and_then(|body| body.get("Agent::run"))
            .cloned();
        let streaming = config.stream.unwrap_or(false);
        tracing::debug!(
            model = %config.model,
            base_url = ?config.base_url,
            streaming,
            "chat completion client created"
        );
        Ok(Self {
            client: Client::with_config(openai),
            model: config.model.clone(),
            extra_body,
            streaming,
        })
    }

    /// 组装请求；`stream` 为真时设置流式标志。
    fn build_request(
        &self,
        request: ChatRequest,
        stream: bool,
    ) -> Result<CreateChatCompletionRequest, AgentError> {
        let message_count = request.messages.len();
        let tool_count = request.tools.len();
        let messages = request
            .messages
            .into_iter()
            .map(to_openai_message)
            .collect::<Result<Vec<ChatCompletionRequestMessage>, _>>()?;
        let tools = request
            .tools
            .iter()
            .map(to_tool_definition)
            .collect::<Result<Vec<ChatCompletionTools>, _>>()?;

        let mut builder = CreateChatCompletionRequestArgs::default();
        builder.model(&self.model).messages(messages);
        if !tools.is_empty() {
            builder.tools(tools);
        }
        if let Some(max_tokens) = request.max_tokens {
            builder.max_tokens(max_tokens);
        }
        if stream {
            builder.stream(true);
            builder.stream_options(ChatCompletionStreamOptions {
                include_usage: Some(true),
                ..Default::default()
            });
        }
        tracing::debug!(
            model = %self.model,
            messages = message_count,
            tools = tool_count,
            stream,
            "chat completion request"
        );
        builder
            .build()
            .map_err(|err| AgentError::Llm(err.to_string()))
    }
}

#[async_trait::async_trait]
impl ChatModel for ChatCompletionClient {
    fn supports_streaming(&self) -> bool {
        self.streaming
    }

    async fn complete(&self, request: ChatRequest) -> Result<ChatResponse, AgentError> {
        let request = self.build_request(request, false)?;

        let response = self
            .client
            .chat()
            .create_byot::<_, CreateChatCompletionResponse>(RequestByot {
                request,
                extra_body: self.extra_body.clone(),
            })
            .await
            .map_err(|err| AgentError::Llm(err.to_string()))?;

        let choice = response
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| AgentError::Llm("model returned no choices".to_owned()))?;
        let message = choice.message;

        let tool_calls = message
            .tool_calls
            .unwrap_or_default()
            .into_iter()
            .filter_map(|call| match call {
                ChatCompletionMessageToolCalls::Function(ChatCompletionMessageToolCall {
                    id,
                    function: FunctionCall { name, arguments },
                }) => Some(crate::agent::ToolCall {
                    tool_call_id: id,
                    name,
                    arguments: serde_json::from_str::<Value>(&arguments)
                        .unwrap_or(serde_json::Value::String(arguments)),
                }),
                ChatCompletionMessageToolCalls::Custom(_) => None,
            })
            .collect::<Vec<crate::agent::ToolCall>>();

        let usage = response
            .usage
            .map(|usage| crate::agent::context::TokenUsage {
                prompt_tokens: usage.prompt_tokens,
                completion_tokens: usage.completion_tokens,
                total_tokens: usage.total_tokens,
            })
            .unwrap_or_default();
        tracing::debug!(
            model = %self.model,
            tool_calls = tool_calls.len(),
            total_tokens = usage.total_tokens,
            "chat completion response"
        );

        Ok(ChatResponse {
            content: message.content,
            tool_calls,
            usage,
        })
    }

    async fn stream(&self, request: ChatRequest) -> Result<ChatStream, AgentError> {
        tracing::debug!(model = %self.model, "chat completion stream start");
        let request = self.build_request(request, true)?;
        let stream = self
            .client
            .chat()
            .create_stream_byot::<_, CreateChatCompletionStreamResponse>(RequestByot {
                request,
                extra_body: self.extra_body.clone(),
            })
            .await
            .map_err(|err| AgentError::Llm(err.to_string()))?;

        let stream = stream.map(|item| {
            item.map(|chunk| {
                let usage = chunk.usage.map(|usage| crate::agent::context::TokenUsage {
                    prompt_tokens: usage.prompt_tokens,
                    completion_tokens: usage.completion_tokens,
                    total_tokens: usage.total_tokens,
                });
                let choice = chunk.choices.into_iter().next();
                let delta = choice.map(|choice| choice.delta);
                let content = delta.as_ref().and_then(|delta| delta.content.clone());
                let tool_calls = delta
                    .and_then(|delta| delta.tool_calls)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|call| ToolCallDelta {
                        index: call.index,
                        id: call.id,
                        name: call
                            .function
                            .as_ref()
                            .and_then(|function| function.name.clone()),
                        arguments: call
                            .function
                            .as_ref()
                            .and_then(|function| function.arguments.clone()),
                    })
                    .collect::<Vec<ToolCallDelta>>();
                ChatDelta {
                    content,
                    tool_calls,
                    usage,
                }
            })
            .map_err(|err| AgentError::Llm(err.to_string()))
        });

        Ok(Box::pin(stream))
    }
}

fn to_openai_message(message: ChatMessage) -> Result<ChatCompletionRequestMessage, AgentError> {
    match message.role {
        Role::System => Ok(ChatCompletionRequestSystemMessageArgs::default()
            .content(message.content.unwrap_or_default())
            .build()
            .map_err(|err| AgentError::Llm(err.to_string()))?
            .into()),
        Role::User => Ok(ChatCompletionRequestUserMessageArgs::default()
            .content(message.content.unwrap_or_default())
            .build()
            .map_err(|err| AgentError::Llm(err.to_string()))?
            .into()),
        Role::Assistant => {
            let tool_calls = message
                .tool_calls
                .iter()
                .map(to_openai_tool_call)
                .collect::<Vec<ChatCompletionMessageToolCalls>>();
            let mut builder = ChatCompletionRequestAssistantMessageArgs::default();
            if let Some(content) = message.content {
                builder.content(content);
            }
            if !tool_calls.is_empty() {
                builder.tool_calls(tool_calls);
            }
            Ok(builder
                .build()
                .map_err(|err| AgentError::Llm(err.to_string()))?
                .into())
        }
        Role::Tool => {
            let tool_call_id = message
                .tool_call_id
                .ok_or_else(|| AgentError::Llm("tool message missing tool_call_id".to_owned()))?;
            Ok(ChatCompletionRequestToolMessageArgs::default()
                .tool_call_id(tool_call_id)
                .content(message.content.unwrap_or_default())
                .build()
                .map_err(|err| AgentError::Llm(err.to_string()))?
                .into())
        }
    }
}

fn to_openai_tool_call(tool_call: &crate::agent::ToolCall) -> ChatCompletionMessageToolCalls {
    ChatCompletionMessageToolCalls::Function(ChatCompletionMessageToolCall {
        id: tool_call.tool_call_id.clone(),
        function: FunctionCall {
            name: tool_call.name.clone(),
            arguments: tool_call.arguments.to_string(),
        },
    })
}

fn to_tool_definition(spec: &ToolSpec) -> Result<ChatCompletionTools, AgentError> {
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
