//! Shared Poise context type, error-reply helper (ephemeral slash / auto-delete prefix), and command registry.

pub mod admin;
pub mod help;
#[allow(unreachable_code)]
pub mod music;

use std::sync::Arc;
use std::time::Duration;

use poise::CreateReply;
use serenity::all::{ChannelId, GuildId};

use crate::i18n::Lang;
use crate::player::AppState;
use crate::rbac::{self, AccessDecision};

pub type Error = anyhow::Error;
pub type Context<'a> = poise::Context<'a, Arc<AppState>, Error>;

/// Return all registered bot commands.
#[must_use]
pub fn all() -> Vec<poise::Command<Arc<AppState>, Error>> {
    vec![
        music::join(),
        music::play(),
        music::playnext(),
        music::search(),
        music::pause(),
        music::resume(),
        music::skip(),
        music::stop(),
        music::leave(),
        music::queue(),
        music::nowplaying(),
        music::loop_cmd(),
        music::shuffle(),
        music::autoplay(),
        music::remove(),
        music::clear(),
        music::removedupes(),
        music::volume(),
        admin::announce(),
        admin::lang(),
        admin::role(),
        admin::bot(),
        help::help(),
    ]
}

/// Send an error/guard message: ephemeral on slash commands, auto-deleted after 12s on prefix commands.
pub async fn send_transient_error(ctx: Context<'_>, text: &str) -> Result<(), Error> {
    let is_slash = matches!(ctx, poise::Context::Application(_));
    let handle = ctx
        .send(CreateReply::default().content(text).ephemeral(is_slash))
        .await?;

    if !is_slash {
        let http = ctx.serenity_context().http.clone();
        if let Ok(msg) = handle.into_message().await {
            let ch = msg.channel_id;
            let id = msg.id;
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(12)).await;
                let _ = ch.delete_message(&http, id).await;
            });
        }
    }
    Ok(())
}

/// Verified caller context returned by [`require_music_access`].
pub struct AuthorizedCaller {
    pub guild_id: GuildId,
    pub lang: Lang,
    pub user_vc: Option<ChannelId>,
}

/// Shared pre-command RBAC + optional VC guard used by all music commands.
pub async fn require_music_access(
    ctx: Context<'_>,
    require_user_in_vc: bool,
    require_same_vc_as_bot: bool,
) -> Result<Option<AuthorizedCaller>, Error> {
    let Some(guild_id) = ctx.guild_id() else {
        send_transient_error(
            ctx,
            "This command can only be used inside a Discord server.",
        )
        .await?;
        return Ok(None);
    };

    let Some(member) = ctx.author_member().await else {
        send_transient_error(ctx, "Could not resolve your server member profile.").await?;
        return Ok(None);
    };

    let perms = member.permissions.unwrap_or_default();
    let state = ctx.data();
    let (settings, decision) = rbac::check_member_access(
        guild_id,
        &member,
        perms,
        &state.store,
        &state.config,
        &state.cooldowns,
    )?;

    let is_privileged = match decision {
        AccessDecision::Allowed { is_privileged } => is_privileged,
        AccessDecision::DeniedRole => {
            send_transient_error(ctx, settings.language.access_denied()).await?;
            return Ok(None);
        }
        AccessDecision::Cooldown { remaining_secs } => {
            send_transient_error(ctx, &format!("Slow down — wait {remaining_secs}s.")).await?;
            return Ok(None);
        }
    };

    let user_vc = ctx.guild().and_then(|g| {
        g.voice_states
            .get(&ctx.author().id)
            .and_then(|vs| vs.channel_id)
    });

    if require_user_in_vc {
        let bot_vc = if require_same_vc_as_bot {
            state.guild_player(guild_id).lock().await.voice_channel
        } else {
            None
        };
        if let Err(err_msg) =
            rbac::verify_same_vc(user_vc, bot_vc, is_privileged, settings.language)
        {
            send_transient_error(ctx, &err_msg).await?;
            return Ok(None);
        }
    }

    Ok(Some(AuthorizedCaller {
        guild_id,
        lang: settings.language,
        user_vc,
    }))
}
