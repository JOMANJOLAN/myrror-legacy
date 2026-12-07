//! 桌面端会话状态。
//!
//! Agent、对话历史和一次待确认的执行放在同一个可变会话里，由 Tauri 命令串行访问。
//! 配置和数据库位置由入口解析 MYRROR_HOME 后传入，不以仓库根目录作为隐式路径。

use crate::{error::CommandErrorCode, shutdown::Shutdown};
use anyhow::{Context, Result, bail};
use myrror_agent::{
    Agent, AgentOutcome, ContentItem, Conversation, Event, PendingExecution, PendingToolCall,
    ToolConfirmation,
    config::{AppConfig, ConfigPaths},
    llm_router::{ProviderRegistry, build_client},
    tools::{builtin_tools, into_toolbox},
};
use myrror_store::{ConversationEventCursor, Store};
use serde::Serialize;
use std::sync::{Arc, atomic::AtomicBool};
use tokio::sync::{Mutex, OnceCell};

pub(crate) const CONVERSATION_ID: &str = "main";

/// 当前状态。
#[derive(Debug, Serialize)]
pub struct AppStatus {
    pub model_id: String,
    pub conversation_id: String,
    pub db_path: String,
    pub pending_count: usize,
}

/// 展示在对话区的一条消息。
#[derive(Debug, Serialize)]
pub struct ChatMessageView {
    pub role: String,
    pub content: String,
}

/// 对话展示层的一页消息与继续向前加载的游标。
#[derive(Debug, Serialize)]
pub struct ChatHistoryPage {
    pub messages: Vec<ChatMessageView>,
    pub cursor: Option<ConversationEventCursor>,
    pub has_more: bool,
}

/// 等待用户决定的工具调用。
#[derive(Debug, Serialize)]
pub struct PendingConfirmation {
    pub tool_call_id: String,
    pub name: String,
    pub message: String,
}

/// 一次对话请求的结果。
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatOutcome {
    Completed {
        output: String,
        steps: u32,
        total_tokens: u32,
        messages: Vec<ChatMessageView>,
    },
    Pending {
        confirmations: Vec<PendingConfirmation>,
        messages: Vec<ChatMessageView>,
    },
}

/// 首次命令调用时才初始化会话，避免阻塞 Tauri 的同步 setup。
pub struct AppState {
    pub(crate) shutdown: Shutdown,

    pub(crate) session: OnceCell<Mutex<Session>>,

    pub(crate) settings_lock: Mutex<()>,

    pub(crate) paths: ConfigPaths,

    pub(crate) restart_required: AtomicBool,
}

impl AppState {
    pub fn new(paths: ConfigPaths) -> Self {
        Self {
            shutdown: Shutdown::default(),
            session: OnceCell::new(),
            settings_lock: Mutex::new(()),
            paths,
            restart_required: AtomicBool::new(false),
        }
    }

    pub(crate) async fn finish_shutdown(&self) {
        self.shutdown
            .finish(async {
                // 不触发惰性初始化；退出时没有打开的 Store 就没有资源需要清理。
                if let Some(session) = self.session.get() {
                    let store = session.lock().await.store();
                    store.close().await;
                }
            })
            .await;
    }

    #[expect(
        clippy::await_holding_invalid_type,
        reason = "初始化和设置保存必须串行，使用异步锁避免阻塞线程"
    )]
    pub async fn session(&self) -> Result<&Mutex<Session>> {
        if let Some(session) = self.session.get() {
            return Ok(session);
        }

        let _guard = self.settings_lock.lock().await;

        self.session
            .get_or_try_init(|| async { Ok(Mutex::new(Session::open(&self.paths).await?)) })
            .await
    }
}

pub struct Session {
    agent: Agent,
    conversation: Conversation,
    conversation_loaded: bool,
    pending: Option<PendingExecution>,
    store: Arc<Store>,
    model_id: String,
    db_path: String,
}

impl Session {
    async fn open(paths: &ConfigPaths) -> Result<Self> {
        let config = AppConfig::load(paths).context("Failed to read application configuration")?;
        let registry = ProviderRegistry::from_file(&paths.providers_file)
            .context("Failed to read provider configuration")?;
        let model_id = registry
            .target_id()
            .context("Failed to resolve the current model target")?;
        let db_path = paths.database_file.to_string_lossy().into_owned();
        let store = Arc::new(
            Store::open_with_config(&db_path, &config.database, &config.query)
                .await
                .context("Failed to open the conversation database")?,
        );
        let agent = build_agent(&config, paths, &registry, &model_id, Arc::clone(&store))?;

        let restored = store
            .load_pending_execution(CONVERSATION_ID)
            .await
            .context("Failed to read pending execution")?
            .and_then(|(_, payload)| serde_json::from_str::<PendingExecution>(&payload).ok())
            .filter(|context| !context.pending_tool_calls.is_empty());

        Ok(Self {
            agent,
            conversation: Conversation::from_events(CONVERSATION_ID, Vec::new()),
            conversation_loaded: false,
            pending: restored,
            store,
            model_id,
            db_path,
        })
    }

