//! Agent 执行循环。
//!
//! 调用方持有 [`Conversation`]；`run_turn` 开始一次新执行，`resume` 继续一次
//! 等待确认的执行。执行结束的事件由循环追加到对话里并落库。

use crate::{
    agent::{
        callback::{
            AfterLlmCallback, AfterToolCallback, BeforeLlmCallback, BeforeToolCallback,
            ToolCallView, ToolResultView,
        },
        confirmation::{PendingToolCall, ToolConfirmation},
        context::{ExecutionContext, TokenUsage},
        conversation::Conversation,
        event::{ContentItem, Event, ToolCall, ToolResultStatus},
    },
    config::AgentConfig,
    error::AgentError,
    llm::{ChatMessage, ChatModel, ChatRequest, ChatResponse, Role},
    tools::{Tool, ToolBox},
};
use futures::StreamExt;
use myrror_store::Store;
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

/// 等待确认的一次执行；确认后原样传回 [`Agent::resume`]。
pub type PendingExecution = ExecutionContext;

/// 一次执行的结果。
#[derive(Debug)]
pub struct AgentResult {
    /// 最终回答。
    pub output: String,

    /// 执行上下文（事件、步数、usage）。
    pub context: ExecutionContext,
}

/// 一次执行结束后的去向。
#[derive(Debug)]
pub enum AgentOutcome {
    /// 已给出最终回答。
    Completed(AgentResult),

    /// 有工具调用在等待用户确认。
    Pending(PendingExecution),
}

/// Agent：模型、工具箱、存储与回调。
///
/// 不持有对话；`Conversation` 由调用方传入。
pub struct Agent {
    client: Arc<dyn ChatModel>,

    model: String,
    instructions: Option<String>,

    toolbox: Arc<ToolBox>,
    store: Arc<Store>,

    max_steps: u32,
    max_output_tokens: Option<u32>,
    streaming: bool,

    before_tool_callbacks: Vec<Arc<dyn BeforeToolCallback>>,
    after_tool_callbacks: Vec<Arc<dyn AfterToolCallback>>,

    before_llm_callbacks: Vec<Arc<dyn BeforeLlmCallback>>,
    after_llm_callbacks: Vec<Arc<dyn AfterLlmCallback>>,
}

impl Agent {
    /// 创建 Agent。
    pub fn new(
        client: Arc<dyn ChatModel>,
        model: impl Into<String>,
        instructions: Option<String>,
        toolbox: ToolBox,
        store: Arc<Store>,
    ) -> Self {
        let streaming = client.supports_streaming();
        Self {
            client,

            model: model.into(),
            instructions,

            toolbox: Arc::new(toolbox),
            store,

            max_steps: AgentConfig::default().max_steps,
            max_output_tokens: None,
            streaming,

            before_tool_callbacks: Vec::new(),
            after_tool_callbacks: Vec::new(),

            before_llm_callbacks: Vec::new(),
            after_llm_callbacks: Vec::new(),
        }
    }

    /// 应用入口加载的运行配置；历史与工具箱保持不变。
    pub fn with_runtime_config(mut self, config: &AgentConfig) -> Self {
        self.max_steps = config.max_steps;
        self.max_output_tokens = config.max_output_tokens;

        self
    }

    /// 覆盖是否使用流式（默认跟随模型的 `supports_streaming`）。
    pub fn with_streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// 覆盖最大步数。
    pub fn with_max_steps(mut self, max_steps: u32) -> Self {
        self.max_steps = max_steps;
        self
    }

    /// 挂一个工具调用前的回调。
    pub fn with_before_tool_callback(mut self, callback: Arc<dyn BeforeToolCallback>) -> Self {
        self.before_tool_callbacks.push(callback);
        self
    }

    /// 挂一个工具调用后的回调。
    pub fn with_after_tool_callback(mut self, callback: Arc<dyn AfterToolCallback>) -> Self {
        self.after_tool_callbacks.push(callback);
        self
    }

