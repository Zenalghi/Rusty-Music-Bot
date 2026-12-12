//! Hybrid slash + prefix music playback and queue control commands.

use std::time::{Duration, Instant};

use poise::CreateReply;
use rand::seq::SliceRandom;
use serenity::all::{ButtonStyle, CreateActionRow, CreateButton, CreateEmbed};

use crate::commands::{require_music_access, send_transient_error, Context, Error};
use crate::i18n::{format_duration, format_progress_bar, Lang};
use crate::media::parser::ytdlp_search;
use crate::player::{EnqueueOutcome, LoopMode};

/// Join your current voice channel without playing music (`v!j`).
#[poise::command(slash_command, prefix_command, aliases("j", "summon"))]
pub async fn join(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, false).await? else {
        return Ok(());
    };
    let Some(user_vc) = caller.user_vc else {
        return Ok(());
    };

    ctx.defer().await?;

    let state = ctx.data();
    if let Err(err_msg) = state
        .ensure_voice_join(
            ctx.serenity_context(),
            caller.guild_id,
            user_vc,
            ctx.channel_id(),
            caller.lang,
        )
        .await
    {
        send_transient_error(ctx, &err_msg).await?;
        return Ok(());
    }

    {
        let player = state.guild_player(caller.guild_id);
        player.lock().await.auto_leave = false;
    }

    ctx.say(match caller.lang {
        Lang::En => format!("👋 Joined <#{user_vc}> (24/7 standby)."),
        Lang::Id => format!("👋 Masuk ke <#{user_vc}> (standby 24/7)."),
    })
    .await?;

    state
        .post_standalone_autoleave_prompt(
            ctx.serenity_context().http.clone(),
            caller.guild_id,
            ctx.channel_id(),
            ctx.author().id,
            caller.lang,
        )
        .await;

    Ok(())
}

/// Play a YouTube/Spotify link or search by song name (`v!p`).
#[poise::command(slash_command, prefix_command, aliases("p"))]
pub async fn play(
    ctx: Context<'_>,
    #[description = "YouTube/Spotify link or song search query"]
    #[rest]
    query: String,
) -> Result<(), Error> {
    handle_play(ctx, &query, false).await
}

/// Insert a YouTube/Spotify link or search result right after the current track (`v!pn`).
#[poise::command(slash_command, prefix_command, aliases("pn", "playtop"))]
pub async fn playnext(
    ctx: Context<'_>,
    #[description = "YouTube/Spotify link or song search query"]
    #[rest]
    query: String,
) -> Result<(), Error> {
    handle_play(ctx, &query, true).await
}

/// Shared playback execution path for `play`, `playnext`, and `search`.
async fn handle_play(ctx: Context<'_>, query: &str, play_next: bool) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, false).await? else {
        return Ok(());
    };
    let Some(user_vc) = caller.user_vc else {
        return Ok(());
    };

    ctx.defer().await?;

    let state = ctx.data();
    if let Err(err_msg) = state
        .ensure_voice_join(
            ctx.serenity_context(),
            caller.guild_id,
            user_vc,
            ctx.channel_id(),
            caller.lang,
        )
        .await
    {
        send_transient_error(ctx, &err_msg).await?;
        return Ok(());
    }

    let resolved = match state
        .resolver
        .resolve(query, ctx.author().id, &ctx.author().name, &state.config)
        .await
    {
        Ok(r) => r,
        Err(err) => {
            send_transient_error(ctx, &format!("❌ Could not resolve `{query}`: {err}")).await?;
            return Ok(());
        }
    };

    match state
        .enqueue_and_play(
            ctx.serenity_context(),
            caller.guild_id,
            ctx.channel_id(),
            resolved,
            play_next,
            caller.lang,
        )
        .await?
    {
        EnqueueOutcome::Started {
            track,
            playlist_name,
            queued_count,
        } => {
            let icon = state.config.source_emoji(&track.display_url);
            let summary = match playlist_name {
                Some(name) if queued_count > 0 => format!(
                    "{icon} Started playlist **{name}** (`{}` more queued) — [{}]({})",
                    queued_count, track.title, track.display_url
                ),
                _ => format!(
                    "{icon} Started playing [{}]({})",
                    track.title, track.display_url
                ),
            };
            ctx.say(summary).await?;
        }
        EnqueueOutcome::Queued {
            track,
            playlist_name,
            extra_count,
        } => {
            let msg = match playlist_name {
                Some(name) => format!(
                    "➕ Added playlist **{name}** to queue (`{extra_count}` total) — [{}]({})",
                    track.title, track.display_url
                ),
                None => format!(
                    "➕ Added to queue [{}]({}) (position `#{extra_count}`)",
                    track.title, track.display_url
                ),
            };
            ctx.say(msg).await?;
            state
                .post_standalone_autoleave_prompt(
                    ctx.serenity_context().http.clone(),
                    caller.guild_id,
                    ctx.channel_id(),
                    ctx.author().id,
                    caller.lang,
                )
                .await;
        }
    }

    Ok(())
}

