//! Lightweight HTTP `/health` endpoint, daily rotating `tracing` setup, and Owner DM alerts.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use anyhow::Result;
use serenity::all::{CreateMessage, Http, UserId};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

use crate::config::Config;

/// Shared health status exposed by `GET /health`.
#[derive(Debug, Default)]
pub struct HealthState {
    pub discord_ready: AtomicBool,
    pub active_voice_guilds: AtomicUsize,
}

/// Initialize `tracing` logging to `stdout` and (when writable) a daily rotating file in `config.log_dir`.
///
/// Keep the returned [`WorkerGuard`] alive for the lifetime of `main`.
///
/// # Errors
/// Never fails on unwritable log directories; falls back to stdout-only logging with a warning.
pub fn init_logging(config: &Config) -> Result<Option<WorkerGuard>> {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,rdm_bot=debug"));

    let file_appender = std::fs::create_dir_all(&config.log_dir).and_then(|()| {
        RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .filename_prefix("rdm-bot.log")
            .build(&config.log_dir)
            .map_err(std::io::Error::other)
    });

    match file_appender {
        Ok(appender) => {
            let (non_blocking, guard) = tracing_appender::non_blocking(appender);
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer().with_target(false))
                .with(
                    tracing_subscriber::fmt::layer()
                        .with_ansi(false)
                        .with_writer(non_blocking),
                )
                .init();
            Ok(Some(guard))
        }
        Err(err) => {
            eprintln!(
                "WARN: file logging disabled for {}: {err} (continuing with stdout logging)",
                config.log_dir.display()
            );
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer().with_target(false))
                .init();
            Ok(None)
        }
    }
}

/// Spawn a minimal HTTP/1.1 `GET /health` listener on `0.0.0.0:{port}`.
pub fn spawn_health_server(port: u16, health: Arc<HealthState>) {
    if port == 0 {
        return;
    }
    tokio::spawn(async move {
        let addr = format!("0.0.0.0:{port}");
        let listener = match TcpListener::bind(&addr).await {
            Ok(l) => l,
            Err(err) => {
                tracing::error!(?err, %addr, "failed to bind healthcheck HTTP server");
                return;
            }
        };
        tracing::info!(%addr, "healthcheck endpoint listening on GET /health");

        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                continue;
            };
            let health = Arc::clone(&health);
            tokio::spawn(async move {
                let mut buf = [0u8; 512];
                let _ = socket.read(&mut buf).await;

                let ready = health.discord_ready.load(Ordering::Relaxed);
                let active_vc = health.active_voice_guilds.load(Ordering::Relaxed);
                let (status_line, body) = if ready {
                    (
                        "HTTP/1.1 200 OK",
                        format!(
                            r#"{{"status":"ok","discord_ready":true,"active_voice_guilds":{active_vc}}}"#
                        ),
                    )
                } else {
                    (
                        "HTTP/1.1 503 Service Unavailable",
                        format!(
                            r#"{{"status":"starting","discord_ready":false,"active_voice_guilds":{active_vc}}}"#
                        ),
                    )
                };

                let response = format!(
                    "{status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
}

/// Send a best-effort DM alert to the configured Bot Owner on critical runtime errors.
pub async fn notify_owner_error(
    http: &Http,
    owner_id: Option<UserId>,
    context: &str,
    detail: &str,
) {
    let Some(owner) = owner_id else {
        return;
    };
    let clipped = truncate_for_discord(detail, 1800);
    let msg = format!("⚠️ **Bot Critical Alert ({context})**\n```\n{clipped}\n```");
    if let Ok(dm) = owner.create_dm_channel(http).await {
        let _ = dm
            .send_message(http, CreateMessage::new().content(msg))
            .await;
    }
}

fn truncate_for_discord(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let cutoff: String = s.chars().take(max_chars.saturating_sub(18)).collect();
    format!("{cutoff}\n... (truncated)")
}
