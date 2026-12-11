//! Media resolution (YouTube, Spotify hybrid, keyword search) and bounded LRU audio cache.

pub mod cache;
pub mod parser;
pub mod spotify;

use std::time::Duration;

use anyhow::Result;
use reqwest::Client;
use serenity::model::id::UserId;

use crate::config::Config;
use crate::storage::PersistedTrack;

pub use cache::AudioCache;
pub use parser::{classify_input, InputKind};
pub use spotify::SpotifyResolver;

/// A playable track item in a guild's queue.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrackRequest {
    pub title: String,
    pub display_url: String,
    /// Direct YouTube URL or `ytsearch1:<query>` resolved before playback.
    pub play_query: String,
    pub duration: Option<Duration>,
    pub thumbnail_url: Option<String>,
    pub requester_id: UserId,
    pub requester_tag: String,
    pub is_live: bool,
    pub is_ambient: bool,
}

impl TrackRequest {
    /// Convert into a serializable snapshot for SQLite restart recovery.
    #[must_use]
    pub fn to_persisted(&self) -> PersistedTrack {
        PersistedTrack {
            title: self.title.clone(),
            display_url: self.display_url.clone(),
            play_query: self.play_query.clone(),
            duration_secs: self.duration.map(|d| d.as_secs()),
            thumbnail_url: self.thumbnail_url.clone(),
            requester_tag: self.requester_tag.clone(),
            requester_id: self.requester_id.get(),
        }
    }

    /// Reconstruct a [`TrackRequest`] from a persisted SQLite record.
    #[must_use]
    pub fn from_persisted(p: PersistedTrack) -> Self {
        Self {
            title: p.title,
            display_url: p.display_url,
            play_query: p.play_query,
            duration: p.duration_secs.map(Duration::from_secs),
            thumbnail_url: p.thumbnail_url,
            requester_id: UserId::new(p.requester_id),
            requester_tag: p.requester_tag,
            is_live: false,
            is_ambient: false,
        }
    }
}

/// Output of resolving a user's `play` query (single track or lazy playlist).
#[derive(Clone, Debug)]
pub enum ResolvedMedia {
    Single(TrackRequest),
    Playlist {
        name: String,
        first: TrackRequest,
        remaining: Vec<TrackRequest>,
    },
}

/// Shared media resolver coordinating YouTube (`yt-dlp`) and Spotify (API + embed fallback).
#[derive(Clone)]
pub struct MediaResolver {
    pub spotify: SpotifyResolver,
}

impl MediaResolver {
    /// Create a new resolver using a shared `reqwest::Client`.
    #[must_use]
    pub fn new(http: Client, config: &Config) -> Self {
        let spotify = SpotifyResolver::new(
            http,
            config.spotify_client_id.clone(),
            config.spotify_client_secret.clone(),
        );
        Self { spotify }
    }

    /// Resolve a user's URL or search query into a single track or lazy playlist.
    ///
    /// # Errors
    /// Returns an error if the link/query fails to resolve, has no results, or exceeds limits.
    pub async fn resolve(
        &self,
        raw_input: &str,
        requester_id: UserId,
        requester_tag: &str,
        config: &Config,
    ) -> Result<ResolvedMedia> {
        match classify_input(raw_input) {
            InputKind::Spotify { kind, id } => {
                self.spotify
                    .resolve(kind, &id, requester_id, requester_tag, config)
                    .await
            }
            InputKind::YouTubePlaylist(url) => {
                parser::ytdlp_extract_playlist(config, &url, requester_id, requester_tag).await
            }
            InputKind::YouTubeVideo(url) => {
                let track =
                    parser::ytdlp_extract_single(config, &url, requester_id, requester_tag).await?;
                Ok(ResolvedMedia::Single(track))
            }
            InputKind::SearchQuery(query) => {
                let search = format!("ytsearch1:{query}");
                let track =
                    parser::ytdlp_extract_single(config, &search, requester_id, requester_tag)
                        .await?;
                Ok(ResolvedMedia::Single(track))
            }
        }
    }
}
