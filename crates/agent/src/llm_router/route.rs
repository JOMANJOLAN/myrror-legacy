//! 进程内顺序路由：失败切换、超时与连接冷却，不重放已开始输出的流。

use crate::{
    AgentError,
    error::LlmError,
    llm::{ChatDelta, ChatModel, ChatRequest, ChatResponse, ChatStream, ToolCallDelta},
};
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct RouteConfig {
    /// 路由展示名称；稳定路由 ID 由 ProviderRegistry.routes 的键决定。
    pub name: String,

    /// 按优先级排列的具体模型键，格式为 model:<供应商 ID>:<模型 ID>。
    /// 首项为首选模型，后续项用于失败切换；不允许引用其他路由或重复模型。
    pub targets: Vec<String>,

    /// 是否在可重试失败时依次尝试后续模型，并跳过冷却中的目标。
    /// 关闭时只调用首项；流式响应一旦开始输出，即使开启也不再切换模型。
    pub failover: bool,

    /// 每个候选模型单次尝试的超时，单位毫秒，不是整条路由的总超时。
    /// 非流式等待完整响应；流式等待建立响应流并取得首个数据项。
    pub request_timeout_ms: u64,

    /// 流式首项之后，每次等待下一个数据项的最长时间，单位毫秒。
    /// 每取得一个数据项后重新计时，不限制整个流的总时长。
    pub stream_idle_timeout_ms: u64,

    /// 同一目标进入冷却前的连续可重试失败次数阈值。
    /// 成功或不可重试错误会清零计数；启用失败切换时才会按冷却状态跳过目标。
    pub failure_threshold: u32,

    /// 达到失败阈值后暂停尝试该目标的时间，单位毫秒。
    /// 冷却结束后由后续请求触发单个恢复探测，不会自动启动后台请求。
    pub cooldown_ms: u64,
}

impl Default for RouteConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            targets: Vec::new(),
            failover: true,
            request_timeout_ms: 60_000,
            stream_idle_timeout_ms: 120_000,
            failure_threshold: 3,
            cooldown_ms: 30_000,
        }
    }
}

impl RouteConfig {
    pub fn validate(&self) -> Result<(), AgentError> {
        if !(1..=32).contains(&self.targets.len())
            || !(1..=600_000).contains(&self.request_timeout_ms)
            || !(1..=600_000).contains(&self.stream_idle_timeout_ms)
            || !(1..=100).contains(&self.failure_threshold)
            || !(1..=3_600_000).contains(&self.cooldown_ms)
        {
            return Err(AgentError::Config(
                "invalid route queue, timeout or cooldown settings".into(),
            ));
        }

        Ok(())
    }
}

#[derive(Default)]
struct Circuit {
    failures: u32,
    opened: Option<Instant>,
    probing: bool,
    generation: u64,
}

struct Endpoint {
    id: String,
    client: Arc<dyn ChatModel>,
    circuit: Arc<Mutex<Circuit>>,
}

struct Permit {
    circuit: Arc<Mutex<Circuit>>,
    generation: u64,
}

impl Permit {
    fn record(&self, failed: bool, config: &RouteConfig) {
        let mut circuit = self
            .circuit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if circuit.generation != self.generation {
            return;
        }

        circuit.probing = false;

        if failed {
            circuit.failures += 1;

            if circuit.failures >= config.failure_threshold {
                circuit.opened = Some(Instant::now());
                circuit.generation += 1;
            }
        } else {
            circuit.failures = 0;
            if circuit.opened.take().is_some() {
                circuit.generation += 1;
            }
        }
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut circuit = self
            .circuit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if circuit.generation == self.generation {
            circuit.probing = false;
        }
    }
}

/// 每个实例对应一条路由；配置应用或重启会重置其连接健康状态。
pub struct RoutedModel {
    config: RouteConfig,
    endpoints: Vec<Endpoint>,
}