/// Search YouTube and choose from the top 5 results.
#[poise::command(slash_command, prefix_command)]
pub async fn search(
    ctx: Context<'_>,
    #[description = "Song title or artist to search"]
    #[rest]
    query: String,
) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, false).await? else {
        return Ok(());
    };
    ctx.defer().await?;

    let results = ytdlp_search(&ctx.data().config, &query, 5).await?;
    if results.is_empty() {
        send_transient_error(ctx, "No search results found.").await?;
        return Ok(());
    }

    let mut desc = String::new();
    let mut buttons = Vec::with_capacity(results.len());
    for (idx, item) in results.iter().enumerate() {
        let dur = item
            .duration
            .map(format_duration)
            .unwrap_or_else(|| "LIVE".to_owned());
        desc.push_str(&format!(
            "**{}.** [{}]({}) `{}`\n",
            idx + 1,
            item.title,
            item.url,
            dur
        ));
        buttons.push(
            CreateButton::new(format!("search_pick:{idx}"))
                .label(format!("{}", idx + 1))
                .style(ButtonStyle::Primary),
        );
    }

    let embed = CreateEmbed::new()
        .title(format!("🔍 Search results for \"{query}\""))
        .description(desc);
    let reply = ctx
        .send(
            CreateReply::default()
                .embed(embed)
                .components(vec![CreateActionRow::Buttons(buttons)]),
        )
        .await?;

    let msg = reply.message().await?;
    let interaction = msg
        .await_component_interaction(ctx.serenity_context())
        .author_id(ctx.author().id)
        .timeout(Duration::from_secs(30))
        .await;

    let _ = reply
        .edit(ctx, CreateReply::default().components(Vec::new()))
        .await;

    let Some(pick) = interaction else {
        return Ok(());
    };
    let _ = pick.defer(&ctx.serenity_context().http).await;

    let Some(idx_str) = pick.data.custom_id.strip_prefix("search_pick:") else {
        return Ok(());
    };
    if let Ok(idx) = idx_str.parse::<usize>() {
        if let Some(chosen) = results.get(idx) {
            let _ = caller;
            handle_play(ctx, &chosen.url, false).await?;
        }
    }
    Ok(())
}

/// Pause the currently playing track (`v!pa`).
#[poise::command(slash_command, prefix_command, aliases("pa"))]
pub async fn pause(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let player = ctx.data().guild_player(caller.guild_id);
    let paused_now = {
        let mut st = player.lock().await;
        if let Some(active) = st.current.as_mut() {
            if !active.is_paused {
                let _ = active.handle.pause();
                active.paused_elapsed += active.started_at.elapsed();
                active.is_paused = true;
                active.pause_started = Some(Instant::now());
                Some(true)
            } else {
                Some(false)
            }
        } else {
            None
        }
    };
    match paused_now {
        Some(true) => {
            ctx.data().sync_presence().await;
            ctx.say("⏸ Paused playback.").await?;
        }
        Some(false) => {
            ctx.say("Playback is already paused.").await?;
        }
        None => {
            send_transient_error(ctx, "Nothing is currently playing.").await?;
        }
    }
    Ok(())
}

