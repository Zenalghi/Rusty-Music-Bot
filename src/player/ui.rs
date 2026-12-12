//! Rich Embeds, two-row interactive player + auto-leave buttons, and prompt lifecycle.

use serenity::all::{
    ButtonStyle, Colour, CreateActionRow, CreateButton, CreateEmbed, CreateEmbedFooter,
    CreateMessage, EditMessage,
};

use crate::i18n::{format_duration, Lang};
use crate::media::TrackRequest;
use crate::player::LoopMode;

pub const BTN_PAUSE_RESUME: &str = "rdmbot:toggle_pause";
pub const BTN_SKIP: &str = "rdmbot:skip";
pub const BTN_STOP: &str = "rdmbot:stop";
pub const BTN_LOOP: &str = "rdmbot:loop";
pub const BTN_SHUFFLE: &str = "rdmbot:shuffle";
pub const BTN_AUTOLEAVE_YES_PREFIX: &str = "rdmbot:autoleave_yes:";
pub const BTN_AUTOLEAVE_NO_PREFIX: &str = "rdmbot:autoleave_no:";

/// Build the `Started playing` Rich Embed containing `[Title](URL)`, thumbnail, duration, and requester.
pub fn build_now_playing_embed(
    track: &TrackRequest,
    source_icon: &str,
    loop_mode: LoopMode,
    smart_shuffle: bool,
    auto_leave: bool,
    auto_leave_prompt_text: Option<&str>,
    lang: Lang,
) -> CreateEmbed {
    let duration_label = if track.is_live {
        "🔴 LIVE".to_owned()
    } else {
        track
            .duration
            .map(format_duration)
            .unwrap_or_else(|| "Unknown".to_owned())
    };

    let mut desc = format!(
        "{source_icon} Started playing [{}]({})",
        track.title, track.display_url
    );
    if let Some(prompt) = auto_leave_prompt_text {
        desc.push_str("\n\n**Auto-Leave:** ");
        desc.push_str(prompt);
    }

    let loop_label = match loop_mode {
        LoopMode::Off => "Off",
        LoopMode::Track => "Track",
        LoopMode::Queue => "Queue",
    };
    let stay_label = if auto_leave {
        match lang {
            Lang::En => "Leave after queue",
            Lang::Id => "Keluar setelah habis",
        }
    } else {
        "24/7 Stay"
    };
    let shuffle_label = if smart_shuffle { "On (Radio)" } else { "Off" };

    let mut embed = CreateEmbed::new()
        .colour(Colour::from_rgb(30, 215, 96))
        .description(desc)
        .field(
            match lang {
                Lang::En => "Duration",
                Lang::Id => "Durasi",
            },
            duration_label,
            true,
        )
        .field(
            "Loop / Shuffle",
            format!("{loop_label} / {shuffle_label}"),
            true,
        )
        .field("Mode", stay_label, true)
        .footer(CreateEmbedFooter::new(format!(
            "Requested by {}",
            track.requester_tag
        )));

    if let Some(thumb) = &track.thumbnail_url {
        embed = embed.thumbnail(thumb);
    }
    embed
}

/// Build the two interactive button rows (Row 1: playback controls + Shuffle, Row 2: Yes/No auto-leave).
#[must_use]
pub fn build_player_components(
    is_paused: bool,
    loop_mode: LoopMode,
    smart_shuffle: bool,
    prompt_id: Option<u64>,
    autoleave_disabled: bool,
    lang: Lang,
) -> Vec<CreateActionRow> {
    let pause_label = if is_paused { "▶ Resume" } else { "⏸ Pause" };
    let loop_label = match loop_mode {
        LoopMode::Off => "🔁 Loop: Off",
        LoopMode::Track => "🔂 Loop: Track",
        LoopMode::Queue => "🔁 Loop: Queue",
    };
    let (shuffle_label, shuffle_style) = if smart_shuffle {
        ("🔀 Shuffle: On", ButtonStyle::Success)
    } else {
        ("🔀 Shuffle: Off", ButtonStyle::Secondary)
    };

    let row1 = CreateActionRow::Buttons(vec![
        CreateButton::new(BTN_PAUSE_RESUME)
            .label(pause_label)
            .style(ButtonStyle::Secondary),
        CreateButton::new(BTN_SKIP)
            .label("⏭ Skip")
            .style(ButtonStyle::Primary),
        CreateButton::new(BTN_STOP)
            .label("⏹ Stop")
            .style(ButtonStyle::Danger),
        CreateButton::new(BTN_LOOP)
            .label(loop_label)
            .style(ButtonStyle::Secondary),
        CreateButton::new(BTN_SHUFFLE)
            .label(shuffle_label)
            .style(shuffle_style),
    ]);

    let Some(pid) = prompt_id else {
        return vec![row1];
    };

    let (yes_label, no_label) = match lang {
        Lang::En => ("Yes, leave after", "No, stay 24/7"),
        Lang::Id => ("Yes, keluar setelah habis", "No, stay 24/7"),
    };

    let row2 = CreateActionRow::Buttons(vec![
        CreateButton::new(format!("{BTN_AUTOLEAVE_YES_PREFIX}{pid}"))
            .label(yes_label)
            .style(ButtonStyle::Danger)
            .disabled(autoleave_disabled),
        CreateButton::new(format!("{BTN_AUTOLEAVE_NO_PREFIX}{pid}"))
            .label(no_label)
            .style(ButtonStyle::Success)
            .disabled(autoleave_disabled),
    ]);

    vec![row1, row2]
}

/// Build a standalone auto-leave confirmation message when a new track is enqueued mid-session.
pub fn build_autoleave_prompt_message(
    prompt_id: u64,
    prompt_text: &str,
    lang: Lang,
) -> CreateMessage {
    let (yes_label, no_label) = match lang {
        Lang::En => ("Yes, leave after", "No, stay 24/7"),
        Lang::Id => ("Yes, keluar setelah habis", "No, stay 24/7"),
    };

    let row = CreateActionRow::Buttons(vec![
        CreateButton::new(format!("{BTN_AUTOLEAVE_YES_PREFIX}{prompt_id}"))
            .label(yes_label)
            .style(ButtonStyle::Danger),
        CreateButton::new(format!("{BTN_AUTOLEAVE_NO_PREFIX}{prompt_id}"))
            .label(no_label)
            .style(ButtonStyle::Success),
    ]);

    CreateMessage::new()
        .content(format!("🕒 {prompt_text}"))
        .components(vec![row])
}

/// Build an [`EditMessage`] to disable/remove auto-leave buttons after selection or timeout.
pub fn build_resolved_prompt_edit(
    track_with_icon: Option<(&TrackRequest, &str)>,
    loop_mode: LoopMode,
    smart_shuffle: bool,
    is_paused: bool,
    auto_leave: bool,
    status_line: &str,
    lang: Lang,
) -> EditMessage {
    match track_with_icon {
        Some((t, source_icon)) => {
            let embed = build_now_playing_embed(
                t,
                source_icon,
                loop_mode,
                smart_shuffle,
                auto_leave,
                Some(status_line),
                lang,
            );
            let rows =
                build_player_components(is_paused, loop_mode, smart_shuffle, None, true, lang);
            EditMessage::new().embed(embed).components(rows)
        }
        None => EditMessage::new()
            .content(format!("🕒 {status_line}"))
            .components(Vec::new()),
    }
}
