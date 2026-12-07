//! Tauri 错误协议：仅公开稳定错误码，内部保留 anyhow 来源链。

use myrror_agent::AgentError;
use serde::{Serialize, Serializer, ser::SerializeStruct};
use std::fmt;

pub type CommandResult<T> = Result<T, CommandError>;

/// 桌面公开错误码，同时可作为 anyhow 的类型化上下文标记。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandErrorCode {
    InvalidInput,
    InvalidProviderCount,
    DuplicateProviderId,
    ConflictingKeyChanges,
    CredentialOriginChanged,
    Busy,
    PendingConfirmation,
    ConfigurationChanged,
    ShuttingDown,
    NoPendingExecution,
    Configuration,
    Model,
    Tool,
    Mcp,
    Retrieval,
    Execution,
    Storage,
    Io,
    Serialization,
    Internal,
}

impl fmt::Display for CommandErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidProviderCount => "Configure between 1 and 128 providers.",
            Self::DuplicateProviderId => "Provider IDs must be unique.",
            Self::ConflictingKeyChanges => {
                "An API key cannot be replaced and cleared at the same time."
            }
            Self::CredentialOriginChanged => {
                "The API origin changed; enter a new API key or explicitly clear the saved key."
            }
            Self::InvalidInput => "Invalid input; check the values and try again.",
            Self::Busy => "A conversation is running; wait before saving settings.",
            Self::PendingConfirmation => "Resolve pending tool confirmations before continuing.",
            Self::ConfigurationChanged => "Configuration changed elsewhere; reload before saving.",
            Self::ShuttingDown => "The application is shutting down.",
            Self::NoPendingExecution => {
                "The execution is no longer awaiting confirmation; start a new turn."
            }
            Self::Configuration => "Invalid configuration.",
            Self::Model => "Model request failed.",
            Self::Tool => "Tool execution failed.",
            Self::Mcp => "MCP service operation failed.",
            Self::Retrieval => "Material retrieval failed.",
            Self::Execution => "Conversation execution failed.",
            Self::Storage => "Storage operation failed.",
            Self::Io => "File or connection operation failed.",
            Self::Serialization => "Data serialization failed.",
            Self::Internal => "Operation failed.",
        })
    }
}

impl std::error::Error for CommandErrorCode {}

#[derive(Debug)]
pub struct CommandError(anyhow::Error);

impl From<anyhow::Error> for CommandError {
    fn from(error: anyhow::Error) -> Self {
        Self(error)
    }
}

impl CommandError {
    fn code(&self) -> CommandErrorCode {
        // 明确的业务标记优先于底层原因；绝不通过中文或英文句子猜测类别。
        if let Some(code) = self.0.downcast_ref::<CommandErrorCode>() {
            return *code;
        }
        if let Some(error) = self.0.downcast_ref::<AgentError>() {
            return match error {
                AgentError::Llm(_) => CommandErrorCode::Model,
                AgentError::Tool(_) => CommandErrorCode::Tool,
                AgentError::Mcp(_) => CommandErrorCode::Mcp,
                AgentError::Retrieval(_) => CommandErrorCode::Retrieval,
                AgentError::Config(_) => CommandErrorCode::Configuration,
                AgentError::Run(_) | AgentError::NotImplemented(_) => CommandErrorCode::Execution,
                AgentError::Store(_) => CommandErrorCode::Storage,
                AgentError::Io(_) => CommandErrorCode::Io,
                AgentError::Json(_) => CommandErrorCode::Serialization,
            };
        }
        if self.0.downcast_ref::<myrror_store::StoreError>().is_some() {
            return CommandErrorCode::Storage;
        }
        if self.0.downcast_ref::<std::io::Error>().is_some() {
            return CommandErrorCode::Io;
        }
        if self.0.downcast_ref::<serde_json::Error>().is_some() {
            return CommandErrorCode::Serialization;
        }
        CommandErrorCode::Internal
    }
}

impl Serialize for CommandError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut payload = serializer.serialize_struct("CommandError", 1)?;
        payload.serialize_field("code", &self.code())?;
        payload.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;

    #[test]
    fn command_error_serializes_only_the_code() {
        let error = Err::<(), _>(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "internal source detail",
        ))
        .context("Failed to read configuration")
        .unwrap_err();
        let error = CommandError::from(error);
        assert!(error.0.downcast_ref::<std::io::Error>().is_some());
        assert_eq!(
            serde_json::to_value(error).unwrap(),
            serde_json::json!({"code":"io"})
        );
    }

    #[test]
    fn unclassified_errors_do_not_guess_codes_from_messages() {
        let error = CommandError::from(anyhow::anyhow!("请先处理待确认工具。"));
        assert_eq!(
            serde_json::to_value(error).unwrap(),
            serde_json::json!({"code":"internal"})
        );
    }

    #[test]
    fn typed_codes_survive_context_and_take_priority_over_sources() {
        let error = Err::<(), _>(std::io::Error::other("private source"))
            .context(CommandErrorCode::Busy)
            .context("Operation is busy")
            .unwrap_err();
        let error = CommandError::from(error);
        assert_eq!(
            serde_json::to_value(error).unwrap(),
            serde_json::json!({"code":"busy"})
        );
    }

    #[test]
    fn agent_categories_survive_anyhow_context() {
        use myrror_agent::error::{McpError, RetrievalError};
        let errors = [
            (
                AgentError::Config("detail".into()),
                CommandErrorCode::Configuration,
            ),
            (
                AgentError::Mcp(McpError::InvalidArguments),
                CommandErrorCode::Mcp,
            ),
            (
                AgentError::Retrieval(RetrievalError::InvalidQueryVector),
                CommandErrorCode::Retrieval,
            ),
        ];
        for (error, expected) in errors {
            let error = anyhow::Error::new(error).context("Operation failed");
            assert_eq!(CommandError::from(error).code(), expected);
        }
    }
}
