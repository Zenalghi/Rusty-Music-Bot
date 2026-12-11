//! Bilingual (`en` / `id`) messaging, randomized creative prompts, and formatting helpers.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use rand::seq::SliceRandom;

/// Supported bot response languages.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Lang {
    #[default]
    En,
    Id,
}

impl Lang {
    /// Short language code (`"en"` or `"id"`).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Id => "id",
        }
    }

    /// Exact message when caller is not in any voice channel.
    #[must_use]
    pub const fn not_in_vc(self) -> &'static str {
        match self {
            Self::En => "You are not in a voice channel",
            Self::Id => "You are not in a voice channel — kamu belum masuk ke voice channel.",
        }
    }

    /// Message when caller is in a different voice channel than the bot.
    #[must_use]
    pub const fn must_be_same_vc(self) -> &'static str {
        match self {
            Self::En => "You must be in the same voice channel as the bot.",
            Self::Id => "Kamu harus berada di voice channel yang sama dengan bot.",
        }
    }

    /// Message when bot is currently busy or standby in another voice channel.
    #[must_use]
    pub fn busy_in_other_vc(self, channel_mention: &str) -> String {
        match self {
            Self::En => format!(
                "I am currently stationed in {channel_mention}. Join that channel or use `leave` first."
            ),
            Self::Id => format!(
                "Bot sedang standby/aktif di {channel_mention}. Silakan masuk ke sana atau ketik `leave` terlebih dahulu."
            ),
        }
    }

    /// Randomized permission-denied response (4 variations per language).
    #[must_use]
    pub fn access_denied(self) -> &'static str {
        const EN: &[&str] = &[
            "Access denied — you need the configured DJ role to control music.",
            "Hold up! Only members with the allowed music role can use voice commands.",
            "You don't have permission to control the music bot (missing DJ role).",
            "Sorry, this voice booth is restricted to authorized DJ roles only.",
        ];
        const ID: &[&str] = &[
            "Akses ditolak — kamu belum memiliki role DJ yang diizinkan.",
            "Maaf! Hanya member dengan role musik tertentu yang bisa mengendalikan bot.",
            "Kamu tidak punya izin untuk mengontrol bot musik ini (role belum terdaftar).",
            "Ups, kontrol voice hanya terbuka untuk role yang diizinkan oleh admin.",
        ];
        pick_random(match self {
            Self::En => EN,
            Self::Id => ID,
        })
    }

    /// Randomized creative auto-leave prompt shown below `Started playing`.
    #[must_use]
    pub fn auto_leave_prompt(self) -> &'static str {
        const EN: &[&str] = &[
            "Should I leave the voice channel after the music / playlist ends? (Ignore to keep me chilling 24/7)",
            "Leave after music / playlist ends? Ignore this if you want me to stay in voice 24/7.",
            "Auto-leave once the queue finishes? Leave untouched to keep the 24/7 vibe going.",
        ];
        const ID: &[&str] = &[
            "Keluar otomatis setelah lagu / playlist habis? Abaikan pesan ini agar bot tetap stay di voice 24/7.",
            "Mau bot keluar setelah antrian selesai? Biarkan saja jika ingin tetap standby 24/7.",
        ];
        pick_random(match self {
            Self::En => EN,
            Self::Id => ID,
        })
    }

    /// Confirmation text after clicking `Yes`, `No`, or after prompt timeout.
    #[must_use]
    pub const fn auto_leave_status(self, enabled: bool, timed_out: bool) -> &'static str {
        match (self, enabled, timed_out) {
            (Self::En, true, _) => "Auto-leave enabled — I'll leave once the queue finishes.",
            (Self::En, false, false) => {
                "Staying 24/7 — I'll keep chilling in voice after the music ends."
            }
            (Self::En, false, true) => "Prompt ignored (60s) — Staying 24/7 in voice channel.",
            (Self::Id, true, _) => {
                "Auto-leave aktif — bot akan keluar otomatis setelah antrian habis."
            }
            (Self::Id, false, false) => {
                "Mode 24/7 aktif — bot akan tetap stay di voice setelah lagu habis."
            }
            (Self::Id, false, true) => {
                "Prompt diabaikan (60d) — bot tetap stay 24/7 di voice channel."
            }
        }
    }

    /// Reminder sent once when queue completes and auto-leave is off.
    #[must_use]
    pub const fn queue_empty_staying(self) -> &'static str {
        match self {
            Self::En => "Queue finished! Staying in voice 24/7 — drop `/play` anytime.",
            Self::Id => {
                "Antrian lagu habis! Bot tetap stay 24/7 di voice — kirim `/play` kapan saja."
            }
        }
    }

    /// Notice sent when a moderator kicks/disconnects the bot from voice.
    #[must_use]
    pub const fn kicked_notice(self) -> &'static str {
        match self {
            Self::En => "Disconnected from voice channel. Queue cleared — call `/play` when you want me back.",
            Self::Id => "Bot terputus/dikeluarkan dari voice channel. Antrian dibersihkan — panggil `/play` lagi jika dibutuhkan.",
        }
    }

    /// Idle Discord Rich Presence texts rotated periodically when not playing.
    #[must_use]
    pub fn idle_presence_text(prefix: &str) -> String {
        const POOL: &[&str] = &[
            "24/7 Ready",
            "Chilling in Voice 24/7",
            "Waiting for your queue",
            "YouTube & Spotify Ready",
            "Vibing 24/7",
        ];
        let picked = pick_random(POOL);
        format!("{picked} | {prefix}play")
    }
}

