//! 终端聊天示例。
//!
//! ```text
//! cargo run -p agent --example chat -- [model-id]
//! ```
//!
//! - 读取 `config/models.json`（格式见 `config/models.json.example`）；
//! - 打开 `myrror.db`（可用 `MYRROR_DB` 覆盖）；
//! - 注册内置工具，跑 `run_turn` / `resume`；
//! - 只打印回答和工具确认，不做流式输出。
//!
//! 这个示例用于把链路跑起来，不是产品入口。

use agent::{
    Agent, AgentOutcome, Conversation, Event, PendingToolCall, ToolConfirmation,
    agent::ToolCall,
    llm_router::{ModelRegistry, build_client, default_db_path, find_model_config},
    tools::{builtin_tools, into_toolbox},
};
use myrror_store::Store;
use std::{
    env,
    io::{self, Write},
    path::PathBuf,
    sync::Arc,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_max_level(tracing_subscriber::filter::LevelFilter::INFO)
        .init();

    let config_path = find_model_config()?;
    let registry = ModelRegistry::from_file(&config_path)?;

    let model_id = env::args()
        .nth(1)
        .or_else(|| env::var("MYRROR_MODEL").ok())
        .or_else(|| registry.default_model_id().map(str::to_owned))
        .ok_or("no models in config/models.json")?;

    let model_config = registry
        .get(&model_id)
        .ok_or_else(|| format!("model config not found: {model_id}"))?;

    let client = build_client(&registry, &model_id)?;

    let db_path = env::var("MYRROR_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_db_path(&config_path))
        .to_string_lossy()
        .into_owned();

    let store = Arc::new(Store::open(&db_path).await?);

    let toolbox = into_toolbox(builtin_tools(Arc::clone(&store)))?;

    let instructions = Some(
        concat!(
            "You are Myrror, a self-reflection assistant.\n",
            "Cite original messages for important conclusions.\n",
            "State evidence gaps instead of inventing.\n",
            "Use tools to save observations or profile facts only with user confirmation.\n"
        )
        .into(),
    );

    let agent = Agent::new(
        client,
        model_config.model.clone(),
        instructions,
        toolbox,
        Arc::clone(&store),
    );

    let conversation_id = "main";

    let raw_events = store.load_conversation_events(conversation_id).await?;

    let events = raw_events
        .iter()
        .map(|json| serde_json::from_str::<Event>(json))
        .collect::<Result<_, _>>()?;

    let mut conversation = Conversation::from_events(conversation_id, events);

    println!("Myrror (model {model_id}, db {db_path})");
    println!("Type /quit to exit.");

    loop {
        print!("you> ");
        io::stdout().flush()?;

        let mut input = String::new();
        if io::stdin().read_line(&mut input)? == 0 {
            break;
        }

        let input = input.trim();
        if input.is_empty() {
            continue;
        }
        if input == "/quit" {
            break;
        }

        let mut outcome = agent.run_turn(&mut conversation, input).await?;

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
                        io::stdout().flush()?;

                        let mut answer = String::new();
                        io::stdin().read_line(&mut answer)?;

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
                        .await?;
                }
            }
        }
    }

    Ok(())
}
