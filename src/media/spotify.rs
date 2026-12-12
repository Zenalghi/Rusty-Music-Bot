//! Hybrid Spotify metadata resolver (Official Web API + public embed JSON fallback).

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use base64::Engine as _;
use reqwest::Client;
use serde::Deserialize;
use serenity::model::id::UserId;
use tokio::sync::Mutex;

use crate::config::Config;
use crate::media::parser::{enforce_duration_limit, SpotifyKind};
use crate::media::{ResolvedMedia, TrackRequest};

#[derive(Clone)]
pub struct SpotifyResolver {
    http: Client,
    credentials: Option<(String, String)>,
    token_cache: Arc<Mutex<Option<(String, Instant)>>>,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct ApiArtist {
    name: String,
}

#[derive(Debug, Deserialize)]
struct ApiImage {
    url: String,
}

#[derive(Debug, Deserialize)]
struct ApiAlbum {
    images: Option<Vec<ApiImage>>,
}

#[derive(Debug, Deserialize)]
struct ApiTrack {
    name: String,
    id: Option<String>,
    duration_ms: Option<u64>,
    artists: Option<Vec<ApiArtist>>,
    album: Option<ApiAlbum>,
    external_urls: Option<ApiExternalUrls>,
}

#[derive(Debug, Deserialize)]
struct ApiExternalUrls {
    spotify: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiPlaylistItem {
    track: Option<ApiTrack>,
}

#[derive(Debug, Deserialize)]
struct ApiPaging<T> {
    items: Vec<T>,
    next: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiPlaylistResponse {
    name: String,
    tracks: ApiPaging<ApiPlaylistItem>,
}

#[derive(Debug, Deserialize)]
struct ApiAlbumResponse {
    name: String,
    images: Option<Vec<ApiImage>>,
    tracks: ApiPaging<ApiTrack>,
}

#[derive(Debug, Deserialize)]
struct ApiArtistTopTracks {
    tracks: Vec<ApiTrack>,
}

#[derive(Debug, Deserialize)]
struct ApiEpisode {
    name: String,
    id: String,
    duration_ms: Option<u64>,
    images: Option<Vec<ApiImage>>,
    show: Option<ApiShow>,
    external_urls: Option<ApiExternalUrls>,
}

#[derive(Debug, Deserialize)]
struct ApiShow {
    name: String,
}

impl SpotifyResolver {
    /// Create a new hybrid Spotify resolver.
    #[must_use]
    pub fn new(http: Client, client_id: Option<String>, client_secret: Option<String>) -> Self {
        let credentials = match (client_id, client_secret) {
            (Some(id), Some(secret)) if !id.is_empty() && !secret.is_empty() => Some((id, secret)),
            _ => None,
        };
        Self {
            http,
            credentials,
            token_cache: Arc::new(Mutex::new(None)),
        }
    }

    /// Resolve a Spotify resource via Web API (when configured) or public embed metadata fallback.
    ///
    /// # Errors
    /// Returns an error if both API and fallback metadata extraction fail or return zero tracks.
    pub async fn resolve(
        &self,
        kind: SpotifyKind,
        id: &str,
        requester_id: UserId,
        requester_tag: &str,
        config: &Config,
    ) -> Result<ResolvedMedia> {
        if let Some((cid, csec)) = &self.credentials {
            match self
                .resolve_via_api(kind, id, cid, csec, requester_id, requester_tag, config)
                .await
            {
                Ok(res) => return Ok(res),
                Err(err) => {
                    tracing::warn!(
                        ?err,
                        "Spotify API lookup failed; falling back to embed scraper"
                    );
                }
            }
        }

        self.resolve_via_embed(kind, id, requester_id, requester_tag, config)
            .await
    }

    async fn access_token(&self, client_id: &str, client_secret: &str) -> Result<String> {
        let mut guard = self.token_cache.lock().await;
        if let Some((token, expires_at)) = guard.as_ref() {
            if Instant::now() + Duration::from_secs(30) < *expires_at {
                return Ok(token.clone());
            }
        }

        let auth = base64::engine::general_purpose::STANDARD
            .encode(format!("{client_id}:{client_secret}"));

        let resp: TokenResponse = self
            .http
            .post("https://accounts.spotify.com/api/token")
            .header("Authorization", format!("Basic {auth}"))
            .form(&[("grant_type", "client_credentials")])
            .send()
            .await
            .context("requesting Spotify OAuth token")?
            .error_for_status()
            .context("Spotify OAuth token HTTP error")?
            .json()
            .await
            .context("parsing Spotify OAuth token JSON")?;

        let expires_at = Instant::now() + Duration::from_secs(resp.expires_in);
        *guard = Some((resp.access_token.clone(), expires_at));
        Ok(resp.access_token)
    }

