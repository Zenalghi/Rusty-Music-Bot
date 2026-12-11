//! 24/7 Discord Music Bot entrypoint: Poise hybrid framework, Songbird voice, health server, and graceful shutdown.

mod commands;
mod config;
mod health;
mod i18n;
mod media;
mod player;
mod rbac;
mod storage;

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use poise::serenity_prelude as serenity;
use serenity::all::{ActivityData, FullEvent, GatewayIntents, Interaction, OnlineStatus};
use songbird::SerenityInit;

use crate::config::Config;
use crate::health::{init_logging, notify_owner_error, spawn_health_server, HealthState};
use crate::i18n::Lang;
use crate::player::AppState;
use crate::storage::Store;

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::from_env()?;
    let _log_guard = init_logging(&config)?;

    tracing::info!(?config, "starting 24/7 discord music bot");

    let store = Store::open(&config.database_path)?;
    let health = Arc::new(HealthState::default());
    spawn_health_server(config.health_port, Arc::clone(&health));

    let state = Arc::new(AppState::new(config.clone(), store, Arc::clone(&health)));

    let mut owners = std::collections::HashSet::new();
    if let Some(owner_id) = config.bot_owner_id {
        owners.insert(owner_id);
    }

    let prefix = config.bot_prefix.clone();
    let state_setup = Arc::clone(&state);

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: commands::all(),
            owners,
            prefix_options: poise::PrefixFrameworkOptions {
                prefix: Some(prefix),
                case_insensitive_commands: true,
                ..Default::default()
            },
            on_error: |err| Box::pin(on_framework_error(err)),
            event_handler: |ctx, event, _framework, data| {
                Box::pin(handle_serenity_event(ctx, event, data))
            },
            ..Default::default()
        })
        .setup(move |ctx, ready, framework| {
            let state = Arc::clone(&state_setup);
            Box::pin(async move {
                tracing::info!(user = %ready.user.name, "connected to Discord Gateway");
                poise::builtins::register_globally(ctx, &framework.options().commands).await?;

                *state.discord_http.lock().await = Some(ctx.http.clone());
                *state.songbird.lock().await = songbird::get(ctx).await;
                state.health.discord_ready.store(true, Ordering::Relaxed);

                ctx.set_presence(
                    Some(ActivityData::listening(Lang::idle_presence_text(
                        &state.config.bot_prefix,
                    ))),
                    OnlineStatus::Online,
                );

                // Auto-rejoin 24/7 voice sessions that were active before restart.
                let state_restore = Arc::clone(&state);
                let ctx_clone = ctx.clone();
                tokio::spawn(async move {
                    state_restore.restore_sessions_on_ready(&ctx_clone).await;
                });

                // Rotate Rich Presence when idle so the bot status stays lively.
                spawn_presence_rotator(ctx.clone(), Arc::clone(&state));

                Ok(state)
            })
        })
        .build();

    let intents = GatewayIntents::non_privileged() | GatewayIntents::MESSAGE_CONTENT;

    let mut client = serenity::ClientBuilder::new(&config.discord_token, intents)
        .framework(framework)
        .register_songbird()
        .await?;

    let shard_manager = client.shard_manager.clone();
    tokio::spawn(async move {
        wait_for_shutdown_signal().await;
        tracing::info!("shutdown signal received; closing Discord shards gracefully");
        shard_manager.shutdown_all().await;
    });

    if let Err(err) = client.start_autosharded().await {
        tracing::error!(?err, "Discord client terminated with error");
        if let Some(http) = state.discord_http.lock().await.clone() {
            notify_owner_error(
                &http,
                state.config.bot_owner_id,
                "ClientCrash",
                &format!("{err:?}"),
            )
            .await;
        }
        return Err(err.into());
    }

    Ok(())
}

async fn handle_serenity_event(
    ctx: &serenity::Context,
    event: &FullEvent,
    state: &Arc<AppState>,
) -> Result<()> {
    match event {
        FullEvent::VoiceStateUpdate { old, new } => {
            state
                .handle_voice_state_update(ctx, old.as_ref(), new)
                .await;
        }
        FullEvent::InteractionCreate {
            interaction: Interaction::Component(component),
        } => {
            state.handle_button_interaction(ctx, component).await;
        }
        _ => {}
    }
    Ok(())
}

async fn on_framework_error(error: poise::FrameworkError<'_, Arc<AppState>, anyhow::Error>) {
    match error {
        poise::FrameworkError::Command { error, ctx, .. } => {
            tracing::error!(?error, command = %ctx.command().name, "command execution error");
            let _ = commands::send_transient_error(ctx, &format!("❌ Error: {error}")).await;
        }
        poise::FrameworkError::ArgumentParse { error, ctx, .. } => {
            let _ = commands::send_transient_error(ctx, &format!("⚠️ Invalid arguments: {error}"))
                .await;
        }
        other => {
            if let Err(err) = poise::builtins::on_error(other).await {
                tracing::error!(?err, "poise built-in error handler failed");
            }
        }
    }
}

fn spawn_presence_rotator(ctx: serenity::Context, state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(120));
        loop {
            interval.tick().await;
            let mut any_playing = false;
            for entry in &state.players {
                if let Ok(st) = entry.value().try_lock() {
                    if let Some(active) = &st.current {
                        if !active.track.is_ambient {
                            any_playing = true;
                            break;
                        }
                    }
                }
            }
            if !any_playing {
                ctx.set_presence(
                    Some(ActivityData::listening(Lang::idle_presence_text(
                        &state.config.bot_prefix,
                    ))),
                    OnlineStatus::Online,
                );
            }
        }
    });
}

async fn wait_for_shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut sigterm = signal(SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {},
            _ = async {
                if let Some(ref mut s) = sigterm {
                    s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {},
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
