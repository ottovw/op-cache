pub mod cache;
pub mod server;

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::error::Error;

use self::server::Server;

/// Daemonize and run the server.
/// Uses traditional double-fork daemonization which is safe because
/// the daemon is just a cache server - it doesn't need D-Bus or any
/// session resources.
#[cfg(unix)]
pub fn daemonize(config: Config) -> Result<(), Error> {
    use fork::{daemon, Fork};

    match daemon(false, false) {
        Ok(Fork::Parent(_)) => {
            // Parent exits immediately
            Ok(())
        }
        Ok(Fork::Child) => {
            // Child continues as daemon
            run_daemon(config)
        }
        Err(e) => Err(Error::SpawnFailed(format!("fork failed: {}", e))),
    }
}

#[cfg(windows)]
pub fn daemonize(config: Config) -> Result<(), Error> {
    let exe_path = std::env::current_exe()
        .map_err(|e| Error::SpawnFailed(format!("failed to get executable path: {}", e)))?;

    ensure_parent_dir(&config.log_path())?;
    let stdout = File::create(config.log_path())
        .map_err(|e| Error::Internal(format!("failed to create log file: {}", e)))?;
    let stderr = stdout
        .try_clone()
        .map_err(|e| Error::Internal(format!("failed to clone log file: {}", e)))?;

    std::process::Command::new(exe_path)
        .arg("daemon-foreground")
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .spawn()
        .map_err(|e| Error::SpawnFailed(format!("failed to spawn daemon: {}", e)))?;

    Ok(())
}

/// Run the daemon in the foreground (for testing/debugging)
pub fn run_foreground(config: Config) -> Result<(), Error> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::from_default_env().add_directive("op_cache=debug".parse().unwrap()),
        )
        .init();

    run_daemon_inner(config)
}

#[cfg(unix)]
fn run_daemon(config: Config) -> Result<(), Error> {
    // Setup logging to file
    let log_path = config.log_path();
    ensure_parent_dir(&log_path)?;
    let file = File::create(&log_path)
        .map_err(|e| Error::Internal(format!("failed to create log file: {}", e)))?;

    tracing_subscriber::fmt()
        .with_writer(std::sync::Mutex::new(file))
        .with_env_filter(
            EnvFilter::from_default_env().add_directive("op_cache=info".parse().unwrap()),
        )
        .init();

    run_daemon_inner(config)
}

fn run_daemon_inner(config: Config) -> Result<(), Error> {
    info!("daemon starting with pid {}", std::process::id());

    // Create tokio runtime
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Error::Internal(format!("failed to create runtime: {}", e)))?;

    // Run server
    rt.block_on(async {
        let server = Server::new(config);
        server.run().await
    })
}

fn ensure_parent_dir(path: &Path) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| Error::Internal(format!("failed to create runtime dir: {}", e)))?;
    }

    Ok(())
}

/// Get the PID of the running daemon
pub fn get_pid(config: &Config) -> Option<u32> {
    let pid_path = config.pid_path();

    if let Ok(contents) = std::fs::read_to_string(&pid_path) {
        contents.trim().parse::<u32>().ok()
    } else {
        None
    }
}