/// Resume paused playback (`v!r`).
#[poise::command(slash_command, prefix_command, aliases("r"))]
pub async fn resume(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let player = ctx.data().guild_player(caller.guild_id);
    let resumed_now = {
        let mut st = player.lock().await;
        if let Some(active) = st.current.as_mut() {
            if active.is_paused {
                let _ = active.handle.play();
                active.started_at = Instant::now();
                active.is_paused = false;
                active.pause_started = None;
                Some(true)
            } else {
                Some(false)
            }
        } else {
            None
        }
    };
    match resumed_now {
        Some(true) => {
            ctx.data().sync_presence().await;
            ctx.say("▶ Resumed playback.").await?;
        }
        Some(false) => {
            ctx.say("Playback is already running.").await?;
        }
        None => {
            send_transient_error(ctx, "Nothing is currently playing.").await?;
        }
    }
    Ok(())
}

/// Skip the current track (`v!s`).
#[poise::command(slash_command, prefix_command, aliases("s"))]
pub async fn skip(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let state = ctx.data();
    let (handle_opt, gen) = {
        let player = state.guild_player(caller.guild_id);
        let mut st = player.lock().await;
        st.track_generation = st.track_generation.wrapping_add(1);
        let h = st.current.as_ref().map(|a| a.handle.clone());
        (h, st.track_generation)
    };
    if let Some(h) = handle_opt {
        let _ = h.stop();
        ctx.say("⏭ Skipped current track.").await?;
        state.advance_after_end(caller.guild_id, gen, true).await;
    } else {
        send_transient_error(ctx, "Nothing to skip.").await?;
    }
    Ok(())
}

/// Stop playback and clear queue while staying 24/7 in voice (`v!st`).
#[poise::command(slash_command, prefix_command, aliases("st"))]
pub async fn stop(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let state = ctx.data();
    let (handle_opt, auto_leave) = {
        let player = state.guild_player(caller.guild_id);
        let mut st = player.lock().await;
        st.track_generation = st.track_generation.wrapping_add(1);
        st.queue.clear();
        let h = st.current.take().map(|a| a.handle);
        (h, st.auto_leave)
    };
    if let Some(h) = handle_opt {
        let _ = h.stop();
    }
    if auto_leave {
        if let Some(manager) = songbird::get(ctx.serenity_context()).await {
            let _ = state.leave_voice(&manager, caller.guild_id).await;
        }
        ctx.say("⏹ Stopped playback and left the voice channel.")
            .await?;
    } else {
        state.sync_presence().await;
        ctx.say(match caller.lang {
            Lang::En => "⏹ Stopped playback and cleared the queue (staying 24/7 in voice).",
            Lang::Id => "⏹ Musik dihentikan dan antrian dibersihkan (tetap stay 24/7 di voice).",
        })
        .await?;
    }
    Ok(())
}

/// Disconnect the bot from the voice channel immediately (`v!dc`).
#[poise::command(slash_command, prefix_command, aliases("dc", "disconnect"))]
pub async fn leave(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let Some(manager) = songbird::get(ctx.serenity_context()).await else {
        return Ok(());
    };
    ctx.data().leave_voice(&manager, caller.guild_id).await?;
    ctx.say("👋 Left the voice channel.").await?;
    Ok(())
}

