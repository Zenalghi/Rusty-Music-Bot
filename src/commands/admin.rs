//! Server admin configuration commands (`announce`, `lang`, `role`) and Bot Owner maintenance (`bot`).

use serenity::all::{Permissions, Role};
use tokio::process::Command;

use crate::commands::{send_transient_error, Context, Error};
use crate::i18n::Lang;

async fn require_guild_admin(ctx: Context<'_>) -> Result<Option<serenity::all::GuildId>, Error> {
    let Some(guild_id) = ctx.guild_id() else {
        send_transient_error(ctx, "Server only command.").await?;
        return Ok(None);
    };
    let Some(member) = ctx.author_member().await else {
        return Ok(None);
    };
    let is_owner = ctx.data().config.bot_owner_id == Some(ctx.author().id);
    let perms = member.permissions.unwrap_or_default();
    let is_admin =
        perms.contains(Permissions::ADMINISTRATOR) || perms.contains(Permissions::MANAGE_GUILD);

    if !is_owner && !is_admin {
        send_transient_error(ctx, "Administrator or Manage Server permission required.").await?;
        return Ok(None);
    }
    Ok(Some(guild_id))
}

async fn require_bot_owner(ctx: Context<'_>) -> Result<bool, Error> {
    let is_owner = ctx.data().config.bot_owner_id == Some(ctx.author().id);
    if !is_owner {
        send_transient_error(
            ctx,
            "This command is restricted to the Bot Owner (`BOT_OWNER_ID`).",
        )
        .await?;
    }
    Ok(is_owner)
}

/// Toggle `Started playing` announcements on track transitions (`on` / `off`).
#[poise::command(slash_command, prefix_command)]
pub async fn announce(
    ctx: Context<'_>,
    #[description = "on or off"] state_arg: String,
) -> Result<(), Error> {
    let Some(guild_id) = require_guild_admin(ctx).await? else {
        return Ok(());
    };
    let enabled = match state_arg.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "1" => true,
        "off" | "false" | "0" => false,
        _ => {
            send_transient_error(ctx, "Usage: `/announce on` or `/announce off`").await?;
            return Ok(());
        }
    };
    let mut settings = ctx.data().settings(guild_id)?;
    settings.announce_enabled = enabled;
    ctx.data().store.save_guild_settings(&settings)?;
    ctx.say(format!(
        "📢 Track announcements set to **{}**.",
        if enabled { "ON" } else { "OFF" }
    ))
    .await?;
    Ok(())
}

/// Set the bot response language for this server (`en` or `id`).
#[poise::command(slash_command, prefix_command)]
pub async fn lang(
    ctx: Context<'_>,
    #[description = "Language code: en or id"] code: String,
) -> Result<(), Error> {
    let Some(guild_id) = require_guild_admin(ctx).await? else {
        return Ok(());
    };
    let parsed: Lang = match code.parse() {
        Ok(l) => l,
        Err(err) => {
            send_transient_error(ctx, &err.to_string()).await?;
            return Ok(());
        }
    };
    let mut settings = ctx.data().settings(guild_id)?;
    settings.language = parsed;
    ctx.data().store.save_guild_settings(&settings)?;
    ctx.say(format!("🌐 Language set to **{}**.", parsed.code()))
        .await?;
    Ok(())
}

/// Manage allowed DJ roles for this server (`/role set|add|remove|clear|list`).
#[poise::command(
    slash_command,
    prefix_command,
    subcommands("role_set", "role_add", "role_remove", "role_clear", "role_list")
)]
pub async fn role(ctx: Context<'_>) -> Result<(), Error> {
    let Some(guild_id) = require_guild_admin(ctx).await? else {
        return Ok(());
    };
    let settings = ctx.data().settings(guild_id)?;
    let list = format_roles(&settings.allowed_role_ids);
    ctx.say(format!("🎧 Allowed DJ roles: {list}")).await?;
    Ok(())
}

/// Replace allowed DJ role with a single role.
#[poise::command(slash_command, prefix_command, rename = "set")]
pub async fn role_set(ctx: Context<'_>, role: Role) -> Result<(), Error> {
    let Some(guild_id) = require_guild_admin(ctx).await? else {
        return Ok(());
    };
    let mut settings = ctx.data().settings(guild_id)?;
    settings.allowed_role_ids = vec![role.id];
    ctx.data().store.save_guild_settings(&settings)?;
    ctx.say(format!("🎧 DJ role set exclusively to <@&{}>.", role.id))
        .await?;
    Ok(())
}

/// Add an allowed DJ role.
#[poise::command(slash_command, prefix_command, rename = "add")]
pub async fn role_add(ctx: Context<'_>, role: Role) -> Result<(), Error> {
    let Some(guild_id) = require_guild_admin(ctx).await? else {
        return Ok(());
    };
    let mut settings = ctx.data().settings(guild_id)?;
    if !settings.allowed_role_ids.contains(&role.id) {
        settings.allowed_role_ids.push(role.id);
        ctx.data().store.save_guild_settings(&settings)?;
    }
    ctx.say(format!("➕ Added <@&{}> to allowed DJ roles.", role.id))
        .await?;
    Ok(())
}

