//! 低成本环境快照：工具注册时读取静态系统信息，调用时仅补充时钟与执行状态。

use super::parse_args;
use crate::{agent::ExecutionContext, error::AgentError, tools::Tool};
use chrono::{Local, SecondsFormat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    sync::{Arc, OnceLock},
    time::Instant,
};
use sysinfo::{MemoryRefreshKind, System};

#[derive(Serialize)]
struct SystemSnapshot {
    os: String,

    os_version: Option<String>,

    arch: &'static str,

    logical_cpu_count: Option<usize>,

    total_memory_bytes: Option<u64>,

    captured_at: String,
}

impl SystemSnapshot {
    fn capture() -> Self {
        let mut system = System::new();
        system.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let total_memory = system.total_memory();

        Self {
            os: std::env::consts::OS.to_owned(),
            os_version: System::os_version(),
            arch: std::env::consts::ARCH,
            logical_cpu_count: std::thread::available_parallelism().ok().map(usize::from),
            total_memory_bytes: (total_memory > 0).then_some(total_memory),
            captured_at: Local::now().to_rfc3339_opts(SecondsFormat::Secs, false),
        }
    }
}

/// 当前时间、缓存的系统参数、工具就绪后的运行时长和当前执行状态。
pub struct GetEnvironmentTool {
    system: Arc<SystemSnapshot>,

    started: Instant,
}

impl GetEnvironmentTool {
    /// 系统参数在进程内只采集一次，不扫描进程、磁盘、网络或目录。
    pub fn new() -> Self {
        static SYSTEM: OnceLock<Arc<SystemSnapshot>> = OnceLock::new();
        static STARTED: OnceLock<Instant> = OnceLock::new();

        Self {
            system: Arc::clone(SYSTEM.get_or_init(|| Arc::new(SystemSnapshot::capture()))),
            started: *STARTED.get_or_init(Instant::now),
        }
    }
}

impl Default for GetEnvironmentTool {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetEnvironmentArgs {}

#[async_trait::async_trait]
impl Tool for GetEnvironmentTool {
    fn name(&self) -> &str {
        "get_environment"
    }

    fn description(&self) -> &str {
        concat!(
            r"Get an immediate environment snapshot: ",
            r"current local/UTC time and UTC offset, cached OS version, ",
            r"architecture, available logical CPU count, total RAM in bytes, ",
            r"Myrror agent version, seconds since environment initialization, ",
            r"and current execution ID/step/token usage. ",
            r"Static system data is captured once at tool initialization; ",
            r"unsupported fields are null. ",
            r"No shell commands, directory exploration, network calls, ",
            r"process scans, CPU utilization sampling or sleeps. ",
            r"UTC offset is not an IANA timezone identifier.",
        )
    }

    fn parameters(&self) -> Value {
        serde_json::json!(schemars::schema_for!(GetEnvironmentArgs))
    }

    async fn execute(
        &self,
        arguments: &Value,
        context: &ExecutionContext,
    ) -> Result<String, AgentError> {
        _ = parse_args::<GetEnvironmentArgs>(arguments)?;

        let now = Local::now();

        serde_json::to_string(&serde_json::json!({
            "time": {
                "local": now.to_rfc3339_opts(SecondsFormat::Secs, false),
                "utc": now.to_utc().to_rfc3339_opts(SecondsFormat::Secs, true),
                "unix_seconds": now.timestamp(),
                "utc_offset_seconds": now.offset().local_minus_utc(),
            },
            "system": self.system,
            "application": {
                "name": "myrror",
                "agent_version": env!("CARGO_PKG_VERSION"),
                "uptime_seconds": self.started.elapsed().as_secs(),
            },
            "execution": {
                "id": context.execution_id,
                "step": context.current_step,
                "token_usage": context.usage,
                "pending_tool_calls": context.pending_tool_calls.len(),
            },
        }))
        .map_err(AgentError::Json)
    }
}
