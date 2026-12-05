//! SDK Client 构建与 HTTP 传输策略；不负责对话消息、工具调用或模型响应转换。
//!
//! 保持现有策略：非成功响应只保留状态码，不保留服务端错误正文。
//! 自定义 HTTP 服务替代 SDK 默认执行器及其重试层；路由层负责候选连接切换。

use crate::{
    error::{AgentError, LlmError},
    llm_router::Provider,
};
use async_openai::{
    Client,
    config::OpenAIConfig,
    error::{ApiError, ApiErrorResponse, OpenAIError},
    middleware::HttpRequestFactory,
};
use std::env;

/// 按供应商的 URL 与凭据构建 SDK Client，不读取具体模型的业务参数。
pub(super) fn build_client(provider: &Provider) -> Result<Client<OpenAIConfig>, AgentError> {
    // OpenAIConfig::new 会读取 OPENAI_API_KEY（或 OPENAI_ADMIN_KEY）、OPENAI_ORG_ID、
    // OPENAI_PROJECT_ID 等环境默认值。显式清空 key / organization / project 后，
    // 凭据只来自当前供应商配置，避免将其他服务的环境凭据误用于该供应商。
    let mut openai = OpenAIConfig::new()
        .with_api_base(provider.base_url.trim_end_matches('/')) // SDK 会追加 /chat/completions，去掉末尾斜杠。
        .with_api_key("")
        .with_org_id("")
        .with_project_id("");

    // 配置了 api_key_env 时必须读取该变量；缺失即报错，不静默退回持久化的 api_key。
    let key =
        match &provider.api_key_env {
            Some(env) => Some(env::var(env).map_err(|_| {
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

    // 仍使用 SDK Client 完成请求编码与响应解码；仅替换其 HTTP 服务。
    // 非标准 429 正文可能使 SDK 只返回反序列化错误，因此在解析正文前保留状态码。
    // 对 5xx 及其他失败也统一省略正文，代价是丢弃标准错误中的 message / type / code。
    // 此服务不重试，也不处理 Retry-After；上层路由根据错误类型决定是否切换候选连接。
    // without_url 仅移除传输错误中的 URL，不影响 SDK 对成功响应的解码。
    Ok(Client::build(http, openai).with_http_service(service))
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_openai::{config::Config, types::chat::CreateChatCompletionRequest};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    #[test]
    fn api_base_trailing_slashes_are_normalized() {
        let provider = serde_json::from_str::<Provider>(
            r#"
            {
                "id": "p",
                "name": "Test",
                "providerType": "custom",
                "baseUrl": "https://example.test/v1/",
                "models": [
                    {
                        "id": "m",
                        "model": "test"
                    }
                ]
            }
            "#,
        )
        .unwrap();
        let client = build_client(&provider).unwrap();

        assert_eq!(
            client.config().url("/chat/completions"),
            "https://example.test/v1/chat/completions"
        );

        assert!(
            client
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
                    concat!(
                        r"HTTP/1.1 {status} Test{crlf}",
                        r"Content-Length: {length}{crlf}",
                        r"Connection: close{crlf}{crlf}",
                        r"{body}",
                    ),
                    status = status,
                    body = body,
                    length = body.len(),
                    crlf = "\r\n", // HTTP 协议要求 CRLF，不能使用普通多行字符串的 LF。
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            });

            let provider = serde_json::from_value(serde_json::json!({
                "id": "test",
                "name": "Test",
                "providerType": "custom",
                "baseUrl": format!("http://{address}"),
                "apiKey": "test-key",
                "models": [{"id": "m", "model": "test"}]
            }))
            .unwrap();

            let client = build_client(&provider).unwrap();

            let error = client
                .chat()
                .create(CreateChatCompletionRequest {
                    model: "test".into(),
                    ..Default::default()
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
