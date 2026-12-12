//! Per-guild voice playback controller, 24/7 standby, auto-leave prompt, and idle ambient logic.

pub mod ui;

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use dashmap::DashMap;
use reqwest::Client as HttpClient;
use serenity::all::{
    ActivityData, ChannelId, ComponentInteraction, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, EditInteractionResponse, GuildId, Http,
    MessageId, OnlineStatus, UserId, VoiceState,
};
use serenity::async_trait;
use serenity::gateway::ShardMessenger;
use serenity::prelude::Context as SerenityContext;
use songbird::driver::Bitrate;
use songbird::input::{File as SongbirdFile, Input, YoutubeDl};
use songbird::tracks::{PlayMode, TrackHandle};
use songbird::{
    CoreEvent, Event, EventContext, EventHandler as VoiceEventHandler, Songbird, TrackEvent,
};
use tokio::sync::Mutex;

use crate::config::Config;
use crate::health::{notify_owner_error, HealthState};
use crate::i18n::Lang;
use crate::media::parser::{extract_youtube_video_id, ytdlp_base_args, ytdlp_extract_radio_mix};
use crate::media::{AudioCache, MediaResolver, ResolvedMedia, TrackRequest};
use crate::rbac::{self, AccessDecision};
use crate::storage::{GuildSettings, Store, VoiceSessionRecord};

/// Queue repeat mode.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LoopMode {
    #[default]
    Off,
    Track,
    Queue,
}

impl LoopMode {
    /// Cycle `Off -> Track -> Queue -> Off`.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Track,
            Self::Track => Self::Queue,
            Self::Queue => Self::Off,
        }
    }

    /// Human-readable label for Discord embeds.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Track => "Track",
            Self::Queue => "Queue",
        }
    }
}

/// Active track handle plus elapsed-time tracking for `nowplaying`.
pub struct ActiveTrack {
    pub track: TrackRequest,
    pub handle: TrackHandle,
    pub started_at: Instant,
    pub paused_elapsed: Duration,
    pub is_paused: bool,
    pub pause_started: Option<Instant>,
}

impl ActiveTrack {
    /// Compute elapsed playback duration excluding paused intervals.
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        match (self.is_paused, self.pause_started) {
            (true, Some(_)) => self.paused_elapsed,
            _ => self.paused_elapsed + self.started_at.elapsed(),
        }
    }
}

/// Metadata for an active `Yes`/`No` auto-leave prompt message.
#[derive(Clone, Debug)]
pub struct AutoLeavePrompt {
    pub channel_id: ChannelId,
    pub message_id: MessageId,
    pub prompt_id: u64,
    pub requester_id: UserId,
    pub is_standalone: bool,
}

/// Per-guild mutable player state.
pub struct GuildPlayerState {
    pub queue: VecDeque<TrackRequest>,
    pub current: Option<ActiveTrack>,
    pub loop_mode: LoopMode,
    pub smart_shuffle: bool,
    pub recent_history: VecDeque<String>,
    pub auto_leave: bool,
    pub pending_prompt: Option<AutoLeavePrompt>,
    pub last_now_playing: Option<(ChannelId, MessageId)>,
    pub last_text_channel: Option<ChannelId>,
    pub voice_channel: Option<ChannelId>,
    pub idle_notified: bool,
    pub track_generation: u64,
    pub idle_generation: u64,
    pub prompt_counter: u64,
    pub intentional_leave: bool,
    pub volume: f32,
}

impl GuildPlayerState {
    #[must_use]
    pub fn new(default_volume: f32) -> Self {
        Self {
            queue: VecDeque::new(),
            current: None,
            loop_mode: LoopMode::Off,
            smart_shuffle: false,
            recent_history: VecDeque::new(),
            auto_leave: false,
            pending_prompt: None,
            last_now_playing: None,
            last_text_channel: None,
            voice_channel: None,
            idle_notified: false,
            track_generation: 0,
            idle_generation: 0,
            prompt_counter: 0,
            intentional_leave: false,
            volume: default_volume,
        }
    }

    fn record_history(&mut self, track: &TrackRequest) {
        if track.is_ambient {
            return;
        }
        for key in [&track.display_url, &track.play_query] {
            if !self.recent_history.contains(key) {
                self.recent_history.push_back(key.clone());
            }
        }
        while self.recent_history.len() > 60 {
            self.recent_history.pop_front();
        }
    }
}

/// Shared application state injected into every Poise command, event handler, and voice callback.
pub struct AppState {
    pub config: Arc<Config>,
    pub store: Store,
    pub resolver: MediaResolver,
    pub cache: AudioCache,
    pub http_client: HttpClient,
    pub health: Arc<HealthState>,
    pub cooldowns: DashMap<(GuildId, UserId), Instant>,
    pub players: DashMap<GuildId, Arc<Mutex<GuildPlayerState>>>,
    pub songbird: Arc<Mutex<Option<Arc<Songbird>>>>,
    pub discord_http: Arc<Mutex<Option<Arc<Http>>>>,
    pub shard: Arc<Mutex<Option<ShardMessenger>>>,
    ytdlp_bin: &'static str,
}

impl AppState {
    /// Construct a new [`AppState`].
    #[must_use]
    pub fn new(config: Config, store: Store, health: Arc<HealthState>) -> Self {
        let http_client = HttpClient::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_default();
        let cache = AudioCache::new(config.cache_dir.clone(), config.audio_cache_max_bytes);
        let resolver = MediaResolver::new(http_client.clone(), &config);
        let ytdlp_bin: &'static str = if config.ytdlp_path == "yt-dlp" {
            "yt-dlp"
        } else {
            Box::leak(config.ytdlp_path.clone().into_boxed_str())
        };