/// Show the current track and upcoming queue (`v!q`).
#[poise::command(slash_command, prefix_command, aliases("q"))]
pub async fn queue(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, false, false).await? else {
        return Ok(());
    };
    let player = ctx.data().guild_player(caller.guild_id);
    let st = player.lock().await;

    let mut desc = String::new();
    if let Some(active) = &st.current {
        desc.push_str(&format!(
            "**Now Playing:** [{}]({}) `{}`\n\n",
            active.track.title,
            active.track.display_url,
            format_duration(active.elapsed())
        ));
    } else {
        desc.push_str("**Now Playing:** *Idle (24/7 standby)*\n\n");
    }

    if st.queue.is_empty() {
        desc.push_str("Queue is empty.");
    } else {
        for (i, t) in st.queue.iter().take(15).enumerate() {
            let dur = t
                .duration
                .map(format_duration)
                .unwrap_or_else(|| "LIVE".to_owned());
            desc.push_str(&format!(
                "`{}.` [{}]({}) `{}`\n",
                i + 1,
                t.title,
                t.display_url,
                dur
            ));
        }
        if st.queue.len() > 15 {
            desc.push_str(&format!("\n*...and {} more tracks*", st.queue.len() - 15));
        }
    }

    let embed = CreateEmbed::new()
        .title(format!(
            "📜 Queue ({} tracks) | Loop: {} | Shuffle: {} | Auto-Leave: {}",
            st.queue.len(),
            st.loop_mode.label(),
            if st.smart_shuffle { "Radio On" } else { "Off" },
            if st.auto_leave { "Yes" } else { "No (24/7)" }
        ))
        .description(desc);
    ctx.send(CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// Show the currently playing track with a live progress bar (`v!np`).
#[poise::command(slash_command, prefix_command, aliases("np"))]
pub async fn nowplaying(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, false, false).await? else {
        return Ok(());
    };
    let player = ctx.data().guild_player(caller.guild_id);
    let st = player.lock().await;
    let Some(active) = &st.current else {
        send_transient_error(ctx, "Nothing is currently playing.").await?;
        return Ok(());
    };

    let bar = format_progress_bar(active.elapsed(), active.track.duration);
    let mut embed = CreateEmbed::new()
        .title("🎵 Now Playing")
        .description(format!(
            "[{}]({})\n\n{}",
            active.track.title, active.track.display_url, bar
        ))
        .field("Loop", st.loop_mode.label(), true)
        .field("Requested by", &active.track.requester_tag, true);
    if let Some(thumb) = &active.track.thumbnail_url {
        embed = embed.thumbnail(thumb);
    }
    ctx.send(CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// Set loop mode (`off`, `track`, or `queue`) (`v!l`).
#[poise::command(slash_command, prefix_command, rename = "loop", aliases("l"))]
pub async fn loop_cmd(
    ctx: Context<'_>,
    #[description = "off | track | queue (omit to cycle)"] mode: Option<String>,
) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let player = ctx.data().guild_player(caller.guild_id);
    let mut st = player.lock().await;
    st.loop_mode = match mode
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("off") => LoopMode::Off,
        Some("track" | "song" | "one") => LoopMode::Track,
        Some("queue" | "all") => LoopMode::Queue,
        None => st.loop_mode.next(),
        Some(other) => {
            send_transient_error(
                ctx,
                &format!("Invalid loop mode `{other}`. Use `off`, `track`, or `queue`."),
            )
            .await?;
            return Ok(());
        }
    };
    ctx.say(format!("🔁 Loop mode set to **{}**.", st.loop_mode.label()))
        .await?;
    Ok(())
}

/// Shuffle the queue, or fill & shuffle 10 same-genre popular tracks if queue is empty (`v!sh`).
#[poise::command(slash_command, prefix_command, aliases("sh"))]
pub async fn shuffle(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let state = ctx.data();
    let player = state.guild_player(caller.guild_id);

    let seed_if_empty = {
        let mut st = player.lock().await;
        if st.queue.len() >= 2 {
            let slice = st.queue.make_contiguous();
            slice.shuffle(&mut rand::thread_rng());
            ctx.say(format!("🔀 Shuffled **{}** queued tracks.", st.queue.len()))
                .await?;
            return Ok(());
        }
        st.current
            .as_ref()
            .map(|a| a.track.clone())
            .filter(|t| !t.is_ambient)
    };

    let Some(seed) = seed_if_empty else {
        send_transient_error(
            ctx,
            "Play a song first or add at least 2 tracks to shuffle.",
        )
        .await?;
        return Ok(());
    };

    ctx.defer().await?;
    let added = state
        .populate_smart_radio(caller.guild_id, &seed, 10)
        .await?;
    if added.is_empty() {
        send_transient_error(
            ctx,
            "Could not find same-genre recommendations for this track.",
        )
        .await?;
        return Ok(());
    }

    let preview: Vec<String> = added
        .iter()
        .take(3)
        .map(|t| format!("• [{}]({})", t.title, t.display_url))
        .collect();
    ctx.say(format!(
        "🔀 Added & shuffled **{}** similar tracks based on **{}**:\n{}",
        added.len(),
        seed.title,
        preview.join("\n")
    ))
    .await?;
    Ok(())
}