    /// 挂一个模型请求前的回调。
    pub fn with_before_llm_callback(mut self, callback: Arc<dyn BeforeLlmCallback>) -> Self {
        self.before_llm_callbacks.push(callback);
        self
    }

    /// 挂一个模型调用后的回调。
    pub fn with_after_llm_callback(mut self, callback: Arc<dyn AfterLlmCallback>) -> Self {
        self.after_llm_callbacks.push(callback);
        self
    }

    /// 开始一轮新执行。
    pub async fn run_turn(
        &self,
        conversation: &mut Conversation,
        user_input: &str,
    ) -> Result<AgentOutcome, AgentError> {
        self.run_turn_inner(conversation, user_input, None).await
    }

    /// 开始一轮新执行，并把文本增量交给回调。
    pub async fn run_turn_stream(
        &self,
        conversation: &mut Conversation,
        user_input: &str,
        on_delta: &mut (dyn FnMut(&str) + Send),
    ) -> Result<AgentOutcome, AgentError> {
        self.run_turn_inner(conversation, user_input, Some(on_delta))
            .await
    }

    async fn run_turn_inner(
        &self,
        conversation: &mut Conversation,
        user_input: &str,
        on_delta: Option<&mut (dyn FnMut(&str) + Send)>,
    ) -> Result<AgentOutcome, AgentError> {
        tracing::info!(
            model = %self.model,
            input_chars = user_input.chars().count(),
            "agent turn start"
        );

        let mut context = ExecutionContext::new();
        let execution_id = context.execution_id.clone();

        context.add_event(Event::new(
            execution_id,
            "user",
            vec![ContentItem::Message {
                role: "user".into(),
                content: user_input.into(),
            }],
        ));

        self.drive(conversation, context, None, on_delta).await
    }

    /// 继续一次等待确认的执行。
    pub async fn resume(
        &self,
        conversation: &mut Conversation,
        pending: PendingExecution,
        confirmations: Vec<ToolConfirmation>,
    ) -> Result<AgentOutcome, AgentError> {
        self.resume_inner(conversation, pending, confirmations, None)
            .await
    }

    /// 继续一次等待确认的执行，并把文本增量交给回调。
    pub async fn resume_stream(
        &self,
        conversation: &mut Conversation,
        pending: PendingExecution,
        confirmations: Vec<ToolConfirmation>,
        on_delta: &mut (dyn FnMut(&str) + Send),
    ) -> Result<AgentOutcome, AgentError> {
        self.resume_inner(conversation, pending, confirmations, Some(on_delta))
            .await
    }

    async fn resume_inner(
        &self,
        conversation: &mut Conversation,
        pending: PendingExecution,
        confirmations: Vec<ToolConfirmation>,
        on_delta: Option<&mut (dyn FnMut(&str) + Send)>,
    ) -> Result<AgentOutcome, AgentError> {
        tracing::info!(
            execution_id = %pending.execution_id,
            confirmations = confirmations.len(),
            "agent resume"
        );
        let mut context = pending;
        self.apply_confirmations(&mut context, confirmations)
            .await?;
        let execution_id = context.execution_id.clone();
        self.drive(conversation, context, Some(execution_id), on_delta)
            .await
    }

