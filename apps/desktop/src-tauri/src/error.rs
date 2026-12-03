//! Tauri 命令边界：保留 Rust 错误链，前端只接收最外层说明。

use serde::{Serialize, Serializer};

pub type CommandResult<T> = Result<T, CommandError>;

#[derive(Debug)]
pub struct CommandError(anyhow::Error);

impl From<anyhow::Error> for CommandError {
    fn from(error: anyhow::Error) -> Self {
        Self(error)
    }
}

impl Serialize for CommandError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;

    #[test]
    fn command_error_serializes_only_the_outer_context() {
        let error = Err::<(), _>(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "internal source detail",
        ))
        .context("读取配置失败")
        .unwrap_err();
        let error = CommandError::from(error);

        assert!(error.0.downcast_ref::<std::io::Error>().is_some());
        assert_eq!(serde_json::to_value(error).unwrap(), "读取配置失败");
    }

    #[test]
    fn validation_errors_keep_the_existing_string_response() {
        let error = CommandError::from(anyhow::anyhow!("请先处理待确认工具。"));

        assert_eq!(serde_json::to_value(error).unwrap(), "请先处理待确认工具。");
    }
}
