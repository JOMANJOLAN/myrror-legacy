use agent::{
    AgentError,
    error::LlmError,
    llm::{ChatDelta, ChatModel, ChatRequest, ChatResponse, ChatStream},
    llm_router::{ProviderRegistry, RouteConfig, RoutedModel},
};
use futures::{StreamExt, stream};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct Fake {
    calls: Arc<AtomicUsize>,
    fail: bool,
    streaming: bool,
}

#[async_trait::async_trait]
impl ChatModel for Fake {
    fn supports_streaming(&self) -> bool {
        self.streaming
    }

    async fn complete(&self, _request: ChatRequest) -> Result<ChatResponse, AgentError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        if self.fail {
            return Err(AgentError::Llm(LlmError::RequestTimeout));
        }
        Ok(ChatResponse {
            content: Some("ok".into()),
            tool_calls: vec![],
            usage: Default::default(),
        })
    }

    async fn stream(&self, _request: ChatRequest) -> Result<ChatStream, AgentError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(Box::pin(stream::iter(vec![
            Ok(ChatDelta {
                content: Some("first".into()),
                tool_calls: vec![],
                usage: None,
            }),
            Err(AgentError::Llm(LlmError::RequestTimeout)),
        ])))
    }
}

fn request() -> ChatRequest {
    ChatRequest {
        model: "route".into(),
        messages: vec![],
        tools: vec![],
        max_tokens: None,
    }
}

fn router(failover: bool, streaming: bool) -> (RoutedModel, Arc<AtomicUsize>, Arc<AtomicUsize>) {
    let first = Arc::new(AtomicUsize::new(0));
    let second = Arc::new(AtomicUsize::new(0));
    let config = RouteConfig {
        targets: vec!["a".into(), "b".into()],
        failover,
        failure_threshold: 1,
        cooldown_ms: 1000,
        ..Default::default()
    };
    let router = RoutedModel::new(
        config,
        vec![
            (
                "a".into(),
                Arc::new(Fake {
                    calls: first.clone(),
                    fail: true,
                    streaming,
                }) as Arc<dyn ChatModel>,
            ),
            (
                "b".into(),
                Arc::new(Fake {
                    calls: second.clone(),
                    fail: false,
                    streaming: false,
                }) as Arc<dyn ChatModel>,
            ),
        ],
    );
    (router, first, second)
}

#[tokio::test]
async fn falls_back_and_skips_a_cooling_connection_then_probes_it() {
    let (router, first, second) = router(true, false);
    router.complete(request()).await.unwrap();
    router.complete(request()).await.unwrap();
    assert_eq!(first.load(Ordering::Relaxed), 1);
    assert_eq!(second.load(Ordering::Relaxed), 2);
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    router.complete(request()).await.unwrap();
    assert_eq!(first.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn disabled_failover_never_calls_a_backup() {
    let (router, first, second) = router(false, false);
    assert!(router.complete(request()).await.is_err());
    assert_eq!(first.load(Ordering::Relaxed), 1);
    assert_eq!(second.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn streaming_never_replays_after_the_first_chunk() {
    let (router, first, second) = router(true, true);
    let mut output = router.stream(request()).await.unwrap();
    assert_eq!(
        output.next().await.unwrap().unwrap().content.as_deref(),
        Some("first")
    );
    assert!(output.next().await.unwrap().is_err());
    assert_eq!(first.load(Ordering::Relaxed), 1);
    assert_eq!(second.load(Ordering::Relaxed), 0);
}

#[test]
fn provider_schema_rejects_old_formats_and_uses_stable_model_references() {
    assert!(ProviderRegistry::from_json(r#"[{"models":["a"],"api_key":"test"}]"#).is_err());
    assert!(ProviderRegistry::from_json(r#"{"models":{"a":{"model":"remote"}}}"#).is_err());
    let mut registry = ProviderRegistry::from_json(r#"{
        "providers":{"p":{"id":"p","name":"Provider","providerType":"custom","baseUrl":"https://example.test/v1",
            "models":[{"id":"m","model":"remote"}]}},
        "routes":{"d":{"name":"Daily","targets":["model:p:m"]}}, "currentTarget":"route:d"
    }"#).unwrap();
    registry.validate().unwrap();
    registry.providers.get_mut("p").unwrap().name = "Renamed".into();
    registry.validate().unwrap();
    assert_eq!(registry.routes["d"].targets, ["model:p:m"]);
    assert_eq!(registry.target_id(None).unwrap(), "route:d");
    registry.routes.get_mut("d").unwrap().targets[0] = "model:missing:m".into();
    assert!(registry.validate().is_err());
}

#[test]
fn disabled_failover_does_not_build_unused_backup_credentials() {
    let registry = ProviderRegistry::from_json(r#"{
        "providers":{
            "p":{"id":"p","name":"Primary","providerType":"custom","baseUrl":"https://example.test/v1","models":[{"id":"m","model":"remote"}]},
            "b":{"id":"b","name":"Backup","providerType":"custom","baseUrl":"https://backup.test/v1","apiKeyEnv":"MYRROR_TEST_MISSING_BACKUP_KEY_91D26","models":[{"id":"m","model":"remote"}]}},
        "routes":{"d":{"name":"Daily","targets":["model:p:m","model:b:m"],"failover":false}}
    }"#).unwrap();
    assert!(agent::llm_router::build_client(&registry, "route:d").is_ok());
}

struct PendingModel;
#[async_trait::async_trait]
impl ChatModel for PendingModel {
    async fn complete(&self, _: ChatRequest) -> Result<ChatResponse, AgentError> {
        std::future::pending().await
    }
    async fn stream(&self, _: ChatRequest) -> Result<ChatStream, AgentError> {
        std::future::pending().await
    }
}

#[tokio::test]
async fn a_request_deadline_advances_to_the_backup() {
    let calls = Arc::new(AtomicUsize::new(0));
    let config = RouteConfig {
        targets: vec!["a".into(), "b".into()],
        request_timeout_ms: 5,
        ..Default::default()
    };
    let router = RoutedModel::new(
        config,
        vec![
            ("a".into(), Arc::new(PendingModel)),
            (
                "b".into(),
                Arc::new(Fake {
                    calls: calls.clone(),
                    fail: false,
                    streaming: false,
                }),
            ),
        ],
    );
    assert_eq!(
        router.complete(request()).await.unwrap().content.as_deref(),
        Some("ok")
    );
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

struct EmptyStreamingModel;
#[async_trait::async_trait]
impl ChatModel for EmptyStreamingModel {
    fn supports_streaming(&self) -> bool {
        true
    }
    async fn complete(&self, _: ChatRequest) -> Result<ChatResponse, AgentError> {
        Err(AgentError::Run("unused".into()))
    }
    async fn stream(&self, _: ChatRequest) -> Result<ChatStream, AgentError> {
        Ok(Box::pin(stream::empty()))
    }
}

#[tokio::test]
async fn an_empty_stream_can_fall_back_before_any_chunk() {
    let calls = Arc::new(AtomicUsize::new(0));
    let config = RouteConfig {
        targets: vec!["a".into(), "b".into()],
        ..Default::default()
    };
    let router = RoutedModel::new(
        config,
        vec![
            ("a".into(), Arc::new(EmptyStreamingModel)),
            (
                "b".into(),
                Arc::new(Fake {
                    calls: calls.clone(),
                    fail: false,
                    streaming: false,
                }),
            ),
        ],
    );
    let mut output = router.stream(request()).await.unwrap();
    assert_eq!(
        output.next().await.unwrap().unwrap().content.as_deref(),
        Some("ok")
    );
    assert!(output.next().await.is_none());
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}
