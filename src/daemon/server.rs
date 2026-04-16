use std::fs::File;
use std::io::Write;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::watch;
use tracing::{debug, error, info};

use crate::config::Config;
use crate::error::Error;
use crate::ipc;
use crate::protocol::{read_message, write_message, Request, Response};

use super::cache::Cache;

pub struct Server {
    config: Config,
    cache: Arc<Cache>,
}

impl Server {
    pub fn new(config: Config) -> Self {
        let cache = Arc::new(Cache::new(config.max_entries, config.ttl_seconds));

        Self { config, cache }
    }

    pub async fn run(&self) -> Result<(), Error> {
        let mut listener = ipc::bind(&self.config.socket_path)
            .map_err(|e| Error::Internal(format!("failed to bind endpoint: {}", e)))?;

        let pid_path = self.config.pid_path();
        if let Some(parent) = pid_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| Error::Internal(format!("failed to create runtime dir: {}", e)))?;
        }

        let mut pid_file = File::create(&pid_path)
            .map_err(|e| Error::Internal(format!("failed to create pid file: {}", e)))?;
        writeln!(pid_file, "{}", std::process::id())
            .map_err(|e| Error::Internal(format!("failed to write pid: {}", e)))?;

        info!(
            "daemon listening on {}",
            ipc::endpoint_display(&self.config.socket_path)
        );

        // Setup shutdown signal
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        let shutdown_tx = Arc::new(shutdown_tx);

        loop {
            tokio::select! {
                result = listener.accept() => {
                    match result {
                        Ok(stream) => {
                            let cache = Arc::clone(&self.cache);
                            let mut conn_shutdown_rx = shutdown_rx.clone();
                            let conn_shutdown_tx = Arc::clone(&shutdown_tx);

                            tokio::spawn(async move {
                                if let Err(e) = handle_connection(
                                    stream,
                                    cache,
                                    &mut conn_shutdown_rx,
                                    conn_shutdown_tx,
                                ).await {
                                    debug!("connection error: {}", e);
                                }
                            });
                        }
                        Err(e) => {
                            error!("accept error: {}", e);
                        }
                    }
                }
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        info!("shutdown signal received");
                        break;
                    }
                }
                _ = tokio::signal::ctrl_c() => {
                    info!("ctrl-c received, shutting down");
                    let _ = shutdown_tx.send(true);
                    break;
                }
            }
        }

        let _ = ipc::cleanup_endpoint(&self.config.socket_path);
        let _ = std::fs::remove_file(self.config.pid_path());

        Ok(())
    }
}

async fn handle_connection<S>(
    mut stream: S,
    cache: Arc<Cache>,
    shutdown_rx: &mut watch::Receiver<bool>,
    shutdown_tx: Arc<watch::Sender<bool>>,
) -> Result<(), Error>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    loop {
        tokio::select! {
            result = read_message::<_, Request>(&mut stream) => {
                let request = match result {
                    Ok(req) => req,
                    Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                        return Ok(());
                    }
                    Err(e) => {
                        return Err(Error::Protocol(e.to_string()));
                    }
                };

                log_request(&request);

                let response = handle_request(&request, &cache).await;
                let is_shutdown = matches!(request, Request::Shutdown);

                write_message(&mut stream, &response).await?;

                if is_shutdown {
                    info!("shutdown request received, signaling main loop");
                    let _ = shutdown_tx.send(true);
                    return Ok(());
                }
            }
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    return Ok(());
                }
            }
        }
    }
}

async fn handle_request(request: &Request, cache: &Cache) -> Response {
    match request {
        Request::Get { key } => {
            if let Some(value) = cache.get(key).await {
                Response::Hit { value }
            } else {
                Response::Miss
            }
        }
        Request::Set { key, value } => {
            cache.insert(key, value.clone()).await;
            Response::Stored
        }
        Request::Ping => Response::Pong,
        Request::ClearCache => {
            cache.clear();
            Response::CacheCleared
        }
        Request::GetStats => Response::Stats(cache.stats()),
        Request::Shutdown => Response::ShuttingDown,
    }
}

#[cfg(all(debug_assertions, feature = "unsafe-debug-secrets"))]
fn log_request(request: &Request) {
    debug!("received request: {:?}", request);
}

#[cfg(not(all(debug_assertions, feature = "unsafe-debug-secrets")))]
fn log_request(request: &Request) {
    debug!(request_kind = request.kind(), "received request");
}
