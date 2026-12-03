use super::convert::*;
use crate::{
    agent::{ToolCall, context::TokenUsage},
    error::{AgentError, LlmError},
    llm::{ChatModel, ChatRequest, ChatResponse, ChatStream},
    llm_router::{ModelConfig, Provider},
};
use async_openai::{
    Client,
    config::OpenAIConfig,
    error::{ApiError, ApiErrorResponse, OpenAIError},
    middleware::HttpRequestFactory,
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
    /// 供应商连接与其下的具体模型独立传入；凭据只从该供应商显式配置读取。
    pub fn new(provider: &Provider, config: &ModelConfig) -> Result<Self, AgentError> {
        let mut openai = OpenAIConfig::new()
            .with_api_base(provider.base_url.trim_end_matches('/'))
            .with_api_key("")
            .with_org_id("")
            .with_project_id("");

        let key = match &provider.api_key_env {
            Some(env) => Some(std::env::var(env).map_err(|_| {
                AgentError::Config(format!("environment variable {env} is not set"))
            })?),
            None => provider.api_key.clone(),
        };
        if let Some(key) = key {
            if key.chars().any(char::is_control) {
                return Err(AgentError::Config(
                    "API key contains control characters".into(),
                ));
            }
            openai = openai.with_api_key(key);
        }

        let http = reqwest::Client::builder()
            .build()
            .map_err(|error| AgentError::Llm(LlmError::OpenAIError(OpenAIError::Reqwest(error))))?;
        let transport = http.clone();
        let service = tower::service_fn(move |factory: HttpRequestFactory| {
            let transport = transport.clone();
            async move {
                let mut request = factory.build().await?;
                if request
                    .headers()
                    .get(reqwest::header::AUTHORIZATION)
                    .is_some_and(|value| value.as_bytes() == b"Bearer ")
                {
                    request.headers_mut().remove(reqwest::header::AUTHORIZATION);
                }
                let response = transport
                    .execute(request)
                    .await
                    .map_err(|error| OpenAIError::Reqwest(error.without_url()))?;
                let status = response.status();
                if !status.is_success() {
                    // 在 SDK 读取错误正文之前保留状态码，避免正文进入日志或错误消息。
                    return Err(OpenAIError::ApiError(ApiErrorResponse {
                        status_code: status,
                        api_error: ApiError {
                            message: format!("upstream returned HTTP {}", status.as_u16()),
                            ..Default::default()
                        },
                    }));
                }
                Ok(response)
            }
        });
        let client = Client::build(http, openai).with_http_service(service);

        let extra_body = config.extra_body.clone();
        let streaming = config.stream;

        tracing::debug!(
            model = %config.model,
            provider = %provider.id,
            streaming,
            "chat completion client created"
        );

        Ok(Self {
            client,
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

        builder
            .build()
            .map_err(LlmError::OpenAIError)
            .map_err(AgentError::Llm)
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

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    #[test]
    fn api_base_trailing_slashes_are_normalized() {
        use async_openai::config::Config;
        let provider: Provider = serde_json::from_str(r#"{"id":"p","name":"Test","providerType":"custom","baseUrl":"https://example.test/v1/","models":[{"id":"m","model":"test"}]}"#).unwrap();
        let client = ChatCompletionClient::new(&provider, &provider.models[0]).unwrap();
        assert_eq!(
            client.client.config().url("/chat/completions"),
            "https://example.test/v1/chat/completions"
        );
        assert!(
            client
                .client
                .config()
                .headers()
                .get("authorization")
                .is_some_and(|value| value.as_bytes() == b"Bearer ")
        );
    }

    #[tokio::test]
    async fn plaintext_gateway_errors_keep_status_without_echoing_response_bodies() {
        for status in [429, 503] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0_u8; 4096];
                let received = socket.read(&mut request).await.unwrap();
                assert!(received > 0);
                let body = "private upstream body";
                let response = format!(
                    "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            });
            let provider: Provider = serde_json::from_value(serde_json::json!({
                "id":"test", "name":"Test", "providerType":"custom", "baseUrl":format!("http://{address}"),
                "apiKey":"test-key", "models":[{"id":"m", "model":"test"}]
            })).unwrap();
            let client = ChatCompletionClient::new(&provider, &provider.models[0]).unwrap();
            let error = client
                .complete(ChatRequest {
                    model: "test".into(),
                    messages: vec![],
                    tools: vec![],
                    max_tokens: None,
                })
                .await
                .err()
                .unwrap();
            let text = error.to_string();
            assert!(
                text.contains(&status.to_string()),
                "status must be preserved"
            );
            assert!(!text.contains("private upstream body"));
            server.await.unwrap();
        }
    }
}