    async fn drive(
        &self,
        conversation: &mut Conversation,
        mut context: ExecutionContext,
        resumed: Option<String>,
        mut on_delta: Option<&mut (dyn FnMut(&str) + Send)>,
    ) -> Result<AgentOutcome, AgentError> {
        self.store
            .ensure_conversation(&conversation.id)
            .await
            .map_err(AgentError::Store)?;

        tracing::debug!(
            conversation = %conversation.id,
            execution_id = %context.execution_id,
            "agent drive start"
        );

        loop {
            if context.current_step >= self.max_steps {
                tracing::warn!(
                    steps = context.current_step,
                    max_steps = self.max_steps,
                    "max steps reached"
                );

                return Err(AgentError::Run(format!(
                    "max steps exceeded: {}",
                    self.max_steps
                )));
            }

            let messages = self.build_messages(conversation, &context);
            let tools = self.toolbox.values().map(|tool| tool.spec()).collect();

            let mut request = ChatRequest {
                model: self.model.clone(),
                messages,
                tools,
                max_tokens: self.max_output_tokens,
            };

            for callback in &self.before_llm_callbacks {
                callback.call(&context, &mut request).await;
            }

            tracing::debug!(
                model = %self.model,
                step = context.current_step,
                messages = request.messages.len(),
                tools = request.tools.len(),
                streaming = self.streaming,
                "llm request"
            );

            let response = if self.streaming {
                match on_delta.as_mut() {
                    Some(callback) => self.consume_stream(request, &mut **callback).await?,
                    None => {
                        let mut sink = |_text: &str| {};
                        self.consume_stream(request, &mut sink).await?
                    }
                }
            } else {
                let response = self.client.complete(request).await?;
                if let (Some(content), Some(callback)) =
                    (response.content.as_deref(), on_delta.as_mut())
                {
                    (**callback)(content);
                }
                response
            };

            for callback in &self.after_llm_callbacks {
                callback.call(&context, &response).await;
            }

            context.usage += response.usage;

            tracing::debug!(
                step = context.current_step,
                tool_calls = response.tool_calls.len(),
                total_tokens = context.usage.total_tokens,
                "llm response"
            );

            let execution_id = context.execution_id.clone();
            let mut items = Vec::new();

            if let Some(content) = response
                .content
                .as_ref()
                .filter(|content| !content.is_empty())
            {
                items.push(ContentItem::Message {
                    role: "assistant".into(),
                    content: content.clone(),
                });
            }

            for call in &response.tool_calls {
                items.push(ContentItem::ToolCall(call.clone()));
            }
            context.add_event(Event::new(execution_id, "agent", items));

            if response.tool_calls.is_empty() {
                let output = response.content.unwrap_or_default();
                context.final_result = Some(output.clone());
                self.commit(conversation, &context).await?;

                if let Some(id) = resumed {
                    self.store
                        .delete_execution(&id)
                        .await
                        .map_err(AgentError::Store)?;
                }

                tracing::info!(
                    steps = context.current_step,
                    total_tokens = context.usage.total_tokens,
                    "agent completed"
                );

                return Ok(AgentOutcome::Completed(AgentResult { output, context }));
            }

            for call in response.tool_calls {
                let Some(tool) = self.toolbox.get(&call.name) else {
                    tracing::warn!(tool = %call.name, "tool not found");

                    let event = tool_result_event(
                        &context,
                        &call,
                        ToolResultStatus::Error,
                        format!("tool not found: {}", call.name),
                    );

                    context.add_event(event);
                    continue;
                };

                if tool.requires_confirmation() {
                    tracing::debug!(tool = %call.name, "tool awaiting confirmation");

                    context.pending_tool_calls.push(PendingToolCall {
                        confirmation_message: tool.confirmation_message(&call.arguments),
                        tool_call: call,
                    });

                    continue;
                }

                tracing::debug!(tool = %call.name, "executing tool");

                let (status, content) = self.execute_tool(tool.as_ref(), &call, &context).await;

                tracing::debug!(
                    tool = %call.name,
                    status = ?status,
                    chars = content.chars().count(),
                    "tool result"
                );

                let event = tool_result_event(&context, &call, status, content);
                context.add_event(event);
            }

            if !context.pending_tool_calls.is_empty() {
                let payload = serde_json::to_string(&context).map_err(AgentError::Json)?;

                self.store
                    .save_execution(&context.execution_id, &conversation.id, "pending", &payload)
                    .await
                    .map_err(AgentError::Store)?;

                tracing::info!(
                    execution_id = %context.execution_id,
                    pending = context.pending_tool_calls.len(),
                    "waiting for confirmation"
                );

                return Ok(AgentOutcome::Pending(context));
            }

            context.increment_step();
        }
    }

