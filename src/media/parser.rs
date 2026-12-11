//! URL classification, Spotify link parsing, and safe `yt-dlp` subprocess wrappers.

use std::collections::HashSet;
use std::time::Duration;

use anyhow::{Context, Result};
use rand::seq::SliceRandom;
use serde::Deserialize;
use serenity::model::id::UserId;
use tokio::process::Command;
use url::Url;

use crate::config::Config;
use crate::media::{ResolvedMedia, TrackRequest};

/// Supported Spotify resource types.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpotifyKind {
    Track,
    Playlist,
    Album,
    Artist,
    Episode,
}

impl SpotifyKind {
    /// Lowercase URL path segment used by Spotify.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Playlist => "playlist",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Episode => "episode",
        }
    }
}

/// Classification of raw user input passed to `/play`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InputKind {
    YouTubeVideo(String),
    YouTubePlaylist(String),
    Spotify { kind: SpotifyKind, id: String },
    SearchQuery(String),
}

/// Candidate item returned by `/search`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchCandidate {
    pub title: String,
    pub url: String,
    pub duration: Option<Duration>,
    pub thumbnail_url: Option<String>,
    pub is_live: bool,
}

/// Classify a raw URL or search phrase into YouTube, Spotify, or SearchQuery.
#[must_use]
pub fn classify_input(raw: &str) -> InputKind {
    let trimmed = raw.trim();
    let Ok(parsed) = Url::parse(trimmed) else {
        return InputKind::SearchQuery(trimmed.to_owned());
    };

    if !matches!(parsed.scheme(), "http" | "https") {
        return InputKind::SearchQuery(trimmed.to_owned());
    }

    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();

    if host == "open.spotify.com" || host.ends_with(".spotify.com") {
        if let Some((kind, id)) = parse_spotify_path(&parsed) {
            return InputKind::Spotify { kind, id };
        }
    }

    if is_youtube_host(&host) {
        let is_playlist_path = parsed.path().starts_with("/playlist");
        let has_list_param = parsed
            .query_pairs()
            .any(|(k, v)| k == "list" && !v.is_empty());
        let has_video_param =
            parsed.query_pairs().any(|(k, v)| k == "v" && !v.is_empty()) || host == "youtu.be";

        if is_playlist_path || (has_list_param && !has_video_param) {
            return InputKind::YouTubePlaylist(trimmed.to_owned());
        }
        return InputKind::YouTubeVideo(trimmed.to_owned());
    }

    InputKind::SearchQuery(trimmed.to_owned())
}

fn is_youtube_host(host: &str) -> bool {
    matches!(
        host,
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be"
    )
}

fn parse_spotify_path(url: &Url) -> Option<(SpotifyKind, String)> {
    let segments: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();

    // Handle optional `/intl-xx/...` prefix on open.spotify.com URLs
    let relevant = match segments.first() {
        Some(first) if first.starts_with("intl-") => &segments[1..],
        _ => &segments[..],
    };

    if relevant.len() < 2 {
        return None;
    }

    let kind = match relevant[0] {
        "track" => SpotifyKind::Track,
        "playlist" => SpotifyKind::Playlist,
        "album" => SpotifyKind::Album,
        "artist" => SpotifyKind::Artist,
        "episode" => SpotifyKind::Episode,
        _ => return None,
    };

    let id = relevant[1].trim();
    if id.is_empty() {
        return None;
    }
    Some((kind, id.to_owned()))
}

/// Build shared `yt-dlp` base arguments (cookies + optional ffmpeg path + extra args from config).
#[must_use]
pub fn ytdlp_base_args(config: &Config) -> Vec<String> {
    let mut args = vec!["--no-warnings".to_owned(), "--ignore-errors".to_owned()];
    if config.ffmpeg_path != "ffmpeg" {
        args.push("--ffmpeg-location".to_owned());
        args.push(config.ffmpeg_path.clone());
    }
    if let Some(cookies) = &config.ytdlp_cookies_file {
        if cookies.exists() {
            args.push("--cookies".to_owned());
            args.push(cookies.to_string_lossy().into_owned());
        }
    }
    args.extend(config.ytdlp_extra_args.iter().cloned());
    args
}

