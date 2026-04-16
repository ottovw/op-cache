use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_socket_path")]
    pub socket_path: PathBuf,

    #[serde(default = "default_ttl_seconds")]
    pub ttl_seconds: u64,

    #[serde(default = "default_max_entries")]
    pub max_entries: u64,

    #[serde(default = "default_op_path")]
    pub op_path: PathBuf,

    #[serde(default = "default_op_timeout_seconds")]
    pub op_timeout_seconds: u64,
}

fn default_socket_path() -> PathBuf {
    #[cfg(unix)]
    {
        unix_runtime_dir().join("op-cache.sock")
    }

    #[cfg(windows)]
    {
        let suffix = directories::ProjectDirs::from("", "", "op-cache")
            .map(|dirs| {
                let hash = blake3::hash(dirs.data_local_dir().to_string_lossy().as_bytes())
                    .to_hex()
                    .to_string();
                hash[..16].to_string()
            })
            .unwrap_or_else(|| "default".to_string());

        PathBuf::from(format!(r"\\.\pipe\op-cache-{}", suffix))
    }
}

#[cfg(unix)]
fn unix_runtime_dir() -> PathBuf {
    if let Some(proj_dirs) = directories::ProjectDirs::from("", "", "op-cache") {
        if let Some(runtime_dir) = proj_dirs.runtime_dir() {
            return runtime_dir.to_path_buf();
        }

        return proj_dirs.cache_dir().to_path_buf();
    }

    PathBuf::from("/tmp/op-cache")
}

fn default_ttl_seconds() -> u64 {
    86400 // 24 hours
}

fn default_max_entries() -> u64 {
    1000
}

fn default_op_path() -> PathBuf {
    PathBuf::from("op")
}

fn default_op_timeout_seconds() -> u64 {
    30
}

impl Default for Config {
    fn default() -> Self {
        Self {
            socket_path: default_socket_path(),
            ttl_seconds: default_ttl_seconds(),
            max_entries: default_max_entries(),
            op_path: default_op_path(),
            op_timeout_seconds: default_op_timeout_seconds(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let config_path = Self::config_path()?;

        if config_path.exists() {
            let contents = std::fs::read_to_string(&config_path)?;
            let config: Config = serde_yaml::from_str(&contents)?;
            Ok(config)
        } else {
            Ok(Config::default())
        }
    }

    pub fn config_path() -> Result<PathBuf> {
        if let Some(proj_dirs) = directories::ProjectDirs::from("", "", "op-cache") {
            Ok(proj_dirs.config_dir().join("config.yaml"))
        } else {
            Ok(PathBuf::from("~/.config/op-cache/config.yaml"))
        }
    }

    pub fn pid_path(&self) -> PathBuf {
        #[cfg(unix)]
        {
            self.socket_path.with_extension("pid")
        }

        #[cfg(windows)]
        {
            self.runtime_dir().join("daemon.pid")
        }
    }

    pub fn log_path(&self) -> PathBuf {
        #[cfg(unix)]
        {
            self.socket_path.with_extension("log")
        }

        #[cfg(windows)]
        {
            self.runtime_dir().join("daemon.log")
        }
    }

    #[cfg(windows)]
    fn runtime_dir(&self) -> PathBuf {
        directories::ProjectDirs::from("", "", "op-cache")
            .map(|dirs| dirs.data_local_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn unix_runtime_paths_follow_socket_path() {
        let config = Config::default();
        let expected_runtime_dir = unix_runtime_dir();

        assert_eq!(
            config.socket_path,
            expected_runtime_dir.join("op-cache.sock")
        );
        assert_eq!(config.pid_path(), expected_runtime_dir.join("op-cache.pid"));
        assert_eq!(config.log_path(), expected_runtime_dir.join("op-cache.log"));
        assert_eq!(config.op_path, PathBuf::from("op"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_default_socket_path_uses_named_pipe_namespace() {
        let config = Config::default();
        let socket_path = config.socket_path.to_string_lossy();

        assert!(socket_path.starts_with(r"\\.\pipe\op-cache-"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_runtime_artifacts_live_in_filesystem() {
        let config = Config::default();

        assert!(config.pid_path().ends_with("daemon.pid"));
        assert!(config.log_path().ends_with("daemon.log"));
        assert_ne!(config.pid_path(), config.socket_path);
        assert_ne!(config.log_path(), config.socket_path);
    }
}
