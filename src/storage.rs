//! Embedded SQLite (WAL mode) persistence for per-guild settings and 24/7 session recovery.

use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serenity::model::id::{ChannelId, GuildId, RoleId};

use crate::i18n::Lang;

/// Persisted per-guild configuration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuildSettings {
    pub guild_id: GuildId,
    pub allowed_role_ids: Vec<RoleId>,
    pub language: Lang,
    pub announce_enabled: bool,
}

impl GuildSettings {
    /// Build default settings for a guild using global fallbacks.
    #[must_use]
    pub fn default_for(
        guild_id: GuildId,
        default_role: Option<RoleId>,
        default_lang: Lang,
    ) -> Self {
        Self {
            guild_id,
            allowed_role_ids: default_role.into_iter().collect(),
            language: default_lang,
            announce_enabled: true,
        }
    }
}

/// Serializable track snapshot stored so playback can resume after restart.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PersistedTrack {
    pub title: String,
    pub display_url: String,
    pub play_query: String,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub requester_tag: String,
    pub requester_id: u64,
}

/// Persisted active voice session used for 24/7 auto-rejoin after restart.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VoiceSessionRecord {
    pub guild_id: GuildId,
    pub channel_id: ChannelId,
    pub text_channel_id: ChannelId,
    pub current_track: Option<PersistedTrack>,
    pub position_secs: u64,
    pub was_connected: bool,
}

/// Thread-safe SQLite store wrapper.
#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