        Self {
            config: Arc::new(config),
            store,
            resolver,
            cache,
            http_client,
            health,
            cooldowns: DashMap::new(),
            players: DashMap::new(),
            songbird: Arc::new(Mutex::new(None)),
            discord_http: Arc::new(Mutex::new(None)),
            shard: Arc::new(Mutex::new(None)),
            ytdlp_bin,
        }
    }

    /// Synchronize Discord presence strictly between **Streaming** (when actively playing) and **Idle** (otherwise).
    pub async fn sync_presence(&self) {
        let Some(shard) = self.shard.lock().await.clone() else {
            return;
        };

        let mut active_track: Option<TrackRequest> = None;
        for entry in &self.players {
            if let Ok(st) = entry.value().try_lock() {
                if let Some(active) = &st.current {
                    if !active.track.is_ambient && !active.is_paused {
                        active_track = Some(active.track.clone());
                        break;
                    }
                }
            }
        }

        match active_track {
            Some(track) => {
                let url = streaming_url_for(&track);
                let activity = ActivityData::streaming(&track.title, url)
                    .unwrap_or_else(|_| ActivityData::listening(&track.title));
                shard.set_presence(Some(activity), OnlineStatus::Online);
            }
            None => {
                shard.set_presence(
                    Some(ActivityData::listening(Lang::idle_presence_text(
                        &self.config.bot_prefix,
                    ))),
                    OnlineStatus::Idle,
                );
            }
        }
    }

    /// Get or lazily create the per-guild player state lock.
    #[must_use]
    pub fn guild_player(&self, guild_id: GuildId) -> Arc<Mutex<GuildPlayerState>> {
        self.players
            .entry(guild_id)
            .or_insert_with(|| {
                Arc::new(Mutex::new(GuildPlayerState::new(
                    self.config.default_volume,
                )))
            })
            .clone()
    }

    /// Load persisted guild settings with global config defaults.
    pub fn settings(&self, guild_id: GuildId) -> Result<GuildSettings> {
        self.store.get_guild_settings(
            guild_id,
            self.config.default_allowed_role_id,
            self.config.default_language,
        )
    }

    /// Ensure the bot joins `user_vc` or rejects if already stationed in another VC.
    pub async fn ensure_voice_join(
        self: &Arc<Self>,
        ctx: &SerenityContext,
        guild_id: GuildId,
        user_vc: ChannelId,
        text_channel: ChannelId,
        lang: Lang,
    ) -> std::result::Result<(), String> {
        let player_lock = self.guild_player(guild_id);
        let existing_vc = {
            let mut st = player_lock.lock().await;
            st.last_text_channel = Some(text_channel);
            st.voice_channel
        };

        if let Some(bot_vc) = existing_vc {
            if bot_vc != user_vc {
                return Err(lang.busy_in_other_vc(&format!("<#{bot_vc}>")));
            }
            return Ok(());
        }

        let manager = songbird::get(ctx)
            .await
            .ok_or_else(|| "Songbird voice manager not initialized".to_owned())?;

        let call_lock = manager
            .join(guild_id, user_vc)
            .await
            .map_err(|e| format!("Failed to join voice channel: {e}"))?;

        {
            let mut call = call_lock.lock().await;
            let _ = call.deafen(true).await;
            call.set_bitrate(Bitrate::Bits(self.config.audio_bitrate_kbps * 1000));
            call.remove_all_global_events();
            call.add_global_event(
                Event::Core(CoreEvent::DriverDisconnect),
                VoiceDisconnectHandler {
                    state: Arc::clone(self),
                    guild_id,
                },
            );
        }

        {
            let mut st = player_lock.lock().await;
            st.voice_channel = Some(user_vc);
            st.last_text_channel = Some(text_channel);
            st.intentional_leave = false;
        }

        self.refresh_health_vc_count();
        let _ = self.store.upsert_voice_session(&VoiceSessionRecord {
            guild_id,
            channel_id: user_vc,
            text_channel_id: text_channel,
            current_track: None,
            position_secs: 0,
            was_connected: true,
        });

        Ok(())
    }

    /// Enqueue resolved single track or lazy playlist; starts playback immediately if idle/ambient.
    pub async fn enqueue_and_play(
        self: &Arc<Self>,
        ctx: &SerenityContext,
        guild_id: GuildId,
        text_channel: ChannelId,
        resolved: ResolvedMedia,
        play_next: bool,
        lang: Lang,
    ) -> Result<EnqueueOutcome> {
        let player_lock = self.guild_player(guild_id);
        let (first, remaining, playlist_name) = match resolved {
            ResolvedMedia::Single(t) => (t, Vec::new(), None),
            ResolvedMedia::Playlist {
                name,
                first,
                remaining,
            } => (first, remaining, Some(name)),
        };

        let should_start_now;
        let mut stop_ambient_first = false;
        let mut old_prompt_to_clear;
        let mut queued_total = 0usize;

        {
            let mut st = player_lock.lock().await;
            st.last_text_channel = Some(text_channel);
            st.idle_notified = false;
            st.idle_generation = st.idle_generation.wrapping_add(1);
            // Reset auto_leave to false (stay 24/7) whenever a new track is added (Q24).
            st.auto_leave = false;
            old_prompt_to_clear = st.pending_prompt.take();

            match &st.current {
                None => {
                    should_start_now = true;
                }
                Some(active) if active.track.is_ambient => {
                    should_start_now = true;
                    stop_ambient_first = true;
                }
                Some(_) => {
                    should_start_now = false;
                    if !play_next {
                        st.queue.push_back(first.clone());
                    }
                }
            }

            if play_next {
                for t in remaining.into_iter().rev() {
                    st.queue.push_front(t);
                }
                if !should_start_now {
                    st.queue.push_front(first.clone());
                }
            } else {
                for t in remaining {
                    st.queue.push_back(t);
                }
            }
            if !should_start_now {
                queued_total = st.queue.len();
            }
        }

        if let Some(old) = old_prompt_to_clear.take() {
            let _ = self
                .clear_prompt_message(&ctx.http, guild_id, &old, false, false, lang)
                .await;
        }

        if !should_start_now {
            return Ok(EnqueueOutcome::Queued {
                track: first,
                playlist_name,
                extra_count: queued_total,
            });
        }

        if stop_ambient_first {
            if let Some(manager) = songbird::get(ctx).await {
                if let Some(call) = manager.get(guild_id) {
                    call.lock().await.stop();
                }
            }
        }

        if should_start_now {
            self.play_track_now(
                ctx,
                guild_id,
                text_channel,
                first.clone(),
                Duration::ZERO,
                true,
            )
            .await?;
        }

        Ok(EnqueueOutcome::Started {
            track: first,
            playlist_name,
            queued_count: remaining_len_hint(&player_lock).await,
        })
    }

    /// Start playing `track` immediately and optionally announce `Started playing` with buttons.
    pub async fn play_track_now(
        self: &Arc<Self>,
        ctx: &SerenityContext,
        guild_id: GuildId,
        text_channel: ChannelId,
        track: TrackRequest,
        seek_pos: Duration,
        with_autoleave_prompt: bool,
    ) -> Result<()> {
        let Some(manager) = songbird::get(ctx).await else {
            anyhow::bail!("Songbird manager missing");
        };
        let Some(call_lock) = manager.get(guild_id) else {
            anyhow::bail!("Bot is not connected to a voice channel in this guild");
        };

        let input = self.build_audio_input(&track).await;

        let player_lock = self.guild_player(guild_id);
        let (gen, loop_mode, smart_shuffle, auto_leave, volume, old_np_msg, prompt_id, settings) = {
            let mut st = player_lock.lock().await;
            st.track_generation = st.track_generation.wrapping_add(1);
            st.idle_generation = st.idle_generation.wrapping_add(1);
            st.idle_notified = false;
            st.prompt_counter = st.prompt_counter.wrapping_add(1);
            st.record_history(&track);
            let settings = self.settings(guild_id)?;
            (
                st.track_generation,
                st.loop_mode,
                st.smart_shuffle,
                st.auto_leave,
                st.volume,
                st.last_now_playing.take(),
                st.prompt_counter,
                settings,
            )
        };

        let handle = {
            let mut call = call_lock.lock().await;
            call.play_only_input(input)
        };

        if self.config.enable_volume {
            let _ = handle.set_volume(volume);
        }
        if !seek_pos.is_zero() {
            let _ = handle.seek_async(seek_pos).await;
        }

        self.attach_track_events(&handle, guild_id, gen, &track);

        {
            let mut st = player_lock.lock().await;
            let vc = st.voice_channel;
            st.current = Some(ActiveTrack {
                track: track.clone(),
                handle,
                started_at: Instant::now(),
                paused_elapsed: seek_pos,
                is_paused: false,
                pause_started: None,
            });
            if let Some(vc_id) = vc {
                let _ = self.store.upsert_voice_session(&VoiceSessionRecord {
                    guild_id,
                    channel_id: vc_id,
                    text_channel_id: text_channel,
                    current_track: if track.is_ambient {
                        None
                    } else {
                        Some(track.to_persisted())
                    },
                    position_secs: seek_pos.as_secs(),
                    was_connected: true,
                });
            }
        }

        if !track.is_ambient {
            self.sync_presence().await;
        }

        if !track.is_ambient {
            self.sync_presence().await;
        }

        if !track.is_ambient && settings.announce_enabled {
            if let Some((prev_ch, prev_msg)) = old_np_msg {
                let _ = prev_ch.delete_message(&ctx.http, prev_msg).await;
            }

            let prompt_text = if with_autoleave_prompt {
                Some(settings.language.auto_leave_prompt())
            } else {
                None
            };
            let embed = ui::build_now_playing_embed(
                &track,
                self.config.source_emoji(&track.display_url),
                loop_mode,
                smart_shuffle,
                auto_leave,
                prompt_text,
                settings.language,
            );
            let components = ui::build_player_components(
                false,
                loop_mode,
                smart_shuffle,
                with_autoleave_prompt.then_some(prompt_id),
                false,
                settings.language,
            );

            if let Ok(sent) = text_channel
                .send_message(
                    &ctx.http,
                    CreateMessage::new().embed(embed).components(components),
                )
                .await
            {
                let mut st = player_lock.lock().await;
                st.last_now_playing = Some((text_channel, sent.id));
                if with_autoleave_prompt {
                    st.pending_prompt = Some(AutoLeavePrompt {
                        channel_id: text_channel,
                        message_id: sent.id,
                        prompt_id,
                        requester_id: track.requester_id,
                        is_standalone: false,
                    });
                    self.spawn_prompt_timeout(
                        ctx.http.clone(),
                        guild_id,
                        prompt_id,
                        settings.language,
                    );
                }
            }
        }

        Ok(())
    }

    /// Post a fresh standalone auto-leave prompt message when a song is added to an existing queue.
    pub async fn post_standalone_autoleave_prompt(
        self: &Arc<Self>,
        http: Arc<Http>,
        guild_id: GuildId,
        text_channel: ChannelId,
        requester_id: UserId,
        lang: Lang,
    ) {
        let player_lock = self.guild_player(guild_id);
        let (old_prompt, prompt_id) = {
            let mut st = player_lock.lock().await;
            st.prompt_counter = st.prompt_counter.wrapping_add(1);
            (st.pending_prompt.take(), st.prompt_counter)
        };
        if let Some(old) = old_prompt {
            let _ = self
                .clear_prompt_message(&http, guild_id, &old, false, false, lang)
                .await;
        }
        let prompt_text = lang.auto_leave_prompt();
        let msg = ui::build_autoleave_prompt_message(prompt_id, prompt_text, lang);
        if let Ok(sent) = text_channel.send_message(&http, msg).await {
            let mut st = player_lock.lock().await;
            st.pending_prompt = Some(AutoLeavePrompt {
                channel_id: text_channel,
                message_id: sent.id,
                prompt_id,
                requester_id,
                is_standalone: true,
            });
            self.spawn_prompt_timeout(http, guild_id, prompt_id, lang);
        }
    }

    /// Spawn a 60-second timer that disables the prompt and confirms 24/7 mode if untouched.
    pub fn spawn_prompt_timeout(
        self: &Arc<Self>,
        http: Arc<Http>,
        guild_id: GuildId,
        prompt_id: u64,
        lang: Lang,
    ) {
        let state = Arc::clone(self);
        let timeout = self.config.auto_leave_prompt_timeout;
        tokio::spawn(async move {
            tokio::time::sleep(timeout).await;
            let player_lock = state.guild_player(guild_id);
            let prompt = {
                let mut st = player_lock.lock().await;
                match st.pending_prompt.as_ref() {
                    Some(p) if p.prompt_id == prompt_id => st.pending_prompt.take(),
                    _ => None,
                }
            };
            if let Some(p) = prompt {
                let _ = state
                    .clear_prompt_message(&http, guild_id, &p, false, true, lang)
                    .await;
            }
        });
    }

    async fn clear_prompt_message(
        &self,
        http: &Http,
        guild_id: GuildId,
        prompt: &AutoLeavePrompt,
        auto_leave: bool,
        timed_out: bool,
        lang: Lang,
    ) -> Result<()> {
        let status_line = lang.auto_leave_status(auto_leave, timed_out);
        let edit = if prompt.is_standalone {
            ui::build_resolved_prompt_edit(
                None,
                LoopMode::Off,
                false,
                false,
                auto_leave,
                status_line,
                lang,
            )
        } else {
            let player_lock = self.guild_player(guild_id);
            let st = player_lock.lock().await;
            let current_track = st.current.as_ref().map(|a| a.track.clone());
            let is_paused = st.current.as_ref().is_some_and(|a| a.is_paused);
            ui::build_resolved_prompt_edit(
                current_track
                    .as_ref()
                    .map(|t| (t, self.config.source_emoji(&t.display_url))),
                st.loop_mode,
                st.smart_shuffle,
                is_paused,
                auto_leave,
                status_line,
                lang,
            )
        };
        prompt
            .channel_id
            .edit_message(http, prompt.message_id, edit)
            .await?;
        Ok(())
    }

    async fn build_audio_input(&self, track: &TrackRequest) -> Input {
        if !track.is_live && !track.is_ambient {
            if let Some(cached_path) = self.cache.get(&track.play_query).await {
                tracing::debug!(path = %cached_path.display(), "serving track from LRU cache");
                return SongbirdFile::new(cached_path).into();
            }
        }

        let yt_dl = if track.play_query.starts_with("ytsearch") {
            let q = track.play_query.trim_start_matches("ytsearch1:");
            YoutubeDl::new_search_ytdl_like(self.ytdlp_bin, self.http_client.clone(), q.to_owned())
        } else {
            YoutubeDl::new_ytdl_like(
                self.ytdlp_bin,
                self.http_client.clone(),
                track.play_query.clone(),
            )
        };
        yt_dl.user_args(ytdlp_base_args(&self.config)).into()
    }

    fn attach_track_events(
        self: &Arc<Self>,
        handle: &TrackHandle,
        guild_id: GuildId,
        generation: u64,
        track: &TrackRequest,
    ) {
        let _ = handle.add_event(
            Event::Track(TrackEvent::End),
            TrackEndHandler {
                state: Arc::clone(self),
                guild_id,
                generation,
            },
        );
        let _ = handle.add_event(
            Event::Track(TrackEvent::Error),
            TrackErrorHandler {
                state: Arc::clone(self),
                guild_id,
                generation,
                title: track.title.clone(),
            },
        );
        if !track.is_live && !track.is_ambient && self.cache.is_enabled() {
            let _ = handle.add_event(
                Event::Track(TrackEvent::Playable),
                TrackPlayableHandler {
                    state: Arc::clone(self),
                    play_query: track.play_query.clone(),
                },
            );
        }
    }

    /// Fetch same-genre popular/viral recommendations via YouTube Music Mix and enqueue them.
    pub async fn populate_smart_radio(
        &self,
        guild_id: GuildId,
        seed: &TrackRequest,
        limit: usize,
    ) -> Result<Vec<TrackRequest>> {
        let player_lock = self.guild_player(guild_id);
        let (exclude, snapshot_gen) = {
            let st = player_lock.lock().await;
            let mut ex: HashSet<String> = st.recent_history.iter().cloned().collect();
            ex.insert(seed.display_url.clone());
            ex.insert(seed.play_query.clone());
            for q in &st.queue {
                ex.insert(q.display_url.clone());
            }
            (ex, st.track_generation)
        };

        let tracks = ytdlp_extract_radio_mix(
            &self.config,
            &seed.play_query,
            &exclude,
            seed.requester_id,
            &format!("Radio from {}", seed.requester_tag),
            limit,
        )
        .await?;

        if tracks.is_empty() {
            return Ok(Vec::new());
        }

        let mut st = player_lock.lock().await;
        if st.track_generation != snapshot_gen {
            return Ok(Vec::new());
        }
        for t in &tracks {
            st.queue.push_back(t.clone());
        }
        Ok(tracks)
    }

    /// Advance the queue after a track naturally ends (or was skipped).
    pub async fn advance_after_end(
        self: &Arc<Self>,
        guild_id: GuildId,
        expected_gen: u64,
        skipped: bool,
    ) {
        let player_lock = self.guild_player(guild_id);
        let (next_action, finished_seed) = {
            let mut st = player_lock.lock().await;
            if st.track_generation != expected_gen {
                return;
            }
            let finished = st.current.take().map(|a| a.track);

            let action = if let Some(prev) = finished.clone() {
                if !prev.is_ambient {
                    match st.loop_mode {
                        LoopMode::Track if !skipped => Some(Advance::Play(prev)),
                        LoopMode::Queue => {
                            st.queue.push_back(prev);
                            st.queue.pop_front().map(Advance::Play)
                        }
                        _ => st.queue.pop_front().map(Advance::Play),
                    }
                } else {
                    st.queue.pop_front().map(Advance::Play)
                }
            } else {
                st.queue.pop_front().map(Advance::Play)
            };
            (action, finished.filter(|t| !t.is_ambient))
        };

        let Some(http) = self.discord_http.lock().await.clone() else {
            return;
        };
        let Some(manager) = self.songbird.lock().await.clone() else {
            return;
        };

        let next_action = match next_action {
            Some(a) => Some(a),
            None => {
                let (auto_leave, smart_shuffle) = {
                    let st = player_lock.lock().await;
                    (st.auto_leave, st.smart_shuffle)
                };
                if !auto_leave && smart_shuffle {
                    if let Some(seed) = finished_seed {
                        match self.populate_smart_radio(guild_id, &seed, 10).await {
                            Ok(added) if !added.is_empty() => player_lock
                                .lock()
                                .await
                                .queue
                                .pop_front()
                                .map(Advance::Play),
                            Ok(_) => None,
                            Err(err) => {
                                tracing::warn!(?err, %guild_id, "smart radio fetch failed; staying idle");
                                None
                            }
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        };

        match next_action {
            Some(Advance::Play(next_track)) => {
                let text_ch = player_lock.lock().await.last_text_channel;
                if let Some(ch) = text_ch {
                    if let Err(err) = self
                        .play_track_direct(
                            &http,
                            &manager,
                            guild_id,
                            ch,
                            next_track,
                            Duration::ZERO,
                            false,
                        )
                        .await
                    {
                        tracing::error!(?err, %guild_id, "failed to play next track; skipping");
                        let _ = ch
                            .send_message(
                                &http,
                                CreateMessage::new().content(format!(
                                    "⚠️ Failed to play next track ({err}), skipping..."
                                )),
                            )
                            .await;
                        let gen = player_lock.lock().await.track_generation;
                        Box::pin(self.advance_after_end(guild_id, gen, true)).await;
                    }
                }
            }
            None => {
                let (should_leave, text_ch, vc_id, idle_gen, already_notified) = {
                    let mut st = player_lock.lock().await;
                    st.idle_generation = st.idle_generation.wrapping_add(1);
                    let notify = !st.idle_notified && !st.auto_leave;
                    if notify {
                        st.idle_notified = true;
                    }
                    (
                        st.auto_leave,
                        st.last_text_channel,
                        st.voice_channel,
                        st.idle_generation,
                        !notify,
                    )
                };

                let settings = self.settings(guild_id).ok();
                let lang = settings
                    .as_ref()
                    .map(|s| s.language)
                    .unwrap_or(self.config.default_language);

                if should_leave {
                    let _ = self.leave_voice(&manager, guild_id).await;
                    if let Some(ch) = text_ch {
                        let _ = ch
                            .send_message(
                                &http,
                                CreateMessage::new().content(lang.auto_leave_status(true, false)),
                            )
                            .await;
                    }
                } else {
                    if let (Some(ch), Some(vc)) = (text_ch, vc_id) {
                        let _ = self.store.upsert_voice_session(&VoiceSessionRecord {
                            guild_id,
                            channel_id: vc,
                            text_channel_id: ch,
                            current_track: None,
                            position_secs: 0,
                            was_connected: true,
                        });
                    }
                    if !already_notified {
                        if let Some(ch) = text_ch {
                            let _ = ch
                                .send_message(
                                    &http,
                                    CreateMessage::new().content(lang.queue_empty_staying()),
                                )
                                .await;
                        }
                    }
                    self.spawn_idle_ambient_timer(http, manager, guild_id, idle_gen);
                }
                self.sync_presence().await;
            }
        }
    }

    fn spawn_idle_ambient_timer(
        self: &Arc<Self>,
        http: Arc<Http>,
        manager: Arc<Songbird>,
        guild_id: GuildId,
        idle_gen: u64,
    ) {
        let Some(ambient_url) = self.config.idle_ambient_url.clone() else {
            return;
        };
        let delay = self.config.idle_ambient_delay;
        let state = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep(delay).await;
            let player_lock = state.guild_player(guild_id);
            let text_ch = {
                let st = player_lock.lock().await;
                if st.idle_generation != idle_gen
                    || st.current.is_some()
                    || st.voice_channel.is_none()
                    || st.auto_leave
                {
                    return;
                }
                st.last_text_channel
            };
            if let Some(ch) = text_ch {
                let ambient = TrackRequest {
                    title: "24/7 Ambient Radio".to_owned(),
                    display_url: ambient_url.clone(),
                    play_query: ambient_url,
                    duration: None,
                    thumbnail_url: None,
                    requester_id: UserId::new(1),
                    requester_tag: "24/7 Auto-Ambient".to_owned(),
                    is_live: true,
                    is_ambient: true,
                };
                if let Err(err) = state
                    .play_track_direct(
                        &http,
                        &manager,
                        guild_id,
                        ch,
                        ambient,
                        Duration::ZERO,
                        false,
                    )
                    .await
                {
                    tracing::debug!(?err, %guild_id, "ambient idle playback failed");
                }
            }
        });
    }

    /// Lower-level track playback using `Http` + `Songbird` directly (usable from background tasks).
    #[allow(clippy::too_many_arguments)]
    pub async fn play_track_direct(
        self: &Arc<Self>,
        http: &Http,
        manager: &Songbird,
        guild_id: GuildId,
        text_channel: ChannelId,
        track: TrackRequest,
        seek_pos: Duration,
        with_autoleave_prompt: bool,
    ) -> Result<()> {
        let Some(call_lock) = manager.get(guild_id) else {
            anyhow::bail!("Not connected to voice");
        };
        let input = self.build_audio_input(&track).await;

        let player_lock = self.guild_player(guild_id);
        let (gen, loop_mode, smart_shuffle, auto_leave, volume, old_np_msg, prompt_id, settings) = {
            let mut st = player_lock.lock().await;
            st.track_generation = st.track_generation.wrapping_add(1);
            st.idle_generation = st.idle_generation.wrapping_add(1);
            st.prompt_counter = st.prompt_counter.wrapping_add(1);
            st.record_history(&track);
            let settings = self.settings(guild_id)?;
            (
                st.track_generation,
                st.loop_mode,
                st.smart_shuffle,
                st.auto_leave,
                st.volume,
                st.last_now_playing.take(),
                st.prompt_counter,
                settings,
            )
        };

        let handle = {
            let mut call = call_lock.lock().await;
            call.play_only_input(input)
        };
        if self.config.enable_volume {
            let _ = handle.set_volume(volume);
        }
        if !seek_pos.is_zero() {
            let _ = handle.seek_async(seek_pos).await;
        }
        self.attach_track_events(&handle, guild_id, gen, &track);

        {
            let mut st = player_lock.lock().await;
            let vc = st.voice_channel;
            st.current = Some(ActiveTrack {
                track: track.clone(),
                handle,
                started_at: Instant::now(),
                paused_elapsed: seek_pos,
                is_paused: false,
                pause_started: None,
            });
            if let Some(vc_id) = vc {
                let _ = self.store.upsert_voice_session(&VoiceSessionRecord {
                    guild_id,
                    channel_id: vc_id,
                    text_channel_id: text_channel,
                    current_track: if track.is_ambient {
                        None
                    } else {
                        Some(track.to_persisted())
                    },
                    position_secs: seek_pos.as_secs(),
                    was_connected: true,
                });
            }
        }

        if !track.is_ambient {
            self.sync_presence().await;
        }

        if !track.is_ambient && settings.announce_enabled {
            if let Some((prev_ch, prev_msg)) = old_np_msg {
                let _ = prev_ch.delete_message(http, prev_msg).await;
            }
            let prompt_text = with_autoleave_prompt.then(|| settings.language.auto_leave_prompt());
            let embed = ui::build_now_playing_embed(
                &track,
                self.config.source_emoji(&track.display_url),
                loop_mode,
                smart_shuffle,
                auto_leave,
                prompt_text,
                settings.language,
            );
            let components = ui::build_player_components(
                false,
                loop_mode,
                smart_shuffle,
                with_autoleave_prompt.then_some(prompt_id),
                false,
                settings.language,
            );
            if let Ok(sent) = text_channel
                .send_message(
                    http,
                    CreateMessage::new().embed(embed).components(components),
                )
                .await
            {
                let mut st = player_lock.lock().await;
                st.last_now_playing = Some((text_channel, sent.id));
            }
        }
        Ok(())
    }

    /// Leave voice cleanly, clear queue and persisted restart-recovery record.
    pub async fn leave_voice(&self, manager: &Songbird, guild_id: GuildId) -> Result<()> {
        let player_lock = self.guild_player(guild_id);
        {
            let mut st = player_lock.lock().await;
            st.intentional_leave = true;
            st.track_generation = st.track_generation.wrapping_add(1);
            st.idle_generation = st.idle_generation.wrapping_add(1);
            st.queue.clear();
            st.current = None;
            st.auto_leave = false;
            st.pending_prompt = None;
            st.voice_channel = None;
        }
        manager
            .remove(guild_id)
            .await
            .context("removing songbird call")?;
        let _ = self.store.clear_voice_session(guild_id);
        self.refresh_health_vc_count();
        self.sync_presence().await;
        Ok(())
    }

    /// Update the active voice-guild counter reported by `/health`.
    pub fn refresh_health_vc_count(&self) {
        let mut active = 0usize;
        for entry in &self.players {
            if let Ok(st) = entry.value().try_lock() {
                if st.voice_channel.is_some() {
                    active += 1;
                }
            }
        }
        self.health
            .active_voice_guilds
            .store(active, Ordering::Relaxed);
    }

    /// Rejoin previously active 24/7 voice channels after a bot restart.
    pub async fn restore_sessions_on_ready(self: &Arc<Self>, ctx: &SerenityContext) {
        let sessions = match self.store.list_active_voice_sessions() {
            Ok(s) => s,
            Err(err) => {
                tracing::error!(?err, "failed to load active voice sessions on startup");
                return;
            }
        };
        let Some(manager) = songbird::get(ctx).await else {
            return;
        };

        for rec in sessions {
            tracing::info!(guild_id = %rec.guild_id, channel_id = %rec.channel_id, "auto-rejoining 24/7 voice session");
            match manager.join(rec.guild_id, rec.channel_id).await {
                Ok(call_lock) => {
                    {
                        let mut call = call_lock.lock().await;
                        let _ = call.deafen(true).await;
                        call.set_bitrate(Bitrate::Bits(self.config.audio_bitrate_kbps * 1000));
                        call.remove_all_global_events();
                        call.add_global_event(
                            Event::Core(CoreEvent::DriverDisconnect),
                            VoiceDisconnectHandler {
                                state: Arc::clone(self),
                                guild_id: rec.guild_id,
                            },
                        );
                    }
                    {
                        let player_lock = self.guild_player(rec.guild_id);
                        let mut st = player_lock.lock().await;
                        st.voice_channel = Some(rec.channel_id);
                        st.last_text_channel = Some(rec.text_channel_id);
                    }
                    self.refresh_health_vc_count();

                    if let Some(track) = rec.current_track {
                        let req = TrackRequest::from_persisted(track);
                        let seek = Duration::from_secs(rec.position_secs);
                        if let Err(err) = self
                            .play_track_now(
                                ctx,
                                rec.guild_id,
                                rec.text_channel_id,
                                req,
                                seek,
                                false,
                            )
                            .await
                        {
                            tracing::warn!(?err, guild_id = %rec.guild_id, "could not resume track after restart");
                        }
                    }
                }
                Err(err) => {
                    tracing::warn!(?err, guild_id = %rec.guild_id, "auto-rejoin failed; clearing session");
                    let _ = self.store.clear_voice_session(rec.guild_id);
                }
            }
        }
    }

    /// Handle moderator kick/disconnect or drag/move of the bot via `VoiceStateUpdate`.
    pub async fn handle_voice_state_update(
        self: &Arc<Self>,
        ctx: &SerenityContext,
        old: Option<&VoiceState>,
        new: &VoiceState,
    ) {
        let bot_id = ctx.cache.current_user().id;
        if new.user_id != bot_id {
            return;
        }
        let Some(guild_id) = new.guild_id else {
            return;
        };

        let player_lock = self.guild_player(guild_id);
        let old_ch = old.and_then(|v| v.channel_id);
        match (old_ch, new.channel_id) {
            (Some(_), None) => {
                // Disconnected: check whether intentional (/leave or auto-leave) or mod kick.
                let (was_intentional, text_ch) = {
                    let mut st = player_lock.lock().await;
                    let intentional = st.intentional_leave;
                    st.intentional_leave = false;
                    if intentional {
                        return;
                    }
                    st.track_generation = st.track_generation.wrapping_add(1);
                    st.idle_generation = st.idle_generation.wrapping_add(1);
                    st.queue.clear();
                    st.current = None;
                    st.auto_leave = false;
                    st.pending_prompt = None;
                    st.voice_channel = None;
                    (false, st.last_text_channel)
                };

                if !was_intentional {
                    if let Some(manager) = songbird::get(ctx).await {
                        let _ = manager.remove(guild_id).await;
                    }
                    let _ = self.store.clear_voice_session(guild_id);
                    self.refresh_health_vc_count();
                    self.sync_presence().await;
                    let lang = self
                        .settings(guild_id)
                        .map(|s| s.language)
                        .unwrap_or(self.config.default_language);
                    if let Some(ch) = text_ch {
                        let _ = ch
                            .send_message(
                                &ctx.http,
                                CreateMessage::new().content(lang.kicked_notice()),
                            )
                            .await;
                    }
                }
            }
            (Some(prev), Some(moved)) if prev != moved => {
                // Moderator moved bot to another VC -> follow & persist new standby VC.
                let text_ch = {
                    let mut st = player_lock.lock().await;
                    st.voice_channel = Some(moved);
                    st.last_text_channel
                };
                if let Some(ch) = text_ch {
                    let _ = self.store.upsert_voice_session(&VoiceSessionRecord {
                        guild_id,
                        channel_id: moved,
                        text_channel_id: ch,
                        current_track: None,
                        position_secs: 0,
                        was_connected: true,
                    });
                }
            }
            _ => {}
        }
    }

    /// Handle interactive button clicks (`Pause/Resume`, `Skip`, `Stop`, `Loop`, `Yes`/`No` auto-leave).
    pub async fn handle_button_interaction(
        self: &Arc<Self>,
        ctx: &SerenityContext,
        interaction: &ComponentInteraction,
    ) {
        let custom_id = interaction.data.custom_id.as_str();
        if !custom_id.starts_with("rdmbot:") {
            return;
        }
        let Some(guild_id) = interaction.guild_id else {
            return;
        };
        let Some(member) = &interaction.member else {
            return;
        };

        let perms = member.permissions.unwrap_or_default();
        let Ok((settings, decision)) = rbac::check_member_access(
            guild_id,
            member,
            perms,
            &self.store,
            &self.config,
            &self.cooldowns,
        ) else {
            return;
        };

        let is_privileged = match decision {
            AccessDecision::Allowed { is_privileged } => is_privileged,
            AccessDecision::DeniedRole => {
                let _ = reply_ephemeral(ctx, interaction, settings.language.access_denied()).await;
                return;
            }
            AccessDecision::Cooldown { remaining_secs } => {
                let _ = reply_ephemeral(
                    ctx,
                    interaction,
                    &format!("Slow down — wait {remaining_secs}s."),
                )
                .await;
                return;
            }
        };

        let user_vc = ctx.cache.guild(guild_id).and_then(|g| {
            g.voice_states
                .get(&interaction.user.id)
                .and_then(|vs| vs.channel_id)
        });
        let player_lock = self.guild_player(guild_id);
        let bot_vc = player_lock.lock().await.voice_channel;

        if let Err(msg) = rbac::verify_same_vc(user_vc, bot_vc, is_privileged, settings.language) {
            let _ = reply_ephemeral(ctx, interaction, &msg).await;
            return;
        }

        if let Some(pid_str) = custom_id
            .strip_prefix(ui::BTN_AUTOLEAVE_YES_PREFIX)
            .or_else(|| custom_id.strip_prefix(ui::BTN_AUTOLEAVE_NO_PREFIX))
        {
            let enable_autoleave = custom_id.starts_with(ui::BTN_AUTOLEAVE_YES_PREFIX);
            let Ok(pid) = pid_str.parse::<u64>() else {
                return;
            };
            let prompt_match = {
                let mut st = player_lock.lock().await;
                match st.pending_prompt.as_ref() {
                    Some(p) if p.prompt_id == pid => {
                        if p.requester_id != interaction.user.id && !is_privileged {
                            return;
                        }
                        st.auto_leave = enable_autoleave;
                        st.pending_prompt.take()
                    }
                    _ => None,
                }
            };
            if let Some(prompt) = prompt_match {
                let _ = interaction
                    .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
                    .await;
                let _ = self
                    .clear_prompt_message(
                        &ctx.http,
                        guild_id,
                        &prompt,
                        enable_autoleave,
                        false,
                        settings.language,
                    )
                    .await;
            } else {
                let _ = reply_ephemeral(ctx, interaction, "This prompt is no longer active.").await;
            }
            return;
        }

        let _ = interaction
            .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
            .await;

        match custom_id {
            ui::BTN_PAUSE_RESUME => {
                {
                    let mut st = player_lock.lock().await;
                    if let Some(active) = st.current.as_mut() {
                        if active.is_paused {
                            let _ = active.handle.play();
                            active.started_at = Instant::now();
                            active.is_paused = false;
                            active.pause_started = None;
                        } else {
                            let _ = active.handle.pause();
                            active.paused_elapsed += active.started_at.elapsed();
                            active.is_paused = true;
                            active.pause_started = Some(Instant::now());
                        }
                    }
                }
                self.refresh_player_interaction(
                    &ctx.http,
                    interaction,
                    guild_id,
                    settings.language,
                )
                .await;
                self.sync_presence().await;
            }
            ui::BTN_SKIP => {
                let (handle_opt, gen) = {
                    let mut st = player_lock.lock().await;
                    st.track_generation = st.track_generation.wrapping_add(1);
                    let h = st.current.as_ref().map(|a| a.handle.clone());
                    (h, st.track_generation)
                };
                if let Some(h) = handle_opt {
                    let _ = h.stop();
                    self.advance_after_end(guild_id, gen, true).await;
                }
            }
            ui::BTN_STOP => {
                let (handle_opt, auto_leave) = {
                    let mut st = player_lock.lock().await;
                    st.track_generation = st.track_generation.wrapping_add(1);
                    st.queue.clear();
                    let h = st.current.take().map(|a| a.handle);
                    (h, st.auto_leave)
                };
                if let Some(h) = handle_opt {
                    let _ = h.stop();
                }
                if auto_leave {
                    if let Some(manager) = songbird::get(ctx).await {
                        let _ = self.leave_voice(&manager, guild_id).await;
                    }
                } else {
                    self.sync_presence().await;
                }
            }
            ui::BTN_LOOP => {
                {
                    let mut st = player_lock.lock().await;
                    st.loop_mode = st.loop_mode.next();
                }
                self.refresh_player_interaction(
                    &ctx.http,
                    interaction,
                    guild_id,
                    settings.language,
                )
                .await;
                self.sync_presence().await;
            }
            ui::BTN_SHUFFLE => {
                let seed_to_fill = {
                    let mut st = player_lock.lock().await;
                    st.smart_shuffle = !st.smart_shuffle;
                    if st.smart_shuffle && st.queue.is_empty() {
                        st.current
                            .as_ref()
                            .map(|a| a.track.clone())
                            .filter(|t| !t.is_ambient)
                    } else {
                        None
                    }
                };
                self.refresh_player_interaction(
                    &ctx.http,
                    interaction,
                    guild_id,
                    settings.language,
                )
                .await;

                if let Some(seed) = seed_to_fill {
                    let state = Arc::clone(self);
                    tokio::spawn(async move {
                        if let Err(err) = state.populate_smart_radio(guild_id, &seed, 10).await {
                            tracing::warn!(?err, %guild_id, "failed to populate radio on Shuffle toggle");
                        }
                    });
                }
            }
            _ => {}
        }
    }

    async fn refresh_player_interaction(
        &self,
        http: &Http,
        interaction: &ComponentInteraction,
        guild_id: GuildId,
        lang: Lang,
    ) {
        let player_lock = self.guild_player(guild_id);
        let snapshot = {
            let st = player_lock.lock().await;
            st.current.as_ref().map(|a| {
                (
                    a.track.clone(),
                    a.is_paused,
                    st.loop_mode,
                    st.smart_shuffle,
                    st.auto_leave,
                    st.pending_prompt.as_ref().map(|p| p.prompt_id),
                )
            })
        };
        if let Some((track, is_paused, loop_mode, smart_shuffle, auto_leave, prompt_id)) = snapshot
        {
            let embed = ui::build_now_playing_embed(
                &track,
                self.config.source_emoji(&track.display_url),
                loop_mode,
                smart_shuffle,
                auto_leave,
                None,
                lang,
            );
            let rows = ui::build_player_components(
                is_paused,
                loop_mode,
                smart_shuffle,
                prompt_id,
                false,
                lang,
            );
            let _ = interaction
                .edit_response(
                    http,
                    EditInteractionResponse::new().embed(embed).components(rows),
                )
                .await;
        }
    }

    /// Cleanly remove duplicate tracks from a guild's queue (keeps first occurrence).
    pub async fn remove_duplicates(&self, guild_id: GuildId) -> usize {
        let player_lock = self.guild_player(guild_id);
        let mut st = player_lock.lock().await;
        let mut seen = HashSet::new();
        if let Some(active) = &st.current {
            seen.insert(active.track.display_url.clone());
        }
        let before = st.queue.len();
        st.queue.retain(|t| seen.insert(t.display_url.clone()));
        before.saturating_sub(st.queue.len())
    }
}

/// Outcome returned by [`AppState::enqueue_and_play`].
pub enum EnqueueOutcome {
    Started {
        track: TrackRequest,
        playlist_name: Option<String>,
        queued_count: usize,
    },
    Queued {
        track: TrackRequest,
        playlist_name: Option<String>,
        extra_count: usize,
    },
}

enum Advance {
    Play(TrackRequest),
}

/// Return a Discord-accepted streaming URL (YouTube URL directly, or Twitch fallback for Spotify tracks).
#[must_use]
pub fn streaming_url_for(track: &TrackRequest) -> &str {
    if extract_youtube_video_id(&track.display_url).is_some() {
        &track.display_url
    } else {
        "https://www.twitch.tv/rustymusicbot"
    }
}

async fn remaining_len_hint(player_lock: &Arc<Mutex<GuildPlayerState>>) -> usize {
    player_lock.lock().await.queue.len()
}

async fn reply_ephemeral(
    ctx: &SerenityContext,
    interaction: &ComponentInteraction,
    msg: &str,
) -> Result<()> {
    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(msg)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

struct TrackEndHandler {
    state: Arc<AppState>,
    guild_id: GuildId,
    generation: u64,
}

#[async_trait]
impl VoiceEventHandler for TrackEndHandler {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        if let EventContext::Track(&[(track_state, _)]) = ctx {
            if track_state.playing.is_done() {
                let state = Arc::clone(&self.state);
                let guild_id = self.guild_id;
                let gen = self.generation;
                tokio::spawn(async move {
                    state.advance_after_end(guild_id, gen, false).await;
                });
            }
        }
        None
    }
}

struct TrackPlayableHandler {
    state: Arc<AppState>,
    play_query: String,
}

#[async_trait]
impl VoiceEventHandler for TrackPlayableHandler {
    async fn act(&self, _ctx: &EventContext<'_>) -> Option<Event> {
        let state = Arc::clone(&self.state);
        let query = self.play_query.clone();
        // Populate LRU disk cache only after playback begins so yt-dlp does not double-hit YouTube during Preparing.
        tokio::spawn(async move {
            state.cache.populate(&state.config, &query).await;
        });
        None
    }
}

struct TrackErrorHandler {
    state: Arc<AppState>,
    guild_id: GuildId,
    generation: u64,
    title: String,
}

#[async_trait]
impl VoiceEventHandler for TrackErrorHandler {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        let err_detail = match ctx {
            EventContext::Track(tracks) => tracks.iter().find_map(|(st, _)| match &st.playing {
                PlayMode::Errored(err) => Some(err.to_string()),
                _ => None,
            }),
            _ => None,
        };
        let state = Arc::clone(&self.state);
        let guild_id = self.guild_id;
        let gen = self.generation;
        let title = self.title.clone();
        tokio::spawn(async move {
            let reason = err_detail.as_deref().unwrap_or("unknown playback error");
            tracing::warn!(%guild_id, %title, error = %reason, "track playback error; skipping");
            if let Some(http) = state.discord_http.lock().await.clone() {
                if let Some(ch) = state.guild_player(guild_id).lock().await.last_text_channel {
                    let public_msg = if is_youtube_bot_check(reason) {
                        format!(
                            "⚠️ Track **{title}** failed: YouTube requested bot/sign-in verification (`YTDLP_COOKIES_FILE` may be needed). Skipping."
                        )
                    } else {
                        format!(
                            "⚠️ Track **{title}** encountered a playback error and was skipped."
                        )
                    };
                    let _ = ch
                        .send_message(&http, CreateMessage::new().content(public_msg))
                        .await;
                }
                let alert = format_track_error_alert(&title, err_detail.as_deref());
                notify_owner_error(&http, state.config.bot_owner_id, "TrackError", &alert).await;
            }
            state.advance_after_end(guild_id, gen, true).await;
        });
        None
    }
}

