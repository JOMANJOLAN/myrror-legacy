//! 配置路径发现与单文件原子写入。

use crate::{AgentError, config::AppConfig};
use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct ConfigPaths {
    pub app_file: PathBuf,

    pub providers_override: Option<PathBuf>,
}

impl ConfigPaths {
    pub fn at(path: impl AsRef<Path>) -> Result<Self, AgentError> {
        Ok(Self {
            app_file: std::path::absolute(path).map_err(AgentError::Io)?,
            providers_override: None,
        })
    }

    pub fn discover(fallback_directory: Option<&Path>) -> Result<Self, AgentError> {
        let providers_override = std::env::var_os("MYRROR_PROVIDERS")
            .map(std::path::absolute)
            .transpose()
            .map_err(AgentError::Io)?;
        let app_file = if let Some(path) = std::env::var_os("MYRROR_CONFIG") {
            std::path::absolute(path).map_err(AgentError::Io)?
        } else if let Some(providers) = &providers_override {
            providers
                .parent()
                .unwrap_or(Path::new("."))
                .join("app.json")
        } else {
            let cwd = std::env::current_dir().map_err(AgentError::Io)?;
            let project = cwd.ancestors().map(|dir| dir.join("config")).find(|dir| {
                ["app.json", "providers.json", "providers.json.example"]
                    .iter()
                    .any(|name| dir.join(name).is_file())
            });

            project
                .or_else(|| fallback_directory.map(Path::to_path_buf))
                .unwrap_or_else(|| cwd.join("config"))
                .join("app.json")
        };

        Ok(Self {
            app_file,
            providers_override,
        })
    }

    /// 应用、供应商和数据库必须使用不同文件，避免首次保存覆盖另一类配置。
    pub fn validate_files(&self, config: &AppConfig) -> Result<(), AgentError> {
        fn resolved(path: &Path) -> Result<PathBuf, AgentError> {
            if let Ok(path) = fs::canonicalize(path) {
                return Ok(path);
            }
            if let Some(parent) = path.parent()
                && let Ok(parent) = fs::canonicalize(parent)
                && let Some(name) = path.file_name()
            {
                return Ok(parent.join(name));
            }
            std::path::absolute(path).map_err(AgentError::Io)
        }
        let paths = [
            &self.app_file,
            &self.providers_file(config),
            &self.database_file(config),
        ]
        .into_iter()
        .map(|path| resolved(path))
        .collect::<Result<Vec<_>, _>>()?;
        for (index, path) in paths.iter().enumerate() {
            for other in &paths[index + 1..] {
                #[cfg(windows)]
                let equal = path
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&other.to_string_lossy());
                #[cfg(not(windows))]
                let equal = path == other;
                if equal {
                    return Err(AgentError::Config(
                        "application, provider and database files must use distinct paths".into(),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn resolve(&self, path: impl AsRef<Path>) -> PathBuf {
        let path = path.as_ref();

        if path.is_absolute() {
            path.to_owned()
        } else {
            self.directory().join(path)
        }
    }

    pub fn directory(&self) -> &Path {
        self.app_file.parent().unwrap_or(Path::new("."))
    }

    pub fn providers_file(&self, config: &AppConfig) -> PathBuf {
        self.providers_override
            .clone()
            .unwrap_or_else(|| self.resolve(&config.agent.providers_file))
    }

    pub fn database_file(&self, config: &AppConfig) -> PathBuf {
        if let Some(path) = std::env::var_os("MYRROR_DB") {
            return PathBuf::from(path);
        }

        if let Some(path) = &config.database.path {
            return self.resolve(path);
        }

        let directory = self.directory();
        let root = if directory.file_name().is_some_and(|name| name == "config") {
            directory.parent().unwrap_or(directory)
        } else {
            directory
        };

        root.join("myrror.db")
    }
}

pub fn write_json(path: &Path, value: &impl Serialize) -> Result<(), AgentError> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(AgentError::Json)?;
    bytes.push(b'\n');

    write_bytes(path, &bytes)
}

pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), AgentError> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(AgentError::Io)?;

    let temporary = parent.join(format!(".myrror-config-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> std::io::Result<()> {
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
        drop(file);
        fs::rename(&temporary, path)?;

        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }

    result.map_err(AgentError::Io)
}