impl Store {
    /// Open (or create) the SQLite database at `path` and initialize WAL tables.
    ///
    /// # Errors
    /// Returns an error if the parent directory cannot be created or SQLite initialization fails.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating db directory {}", parent.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("opening sqlite db {}", path.display()))?;
        Self::init_conn(conn)
    }

    /// Create an in-memory SQLite store for unit tests.
    ///
    /// # Errors
    /// Returns an error if SQLite initialization fails.
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init_conn(conn)
    }

    fn init_conn(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS guild_settings (
                 guild_id INTEGER PRIMARY KEY,
                 allowed_role_ids TEXT NOT NULL,
                 language TEXT NOT NULL,
                 announce_enabled INTEGER NOT NULL DEFAULT 1
             );
             CREATE TABLE IF NOT EXISTS voice_sessions (
                 guild_id INTEGER PRIMARY KEY,
                 channel_id INTEGER NOT NULL,
                 text_channel_id INTEGER NOT NULL,
                 current_track_json TEXT,
                 position_secs INTEGER NOT NULL DEFAULT 0,
                 was_connected INTEGER NOT NULL DEFAULT 1
             );",
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Load settings for `guild_id`, returning defaults if none are persisted yet.
    ///
    /// # Errors
    /// Returns an error if the SQLite query or JSON deserialization fails.
    pub fn get_guild_settings(
        &self,
        guild_id: GuildId,
        default_role: Option<RoleId>,
        default_lang: Lang,
    ) -> Result<GuildSettings> {
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        let row = conn
            .query_row(
                "SELECT allowed_role_ids, language, announce_enabled
                 FROM guild_settings WHERE guild_id = ?1",
                params![guild_id.get() as i64],
                |r| {
                    let roles_json: String = r.get(0)?;
                    let lang_raw: String = r.get(1)?;
                    let announce_int: i64 = r.get(2)?;
                    Ok((roles_json, lang_raw, announce_int != 0))
                },
            )
            .optional()?;

        match row {
            Some((roles_json, lang_raw, announce_enabled)) => {
                let raw_ids: Vec<u64> = serde_json::from_str(&roles_json)
                    .context("parsing allowed_role_ids JSON from sqlite")?;
                Ok(GuildSettings {
                    guild_id,
                    allowed_role_ids: raw_ids.into_iter().map(RoleId::new).collect(),
                    language: lang_raw.parse().unwrap_or(default_lang),
                    announce_enabled,
                })
            }
            None => Ok(GuildSettings::default_for(
                guild_id,
                default_role,
                default_lang,
            )),
        }
    }

    /// Upsert per-guild settings.
    ///
    /// # Errors
    /// Returns an error if serialization or the SQLite write fails.
    pub fn save_guild_settings(&self, settings: &GuildSettings) -> Result<()> {
        let raw_ids: Vec<u64> = settings.allowed_role_ids.iter().map(|r| r.get()).collect();
        let roles_json = serde_json::to_string(&raw_ids)?;
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        conn.execute(
            "INSERT INTO guild_settings (guild_id, allowed_role_ids, language, announce_enabled)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(guild_id) DO UPDATE SET
                 allowed_role_ids = excluded.allowed_role_ids,
                 language = excluded.language,
                 announce_enabled = excluded.announce_enabled",
            params![
                settings.guild_id.get() as i64,
                roles_json,
                settings.language.code(),
                i64::from(settings.announce_enabled),
            ],
        )?;
        Ok(())
    }

    /// Persist or update an active voice session for 24/7 restart recovery.
    ///
    /// # Errors
    /// Returns an error if serialization or SQLite write fails.
    pub fn upsert_voice_session(&self, session: &VoiceSessionRecord) -> Result<()> {
        let track_json = session
            .current_track
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        conn.execute(
            "INSERT INTO voice_sessions
                (guild_id, channel_id, text_channel_id, current_track_json, position_secs, was_connected)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(guild_id) DO UPDATE SET
                 channel_id = excluded.channel_id,
                 text_channel_id = excluded.text_channel_id,
                 current_track_json = excluded.current_track_json,
                 position_secs = excluded.position_secs,
                 was_connected = excluded.was_connected",
            params![
                session.guild_id.get() as i64,
                session.channel_id.get() as i64,
                session.text_channel_id.get() as i64,
                track_json,
                session.position_secs as i64,
                i64::from(session.was_connected),
            ],
        )?;
        Ok(())
    }

    /// Mark a guild's voice session as disconnected so it won't auto-rejoin on next boot.
    ///
    /// # Errors
    /// Returns an error if the SQLite update fails.
    pub fn clear_voice_session(&self, guild_id: GuildId) -> Result<()> {
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        conn.execute(
            "DELETE FROM voice_sessions WHERE guild_id = ?1",
            params![guild_id.get() as i64],
        )?;
        Ok(())
    }

    /// List all voice sessions that were active prior to shutdown.
    ///
    /// # Errors
    /// Returns an error if reading or parsing rows fails.
    pub fn list_active_voice_sessions(&self) -> Result<Vec<VoiceSessionRecord>> {
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT guild_id, channel_id, text_channel_id, current_track_json, position_secs, was_connected
             FROM voice_sessions WHERE was_connected = 1",
        )?;
        let rows = stmt.query_map([], |r| {
            let guild_id: i64 = r.get(0)?;
            let channel_id: i64 = r.get(1)?;
            let text_channel_id: i64 = r.get(2)?;
            let track_json: Option<String> = r.get(3)?;
            let position_secs: i64 = r.get(4)?;
            let was_connected: i64 = r.get(5)?;
            Ok((
                guild_id,
                channel_id,
                text_channel_id,
                track_json,
                position_secs,
                was_connected,
            ))
        })?;

        let mut out = Vec::new();
        for row in rows {
            let (gid, cid, tcid, track_json, pos, connected) = row?;
            let current_track = track_json
                .as_deref()
                .map(serde_json::from_str::<PersistedTrack>)
                .transpose()?;
            out.push(VoiceSessionRecord {
                guild_id: GuildId::new(gid as u64),
                channel_id: ChannelId::new(cid as u64),
                text_channel_id: ChannelId::new(tcid as u64),
                current_track,
                position_secs: pos.max(0) as u64,
                was_connected: connected != 0,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guild_settings_and_voice_session_roundtrip() {
        let store = Store::open_in_memory().expect("in-memory db opens");
        let gid = GuildId::new(12345);

        let initial = store
            .get_guild_settings(gid, Some(RoleId::new(999)), Lang::En)
            .expect("reads default");
        assert_eq!(initial.allowed_role_ids, vec![RoleId::new(999)]);
        assert_eq!(initial.language, Lang::En);

        let updated = GuildSettings {
            guild_id: gid,
            allowed_role_ids: vec![RoleId::new(111), RoleId::new(222)],
            language: Lang::Id,
            announce_enabled: false,
        };
        store.save_guild_settings(&updated).expect("saves settings");
        let loaded = store
            .get_guild_settings(gid, None, Lang::En)
            .expect("reloads settings");
        assert_eq!(loaded, updated);

        let session = VoiceSessionRecord {
            guild_id: gid,
            channel_id: ChannelId::new(555),
            text_channel_id: ChannelId::new(666),
            current_track: Some(PersistedTrack {
                title: "Prom Queen".into(),
                display_url: "https://open.spotify.com/track/abc".into(),
                play_query: "ytsearch1:Beach Bunny Prom Queen".into(),
                duration_secs: Some(136),
                thumbnail_url: None,
                requester_tag: "user".into(),
                requester_id: 42,
            }),
            position_secs: 30,
            was_connected: true,
        };
        store
            .upsert_voice_session(&session)
            .expect("upserts session");
        let active = store
            .list_active_voice_sessions()
            .expect("lists active sessions");
        assert_eq!(active, vec![session]);

        store.clear_voice_session(gid).expect("clears session");
        assert!(store
            .list_active_voice_sessions()
            .expect("empty after clear")
            .is_empty());
    }
}
