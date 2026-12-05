//! 从 MYRROR_HOME 派生固定文件位置，并提供配置保存所需的单文件替换。

use crate::AgentError;
use serde::Serialize;
use std::{
    env, fs,
    io::{self, Write},
    path::{self, Path, PathBuf},
};
use uuid::Uuid;

/// 主目录内的固定文件位置；业务模块使用解析后的路径，不重复读取环境。
#[derive(Debug, Clone)]
pub struct ConfigPaths {
    pub app_file: PathBuf,

    pub providers_file: PathBuf,

    pub database_file: PathBuf,

    /// 主目录内的外部提示词路径；未指定或文件不存在时使用内置提示词。
    pub instructions_file: Option<PathBuf>,
}

impl ConfigPaths {
    /// 仅从 MYRROR_HOME 读取主目录；相对目录以进程工作目录为基准。
    pub fn from_env() -> Result<Self, AgentError> {
        let home = environment_path("MYRROR_HOME")?;

        let paths = Self {
            app_file: home.join("config/app.json"),
            providers_file: home.join("config/providers.json"),
            database_file: home.join("myrror.db"),
            instructions_file: Some(home.join("config/prompts/reflection.md")),
        };
        paths.validate()?;

        Ok(paths)
    }

    /// 保存目标不得共用文件；不再做目录发现或文件身份推断。
    pub fn validate(&self) -> Result<(), AgentError> {
        if self.app_file == self.providers_file
            || self.app_file == self.database_file
            || self.providers_file == self.database_file
        {
            return Err(AgentError::Config(
                "application, provider and database files must use distinct paths".into(),
            ));
        }

        Ok(())
    }
}

fn environment_path(name: &str) -> Result<PathBuf, AgentError> {
    let value = env::var_os(name)
        .filter(|value| !value.to_string_lossy().trim().is_empty())
        .ok_or_else(|| AgentError::Config(format!("{name} must be set to a nonempty file path")))?;

    path::absolute(value).map_err(AgentError::Io)
}

/// 入口在创建后台线程前调用。开发时加载 .env，已设置的进程环境变量优先。
/// 发布构建不读取 .env；缺少开发文件可以使用进程环境，文件格式错误则返回错误。
pub fn load_environment() -> Result<(), AgentError> {
    #[cfg(debug_assertions)]
    match dotenvy::dotenv() {
        Ok(_) => {}
        Err(error) if error.not_found() => {}
        Err(_) => {
            return Err(AgentError::Config(
                "failed to load .env; check its format and permissions".into(),
            ));
        }
    }

    Ok(())
}

/// 将值序列化为带末尾换行的格式化 JSON，再使用同目录临时文件替换目标。
pub fn write_json(path: &Path, value: &impl Serialize) -> Result<(), AgentError> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(AgentError::Json)?;
    bytes.push(b'\n');

    write_bytes(path, &bytes)
}

/// 通过同目录临时文件替换目标，避免直接写入目标文件时暴露不完整内容。
///
/// 顺序为创建临时文件、写入全部字节、sync_all、关闭文件、rename 替换目标。
/// 临时文件与目标位于同一目录，避免跨文件系统移动；Unix 临时文件权限限制为当前用户读写。
/// 发生错误时尽力清理临时文件，原始错误仍返回调用方。
///
/// 本函数不提供写入互斥或多文件事务；桌面设置保存由调用方持有 settings_lock 串行化。
/// sync_all 只同步临时文件，未同步父目录，不承诺突然断电后目录项替换仍已持久化。
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), AgentError> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(AgentError::Io)?;

    let temporary = parent.join(format!(".myrror-config-{}.tmp", Uuid::new_v4()));
    let result = (|| -> io::Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);

        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options.open(&temporary)?;

        file.write_all(bytes)?;
        file.sync_all()?;

        // Windows 下也必须先释放文件句柄，再执行路径替换。
        drop(file);

        fs::rename(&temporary, path)?;

        Ok(())
    })();

    if result.is_err() {
        _ = fs::remove_file(&temporary);
    }

    result.map_err(AgentError::Io)
}