impl RoutedModel {
    pub fn new(config: RouteConfig, endpoints: Vec<(String, Arc<dyn ChatModel>)>) -> Self {
        Self {
            config,
            endpoints: endpoints
                .into_iter()
                .map(|(id, client)| Endpoint {
                    id,
                    client,
                    circuit: Arc::new(Mutex::new(Circuit::default())),
                })
                .collect(),
        }
    }

    fn permit(&self, endpoint: &Endpoint) -> Option<Permit> {
        let mut circuit = endpoint
            .circuit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if self.config.failover
            && let Some(opened) = circuit.opened
        {
            if opened.elapsed() < Duration::from_millis(self.config.cooldown_ms) || circuit.probing
            {
                return None;
            }

            circuit.probing = true;
        }

        Some(Permit {
            circuit: endpoint.circuit.clone(),
            generation: circuit.generation,
        })
    }

    fn targets(&self) -> impl Iterator<Item = &Endpoint> {
        self.endpoints.iter().take(if self.config.failover {
            self.endpoints.len()
        } else {
            1
        })
    }
}

fn retryable(error: &AgentError) -> bool {
    use async_openai::error::OpenAIError;

    match error {
        AgentError::Llm(
            LlmError::RequestTimeout | LlmError::EmptyStream | LlmError::StreamTimeout,
        ) => true,
        AgentError::Llm(LlmError::OpenAIError(OpenAIError::StreamError(error))) => matches!(
            error.as_ref(),
            async_openai::error::StreamError::EventStream(_)
        ),
        AgentError::Llm(LlmError::OpenAIError(OpenAIError::Reqwest(error))) => {
            error.is_connect() || error.is_timeout() || error.is_body()
        }
        AgentError::Llm(LlmError::OpenAIError(OpenAIError::ApiError(error))) => {
            let status = error.status_code;
            status == reqwest::StatusCode::REQUEST_TIMEOUT
                || status == reqwest::StatusCode::TOO_MANY_REQUESTS
                || status.is_server_error()
        }
        _ => false,
    }
}

async fn bounded<T>(
    ms: u64,
    future: impl std::future::Future<Output = Result<T, AgentError>>,
) -> Result<T, AgentError> {
    tokio::time::timeout(Duration::from_millis(ms), future)
        .await
        .map_err(|_| AgentError::Llm(LlmError::RequestTimeout))?
}

fn single_response(response: ChatResponse) -> ChatStream {
    let delta = ChatDelta {
        content: response.content,
        tool_calls: response
            .tool_calls
            .into_iter()
            .enumerate()
            .map(|(index, call)| ToolCallDelta {
                index: index as u32,
                id: Some(call.tool_call_id),
                name: Some(call.name),
                arguments: Some(call.arguments.to_string()),
            })
            .collect(),
        usage: Some(response.usage),
    };

    Box::pin(stream::iter([Ok(delta)]))
}

#[async_trait::async_trait]
impl ChatModel for RoutedModel {
    fn supports_streaming(&self) -> bool {
        self.targets()
            .any(|endpoint| endpoint.client.supports_streaming())
    }

    async fn complete(&self, request: ChatRequest) -> Result<ChatResponse, AgentError> {
        let mut last = None;

        for endpoint in self.targets() {
            let Some(permit) = self.permit(endpoint) else {
                continue;
            };
            tracing::debug!(connection = %endpoint.id, "trying routed connection");
            let result = bounded(
                self.config.request_timeout_ms,
                endpoint.client.complete(request.clone()),
            )
            .await;

            match result {
                Ok(response) => {
                    permit.record(false, &self.config);
                    return Ok(response);
                }
                Err(error) => {
                    let transient = retryable(&error);
                    permit.record(transient, &self.config);

                    if !transient {
                        return Err(error);
                    }

                    tracing::debug!(connection = %endpoint.id, "routed connection failed; trying next candidate");
                    last = Some(error);
                }
            }
        }

        Err(last
            .unwrap_or_else(|| AgentError::Run("all route connections are cooling down".into())))
    }

