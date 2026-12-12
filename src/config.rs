//! Application configuration loaded from environment variables and `.env`.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use serenity::model::id::{RoleId, UserId};

use crate::i18n::Lang;

/// Runtime configuration for the Discord bot and audio subsystem.
#[derive(Clone)]
pub struct Config {
    pub discord_token: String,
    pub bot_prefix: String,
    pub bot_owner_id: Option<UserId>,
    pub default_allowed_role_id: Option<RoleId>,
    pub spotify_client_id: Option<String>,
    pub spotify_client_secret: Option<String>,
    pub spotify_emoji: Option<String>,
    pub youtube_emoji: Option<String>,
    pub default_language: Lang,
    pub max_playlist_tracks: usize,
    pub max_track_duration: Duration,
    pub idle_ambient_delay: Duration,
    pub idle_ambient_url: Option<String>,
    pub auto_leave_prompt_timeout: Duration,
    pub command_cooldown: Duration,
    pub enable_volume: bool,
    pub default_volume: f32,
    pub audio_bitrate_kbps: i32,
    pub audio_cache_max_bytes: u64,
    pub cache_dir: PathBuf,
    pub ytdlp_path: String,
    pub ffmpeg_path: String,
    pub ytdlp_cookies_file: Option<PathBuf>,
    pub ytdlp_extra_args: Vec<String>,
    pub database_path: PathBuf,
    pub log_dir: PathBuf,
    pub health_port: u16,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("discord_token", &"[REDACTED]")
            .field("bot_prefix", &self.bot_prefix)
            .field("bot_owner_id", &self.bot_owner_id)
            .field("default_allowed_role_id", &self.default_allowed_role_id)
            .field("spotify_configured", &self.has_spotify_credentials())
            .field("default_language", &self.default_language)
            .field("max_playlist_tracks", &self.max_playlist_tracks)
            .field("enable_volume", &self.enable_volume)
            .field("audio_bitrate_kbps", &self.audio_bitrate_kbps)
            .field("audio_cache_max_bytes", &self.audio_cache_max_bytes)
            .field("database_path", &self.database_path)
            .field("health_port", &self.health_port)
            .finish()
    }
}

impl Config {
    /// Load configuration from `.env` (if present) and process environment variables.
    ///
    /// # Errors
    /// Returns an error if `DISCORD_TOKEN` is missing or empty, or if numeric env vars fail to parse.
    pub fn from_env() -> Result<Self> {
        let _ = dotenvy::dotenv();

        let discord_token = std::env::var("DISCORD_TOKEN")
            .context("DISCORD_TOKEN environment variable is required")?
            .trim()
            .to_owned();
        if discord_token.is_empty() || discord_token == "your_discord_bot_token_here" {
            anyhow::bail!("DISCORD_TOKEN is empty or still set to placeholder value");
        }

        let default_volume_pct: u8 = env_parse("DEFAULT_VOLUME", 100)?;
        let cache_max_mb: u64 = env_parse("AUDIO_CACHE_MAX_MB", 512)?;

        Ok(Self {
            discord_token,
            bot_prefix: env_or("BOT_PREFIX", "v!"),
            bot_owner_id: env_opt_u64("BOT_OWNER_ID")?
                .filter(|&id| id != 0)
                .map(UserId::new),
            default_allowed_role_id: env_opt_u64("DEFAULT_ALLOWED_ROLE_ID")?
                .filter(|&id| id != 0)
                .map(RoleId::new),
            spotify_client_id: env_non_empty("SPOTIFY_CLIENT_ID"),
            spotify_client_secret: env_non_empty("SPOTIFY_CLIENT_SECRET"),
            spotify_emoji: env_non_empty("SPOTIFY_EMOJI"),
            youtube_emoji: env_non_empty("YOUTUBE_EMOJI"),
            default_language: env_or("DEFAULT_LANGUAGE", "en").parse().unwrap_or(Lang::En),
            max_playlist_tracks: env_parse("MAX_PLAYLIST_TRACKS", 100)?,
            max_track_duration: Duration::from_secs(env_parse("MAX_TRACK_DURATION_SECS", 7200)?),
            idle_ambient_delay: Duration::from_secs(env_parse("IDLE_AMBIENT_DELAY_SECS", 300)?),
            idle_ambient_url: env_non_empty("IDLE_AMBIENT_URL"),
            auto_leave_prompt_timeout: Duration::from_secs(env_parse(
                "AUTO_LEAVE_PROMPT_TIMEOUT_SECS",
                60,
            )?),
            command_cooldown: Duration::from_secs(env_parse("COMMAND_COOLDOWN_SECS", 3)?),
            enable_volume: env_bool("ENABLE_VOLUME", false),
            default_volume: (f32::from(default_volume_pct.min(150))) / 100.0,
            audio_bitrate_kbps: env_parse("AUDIO_BITRATE_KBPS", 128)?,
            audio_cache_max_bytes: cache_max_mb.saturating_mul(1024 * 1024),
            cache_dir: PathBuf::from(env_or("CACHE_DIR", "./cache")),
            ytdlp_path: env_or("YTDLP_PATH", "yt-dlp"),
            ffmpeg_path: env_or("FFMPEG_PATH", "ffmpeg"),
            ytdlp_cookies_file: env_non_empty("YTDLP_COOKIES_FILE").map(PathBuf::from),
            ytdlp_extra_args: env_non_empty("YTDLP_EXTRA_ARGS")
                .map(|s| s.split_whitespace().map(str::to_owned).collect())
                .unwrap_or_default(),
            database_path: PathBuf::from(env_or("DATABASE_PATH", "./data/bot.db")),
            log_dir: PathBuf::from(env_or("LOG_DIR", "./logs")),
            health_port: env_parse("HEALTH_PORT", 8080)?,
        })
    }

