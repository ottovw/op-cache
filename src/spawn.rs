use std::process::Command;
use std::time::Duration;

use crate::config::Config;
use crate::error::Error;
use crate::ipc;
use crate::protocol::{read_message, write_message, Request, Response};

const SPAWN_TIMEOUT: Duration = Duration::from_secs(5);
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Spawn the daemon if not already running
pub async fn ensure_daemon_running(config: &Config) -> Result<(), Error> {
    if ping_daemon(config).await.is_ok() {
        return Ok(());
    }

    spawn_daemon()?;
    wait_for_daemon(config).await
}

fn spawn_daemon() -> Result<(), Error> {
    let exe_path = std::env::current_exe()
        .map_err(|e| Error::SpawnFailed(format!("failed to get executable path: {}", e)))?;

    // Spawn the daemon launcher for the current platform.
    Command::new(exe_path)
        .arg("daemon")
        .spawn()
        .map_err(|e| Error::SpawnFailed(format!("failed to spawn daemon: {}", e)))?;

    Ok(())
}

pub async fn ping_daemon(config: &Config) -> Result<(), Error> {
    let mut stream = ipc::connect(&config.socket_path)
        .await
        .map_err(Error::ConnectionFailed)?;

    write_message(&mut stream, &Request::Ping).await?;

    match read_message(&mut stream).await? {
        Response::Pong => Ok(()),
        _ => Err(Error::Protocol("unexpected response".to_string())),
    }
}

async fn wait_for_daemon(config: &Config) -> Result<(), Error> {
    let start = tokio::time::Instant::now();

    while start.elapsed() < SPAWN_TIMEOUT {
        if ping_daemon(config).await.is_ok() {
            return Ok(());
        }

        tokio::time::sleep(POLL_INTERVAL).await;
    }

    Err(Error::DaemonStartTimeout)
}