    pub(crate) fn ensure_configurable(&self) -> Result<()> {
        if self.pending.is_some() {
            bail!(CommandErrorCode::PendingConfirmation);
        }

        Ok(())
    }

    pub(crate) fn store(&self) -> Arc<Store> {
        Arc::clone(&self.store)
    }

    pub(crate) fn replace_agent(&mut self, agent: Agent, model_id: String) {
        self.agent = agent;
        self.model_id = model_id;
    }

    pub fn status(&self) -> AppStatus {
        AppStatus {
            model_id: self.model_id.clone(),
            conversation_id: self.conversation.id.clone(),
            db_path: self.db_path.clone(),
            pending_count: self
                .pending
                .as_ref()
                .map_or(0, |context| context.pending_tool_calls.len()),
        }
    }

    /// 只展示用户和助手的消息；工具调用细节留给确认区。
    /// 待确认执行的事件还没提交到对话，也要一并展示，否则恢复审批时看不到触发它的用户消息。
    pub fn history(&self) -> Vec<ChatMessageView> {
        message_views(&self.conversation.events, self.pending.as_ref())
    }

    /// 只取一页已提交事件；待确认事件只附在最新一页末尾。
    pub async fn history_page(
        &self,
        cursor: Option<ConversationEventCursor>,
        limit: usize,
    ) -> Result<ChatHistoryPage> {
        let latest = cursor.is_none();
        let page = self
            .store
            .load_conversation_events_page(CONVERSATION_ID, cursor, limit)
            .await
            .context("Failed to read conversation history page")?;
        let events = page
            .events
            .iter()
            .map(|json| serde_json::from_str::<Event>(json))
            .collect::<Result<Vec<_>, _>>()
            .context("Failed to parse conversation history page")?;
        let pending = if latest { self.pending.as_ref() } else { None };

        Ok(ChatHistoryPage {
            messages: message_views(&events, pending),
            cursor: page.next_cursor,
            has_more: page.has_more,
        })
    }

    async fn ensure_conversation_loaded(&mut self) -> Result<()> {
        if self.conversation_loaded {
            return Ok(());
        }
        let stored = self
            .store
            .load_conversation_events(CONVERSATION_ID)
            .await
            .context("Failed to read conversation history")?;
        let events = stored
            .iter()
            .map(|json| serde_json::from_str::<Event>(json))
            .collect::<Result<Vec<_>, _>>()
            .context("Failed to parse conversation history")?;
        self.conversation = Conversation::from_events(CONVERSATION_ID, events);
        self.conversation_loaded = true;
        Ok(())
    }

    pub async fn send(&mut self, input: &str) -> Result<ChatOutcome> {
        if self.pending.is_some() {
            bail!(CommandErrorCode::PendingConfirmation);
        }
        self.ensure_conversation_loaded().await?;
        let outcome = self
            .agent
            .run_turn(&mut self.conversation, input)
            .await
            .context("Failed to execute conversation")?;
        Ok(self.settle(outcome))
    }

    pub async fn confirm(&mut self, decisions: Vec<ToolConfirmation>) -> Result<ChatOutcome> {
        self.ensure_conversation_loaded().await?;
        let pending = self.pending.take().context("no pending confirmation")?;
        let execution_id = pending.execution_id.clone();

        // 先把记录从 pending 领取为 running：中途退出后重启不会重放已批准的写入。
        // 只有明确返回“已被领取”才丢弃本地审批；数据库报错时放回，让用户能重试。
        let claimed = match self.store.claim_pending_execution(&execution_id).await {
            Ok(claimed) => claimed,
            Err(err) => {
                self.pending = Some(pending);
                return Err(err).context("Failed to claim pending execution");
            }
        };
        if !claimed {
            bail!(CommandErrorCode::NoPendingExecution);
        }

        let outcome = match self
            .agent
            .resume(&mut self.conversation, pending, decisions)
            .await
        {
            Ok(outcome) => outcome,
            Err(err) => {
                // 批准的工具可能已经写入数据；终止该执行，不能让重试再跑一遍。
                let cleanup = self.store.delete_execution(&execution_id).await;
                let err = anyhow::Error::new(err);
                return Err(match cleanup {
                    Ok(()) => err.context("The execution was terminated; start a new turn."),
                    Err(cleanup_err) => err.context(cleanup_err).context(
                        "Execution and execution-state cleanup failed; reload the application.",
                    ),
                });
            }
        };
        Ok(self.settle(outcome))
    }