    async fn apply_confirmations(
        &self,
        context: &mut ExecutionContext,
        confirmations: Vec<ToolConfirmation>,
    ) -> Result<(), AgentError> {
        let pending = std::mem::take(&mut context.pending_tool_calls);

        for PendingToolCall { tool_call, .. } in pending {
            let confirmation = confirmations
                .iter()
                .find(|confirmation| confirmation.tool_call_id == tool_call.tool_call_id);

            let Some(confirmation) = confirmation else {
                tracing::warn!(tool = %tool_call.name, "missing confirmation, denied");

                let event = tool_result_event(
                    context,
                    &tool_call,
                    ToolResultStatus::Error,
                    "missing confirmation; denied by default".into(),
                );

                context.add_event(event);
                continue;
            };

            if !confirmation.approved {
                tracing::info!(tool = %tool_call.name, "tool denied by user");

                let reason = confirmation
                    .reason
                    .clone()
                    .unwrap_or_else(|| "denied by user".into());

                let event = tool_result_event(context, &tool_call, ToolResultStatus::Error, reason);
                context.add_event(event);
                continue;
            }
            tracing::debug!(tool = %tool_call.name, "tool approved");

            let arguments = confirmation
                .modified_arguments
                .as_ref()
                .map(|map| Value::Object(map.clone()))
                .unwrap_or_else(|| tool_call.arguments.clone());

            let call = ToolCall {
                tool_call_id: tool_call.tool_call_id.clone(),
                name: tool_call.name.clone(),
                arguments,
            };

            let Some(tool) = self.toolbox.get(&call.name) else {
                tracing::warn!(tool = %call.name, "tool not found after approval");

                let event = tool_result_event(
                    context,
                    &call,
                    ToolResultStatus::Error,
                    format!("tool not found: {}", call.name),
                );

                context.add_event(event);
                continue;
            };

            tracing::debug!(tool = %call.name, "executing approved tool");

            let (status, content) = self.execute_tool(tool.as_ref(), &call, context).await;

            tracing::debug!(
                tool = %call.name,
                status = ?status,
                chars = content.chars().count(),
                "tool result"
            );

            let event = tool_result_event(context, &call, status, content);
            context.add_event(event);
        }

        Ok(())
    }

    async fn execute_tool(
        &self,
        tool: &dyn Tool,
        call: &ToolCall,
        context: &ExecutionContext,
    ) -> (ToolResultStatus, String) {
        let view = ToolCallView {
            tool_call_id: &call.tool_call_id,
            name: &call.name,
            arguments: &call.arguments,
        };

        for callback in &self.before_tool_callbacks {
            if let Some(reason) = callback.call(context, view).await {
                return (ToolResultStatus::Error, reason);
            }
        }

        let (mut status, mut content) = match tool.execute(&call.arguments, context).await {
            Ok(content) => (ToolResultStatus::Success, content),
            Err(err) => (ToolResultStatus::Error, err.to_string()),
        };

        for callback in &self.after_tool_callbacks {
            let view = ToolResultView {
                tool_call_id: &call.tool_call_id,
                name: &call.name,
                status,
                content: &content,
            };

            if let Some((new_status, new_content)) = callback.call(context, view).await {
                status = new_status;
                content = new_content;
            }
        }

        (status, content)
    }

