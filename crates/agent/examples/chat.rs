//! 终端聊天示例。
//!
//! ```text
//! cargo run -p agent --example chat -- [model-id]
//! ```
//!
//! - 从环境变量读取文件路径，开发构建自动加载 .env；
//! - 从 MYRROR_HOME 主目录读取供应商配置与数据库；
//! - 注册内置工具，跑 `run_turn` / `resume`；
//! - 只打印回答和工具确认，不做流式输出。
//!
//! 这个示例用于把链路跑起来，不是产品入口。

use agent::{
    Agent, AgentOutcome, Conversation, Event, PendingToolCall, ToolConfirmation,
    agent::ToolCall,
    config::{AppConfig, ConfigPaths, init_logging, load_environment},
    llm_router::{ProviderRegistry, build_client},
    tools::{builtin_tools, into_toolbox},
};
use anyhow::{Context, Result};
use myrror_store::Store;
use std::{
    env,
    io::{self, Write},
    sync::Arc,
};

fn main() -> Result<()> {
    load_environment().context("failed to load development environment")?;
    tokio::runtime::Runtime::new()
        .context("failed to create runtime")?
        .block_on(run())
}

async fn run() -> Result<()> {
    let paths = ConfigPaths::from_env().context("failed to locate application configuration")?;
    let config = AppConfig::load(&paths).context("failed to load application configuration")?;
    init_logging(&config.logging).context("failed to initialize logging")?;

    let registry = ProviderRegistry::from_file(&paths.providers_file)
        .context("failed to load provider configuration")?;
    let override_model = env::args()
        .nth(1)
        .or_else(|| env::var("MYRROR_TARGET").ok());
    let model_id = registry
        .target_id(override_model.as_deref())
        .context("failed to resolve model target")?;
    let client = build_client(&registry, &model_id).context("failed to build model client")?;
    let db_path = paths.database_file.to_string_lossy().into_owned();
    let store = Arc::new(
        Store::open_with_config(&db_path, &config.database, &config.query)
            .await
            .with_context(|| format!("failed to open database: {db_path}"))?,
    );
    let toolbox = into_toolbox(builtin_tools(Arc::clone(&store)))
        .context("failed to register agent tools")?;

    let agent = Agent::new(
        client,
        model_id.clone(),
        config
            .instructions(&paths)
            .context("failed to load agent instructions")?,
        toolbox,
        Arc::clone(&store),
    )
    .with_runtime_config(&config.agent);

    let conversation_id = "main";

    let raw_events = store
        .load_conversation_events(conversation_id)
        .await
        .context("failed to load conversation history")?;

    let events = raw_events
        .iter()
        .map(|json| serde_json::from_str::<Event>(json))
        .collect::<Result<_, _>>()
        .context("failed to decode conversation history")?;

    let mut conversation = Conversation::from_events(conversation_id, events);

    println!("Myrror (model {}, db {})", model_id, db_path);
    println!("Type /quit to exit.");

    loop {
        print!("you> ");
        io::stdout()
            .flush()
            .context("failed to flush terminal output")?;

        let mut input = String::new();
        if io::stdin()
            .read_line(&mut input)
            .context("failed to read chat input")?
            == 0
        {
            break;
        }

        let input = input.trim();
        if input.is_empty() {
            continue;
        }
        if input == "/quit" {
            break;
        }

        let mut outcome = agent
            .run_turn(&mut conversation, input)
            .await
            .context("agent turn failed")?;

        loop {
            match outcome {
                AgentOutcome::Completed(result) => {
                    println!("assistant> {}", result.output);
                    println!(
                        "({} steps, {} tokens)",
                        result.context.current_step, result.context.usage.total_tokens
                    );
                    break;
                }
                AgentOutcome::Pending(pending) => {
                    println!("confirmation required:");
                    let mut confirmations = Vec::new();
                    for PendingToolCall {
                        confirmation_message,
                        tool_call:
                            ToolCall {
                                tool_call_id,
                                name,
                                arguments: _,
                            },
                    } in &pending.pending_tool_calls
                    {
                        println!("- {}：{}", name, confirmation_message);
                        print!("approve? (y/n) ");
                        io::stdout()
                            .flush()
                            .context("failed to flush terminal output")?;

                        let mut answer = String::new();
                        io::stdin()
                            .read_line(&mut answer)
                            .context("failed to read tool confirmation")?;

                        let approved = answer.trim().eq_ignore_ascii_case("y");
                        confirmations.push(ToolConfirmation {
                            tool_call_id: tool_call_id.clone(),
                            reason: (!approved).then(|| "denied by user".to_owned()),
                            approved,
                            modified_arguments: None,
                        });
                    }

                    outcome = agent
                        .resume(&mut conversation, pending, confirmations)
                        .await
                        .context("failed to resume confirmed execution")?;
                }
            }
        }
    }

    Ok(())
}