#[derive(Debug, Deserialize)]
struct YtDlpJson {
    title: Option<String>,
    webpage_url: Option<String>,
    url: Option<String>,
    id: Option<String>,
    duration: Option<f64>,
    thumbnail: Option<String>,
    is_live: Option<bool>,
    entries: Option<Vec<YtDlpJson>>,
}

impl YtDlpJson {
    fn resolve_url(&self) -> Option<String> {
        self.webpage_url
            .clone()
            .or_else(|| {
                self.url
                    .as_deref()
                    .filter(|u| u.starts_with("http"))
                    .map(str::to_owned)
            })
            .or_else(|| {
                self.id
                    .as_deref()
                    .map(|id| format!("https://www.youtube.com/watch?v={id}"))
            })
    }

    fn to_candidate(&self) -> Option<SearchCandidate> {
        let title = self.title.as_deref()?.trim().to_owned();
        if title.is_empty() || title == "[Deleted video]" || title == "[Private video]" {
            return None;
        }
        let url = self.resolve_url()?;
        let duration = self
            .duration
            .filter(|d| *d > 0.0 && d.is_finite())
            .map(|d| Duration::from_secs(d.round() as u64));
        Some(SearchCandidate {
            title,
            url,
            duration,
            thumbnail_url: self.thumbnail.clone(),
            is_live: self.is_live.unwrap_or(false),
        })
    }
}

/// Extract metadata for a single video or `ytsearch1:` query via `yt-dlp`.
///
/// # Errors
/// Returns an error if `yt-dlp` fails, yields no playable entry, or exceeds `max_track_duration`.
pub async fn ytdlp_extract_single(
    config: &Config,
    query_or_url: &str,
    requester_id: UserId,
    requester_tag: &str,
) -> Result<TrackRequest> {
    let mut args = ytdlp_base_args(config);
    args.extend([
        "-J".to_owned(),
        "--no-playlist".to_owned(),
        "--default-search".to_owned(),
        "ytsearch".to_owned(),
        query_or_url.to_owned(),
    ]);

    let output = run_ytdlp(&config.ytdlp_path, &args).await?;
    let parsed: YtDlpJson =
        serde_json::from_slice(&output).context("parsing yt-dlp single JSON output")?;

    let entry = match parsed.entries {
        Some(mut entries) if !entries.is_empty() => entries.remove(0),
        _ => parsed,
    };

    let candidate = entry
        .to_candidate()
        .context("no playable video found for query/URL")?;

    enforce_duration_limit(candidate.duration, candidate.is_live, config)?;

    Ok(TrackRequest {
        title: candidate.title,
        display_url: candidate.url.clone(),
        play_query: candidate.url,
        duration: candidate.duration,
        thumbnail_url: candidate.thumbnail_url,
        requester_id,
        requester_tag: requester_tag.to_owned(),
        is_live: candidate.is_live,
        is_ambient: false,
    })
}

/// Search YouTube via `yt-dlp` and return up to `limit` candidates for `/search`.
///
/// # Errors
/// Returns an error if `yt-dlp` execution or JSON parsing fails.
pub async fn ytdlp_search(
    config: &Config,
    query: &str,
    limit: usize,
) -> Result<Vec<SearchCandidate>> {
    let count = limit.clamp(1, 10);
    let mut args = ytdlp_base_args(config);
    args.extend([
        "-J".to_owned(),
        "--flat-playlist".to_owned(),
        format!("ytsearch{count}:{query}"),
    ]);

    let output = run_ytdlp(&config.ytdlp_path, &args).await?;
    let parsed: YtDlpJson =
        serde_json::from_slice(&output).context("parsing yt-dlp search JSON output")?;

    let candidates = parsed
        .entries
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| e.to_candidate())
        .collect();
    Ok(candidates)
}