    async fn stream(&self, request: ChatRequest) -> Result<ChatStream, AgentError> {
        let mut last = None;

        for endpoint in self.targets() {
            let Some(permit) = self.permit(endpoint) else {
                continue;
            };
            let result = bounded(self.config.request_timeout_ms, async {
                let mut output = if endpoint.client.supports_streaming() {
                    endpoint.client.stream(request.clone()).await?
                } else {
                    single_response(endpoint.client.complete(request.clone()).await?)
                };
                let first = output
                    .next()
                    .await
                    .ok_or(AgentError::Llm(LlmError::EmptyStream))??;

                Ok((first, output))
            })
            .await;

            match result {
                Ok((first, output)) => {
                    let config = self.config.clone();
                    let output = stream::try_unfold(
                        (Some(first), output, permit, config),
                        |(mut first, mut output, permit, config)| async move {
                            if let Some(first) = first.take() {
                                return Ok(Some((first, (None, output, permit, config))));
                            }

                            match tokio::time::timeout(
                                Duration::from_millis(config.stream_idle_timeout_ms),
                                output.next(),
                            )
                            .await
                            {
                                Ok(Some(Ok(chunk))) => {
                                    Ok(Some((chunk, (None, output, permit, config))))
                                }
                                Ok(None) => {
                                    permit.record(false, &config);
                                    Ok(None)
                                }
                                Ok(Some(Err(error))) => {
                                    permit.record(retryable(&error), &config);
                                    Err(error)
                                }
                                Err(_) => {
                                    permit.record(true, &config);
                                    Err(AgentError::Llm(LlmError::StreamTimeout))
                                }
                            }
                        },
                    );

                    return Ok(Box::pin(output));
                }
                Err(error) => {
                    let transient = retryable(&error);
                    permit.record(transient, &self.config);

                    if !transient {
                        return Err(error);
                    }

                    last = Some(error);
                }
            }
        }

        Err(last
            .unwrap_or_else(|| AgentError::Run("all route connections are cooling down".into())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_success_does_not_hide_a_later_failure() {
        let config = RouteConfig {
            failure_threshold: 1,
            ..Default::default()
        };
        let circuit = Arc::new(Mutex::new(Circuit::default()));
        let first = Permit {
            circuit: circuit.clone(),
            generation: 0,
        };
        let second = Permit {
            circuit: circuit.clone(),
            generation: 0,
        };
        first.record(false, &config);
        second.record(true, &config);
        assert!(circuit.lock().unwrap().opened.is_some());
    }

    #[test]
    fn sdk_sse_transport_disconnects_are_retryable() {
        let error = AgentError::Llm(LlmError::OpenAIError(
            async_openai::error::OpenAIError::StreamError(Box::new(
                async_openai::error::StreamError::EventStream("test disconnect".into()),
            )),
        ));
        assert!(retryable(&error));
    }

    #[test]
    fn only_transient_http_errors_are_retryable() {
        use async_openai::error::{ApiErrorResponse, OpenAIError};
        for (status, expected) in [
            (400_u16, false),
            (401, false),
            (403, false),
            (408, true),
            (429, true),
            (503, true),
        ] {
            let error = AgentError::Llm(LlmError::OpenAIError(OpenAIError::ApiError(
                ApiErrorResponse {
                    status_code: status.try_into().unwrap(),
                    api_error: serde_json::from_str(r#"{"message":"test error"}"#).unwrap(),
                },
            )));
            assert_eq!(retryable(&error), expected);
        }
    }

    #[test]
    fn dropping_a_probe_returns_its_single_recovery_slot() {
        let config = RouteConfig {
            targets: vec!["a".into()],
            cooldown_ms: 1,
            ..Default::default()
        };
        let circuit = Arc::new(Mutex::new(Circuit {
            failures: 3,
            opened: Some(Instant::now() - Duration::from_secs(1)),
            probing: true,
            generation: 7,
        }));
        let permit = Permit {
            circuit: circuit.clone(),
            generation: 7,
        };
        drop(permit);
        let state = circuit.lock().unwrap();
        assert!(!state.probing);
        assert!(state.opened.unwrap().elapsed() > Duration::from_millis(config.cooldown_ms));
    }
}