    /// 页面重载后重新取回待确认项。
    pub fn pending_confirmations(&self) -> Vec<PendingConfirmation> {
        self.pending
            .as_ref()
            .map(to_confirmations)
            .unwrap_or_default()
    }

    fn settle(&mut self, outcome: AgentOutcome) -> ChatOutcome {
        match outcome {
            AgentOutcome::Completed(result) => {
                self.pending = None;
                ChatOutcome::Completed {
                    output: result.output,
                    steps: result.context.current_step,
                    total_tokens: result.context.usage.total_tokens,
                    messages: self.history(),
                }
            }
            AgentOutcome::Pending(pending) => {
                let confirmations = to_confirmations(&pending);
                let messages = message_views(&self.conversation.events, Some(&pending));
                self.pending = Some(pending);
                ChatOutcome::Pending {
                    confirmations,
                    messages,
                }
            }
        }
    }
}

pub(crate) fn build_agent(
    config: &AppConfig,
    paths: &ConfigPaths,
    registry: &ProviderRegistry,
    model_id: &str,
    store: Arc<Store>,
) -> Result<Agent> {
    let client = build_client(registry, model_id).context("Failed to build the model client")?;
    let instructions = config
        .instructions(paths)
        .context("Failed to read Agent instructions")?;
    let toolbox = into_toolbox(builtin_tools(Arc::clone(&store)))
        .context("Failed to register Agent tools")?;

    Ok(Agent::new(client, model_id, instructions, toolbox, store)
        .with_runtime_config(&config.agent))
}

fn to_confirmations(pending: &PendingExecution) -> Vec<PendingConfirmation> {
    pending
        .pending_tool_calls
        .iter()
        .map(
            |PendingToolCall {
                 confirmation_message,
                 tool_call,
             }| PendingConfirmation {
                tool_call_id: tool_call.tool_call_id.clone(),
                name: tool_call.name.clone(),
                message: confirmation_message.clone(),
            },
        )
        .collect()
}