    async fn consume_stream(
        &self,
        request: ChatRequest,
        on_delta: &mut (dyn FnMut(&str) + Send),
    ) -> Result<ChatResponse, AgentError> {
        let mut stream = self.client.stream(request).await?;
        let mut content = String::new();
        let mut usage = TokenUsage::default();
        let mut calls = BTreeMap::<_, ToolCallAccumulator>::new();

        while let Some(delta) = stream.next().await {
            let delta = delta?;
            if let Some(text) = delta.content {
                content.push_str(&text);
                on_delta(&text);
            }
            if let Some(value) = delta.usage {
                usage = value;
            }

            for call in delta.tool_calls {
                let accumulator = calls.entry(call.index).or_default();
                if let Some(id) = call.id {
                    accumulator.id = Some(id);
                }
                if let Some(name) = call.name {
                    accumulator.name = Some(name);
                }
                if let Some(arguments) = call.arguments {
                    accumulator.arguments.push_str(&arguments);
                }
            }
        }

        let tool_calls = calls
            .into_values()
            .filter_map(|accumulator| {
                let id = accumulator.id?;
                let name = accumulator.name?;

                let arguments = if accumulator.arguments.is_empty() {
                    Value::Null
                } else {
                    serde_json::from_str::<Value>(&accumulator.arguments)
                        .unwrap_or(Value::String(accumulator.arguments))
                };

                Some(ToolCall {
                    tool_call_id: id,
                    name,
                    arguments,
                })
            })
            .collect::<Vec<_>>();

        tracing::debug!(
            chars = content.chars().count(),
            tool_calls = tool_calls.len(),
            "stream finished"
        );

        Ok(ChatResponse {
            content: (!content.is_empty()).then_some(content),
            tool_calls,
            usage,
        })
    }

    fn build_messages(
        &self,
        conversation: &Conversation,
        context: &ExecutionContext,
    ) -> Vec<ChatMessage> {
        let mut messages = Vec::new();

        if let Some(instructions) = &self.instructions {
            messages.push(ChatMessage::system(instructions.clone()));
        }

        append_events(&conversation.events, &mut messages);
        append_events(&context.events, &mut messages);

        messages
    }

    async fn commit(
        &self,
        conversation: &mut Conversation,
        context: &ExecutionContext,
    ) -> Result<(), AgentError> {
        tracing::debug!(
            conversation_id = %conversation.id,
            events = context.events.len(),
            "committing conversation events"
        );

        let mut pairs = Vec::new();

        for event in &context.events {
            pairs.push((
                event.id.clone(),
                serde_json::to_string(event).map_err(AgentError::Json)?,
            ));

            conversation.add_event(event.clone());
        }

        self.store
            .append_conversation_events(&conversation.id, &pairs)
            .await
            .map_err(AgentError::Store)?;

        Ok(())
    }
}

#[derive(Default)]
struct ToolCallAccumulator {
    id: Option<String>,
    name: Option<String>,
    arguments: String,
}