    #[allow(clippy::too_many_arguments)]
    async fn resolve_via_api(
        &self,
        kind: SpotifyKind,
        id: &str,
        client_id: &str,
        client_secret: &str,
        requester_id: UserId,
        requester_tag: &str,
        config: &Config,
    ) -> Result<ResolvedMedia> {
        let token = self.access_token(client_id, client_secret).await?;

        match kind {
            SpotifyKind::Track => {
                let url = format!("https://api.spotify.com/v1/tracks/{id}");
                let track: ApiTrack = self.api_get(&url, &token).await?;
                let req = track_to_request(track, None, requester_id, requester_tag, config)?;
                Ok(ResolvedMedia::Single(req))
            }
            SpotifyKind::Episode => {
                let url = format!("https://api.spotify.com/v1/episodes/{id}");
                let ep: ApiEpisode = self.api_get(&url, &token).await?;
                let duration = ep.duration_ms.map(Duration::from_millis);
                enforce_duration_limit(duration, false, config)?;
                let show_name = ep.show.map(|s| s.name).unwrap_or_default();
                let title = if show_name.is_empty() {
                    ep.name.clone()
                } else {
                    format!("{} - {}", ep.name, show_name)
                };
                let display_url = ep
                    .external_urls
                    .and_then(|e| e.spotify)
                    .unwrap_or_else(|| format!("https://open.spotify.com/episode/{}", ep.id));
                let thumb = ep
                    .images
                    .and_then(|mut v| v.drain(..).next().map(|i| i.url));
                Ok(ResolvedMedia::Single(TrackRequest {
                    play_query: build_spotify_yt_query(&ep.name, &show_name),
                    title,
                    display_url,
                    duration,
                    thumbnail_url: thumb,
                    requester_id,
                    requester_tag: requester_tag.to_owned(),
                    is_live: false,
                    is_ambient: false,
                }))
            }
            SpotifyKind::Playlist => {
                let url = format!("https://api.spotify.com/v1/playlists/{id}");
                let first_page: ApiPlaylistResponse = self.api_get(&url, &token).await?;
                let name = first_page.name;
                let mut collected = Vec::new();
                for item in first_page.tracks.items {
                    if let Some(t) = item.track {
                        if let Ok(req) =
                            track_to_request(t, None, requester_id, requester_tag, config)
                        {
                            collected.push(req);
                            if collected.len() >= config.max_playlist_tracks {
                                break;
                            }
                        }
                    }
                }
                let mut next_url = first_page.tracks.next;
                while let Some(url) = next_url.take() {
                    if collected.len() >= config.max_playlist_tracks {
                        break;
                    }
                    let page: ApiPaging<ApiPlaylistItem> = self.api_get(&url, &token).await?;
                    next_url = page.next;
                    for item in page.items {
                        if let Some(t) = item.track {
                            if let Ok(req) =
                                track_to_request(t, None, requester_id, requester_tag, config)
                            {
                                collected.push(req);
                                if collected.len() >= config.max_playlist_tracks {
                                    break;
                                }
                            }
                        }
                    }
                }
                into_resolved_playlist(name, collected)
            }
            SpotifyKind::Album => {
                let url = format!("https://api.spotify.com/v1/albums/{id}");
                let album: ApiAlbumResponse = self.api_get(&url, &token).await?;
                let cover = album
                    .images
                    .and_then(|mut imgs| imgs.drain(..).next().map(|i| i.url));
                let mut collected = Vec::new();
                for t in album.tracks.items {
                    if let Ok(req) =
                        track_to_request(t, cover.clone(), requester_id, requester_tag, config)
                    {
                        collected.push(req);
                        if collected.len() >= config.max_playlist_tracks {
                            break;
                        }
                    }
                }
                into_resolved_playlist(album.name, collected)
            }
            SpotifyKind::Artist => {
                let url = format!("https://api.spotify.com/v1/artists/{id}/top-tracks?market=US");
                let resp: ApiArtistTopTracks = self.api_get(&url, &token).await?;
                let collected: Vec<TrackRequest> = resp
                    .tracks
                    .into_iter()
                    .take(config.max_playlist_tracks)
                    .filter_map(|t| {
                        track_to_request(t, None, requester_id, requester_tag, config).ok()
                    })
                    .collect();
                into_resolved_playlist("Artist Top Tracks".to_owned(), collected)
            }
        }
    }

    async fn api_get<T: for<'de> Deserialize<'de>>(&self, url: &str, token: &str) -> Result<T> {
        self.http
            .get(url)
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()?
            .json::<T>()
            .await
            .map_err(Into::into)
    }

