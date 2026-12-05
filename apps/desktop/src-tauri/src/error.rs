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
    CredentialEnvironmentChanged,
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
            Self::InvalidProviderCount => "请配置 1 至 128 个供应商。",
            Self::DuplicateProviderId => "供应商 ID 不能重复。",
            Self::CredentialEnvironmentChanged => {
                "修改 API URL 的站点时，必须移除或更换原密钥环境变量。"
            }
            Self::ConflictingKeyChanges => "不能同时替换和清除 API Key。",
            Self::CredentialOriginChanged => {
                "API URL 的站点已改变，请填写新 API Key 或明确清除原密钥。"
            }
            Self::InvalidInput => "输入无效，请检查后重试。",
            Self::Busy => "对话正在运行，请结束后再保存设置。",
            Self::PendingConfirmation => "请先处理待确认工具，再继续操作。",
            Self::ConfigurationChanged => "配置已被其他操作修改，请重新加载后再保存。",
            Self::ShuttingDown => "应用正在退出，请稍候。",
            Self::NoPendingExecution => "执行已不再等待确认，请重新发起对话。",
            Self::Configuration => "配置无效。",
            Self::Model => "模型调用失败。",
            Self::Tool => "工具执行失败。",
            Self::Mcp => "MCP 服务操作失败。",
            Self::Retrieval => "材料检索失败。",
            Self::Execution => "对话执行失败。",
            Self::Storage => "数据存储操作失败。",
            Self::Io => "文件或连接操作失败。",
            Self::Serialization => "数据格式处理失败。",
            Self::Internal => "操作失败。",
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
        .context("读取配置失败")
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
            let error = anyhow::Error::new(error).context("操作失败");
            assert_eq!(CommandError::from(error).code(), expected);
        }
    }
}