impl fmt::Display for Lang {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl FromStr for Lang {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "en" | "english" => Ok(Self::En),
            "id" | "indonesia" | "indonesian" => Ok(Self::Id),
            other => anyhow::bail!("unsupported language '{other}' (use 'en' or 'id')"),
        }
    }
}

/// Format playback duration (`MM:SS` or `HH:MM:SS`).
#[must_use]
pub fn format_duration(d: Duration) -> String {
    let secs = d.as_secs();
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Render a 12-segment playback progress bar (`01:20 ▬▬▬🔘▬▬▬▬ 03:45`).
#[must_use]
pub fn format_progress_bar(elapsed: Duration, total: Option<Duration>) -> String {
    let Some(total) = total.filter(|t| !t.is_zero()) else {
        return format!("`{}` ▬▬▬▬▬▬▬▬▬▬▬▬ 🔴 LIVE", format_duration(elapsed));
    };

    const WIDTH: usize = 12;
    let ratio = (elapsed.as_secs_f64() / total.as_secs_f64()).clamp(0.0, 1.0);
    let marker = ((ratio * (WIDTH as f64)).round() as usize).min(WIDTH - 1);

    let mut bar = String::with_capacity(WIDTH * 4);
    for i in 0..WIDTH {
        if i == marker {
            bar.push('🔘');
        } else {
            bar.push('▬');
        }
    }

    format!(
        "`{}` {bar} `{}`",
        format_duration(elapsed.min(total)),
        format_duration(total)
    )
}

fn pick_random<T>(items: &[T]) -> &T {
    let mut rng = rand::thread_rng();
    items
        .choose(&mut rng)
        .expect("static message pool must never be empty")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_bar_renders_expected_bounds() {
        let bar = format_progress_bar(Duration::from_secs(60), Some(Duration::from_secs(120)));
        assert!(bar.contains("01:00"));
        assert!(bar.contains("02:00"));
        assert!(bar.contains('🔘'));

        let live = format_progress_bar(Duration::from_secs(15), None);
        assert!(live.contains("LIVE"));
    }

    #[test]
    fn language_parses_case_insensitively() {
        assert_eq!("EN".parse::<Lang>().expect("en parses"), Lang::En);
        assert_eq!("id".parse::<Lang>().expect("id parses"), Lang::Id);
        assert!("fr".parse::<Lang>().is_err());
    }
}