/// Remove an allowed DJ role.
#[poise::command(slash_command, prefix_command, rename = "remove")]
pub async fn role_remove(ctx: Context<'_>, role: Role) -> Result<(), Error> {
    let Some(guild_id) = require_guild_admin(ctx).await? else {
        return Ok(());
    };
    let mut settings = ctx.data().settings(guild_id)?;
    settings.allowed_role_ids.retain(|id| *id != role.id);
    ctx.data().store.save_guild_settings(&settings)?;
    ctx.say(format!("➖ Removed <@&{}> from allowed DJ roles.", role.id))
        .await?;
    Ok(())
}

/// Clear all allowed DJ roles (only Admins/Owner will be able to control music).
#[poise::command(slash_command, prefix_command, rename = "clear")]
pub async fn role_clear(ctx: Context<'_>) -> Result<(), Error> {
    let Some(guild_id) = require_guild_admin(ctx).await? else {
        return Ok(());
    };
    let mut settings = ctx.data().settings(guild_id)?;
    settings.allowed_role_ids.clear();
    ctx.data().store.save_guild_settings(&settings)?;
    ctx.say("🧹 Cleared all DJ roles for this server.").await?;
    Ok(())
}

/// List allowed DJ roles for this server.
#[poise::command(slash_command, prefix_command, rename = "list")]
pub async fn role_list(ctx: Context<'_>) -> Result<(), Error> {
    let Some(guild_id) = require_guild_admin(ctx).await? else {
        return Ok(());
    };
    let settings = ctx.data().settings(guild_id)?;
    ctx.say(format!(
        "🎧 Allowed DJ roles: {}",
        format_roles(&settings.allowed_role_ids)
    ))
    .await?;
    Ok(())
}

fn format_roles(roles: &[serenity::all::RoleId]) -> String {
    if roles.is_empty() {
        "*none configured (Admins/Owner only)*".to_owned()
    } else {
        roles
            .iter()
            .map(|r| format!("<@&{r}>"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Bot Owner maintenance commands (`/bot status|reload|update_ytdlp|shutdown`).
#[poise::command(
    slash_command,
    prefix_command,
    subcommands("bot_status", "bot_reload", "bot_update_ytdlp", "bot_shutdown")
)]
pub async fn bot(ctx: Context<'_>) -> Result<(), Error> {
    if !require_bot_owner(ctx).await? {
        return Ok(());
    }
    ctx.say("Available subcommands: `status`, `reload`, `update_ytdlp`, `shutdown`")
        .await?;
    Ok(())
}

/// Show runtime status, active voice guilds, and cache configuration.
#[poise::command(slash_command, prefix_command, rename = "status")]
pub async fn bot_status(ctx: Context<'_>) -> Result<(), Error> {
    if !require_bot_owner(ctx).await? {
        return Ok(());
    }
    let state = ctx.data();
    state.refresh_health_vc_count();
    let vc_count = state
        .health
        .active_voice_guilds
        .load(std::sync::atomic::Ordering::Relaxed);
    let guilds = ctx.cache().guilds().len();
    ctx.say(format!(
        "🤖 **Status:** Online | **Guilds:** `{guilds}` | **Active VCs:** `{vc_count}` | **Volume:** `{}` | **Cache Cap:** `{} MB`",
        state.config.enable_volume,
        state.config.audio_cache_max_bytes / (1024 * 1024)
    ))
    .await?;
    Ok(())
}

/// Clear expired cooldown entries and re-sync slash commands globally.
#[poise::command(slash_command, prefix_command, rename = "reload")]
pub async fn bot_reload(ctx: Context<'_>) -> Result<(), Error> {
    if !require_bot_owner(ctx).await? {
        return Ok(());
    }
    ctx.data().cooldowns.clear();
    poise::builtins::register_globally(ctx.serenity_context(), &ctx.framework().options().commands)
        .await?;
    ctx.say("♻️ Cooldown cache cleared and slash commands re-registered.")
        .await?;
    Ok(())
}

/// Run `yt-dlp -U` to update the YouTube extractor without restarting the bot.
#[poise::command(slash_command, prefix_command, rename = "update_ytdlp")]
pub async fn bot_update_ytdlp(ctx: Context<'_>) -> Result<(), Error> {
    if !require_bot_owner(ctx).await? {
        return Ok(());
    }
    ctx.defer().await?;
    let out = Command::new(&ctx.data().config.ytdlp_path)
        .arg("-U")
        .output()
        .await?;
    let msg = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    ctx.say(format!(
        "⬆️ `yt-dlp -U` exited with `{}`:\n```\n{}{}\n```",
        out.status,
        msg.trim(),
        err.trim()
    ))
    .await?;
    Ok(())
}

/// Gracefully shut down the bot process (supervisor will restart if configured).
#[poise::command(slash_command, prefix_command, rename = "shutdown")]
pub async fn bot_shutdown(ctx: Context<'_>) -> Result<(), Error> {
    if !require_bot_owner(ctx).await? {
        return Ok(());
    }
    ctx.say("🛑 Shutting down gracefully...").await?;
    ctx.framework().shard_manager().shutdown_all().await;
    Ok(())
}
