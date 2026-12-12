//! Shared Role-Based Access Control (RBAC), Voice Channel checks, and cooldown guards.

use std::time::Instant;

use dashmap::DashMap;
use serenity::model::guild::Member;
use serenity::model::id::{ChannelId, GuildId, RoleId, UserId};
use serenity::model::Permissions;

use crate::config::Config;
use crate::i18n::Lang;
use crate::storage::{GuildSettings, Store};

/// Outcome of validating a user's right to invoke a music command or button.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccessDecision {
    Allowed { is_privileged: bool },
    DeniedRole,
    Cooldown { remaining_secs: u64 },
}

/// Evaluate whether `user_id` with `member_roles` and `perms` may use music features.
///
/// Privileged users (Bot Owner, Administrator, Manage Guild) always bypass role & cooldown checks.
#[must_use]
pub fn evaluate_access(
    user_id: UserId,
    member_roles: &[RoleId],
    perms: Permissions,
    settings: &GuildSettings,
    config: &Config,
    cooldowns: &DashMap<(GuildId, UserId), Instant>,
) -> AccessDecision {
    let is_owner = config.bot_owner_id == Some(user_id);
    let is_guild_admin =
        perms.contains(Permissions::ADMINISTRATOR) || perms.contains(Permissions::MANAGE_GUILD);

    if is_owner || is_guild_admin {
        return AccessDecision::Allowed {
            is_privileged: true,
        };
    }

    let has_allowed_role = settings
        .allowed_role_ids
        .iter()
        .any(|allowed| member_roles.contains(allowed));

    if !has_allowed_role {
        return AccessDecision::DeniedRole;
    }

    let cooldown = config.command_cooldown;
    if !cooldown.is_zero() {
        let key = (settings.guild_id, user_id);
        let now = Instant::now();
        if let Some(last) = cooldowns.get(&key) {
            let elapsed = now.saturating_duration_since(*last);
            if elapsed < cooldown {
                let remaining = (cooldown - elapsed).as_secs().max(1);
                return AccessDecision::Cooldown {
                    remaining_secs: remaining,
                };
            }
        }
        cooldowns.insert(key, now);
    }

    AccessDecision::Allowed {
        is_privileged: false,
    }
}

/// Verify whether a user has permission to act on a playback/auto-leave control in a voice channel.
///
/// If `bot_vc` is `Some`, non-privileged users must be in the exact same voice channel.
pub fn verify_same_vc(
    user_vc: Option<ChannelId>,
    bot_vc: Option<ChannelId>,
    is_privileged: bool,
    lang: Lang,
) -> Result<(), String> {
    let Some(user_ch) = user_vc else {
        return Err(lang.not_in_vc().to_owned());
    };
    if let Some(bot_ch) = bot_vc {
        if user_ch != bot_ch && !is_privileged {
            return Err(lang.must_be_same_vc().to_owned());
        }
    }
    Ok(())
}

/// Convenience helper for Discord interactions / prefix commands to fetch guild settings & evaluate access.
pub fn check_member_access(
    guild_id: GuildId,
    member: &Member,
    perms: Permissions,
    store: &Store,
    config: &Config,
    cooldowns: &DashMap<(GuildId, UserId), Instant>,
) -> anyhow::Result<(GuildSettings, AccessDecision)> {
    let settings = store.get_guild_settings(
        guild_id,
        config.default_allowed_role_id,
        config.default_language,
    )?;
    let decision = evaluate_access(
        member.user.id,
        &member.roles,
        perms,
        &settings,
        config,
        cooldowns,
    );
    Ok((settings, decision))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;

    fn test_config() -> Config {
        Config {
            discord_token: "token".into(),
            bot_prefix: "v!".into(),
            bot_owner_id: Some(UserId::new(1)),
            default_allowed_role_id: Some(RoleId::new(50)),
            spotify_client_id: None,
            spotify_client_secret: None,
            spotify_emoji: None,
            youtube_emoji: None,
            default_language: Lang::En,
            max_playlist_tracks: 100,
            max_track_duration: Duration::from_secs(7200),
            idle_ambient_delay: Duration::from_secs(300),
            idle_ambient_url: None,
            auto_leave_prompt_timeout: Duration::from_secs(60),
            command_cooldown: Duration::from_secs(3),
            enable_volume: false,
            default_volume: 1.0,
            audio_bitrate_kbps: 128,
            audio_cache_max_bytes: 512 * 1024 * 1024,
            cache_dir: PathBuf::from("./cache"),
            ytdlp_path: "yt-dlp".into(),
            ffmpeg_path: "ffmpeg".into(),
            ytdlp_cookies_file: None,
            ytdlp_extra_args: Vec::new(),
            database_path: PathBuf::from("./data/bot.db"),
            log_dir: PathBuf::from("./logs"),
            health_port: 8080,
        }
    }

    #[test]
    fn rbac_enforces_roles_and_allows_admin_and_owner_bypass() {
        let cfg = test_config();
        let settings =
            GuildSettings::default_for(GuildId::new(10), cfg.default_allowed_role_id, Lang::En);
        let cooldowns = DashMap::new();

        // Missing role -> Denied
        assert_eq!(
            evaluate_access(
                UserId::new(99),
                &[RoleId::new(12)],
                Permissions::empty(),
                &settings,
                &cfg,
                &cooldowns,
            ),
            AccessDecision::DeniedRole
        );

        // Has role -> Allowed, then Cooldown on immediate second call
        assert_eq!(
            evaluate_access(
                UserId::new(99),
                &[RoleId::new(50)],
                Permissions::empty(),
                &settings,
                &cfg,
                &cooldowns,
            ),
            AccessDecision::Allowed {
                is_privileged: false
            }
        );
        assert!(matches!(
            evaluate_access(
                UserId::new(99),
                &[RoleId::new(50)],
                Permissions::empty(),
                &settings,
                &cfg,
                &cooldowns,
            ),
            AccessDecision::Cooldown { .. }
        ));

        // Bot owner -> Always Allowed without role & without cooldown
        assert_eq!(
            evaluate_access(
                UserId::new(1),
                &[],
                Permissions::empty(),
                &settings,
                &cfg,
                &cooldowns,
            ),
            AccessDecision::Allowed {
                is_privileged: true
            }
        );

        // Guild Administrator -> Allowed without DJ role
        assert_eq!(
            evaluate_access(
                UserId::new(77),
                &[],
                Permissions::ADMINISTRATOR,
                &settings,
                &cfg,
                &cooldowns,
            ),
            AccessDecision::Allowed {
                is_privileged: true
            }
        );
    }

    #[test]
    fn same_vc_guard_validates_presence_and_match() {
        assert_eq!(
            verify_same_vc(None, Some(ChannelId::new(1)), false, Lang::En).expect_err("not in vc"),
            "You are not in a voice channel"
        );
        assert_eq!(
            verify_same_vc(
                Some(ChannelId::new(2)),
                Some(ChannelId::new(1)),
                false,
                Lang::En
            )
            .expect_err("different vc"),
            "You must be in the same voice channel as the bot."
        );
        assert!(verify_same_vc(
            Some(ChannelId::new(2)),
            Some(ChannelId::new(1)),
            true,
            Lang::En
        )
        .is_ok());
        assert!(verify_same_vc(
            Some(ChannelId::new(1)),
            Some(ChannelId::new(1)),
            false,
            Lang::En
        )
        .is_ok());
    }
}
