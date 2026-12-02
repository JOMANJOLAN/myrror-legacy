//! 桌面端会话状态。
//!
//! Agent、对话历史和一次待确认的执行放在同一个可变会话里，由 Tauri 命令串行访问。
//! 模型配置和数据路径沿用命令行示例：根目录的 `config/models.json` 与本地 SQLite。

use myrror_agent::{
    Agent, AgentOutcome, ContentItem, Conversation, Event, PendingExecution, PendingToolCall,
    ToolConfirmation,
    llm_router::{ModelRegistry, build_client, default_db_path, find_model_config},
    tools::{builtin_tools, into_toolbox},
};
use myrror_store::Store;
use serde::Serialize;
use std::{env, sync::Arc};
use tokio::sync::{Mutex, OnceCell};

const CONVERSATION_ID: &str = "main";

const INSTRUCTIONS: &str = "\
你是 Myrror，一个基于个人经历的自省助手。
重要结论要关联具体材料；证据不足时说明缺口，不要编造动机或背景。
保存观察和人物档案需要用户确认；建议要具体、可执行，并说明收益与代价。
";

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
#[derive(Default)]
pub struct AppState {
    session: OnceCell<Mutex<Session>>,
}

impl AppState {
    pub async fn session(&self) -> Result<&Mutex<Session>, String> {
        self.session
            .get_or_try_init(|| async { Ok(Mutex::new(Session::open().await?)) })
            .await
    }
}

pub struct Session {
    agent: Agent,
    conversation: Conversation,
    pending: Option<PendingExecution>,
    store: Arc<Store>,
    model_id: String,
    db_path: String,
}

impl Session {
    async fn open() -> Result<Self, String> {
        let config_path = find_model_config().map_err(|err| err.to_string())?;
        let registry = ModelRegistry::from_file(&config_path).map_err(|err| err.to_string())?;
        let model_id = env::var("MYRROR_MODEL")
            .ok()
            .or_else(|| registry.default_model_id().map(str::to_owned))
            .ok_or_else(|| format!("no models in {}", config_path.display()))?;
        let model_config = registry
            .get(&model_id)
            .ok_or_else(|| format!("model config not found: {model_id}"))?;
        let client = build_client(&registry, &model_id).map_err(|err| err.to_string())?;

        let db_path = env::var("MYRROR_DB")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| default_db_path(&config_path))
            .to_string_lossy()
            .into_owned();
        let store = Arc::new(Store::open(&db_path).await.map_err(|err| err.to_string())?);
        let toolbox =
            into_toolbox(builtin_tools(Arc::clone(&store))).map_err(|err| err.to_string())?;
        let agent = Agent::new(
            client,
            model_config.model.clone(),
            Some(INSTRUCTIONS.to_owned()),
            toolbox,
            Arc::clone(&store),
        );

        let stored = store
            .load_conversation_events(CONVERSATION_ID)
            .await
            .map_err(|err| err.to_string())?;
        let events = stored
            .iter()
            .map(|json| serde_json::from_str::<Event>(json))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| err.to_string())?;

        let restored = store
            .load_pending_execution(CONVERSATION_ID)
            .await
            .map_err(|err| err.to_string())?
            .and_then(|(_, payload)| serde_json::from_str::<PendingExecution>(&payload).ok())
            .filter(|context| !context.pending_tool_calls.is_empty());

        Ok(Self {
            agent,
            conversation: Conversation::from_events(CONVERSATION_ID, events),
            pending: restored,
            store,
            model_id,
            db_path,
        })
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

    pub async fn send(&mut self, input: &str) -> Result<ChatOutcome, String> {
        if self.pending.is_some() {
            return Err("confirm pending tool calls before sending a new message".to_owned());
        }
        let outcome = self
            .agent
            .run_turn(&mut self.conversation, input)
            .await
            .map_err(|err| err.to_string())?;
        Ok(self.settle(outcome))
    }

    pub async fn confirm(
        &mut self,
        decisions: Vec<ToolConfirmation>,
    ) -> Result<ChatOutcome, String> {
        let pending = self
            .pending
            .take()
            .ok_or_else(|| "no pending confirmation".to_owned())?;
        let execution_id = pending.execution_id.clone();

        // 先把记录从 pending 领取为 running：中途退出后重启不会重放已批准的写入。
        // 只有明确返回“已被领取”才丢弃本地审批；数据库报错时放回，让用户能重试。
        let claimed = match self.store.claim_pending_execution(&execution_id).await {
            Ok(claimed) => claimed,
            Err(err) => {
                self.pending = Some(pending);
                return Err(err.to_string());
            }
        };
        if !claimed {
            return Err("execution is no longer pending; please start a new message".to_owned());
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
                return Err(match cleanup {
                    Ok(()) => format!("{err}; execution terminated, please start a new message"),
                    Err(cleanup_err) => {
                        format!("{err}; failed to clean up execution: {cleanup_err}")
                    }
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
}