fn message_views(committed: &[Event], pending: Option<&PendingExecution>) -> Vec<ChatMessageView> {
    committed
        .iter()
        .chain(
            pending
                .into_iter()
                .flat_map(|context| context.events.iter()),
        )
        .flat_map(|event| event.content.iter())
        .filter_map(|item| match item {
            ContentItem::Message { role, content } if role == "user" || role == "assistant" => {
                Some(ChatMessageView {
                    role: role.clone(),
                    content: content.clone(),
                })
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use myrror_agent::{ExecutionContext, agent::ToolCall};

    fn message(role: &str, content: &str) -> ContentItem {
        ContentItem::Message {
            role: role.to_owned(),
            content: content.to_owned(),
        }
    }

    #[test]
    fn history_includes_pending_user_message() {
        let committed = vec![Event::new(
            "past",
            "user",
            vec![message("user", "之前的问题")],
        )];

        let mut pending = ExecutionContext::new();
        pending.add_event(Event::new(
            "current",
            "user",
            vec![message("user", "触发审批的问题")],
        ));
        pending.add_event(Event::new(
            "current",
            "agent",
            vec![
                message("assistant", "我先保存这条观察"),
                ContentItem::ToolCall(ToolCall {
                    tool_call_id: "call-1".into(),
                    name: "save_observation".into(),
                    arguments: serde_json::json!({}),
                }),
            ],
        ));

        let views = message_views(&committed, Some(&pending));
        assert_eq!(views.len(), 3);
        assert_eq!(views[1].role, "user");
        assert_eq!(views[1].content, "触发审批的问题");
        assert_eq!(views[2].role, "assistant");
    }

    async fn configurable_session() -> Session {
        configurable_session_with_store(Arc::new(Store::in_memory().await.unwrap())).await
    }

    async fn configurable_session_with_store(store: Arc<Store>) -> Session {
        let registry = ProviderRegistry::from_json(r#"{"providers":{"p":{"id":"p","name":"Test","providerType":"custom","baseUrl":"https://example.test/v1","apiKey":"test-key","models":[{"id":"test","model":"test"},{"id":"other","model":"other"}]}}}"#).unwrap();
        let config = AppConfig::default();
        let paths = crate::test_paths(std::env::temp_dir().join("myrror-session-test-app.json"));
        let agent = build_agent(
            &config,
            &paths,
            &registry,
            "model:p:test",
            Arc::clone(&store),
        )
        .unwrap();

        Session {
            agent,
            conversation: Conversation::new(),
            conversation_loaded: true,
            pending: None,
            store,
            model_id: "model:p:test".into(),
            db_path: "memory".into(),
        }
    }

    #[tokio::test]
    async fn agent_build_failure_keeps_the_domain_error() {
        let store = Arc::new(Store::in_memory().await.unwrap());
        let paths = crate::test_paths(std::env::temp_dir().join("unused-myrror-error.json"));
        let error = build_agent(
            &AppConfig::default(),
            &paths,
            &ProviderRegistry::default(),
            "missing",
            store,
        )
        .err()
        .unwrap();

        assert_eq!(error.to_string(), "Failed to build the model client");
        assert!(error.downcast_ref::<myrror_agent::AgentError>().is_some());
    }

    #[tokio::test]
    async fn shutdown_does_not_initialize_an_unused_session() {
        let state = AppState::new(crate::test_paths(
            std::env::temp_dir().join("unused-myrror-shutdown.json"),
        ));

        state.finish_shutdown().await;

        assert!(state.session.get().is_none());
        assert!(state.shutdown.is_finished());
        assert!(state.shutdown.operation().await.is_err());
    }

    #[tokio::test]
    async fn shutdown_releases_store_and_preserves_pending_execution() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "myrror-shutdown-{}-{stamp}.sqlite",
            std::process::id()
        ));
        let store = Arc::new(Store::open(&path).await.unwrap());
        store.ensure_conversation(CONVERSATION_ID).await.unwrap();
        store
            .save_execution("pending-shutdown", CONVERSATION_ID, "pending", r"{}")
            .await
            .unwrap();
        let session = configurable_session_with_store(Arc::clone(&store)).await;
        let state = AppState::new(crate::test_paths(
            std::env::temp_dir().join("unused-myrror-shutdown.json"),
        ));
        assert!(state.session.set(Mutex::new(session)).is_ok());

        state.finish_shutdown().await;
        state.finish_shutdown().await;

        assert!(store.query_database(r"select 1", &[]).await.is_err());
        assert!(store.load_pending_execution(CONVERSATION_ID).await.is_err());
        let reopened = Store::open(&path).await.unwrap();
        let pending = reopened
            .load_pending_execution(CONVERSATION_ID)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(pending, ("pending-shutdown".into(), "{}".into()));
        reopened.close().await;
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    #[expect(
        clippy::await_holding_invalid_type,
        reason = "故意持有会话锁，验证并发保存会被拒绝"
    )]
    async fn settings_reject_busy_and_pending_sessions() {
        let state = AppState::new(crate::test_paths(
            std::env::temp_dir().join("unused-myrror-settings.json"),
        ));
        assert!(
            state
                .session
                .set(Mutex::new(configurable_session().await))
                .is_ok()
        );
        let mut session = state.session.get().unwrap().lock().await;

        let input = crate::settings::SaveProviderSettings {
            providers: Vec::new(),
            routes: Default::default(),
            current_target: None,
            revision: String::new(),
        };
        let error = state.save_provider_settings(input).await.err().unwrap();

        assert_eq!(
            error.downcast_ref::<CommandErrorCode>(),
            Some(&CommandErrorCode::Busy)
        );

        session.pending = Some(PendingExecution::new());

        assert!(session.ensure_configurable().is_err());

        drop(session);

        let input = crate::settings::SaveProviderSettings {
            providers: Vec::new(),
            routes: Default::default(),
            current_target: None,
            revision: String::new(),
        };
        let error = state.save_provider_settings(input).await.err().unwrap();

        assert_eq!(
            error.downcast_ref::<CommandErrorCode>(),
            Some(&CommandErrorCode::PendingConfirmation)
        );
    }

    #[tokio::test]
    async fn replacing_agent_keeps_conversation_history() {
        let mut session = configurable_session().await;
        session.conversation.add_event(Event::new(
            "past",
            "user",
            vec![message("user", "keep this conversation")],
        ));
        let before = session.conversation.id.clone();
        let registry = ProviderRegistry::from_json(
            r#"{"providers":{"p":{"id":"p","name":"Test","providerType":"custom","baseUrl":"https://example.test/v1","apiKey":"test-key","models":[{"id":"other","model":"other"}]}}}"#,
        )
        .unwrap();
        let paths = crate::test_paths(std::env::temp_dir().join("unused-myrror-app.json"));
        let agent = build_agent(
            &AppConfig::default(),
            &paths,
            &registry,
            "model:p:other",
            session.store(),
        )
        .unwrap();

        session.replace_agent(agent, "model:p:other".into());

        assert_eq!(session.conversation.id, before);
        assert_eq!(session.history()[0].content, "keep this conversation");
        assert_eq!(session.status().model_id, "model:p:other");
    }
}