/// Toggle YouTube Music-style Smart Radio autoplay (`v!ap`, `v!radio`).
#[poise::command(slash_command, prefix_command, aliases("ap", "radio"))]
pub async fn autoplay(
    ctx: Context<'_>,
    #[description = "on or off (omit to toggle)"] mode: Option<String>,
) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let state = ctx.data();
    let player = state.guild_player(caller.guild_id);
    let (enabled, seed_to_fill) = {
        let mut st = player.lock().await;
        let next_state = match mode
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("on" | "true" | "1") => true,
            Some("off" | "false" | "0") => false,
            None => !st.smart_shuffle,
            Some(other) => {
                send_transient_error(ctx, &format!("Invalid mode `{other}`. Use `on` or `off`."))
                    .await?;
                return Ok(());
            }
        };
        st.smart_shuffle = next_state;
        let seed = if next_state && st.queue.is_empty() {
            st.current
                .as_ref()
                .map(|a| a.track.clone())
                .filter(|t| !t.is_ambient)
        } else {
            None
        };
        (next_state, seed)
    };

    if let Some(seed) = seed_to_fill {
        ctx.defer().await?;
        match state.populate_smart_radio(caller.guild_id, &seed, 10).await {
            Ok(added) if !added.is_empty() => {
                ctx.say(format!(
                    "📻 Smart Shuffle Radio **ON** — queued **{}** same-genre tracks based on **{}**.",
                    added.len(),
                    seed.title
                ))
                .await?;
                return Ok(());
            }
            _ => {}
        }
    }

    ctx.say(format!(
        "📻 Smart Shuffle Radio is now **{}**.",
        if enabled { "ON" } else { "OFF" }
    ))
    .await?;
    Ok(())
}

/// Remove a track from the queue by 1-based position (`v!rm`).
#[poise::command(slash_command, prefix_command, aliases("rm"))]
pub async fn remove(
    ctx: Context<'_>,
    #[description = "1-based position in the queue"] index: usize,
) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let player = ctx.data().guild_player(caller.guild_id);
    let mut st = player.lock().await;
    if index == 0 || index > st.queue.len() {
        send_transient_error(ctx, "Queue index out of range.").await?;
        return Ok(());
    }
    if let Some(removed) = st.queue.remove(index - 1) {
        ctx.say(format!("🗑 Removed **{}** from the queue.", removed.title))
            .await?;
    }
    Ok(())
}

/// Clear all upcoming tracks without disconnecting (`v!c`).
#[poise::command(slash_command, prefix_command, aliases("c"))]
pub async fn clear(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let player = ctx.data().guild_player(caller.guild_id);
    let count = {
        let mut st = player.lock().await;
        let len = st.queue.len();
        st.queue.clear();
        len
    };
    ctx.say(format!("🧹 Cleared **{count}** upcoming tracks."))
        .await?;
    Ok(())
}

/// Remove duplicate tracks from the queue (`v!rd`).
#[poise::command(slash_command, prefix_command, aliases("rd"))]
pub async fn removedupes(ctx: Context<'_>) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    let removed = ctx.data().remove_duplicates(caller.guild_id).await;
    ctx.say(format!(
        "✨ Removed **{removed}** duplicate tracks from the queue."
    ))
    .await?;
    Ok(())
}

/// Adjust playback volume (1-150%) if `ENABLE_VOLUME=true`.
#[poise::command(slash_command, prefix_command, aliases("vol"))]
pub async fn volume(
    ctx: Context<'_>,
    #[description = "Volume percentage (1-150)"] percent: u8,
) -> Result<(), Error> {
    let Some(caller) = require_music_access(ctx, true, true).await? else {
        return Ok(());
    };
    if !ctx.data().config.enable_volume {
        send_transient_error(
            ctx,
            "Volume control is disabled (`ENABLE_VOLUME=false`) to keep CPU usage minimal. Use Discord's per-user volume slider instead.",
        )
        .await?;
        return Ok(());
    }
    let clamped = percent.clamp(1, 150);
    let level = f32::from(clamped) / 100.0;
    let player = ctx.data().guild_player(caller.guild_id);
    let mut st = player.lock().await;
    st.volume = level;
    if let Some(active) = &st.current {
        let _ = active.handle.set_volume(level);
    }
    ctx.say(format!("🔊 Volume set to **{clamped}%**.")).await?;
    Ok(())
}