    /// Return `true` if both Spotify Client ID and Secret are configured.
    #[must_use]
    pub fn has_spotify_credentials(&self) -> bool {
        self.spotify_client_id.is_some() && self.spotify_client_secret.is_some()
    }

    /// Return the configured source icon for a track URL (`open.spotify.com` or YouTube), falling back to `🎶`.
    #[must_use]
    pub fn source_emoji(&self, display_url: &str) -> &str {
        let lower = display_url.to_ascii_lowercase();
        if lower.contains("spotify.com") {
            self.spotify_emoji.as_deref().unwrap_or("🎶")
        } else if lower.contains("youtube.com") || lower.contains("youtu.be") {
            self.youtube_emoji.as_deref().unwrap_or("🎶")
        } else {
            "🎶"
        }
    }
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn env_or(key: &str, default: &str) -> String {
    env_non_empty(key).unwrap_or_else(|| default.to_owned())
}

fn env_parse<T: std::str::FromStr>(key: &str, default: T) -> Result<T>
where
    <T as std::str::FromStr>::Err: std::fmt::Display,
{
    match env_non_empty(key) {
        Some(raw) => raw
            .parse::<T>()
            .map_err(|e| anyhow::anyhow!("invalid value for {key} ({raw:?}): {e}")),
        None => Ok(default),
    }
}

fn env_bool(key: &str, default: bool) -> bool {
    match env_non_empty(key).as_deref() {
        Some("1" | "true" | "TRUE" | "yes" | "YES" | "on" | "ON") => true,
        Some("0" | "false" | "FALSE" | "no" | "NO" | "off" | "OFF") => false,
        _ => default,
    }
}

fn env_opt_u64(key: &str) -> Result<Option<u64>> {
    match env_non_empty(key) {
        Some(raw) => {
            Ok(Some(raw.parse::<u64>().with_context(|| {
                format!("invalid integer for {key}: {raw:?}")
            })?))
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_token_in_debug() {
        let cfg = Config {
            discord_token: "secret-token-value".into(),
            bot_prefix: "v!".into(),
            bot_owner_id: None,
            default_allowed_role_id: None,
            spotify_client_id: None,
            spotify_client_secret: Some("super-secret".into()),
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
        };
        let debug_str = format!("{cfg:?}");
        assert!(!debug_str.contains("secret-token-value"));
        assert!(!debug_str.contains("super-secret"));
        assert!(debug_str.contains("[REDACTED]"));
    }

    #[test]
    fn source_emoji_picks_configured_or_fallback() {
        let mut cfg = Config {
            discord_token: "t".into(),
            bot_prefix: "v!".into(),
            bot_owner_id: None,
            default_allowed_role_id: None,
            spotify_client_id: None,
            spotify_client_secret: None,
            spotify_emoji: Some("<:spotify:1581316361445970044>".into()),
            youtube_emoji: Some("<:yt:1581316704460341279>".into()),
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
            audio_cache_max_bytes: 0,
            cache_dir: PathBuf::from("./cache"),
            ytdlp_path: "yt-dlp".into(),
            ffmpeg_path: "ffmpeg".into(),
            ytdlp_cookies_file: None,
            ytdlp_extra_args: Vec::new(),
            database_path: PathBuf::from("./data/bot.db"),
            log_dir: PathBuf::from("./logs"),
            health_port: 8080,
        };
        assert_eq!(
            cfg.source_emoji("https://open.spotify.com/track/abc"),
            "<:spotify:1581316361445970044>"
        );
        assert_eq!(
            cfg.source_emoji("https://www.youtube.com/watch?v=abc"),
            "<:yt:1581316704460341279>"
        );
        assert_eq!(
            cfg.source_emoji("https://youtu.be/abc"),
            "<:yt:1581316704460341279>"
        );
        cfg.spotify_emoji = None;
        assert_eq!(cfg.source_emoji("https://open.spotify.com/track/abc"), "🎶");
    }
}