fn append_events(events: &[Event], messages: &mut Vec<ChatMessage>) {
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

fn tool_result_event(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        llm::{ChatDelta, ChatResponse, ChatStream},
        tools::{into_toolbox, tool::ToolSpec},
    };
    use std::{collections::VecDeque, sync::Mutex};

    struct FakeModel {
        responses: Mutex<VecDeque<ChatResponse>>,
    }

    impl FakeModel {
        fn new(responses: Vec<ChatResponse>) -> Self {
            Self {
                responses: Mutex::new(responses.into()),
            }
        }
    }

    #[async_trait::async_trait]
    impl ChatModel for FakeModel {
        fn supports_streaming(&self) -> bool {
            false
        }

        async fn complete(&self, _request: ChatRequest) -> Result<ChatResponse, AgentError> {
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .ok_or_else(|| AgentError::Run("no queued response".into()))
        }

        async fn stream(&self, _request: ChatRequest) -> Result<ChatStream, AgentError> {
            Err(AgentError::NotImplemented(
                "streaming not implemented in tests".into(),
            ))
        }
    }

    struct EchoTool {
        confirm: bool,
    }

    struct StreamingModel {
        deltas: Vec<ChatDelta>,
    }

    #[async_trait::async_trait]
    impl ChatModel for StreamingModel {
        fn supports_streaming(&self) -> bool {
            true
        }

        async fn complete(&self, _request: ChatRequest) -> Result<ChatResponse, AgentError> {
            Err(AgentError::Run(
                "test model does not support complete".into(),
            ))
        }

        async fn stream(&self, _request: ChatRequest) -> Result<ChatStream, AgentError> {
            Ok(Box::pin(futures::stream::iter(
                self.deltas.clone().into_iter().map(Ok),
            )))
        }
    }

    #[async_trait::async_trait]
    impl Tool for EchoTool {
        fn name(&self) -> &str {
            "echo"
        }

        fn description(&self) -> &str {
            "returns a fixed string"
        }

        fn parameters(&self) -> Value {
            serde_json::json!({"type": "object", "properties": {}})
        }

        async fn execute(
            &self,
            _arguments: &Value,
            _context: &ExecutionContext,
        ) -> Result<String, AgentError> {
            Ok("echo-ok".into())
        }

        fn requires_confirmation(&self) -> bool {
            self.confirm
        }

        fn spec(&self) -> ToolSpec {
            ToolSpec {
                name: self.name().into(),
                description: self.description().into(),
                parameters: self.parameters(),
            }
        }
    }

    fn chat_response(content: &str) -> ChatResponse {
        ChatResponse {
            content: Some(content.into()),
            tool_calls: Vec::new(),
            usage: Default::default(),
        }
    }

    fn tool_call_response() -> ChatResponse {
        ChatResponse {
            content: None,
            tool_calls: vec![ToolCall {
                tool_call_id: "call-1".into(),
                name: "echo".into(),
                arguments: serde_json::json!({}),
            }],
            usage: Default::default(),
        }
    }

    async fn setup(
        responses: Vec<ChatResponse>,
        toolbox: ToolBox,
    ) -> (Agent, Arc<Store>, Conversation) {
        let store = Arc::new(Store::in_memory().await.unwrap());
        let model: Arc<dyn ChatModel> = Arc::new(FakeModel::new(responses));
        let agent = Agent::new(model, "fake", None, toolbox, Arc::clone(&store));

        (agent, store, Conversation::new())
    }

    #[derive(Default)]
    struct RecordingCallback {
        seen: Mutex<Vec<String>>,
    }

    #[async_trait::async_trait]
    impl AfterLlmCallback for RecordingCallback {
        async fn call(&self, _context: &ExecutionContext, response: &ChatResponse) {
            self.seen
                .lock()
                .unwrap()
                .push(response.content.clone().unwrap_or_default());
        }
    }

    struct RequestLimits;

    #[async_trait::async_trait]
    impl BeforeLlmCallback for RequestLimits {
        async fn call(&self, _context: &ExecutionContext, request: &mut ChatRequest) {
            assert_eq!(request.max_tokens, Some(77));
        }
    }

    #[tokio::test]
    async fn runtime_config_controls_output_tokens_and_step_budget() {
        let toolbox = into_toolbox(vec![Box::new(EchoTool { confirm: false })]).unwrap();
        let (agent, _store, mut conversation) = setup(
            vec![tool_call_response(), chat_response("should not be reached")],
            toolbox,
        )
        .await;
        let config = crate::config::AgentConfig {
            max_steps: 1,
            max_output_tokens: Some(77),
            ..Default::default()
        };
        let agent = agent
            .with_runtime_config(&config)
            .with_before_llm_callback(Arc::new(RequestLimits));
        let error = agent
            .run_turn(&mut conversation, "ping")
            .await
            .err()
            .unwrap();

        assert!(error.to_string().contains("max steps exceeded: 1"));
    }

    #[tokio::test]
    async fn after_llm_callback_sees_response() {
        let (agent, _store, mut conversation) =
            setup(vec![chat_response("hello")], ToolBox::new()).await;

        let callback = Arc::new(RecordingCallback::default());
        let agent = agent.with_after_llm_callback(callback.clone());

        let outcome = agent.run_turn(&mut conversation, "ping").await.unwrap();
        assert!(matches!(outcome, AgentOutcome::Completed(_)));

        let seen = callback.seen.lock().unwrap();
        assert_eq!(seen.as_slice(), ["hello"]);
    }

    #[tokio::test]
    async fn streams_content_deltas() {
        let store = Arc::new(Store::in_memory().await.unwrap());
        let model: Arc<dyn ChatModel> = Arc::new(StreamingModel {
            deltas: vec![
                ChatDelta {
                    content: Some("he".into()),
                    tool_calls: Vec::new(),
                    usage: None,
                },
                ChatDelta {
                    content: Some("llo".into()),
                    tool_calls: Vec::new(),
                    usage: None,
                },
            ],
        });

        let agent = Agent::new(model, "fake", None, ToolBox::new(), store);

        let mut conversation = Conversation::new();
        let mut collected = String::new();

        let outcome = agent
            .run_turn_stream(&mut conversation, "ping", &mut |delta| {
                collected.push_str(delta);
            })
            .await
            .unwrap();

        assert_eq!(collected, "hello");

        match outcome {
            AgentOutcome::Completed(result) => assert_eq!(result.output, "hello"),
            AgentOutcome::Pending(_) => panic!("should not wait for confirmation"),
        }
    }

    #[tokio::test]
    async fn completes_and_persists() {
        let (agent, store, mut conversation) =
            setup(vec![chat_response("hello")], ToolBox::new()).await;

        let outcome = agent.run_turn(&mut conversation, "ping").await.unwrap();
        match outcome {
            AgentOutcome::Completed(result) => assert_eq!(result.output, "hello"),
            AgentOutcome::Pending(_) => panic!("should not wait for confirmation"),
        }
        assert!(!conversation.events.is_empty());

        let events = store
            .load_conversation_events(&conversation.id)
            .await
            .unwrap();
        assert!(!events.is_empty());
    }

    #[tokio::test]
    async fn executes_tool_and_continues() {
        let toolbox = into_toolbox(vec![Box::new(EchoTool { confirm: false })]).unwrap();

        let (agent, _, mut conversation) =
            setup(vec![tool_call_response(), chat_response("done")], toolbox).await;

        let outcome = agent
            .run_turn(&mut conversation, "use the tool")
            .await
            .unwrap();

        match outcome {
            AgentOutcome::Completed(result) => assert_eq!(result.output, "done"),
            AgentOutcome::Pending(_) => panic!("should not wait for confirmation"),
        }

        assert!(conversation.events.iter().any(|event| {
            event
                .content
                .iter()
                .any(|item| matches!(item, ContentItem::ToolResult { .. }))
        }));
    }

    #[tokio::test]
    async fn pauses_for_confirmation_and_resumes() {
        let toolbox = into_toolbox(vec![Box::new(EchoTool { confirm: true })]).unwrap();
        let (agent, store, mut conversation) = setup(
            vec![tool_call_response(), chat_response("confirmed")],
            toolbox,
        )
        .await;

        let pending = match agent
            .run_turn(&mut conversation, "use the tool")
            .await
            .unwrap()
        {
            AgentOutcome::Pending(pending) => pending,
            AgentOutcome::Completed(_) => panic!("should wait for confirmation"),
        };
        assert_eq!(pending.pending_tool_calls.len(), 1);

        let saved = store.load_execution(&pending.execution_id).await.unwrap();
        assert!(saved.is_some());

        let outcome = agent
            .resume(
                &mut conversation,
                pending,
                vec![ToolConfirmation {
                    tool_call_id: "call-1".into(),
                    reason: None,
                    approved: true,
                    modified_arguments: None,
                }],
            )
            .await
            .unwrap();

        match outcome {
            AgentOutcome::Completed(result) => assert_eq!(result.output, "confirmed"),
            AgentOutcome::Pending(_) => panic!("should not wait again after confirmation"),
        }
    }

    #[test]
    fn duplicate_tool_names_are_rejected() {
        let result = into_toolbox(vec![
            Box::new(EchoTool { confirm: false }),
            Box::new(EchoTool { confirm: false }),
        ]);
        assert!(result.is_err());
    }
}