fn is_youtube_bot_check(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("sign in to confirm") || lower.contains("not a bot")
}

fn format_track_error_alert(title: &str, err_detail: Option<&str>) -> String {
    match err_detail.map(str::trim).filter(|s| !s.is_empty()) {
        Some(err) if is_youtube_bot_check(err) => format!(
            "{title}\n\n{err}\n\nHint: YouTube requested sign-in verification. Configure YTDLP_COOKIES_FILE in .env and run /bot update_ytdlp if needed."
        ),
        Some(err) => format!("{title}\n\n{err}"),
        None => title.to_owned(),
    }
}

struct VoiceDisconnectHandler {
    state: Arc<AppState>,
    guild_id: GuildId,
}

#[async_trait]
impl VoiceEventHandler for VoiceDisconnectHandler {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        if let EventContext::DriverDisconnect(info) = ctx {
            tracing::warn!(guild_id = %self.guild_id, reason = ?info.reason, "voice driver disconnected");
            let state = Arc::clone(&self.state);
            let guild_id = self.guild_id;
            tokio::spawn(async move {
                // Attempt exponential backoff reconnect if not intentionally removed.
                let player_lock = state.guild_player(guild_id);
                let (vc_opt, intentional) = {
                    let st = player_lock.lock().await;
                    (st.voice_channel, st.intentional_leave)
                };
                if intentional {
                    return;
                }
                let Some(vc_id) = vc_opt else {
                    return;
                };
                let Some(manager) = state.songbird.lock().await.clone() else {
                    return;
                };

                for attempt in 0..4u32 {
                    let backoff = Duration::from_secs(2u64.pow(attempt));
                    tokio::time::sleep(backoff).await;
                    if state.guild_player(guild_id).lock().await.intentional_leave {
                        return;
                    }
                    if let Ok(call_lock) = manager.join(guild_id, vc_id).await {
                        let mut call = call_lock.lock().await;
                        let _ = call.deafen(true).await;
                        tracing::info!(%guild_id, %vc_id, "reconnected to voice channel");
                        return;
                    }
                }
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_mode_cycles_cleanly() {
        assert_eq!(LoopMode::Off.next(), LoopMode::Track);
        assert_eq!(LoopMode::Track.next(), LoopMode::Queue);
        assert_eq!(LoopMode::Queue.next(), LoopMode::Off);
    }

    #[test]
    fn streaming_url_uses_youtube_or_twitch_fallback() {
        let yt = TrackRequest {
            title: "Song".into(),
            display_url: "https://www.youtube.com/watch?v=dc6SSu5pnHw".into(),
            play_query: "https://www.youtube.com/watch?v=dc6SSu5pnHw".into(),
            duration: None,
            thumbnail_url: None,
            requester_id: UserId::new(1),
            requester_tag: "u".into(),
            is_live: false,
            is_ambient: false,
        };
        assert_eq!(
            streaming_url_for(&yt),
            "https://www.youtube.com/watch?v=dc6SSu5pnHw"
        );

        let sp = TrackRequest {
            display_url: "https://open.spotify.com/track/3frZl6bno6us1TLjr6PZ4h".into(),
            ..yt
        };
        assert_eq!(
            streaming_url_for(&sp),
            "https://www.twitch.tv/rustymusicbot"
        );
    }

    #[test]
    fn track_error_alert_detects_youtube_bot_check() {
        let err = "runtime error while playing track: input creation [yt-dlp failed: ERROR: [youtube] g6YSdMnCOCU: Sign in to confirm you're not a bot]";
        assert!(is_youtube_bot_check(err));
        let alert = format_track_error_alert("SKINNY by Billie Eilish", Some(err));
        assert!(alert.contains("SKINNY by Billie Eilish"));
        assert!(alert.contains("YTDLP_COOKIES_FILE"));

        let generic = format_track_error_alert("Song", Some("HTTP 403"));
        assert_eq!(generic, "Song\n\nHTTP 403");
        assert!(!is_youtube_bot_check("HTTP 403"));
    }
}