    async fn resolve_via_embed(
        &self,
        kind: SpotifyKind,
        id: &str,
        requester_id: UserId,
        requester_tag: &str,
        config: &Config,
    ) -> Result<ResolvedMedia> {
        let embed_url = format!("https://open.spotify.com/embed/{}/{id}", kind.as_str());
        let html = self
            .http
            .get(&embed_url)
            .header("User-Agent", "Mozilla/5.0")
            .send()
            .await
            .context("fetching Spotify embed page")?
            .error_for_status()
            .context("Spotify embed page returned error status")?
            .text()
            .await?;

        let json_str = extract_next_data_json(&html)
            .context("could not locate Spotify metadata payload in embed page")?;

        parse_embed_next_data(json_str, kind, id, requester_id, requester_tag, config)
    }
}

fn track_to_request(
    t: ApiTrack,
    fallback_thumb: Option<String>,
    requester_id: UserId,
    requester_tag: &str,
    config: &Config,
) -> Result<TrackRequest> {
    let duration = t.duration_ms.map(Duration::from_millis);
    enforce_duration_limit(duration, false, config)?;

    let artists = t
        .artists
        .unwrap_or_default()
        .into_iter()
        .map(|a| a.name)
        .collect::<Vec<_>>()
        .join(", ");

    let display_title = if artists.is_empty() {
        t.name.clone()
    } else {
        format!("{} by {}", t.name, artists)
    };

    let display_url = t
        .external_urls
        .and_then(|e| e.spotify)
        .or_else(|| {
            t.id.map(|id| format!("https://open.spotify.com/track/{id}"))
        })
        .unwrap_or_else(|| "https://open.spotify.com".to_owned());

    let thumb = t
        .album
        .and_then(|a| a.images)
        .and_then(|mut imgs| imgs.drain(..).next().map(|i| i.url))
        .or(fallback_thumb);

    Ok(TrackRequest {
        title: display_title,
        display_url,
        play_query: build_spotify_yt_query(&t.name, &artists),
        duration,
        thumbnail_url: thumb,
        requester_id,
        requester_tag: requester_tag.to_owned(),
        is_live: false,
        is_ambient: false,
    })
}

fn into_resolved_playlist(name: String, mut tracks: Vec<TrackRequest>) -> Result<ResolvedMedia> {
    if tracks.is_empty() {
        anyhow::bail!("Spotify resource contains no playable tracks");
    }
    let first = tracks.remove(0);
    if tracks.is_empty() {
        Ok(ResolvedMedia::Single(first))
    } else {
        Ok(ResolvedMedia::Playlist {
            name,
            first,
            remaining: tracks,
        })
    }
}

/// Build a YouTube query tuned for official audio / YouTube Music Topic results.
#[must_use]
pub fn build_spotify_yt_query(title: &str, artist: &str) -> String {
    if artist.trim().is_empty() {
        format!("ytsearch1:{title} official audio")
    } else {
        format!("ytsearch1:{artist} - {title} official audio")
    }
}

/// Extract the JSON payload inside `<script id="__NEXT_DATA__" ...>...</script>`.
pub fn extract_next_data_json(html: &str) -> Option<&str> {
    let marker = "id=\"__NEXT_DATA__\"";
    let start_marker = html.find(marker)?;
    let gt = html[start_marker..].find('>')? + start_marker + 1;
    let end = html[gt..].find("</script>")? + gt;
    Some(html[gt..end].trim())
}

#[derive(Debug, Deserialize)]
struct EmbedNextData {
    props: Option<EmbedProps>,
}

#[derive(Debug, Deserialize)]
struct EmbedProps {
    #[serde(rename = "pageProps")]
    page_props: Option<EmbedPageProps>,
}

#[derive(Debug, Deserialize)]
struct EmbedPageProps {
    state: Option<EmbedState>,
}

#[derive(Debug, Deserialize)]
struct EmbedState {
    data: Option<EmbedData>,
}

#[derive(Debug, Deserialize)]
struct EmbedData {
    entity: Option<EmbedEntity>,
}

#[derive(Debug, Deserialize)]
struct EmbedEntity {
    name: Option<String>,
    title: Option<String>,
    subtitle: Option<String>,
    uri: Option<String>,
    duration: Option<u64>,
    artists: Option<Vec<ApiArtist>>,
    #[serde(rename = "coverArt")]
    cover_art: Option<EmbedCoverArt>,
    #[serde(rename = "trackList")]
    track_list: Option<Vec<EmbedTrackItem>>,
}

#[derive(Debug, Deserialize)]
struct EmbedCoverArt {
    sources: Option<Vec<ApiImage>>,
}

#[derive(Debug, Deserialize)]
struct EmbedTrackItem {
    title: String,
    subtitle: Option<String>,
    uri: Option<String>,
    duration: Option<u64>,
}

fn uri_to_spotify_url(uri: Option<&str>, fallback_kind: SpotifyKind, fallback_id: &str) -> String {
    if let Some(u) = uri {
        let parts: Vec<&str> = u.split(':').collect();
        if parts.len() == 3 && parts[0] == "spotify" {
            return format!("https://open.spotify.com/{}/{}", parts[1], parts[2]);
        }
    }
    format!(
        "https://open.spotify.com/{}/{}",
        fallback_kind.as_str(),
        fallback_id
    )
}

pub fn parse_embed_next_data(
    json_str: &str,
    kind: SpotifyKind,
    id: &str,
    requester_id: UserId,
    requester_tag: &str,
    config: &Config,
) -> Result<ResolvedMedia> {
    let parsed: EmbedNextData =
        serde_json::from_str(json_str).context("parsing Spotify embed __NEXT_DATA__ JSON")?;
    let entity = parsed
        .props
        .and_then(|p| p.page_props)
        .and_then(|pp| pp.state)
        .and_then(|s| s.data)
        .and_then(|d| d.entity)
        .context("missing entity in Spotify embed payload")?;

    let thumb = entity
        .cover_art
        .and_then(|c| c.sources)
        .and_then(|mut s| s.drain(..).next().map(|i| i.url));

    if let Some(items) = entity.track_list.filter(|l| !l.is_empty()) {
        let collection_name = entity
            .name
            .or(entity.title)
            .unwrap_or_else(|| "Spotify Collection".to_owned());
        let mut tracks = Vec::new();
        for item in items.into_iter().take(config.max_playlist_tracks) {
            let duration = item.duration.map(Duration::from_millis);
            if enforce_duration_limit(duration, false, config).is_err() {
                continue;
            }
            let artist = item.subtitle.unwrap_or_default();
            let title = if artist.is_empty() {
                item.title.clone()
            } else {
                format!("{} by {}", item.title, artist)
            };
            tracks.push(TrackRequest {
                title,
                display_url: uri_to_spotify_url(item.uri.as_deref(), SpotifyKind::Track, id),
                play_query: build_spotify_yt_query(&item.title, &artist),
                duration,
                thumbnail_url: thumb.clone(),
                requester_id,
                requester_tag: requester_tag.to_owned(),
                is_live: false,
                is_ambient: false,
            });
        }
        return into_resolved_playlist(collection_name, tracks);
    }

    let name = entity
        .name
        .or(entity.title)
        .context("Spotify track title missing")?;
    let artist = entity
        .artists
        .map(|a| a.into_iter().map(|x| x.name).collect::<Vec<_>>().join(", "))
        .or(entity.subtitle)
        .unwrap_or_default();

    let duration = entity.duration.map(Duration::from_millis);
    enforce_duration_limit(duration, false, config)?;

    let display_title = if artist.is_empty() {
        name.clone()
    } else {
        format!("{name} by {artist}")
    };

    Ok(ResolvedMedia::Single(TrackRequest {
        title: display_title,
        display_url: uri_to_spotify_url(entity.uri.as_deref(), kind, id),
        play_query: build_spotify_yt_query(&name, &artist),
        duration,
        thumbnail_url: thumb,
        requester_id,
        requester_tag: requester_tag.to_owned(),
        is_live: false,
        is_ambient: false,
    }))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::i18n::Lang;

    fn test_config() -> Config {
        Config {
            discord_token: "t".into(),
            bot_prefix: "v!".into(),
            bot_owner_id: None,
            default_allowed_role_id: None,
            spotify_client_id: None,
            spotify_client_secret: None,
            spotify_emoji: None,
            youtube_emoji: None,
            default_language: Lang::En,
            max_playlist_tracks: 50,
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
        }
    }

    #[test]
    fn parses_spotify_embed_track_and_playlist() {
        let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Prom Queen","uri":"spotify:track:3frZl6bno6us1TLjr6PZ4h","duration":136000,"artists":[{"name":"Beach Bunny"}]}}}}}}</script></html>"#;
        let json = extract_next_data_json(html).expect("extracts __NEXT_DATA__");
        let resolved = parse_embed_next_data(
            json,
            SpotifyKind::Track,
            "3frZl6bno6us1TLjr6PZ4h",
            UserId::new(1),
            "tester",
            &test_config(),
        )
        .expect("parses single track");

        match resolved {
            ResolvedMedia::Single(t) => {
                assert_eq!(t.title, "Prom Queen by Beach Bunny");
                assert_eq!(
                    t.display_url,
                    "https://open.spotify.com/track/3frZl6bno6us1TLjr6PZ4h"
                );
                assert_eq!(
                    t.play_query,
                    "ytsearch1:Beach Bunny - Prom Queen official audio"
                );
            }
            ResolvedMedia::Playlist { .. } => panic!("expected single track"),
        }
    }
}