/// Extract a YouTube playlist quickly using `--flat-playlist` up to `config.max_playlist_tracks`.
///
/// # Errors
/// Returns an error if the playlist is empty or inaccessible.
pub async fn ytdlp_extract_playlist(
    config: &Config,
    url: &str,
    requester_id: UserId,
    requester_tag: &str,
) -> Result<ResolvedMedia> {
    let mut args = ytdlp_base_args(config);
    args.extend([
        "-J".to_owned(),
        "--flat-playlist".to_owned(),
        "--playlist-end".to_owned(),
        config.max_playlist_tracks.to_string(),
        url.to_owned(),
    ]);

    let output = run_ytdlp(&config.ytdlp_path, &args).await?;
    let parsed: YtDlpJson =
        serde_json::from_slice(&output).context("parsing yt-dlp playlist JSON")?;

    let playlist_name = parsed
        .title
        .unwrap_or_else(|| "YouTube Playlist".to_owned());

    let mut tracks: Vec<TrackRequest> = parsed
        .entries
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| e.to_candidate())
        .filter(|c| enforce_duration_limit(c.duration, c.is_live, config).is_ok())
        .map(|c| TrackRequest {
            title: c.title,
            display_url: c.url.clone(),
            play_query: c.url,
            duration: c.duration,
            thumbnail_url: c.thumbnail_url,
            requester_id,
            requester_tag: requester_tag.to_owned(),
            is_live: c.is_live,
            is_ambient: false,
        })
        .collect();

    if tracks.is_empty() {
        anyhow::bail!("playlist is empty or contains no playable videos within duration limits");
    }

    let first = tracks.remove(0);
    if tracks.is_empty() {
        Ok(ResolvedMedia::Single(first))
    } else {
        Ok(ResolvedMedia::Playlist {
            name: playlist_name,
            first,
            remaining: tracks,
        })
    }
}

/// Extract a YouTube video ID from `youtube.com/watch?v=...`, `youtu.be/...`, `shorts/...`, or `live/...`.
#[must_use]
pub fn extract_youtube_video_id(raw_url: &str) -> Option<String> {
    let parsed = Url::parse(raw_url.trim()).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if !is_youtube_host(&host) {
        return None;
    }
    if host == "youtu.be" {
        return parsed
            .path_segments()?
            .find(|s| !s.is_empty())
            .map(str::to_owned);
    }
    if let Some((_, v)) = parsed
        .query_pairs()
        .find(|(k, v)| k == "v" && !v.is_empty())
    {
        return Some(v.into_owned());
    }
    let segs: Vec<&str> = parsed.path_segments()?.filter(|s| !s.is_empty()).collect();
    if segs.len() >= 2 && matches!(segs[0], "shorts" | "live" | "embed") {
        return Some(segs[1].to_owned());
    }
    None
}

/// Resolve a `play_query` (YouTube URL or `ytsearch1:...`) into its YouTube video ID.
async fn resolve_seed_video_id(config: &Config, play_query: &str) -> Result<String> {
    if let Some(id) = extract_youtube_video_id(play_query) {
        return Ok(id);
    }
    let mut args = ytdlp_base_args(config);
    args.extend([
        "--get-id".to_owned(),
        "--no-playlist".to_owned(),
        "--default-search".to_owned(),
        "ytsearch".to_owned(),
        play_query.to_owned(),
    ]);
    let output = run_ytdlp(&config.ytdlp_path, &args).await?;
    let id = String::from_utf8_lossy(&output)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_owned)
        .context("could not resolve seed YouTube video ID for radio mix")?;
    Ok(id)
}

