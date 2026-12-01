use super::convert::*;
use crate::{
    agent::{ToolCall, context::TokenUsage},
    error::{AgentError, LlmError},
    llm::{ChatModel, ChatRequest, ChatResponse, ChatStream},
    llm_router::ModelConfig,
};
use async_openai::{
    Client,
    config::OpenAIConfig,
    types::chat::{
        ChatCompletionMessageToolCall, ChatCompletionMessageToolCalls, ChatCompletionStreamOptions,
        CreateChatCompletionRequest, CreateChatCompletionRequestArgs, CreateChatCompletionResponse,
        CreateChatCompletionStreamResponse, FunctionCall,
    },
};
use futures::StreamExt;
use serde::Serialize;
use serde_json::Value;

/// 带 `extra_body` 的请求包装。
#[derive(Serialize)]
struct CreateChatCompletionRequestByot {
    #[serde(flatten)]
    request: CreateChatCompletionRequest,

    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    yot: Option<Value>,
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

        let extra_body = config.extra_body.clone();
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
            .map(to_chat_completion_message)
            .collect::<Result<Vec<_>, _>>()?;

        let tools = request
            .tools
            .iter()
            .map(to_chat_completion_tool_definition)
            .collect::<Result<Vec<_>, _>>()?;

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

        Ok(builder
            .build()
            .map_err(LlmError::OpenAIError)
            .map_err(AgentError::Llm)?)
    }

    fn get_yot(&self, index: &str) -> Option<Value> {
        self.extra_body
            .as_ref()
            .and_then(|value| value.get(index))
            .cloned()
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
            .create_byot::<_, CreateChatCompletionResponse>(CreateChatCompletionRequestByot {
                request,
                yot: self.get_yot("ChatCompletionClient::complete"),
            })
            .await
            .map_err(LlmError::OpenAIError)
            .map_err(AgentError::Llm)?;

        let choice = response
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| AgentError::Run("model returned no choices".into()))?;

        let message = choice.message;

        let tool_calls = message
            .tool_calls
            .unwrap_or_default()
            .into_iter()
            .filter_map(|call| match call {
                ChatCompletionMessageToolCalls::Function(ChatCompletionMessageToolCall {
                    id,
                    function: FunctionCall { name, arguments },
                }) => Some(ToolCall {
                    tool_call_id: id,
                    name,
                    arguments: serde_json::from_str(&arguments).unwrap_or(Value::String(arguments)),
                }),
                ChatCompletionMessageToolCalls::Custom(_) => None,
            })
            .collect::<Vec<_>>();

        let usage = response.usage.map(TokenUsage::from).unwrap_or_default();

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
            .create_stream_byot::<_, CreateChatCompletionStreamResponse>(
                CreateChatCompletionRequestByot {
                    request,
                    yot: self.get_yot("ChatCompletionClient::stream"),
                },
            )
            .await
            .map_err(LlmError::OpenAIError)
            .map_err(AgentError::Llm)?;

        let stream = stream.map(|item| {
            item.map(to_chat_delta)
                .map_err(LlmError::OpenAIError)
                .map_err(AgentError::Llm)
        });

        Ok(Box::pin(stream))
    }
}