/// Fetch same-genre popular/viral recommendations using YouTube Music's `RDAMVM` Mix playlist.
///
/// Filters out the seed track and any URLs in `exclude_urls`, shuffles the top candidates lightly,
/// and returns up to `limit` tracks.
///
/// # Errors
/// Returns an error if `yt-dlp` cannot resolve the seed video ID or fetch the mix playlist.
pub async fn ytdlp_extract_radio_mix(
    config: &Config,
    seed_play_query: &str,
    exclude_urls: &HashSet<String>,
    requester_id: UserId,
    requester_tag: &str,
    limit: usize,
) -> Result<Vec<TrackRequest>> {
    let seed_id = resolve_seed_video_id(config, seed_play_query).await?;
    let mix_url = format!("https://music.youtube.com/watch?v={seed_id}&list=RDAMVM{seed_id}");
    let fetch_cap = (limit + exclude_urls.len() + 5).clamp(15, 35);

    let mut args = ytdlp_base_args(config);
    args.extend([
        "-J".to_owned(),
        "--flat-playlist".to_owned(),
        "--playlist-end".to_owned(),
        fetch_cap.to_string(),
        mix_url,
    ]);

    let output = run_ytdlp(&config.ytdlp_path, &args).await?;
    let parsed: YtDlpJson =
        serde_json::from_slice(&output).context("parsing yt-dlp radio mix JSON")?;

    let mut candidates: Vec<TrackRequest> = parsed
        .entries
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| e.to_candidate())
        .filter(|c| extract_youtube_video_id(&c.url).as_deref() != Some(seed_id.as_str()))
        .filter(|c| !exclude_urls.contains(&c.url))
        .filter(|c| enforce_duration_limit(c.duration, c.is_live, config).is_ok())
        .map(|c| TrackRequest {
            title: c.title,
            display_url: c.url.clone(),
            play_query: c.url,
            duration: c.duration,
            thumbnail_url: c.thumbnail_url,
            requester_id,
            requester_tag: requester_tag.to_owned(),
            is_live: c.is_live,
            is_ambient: false,
        })
        .collect();

    // Shuffle within the top mix window so results stay popular & genre-cohesive without static order.
    candidates.shuffle(&mut rand::thread_rng());
    candidates.truncate(limit);
    Ok(candidates)
}

/// Check `max_track_duration` when configured (> 0s) and not a live stream.
pub fn enforce_duration_limit(
    duration: Option<Duration>,
    is_live: bool,
    config: &Config,
) -> Result<()> {
    if is_live || config.max_track_duration.is_zero() {
        return Ok(());
    }
    if let Some(d) = duration {
        if d > config.max_track_duration {
            anyhow::bail!(
                "track duration ({}s) exceeds max allowed ({}s)",
                d.as_secs(),
                config.max_track_duration.as_secs()
            );
        }
    }
    Ok(())
}

async fn run_ytdlp(bin: &str, args: &[String]) -> Result<Vec<u8>> {
    let output = Command::new(bin)
        .args(args)
        .output()
        .await
        .with_context(|| format!("failed to execute '{bin}' — is yt-dlp installed?"))?;

    if !output.status.success() && output.stdout.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("yt-dlp exited with {}: {}", output.status, stderr.trim());
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_youtube_spotify_and_search() {
        assert_eq!(
            classify_input("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            InputKind::YouTubeVideo("https://www.youtube.com/watch?v=dQw4w9WgXcQ".into())
        );
        assert_eq!(
            classify_input("https://music.youtube.com/watch?v=abc123&list=RDabc123"),
            InputKind::YouTubeVideo(
                "https://music.youtube.com/watch?v=abc123&list=RDabc123".into()
            )
        );
        assert_eq!(
            classify_input("https://www.youtube.com/playlist?list=PL12345"),
            InputKind::YouTubePlaylist("https://www.youtube.com/playlist?list=PL12345".into())
        );
        assert_eq!(
            classify_input("https://open.spotify.com/track/3frZl6bno6us1TLjr6PZ4h?si=xyz"),
            InputKind::Spotify {
                kind: SpotifyKind::Track,
                id: "3frZl6bno6us1TLjr6PZ4h".into()
            }
        );
        assert_eq!(
            classify_input("https://open.spotify.com/intl-id/playlist/37i9dQZF1DXcBWIGoYBM5M"),
            InputKind::Spotify {
                kind: SpotifyKind::Playlist,
                id: "37i9dQZF1DXcBWIGoYBM5M".into()
            }
        );
        assert_eq!(
            classify_input("prom queen beach bunny"),
            InputKind::SearchQuery("prom queen beach bunny".into())
        );
        assert_eq!(
            extract_youtube_video_id("https://youtu.be/dc6SSu5pnHw?si=123").as_deref(),
            Some("dc6SSu5pnHw")
        );
        assert_eq!(
            extract_youtube_video_id("https://music.youtube.com/watch?v=dc6SSu5pnHw&list=RD1")
                .as_deref(),
            Some("dc6SSu5pnHw")
        );
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/shorts/abcDEF123").as_deref(),
            Some("abcDEF123")
        );
    }
}
