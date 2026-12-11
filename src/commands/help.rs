//! `/help` (`v!h`) command backed by a single verified command-documentation table.

use poise::CreateReply;
use serenity::all::{Colour, CreateEmbed, CreateEmbedFooter};

use crate::commands::{send_transient_error, Context, Error};
use crate::i18n::Lang;

#[derive(Clone, Copy)]
enum Category {
    VoicePlayback,
    QueueRadio,
    ServerAdmin,
    BotOwner,
    General,
}

impl Category {
    const fn title(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::VoicePlayback, Lang::En) => "🎵 Voice & Playback",
            (Self::VoicePlayback, Lang::Id) => "🎵 Voice & Pemutaran",
            (Self::QueueRadio, Lang::En) => "📜 Queue, Loop & Smart Radio",
            (Self::QueueRadio, Lang::Id) => "📜 Antrian, Loop & Smart Radio",
            (Self::ServerAdmin, Lang::En) => "⚙️ Server Admin",
            (Self::ServerAdmin, Lang::Id) => "⚙️ Pengaturan Admin Server",
            (Self::BotOwner, Lang::En) => "🛠️ Bot Owner Maintenance",
            (Self::BotOwner, Lang::Id) => "🛠️ Maintenance Bot Owner",
            (Self::General, Lang::En) => "❓ General",
            (Self::General, Lang::Id) => "❓ Umum",
        }
    }
}

#[derive(Clone, Copy)]
enum AccessLevel {
    Everyone,
    DjRole,
    Admin,
    Owner,
}

impl AccessLevel {
    const fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Everyone, Lang::En) => "Everyone",
            (Self::Everyone, Lang::Id) => "Semua Member",
            (Self::DjRole, Lang::En) => "DJ Role / Admin / Owner",
            (Self::DjRole, Lang::Id) => "Role DJ / Admin / Owner",
            (Self::Admin, Lang::En) => "Administrator / Manage Server / Owner",
            (Self::Admin, Lang::Id) => "Administrator / Manage Server / Owner",
            (Self::Owner, Lang::En) => "Bot Owner Only (`BOT_OWNER_ID`)",
            (Self::Owner, Lang::Id) => "Khusus Bot Owner (`BOT_OWNER_ID`)",
        }
    }
}

struct CommandDoc {
    name: &'static str,
    aliases: &'static [&'static str],
    category: Category,
    access: AccessLevel,
    usage: &'static str,
    desc_en: &'static str,
    desc_id: &'static str,
}

const COMMAND_DOCS: &[CommandDoc] = &[
    CommandDoc {
        name: "join",
        aliases: &["j", "summon"],
        category: Category::VoicePlayback,
        access: AccessLevel::DjRole,
        usage: "join",
        desc_en: "Join your voice channel in 24/7 standby without playing music, with Yes/No auto-leave prompt.",
        desc_id: "Masuk ke voice channel Anda tanpa memutar lagu (standby 24/7) beserta prompt Yes/No.",
    },
    CommandDoc {
        name: "play",
        aliases: &["p"],
        category: Category::VoicePlayback,
        access: AccessLevel::DjRole,
        usage: "play <YouTube/Spotify URL or search>",
        desc_en: "Play or enqueue a YouTube/Spotify track or playlist, or search YouTube (#1 result).",
        desc_id: "Putar atau tambahkan link/playlist YouTube & Spotify, atau cari lagu (#1 teratas).",
    },
    CommandDoc {
        name: "playnext",
        aliases: &["pn", "playtop"],
        category: Category::VoicePlayback,
        access: AccessLevel::DjRole,
        usage: "playnext <URL or search>",
        desc_en: "Insert a track or playlist immediately after the currently playing song.",
        desc_id: "Sisipkan lagu tepat setelah lagu yang sedang diputar.",
    },
    CommandDoc {
        name: "search",
        aliases: &[],
        category: Category::VoicePlayback,
        access: AccessLevel::DjRole,
        usage: "search <query>",
        desc_en: "Search YouTube and pick from the top 5 interactive results.",
        desc_id: "Cari di YouTube lalu pilih 1 dari 5 hasil teratas lewat tombol.",
    },
    CommandDoc {
        name: "pause",
        aliases: &["pa"],
        category: Category::VoicePlayback,
        access: AccessLevel::DjRole,
        usage: "pause",
        desc_en: "Pause the currently playing track.",
        desc_id: "Menjeda pemutaran lagu saat ini.",
    },
    CommandDoc {
        name: "resume",
        aliases: &["r"],
        category: Category::VoicePlayback,
        access: AccessLevel::DjRole,
        usage: "resume",
        desc_en: "Resume a paused track.",
        desc_id: "Melanjutkan lagu yang sedang dijeda.",
    },
    CommandDoc {
        name: "skip",
        aliases: &["s"],
        category: Category::VoicePlayback,
        access: AccessLevel::DjRole,
        usage: "skip",
        desc_en: "Skip the current track and play the next one (or trigger Smart Radio if enabled).",
        desc_id: "Melewati lagu saat ini dan lanjut ke lagu berikutnya.",
    },
    CommandDoc {
        name: "stop",
        aliases: &["st"],
        category: Category::VoicePlayback,
        access: AccessLevel::DjRole,
        usage: "stop",
        desc_en: "Stop playback and clear the queue while staying 24/7 in voice (unless auto-leave is Yes).",
        desc_id: "Menghentikan lagu dan menghapus antrian sambil tetap standby 24/7 di voice.",
    },
    CommandDoc {
        name: "leave",
        aliases: &["dc", "disconnect"],
        category: Category::VoicePlayback,
        access: AccessLevel::DjRole,
        usage: "leave",
        desc_en: "Clear the queue and disconnect the bot from the voice channel immediately.",
        desc_id: "Mengosongkan antrian dan mengeluarkan bot dari voice channel sekarang juga.",
    },
    CommandDoc {
        name: "queue",
        aliases: &["q"],
        category: Category::QueueRadio,
        access: AccessLevel::DjRole,
        usage: "queue",
        desc_en: "Show the current track, upcoming queue, Loop, Smart Shuffle, and Auto-Leave status.",
        desc_id: "Menampilkan lagu aktif, daftar antrian, serta status Loop, Shuffle, dan Auto-Leave.",
    },
    CommandDoc {
        name: "nowplaying",
        aliases: &["np"],
        category: Category::QueueRadio,
        access: AccessLevel::DjRole,
        usage: "nowplaying",
        desc_en: "Display the active track with a live playback progress bar.",
        desc_id: "Menampilkan lagu yang sedang diputar beserta progress bar durasi.",
    },
    CommandDoc {
        name: "loop",
        aliases: &["l"],
        category: Category::QueueRadio,
        access: AccessLevel::DjRole,
        usage: "loop [off|track|queue]",
        desc_en: "Set or cycle repeat mode (`off`, `track`, `queue`).",
        desc_id: "Mengatur mode pengulangan (`off`, `track`, atau `queue`).",
    },
    CommandDoc {
        name: "shuffle",
        aliases: &["sh"],
        category: Category::QueueRadio,
        access: AccessLevel::DjRole,
        usage: "shuffle",
        desc_en: "Shuffle queued tracks, or auto-fill 10 same-genre YouTube Music Radio tracks if queue is empty.",
        desc_id: "Acak antrian yang ada, atau otomatis isi 10 lagu populer se-genre jika antrian kosong.",
    },
    CommandDoc {
        name: "autoplay",
        aliases: &["ap", "radio"],
        category: Category::QueueRadio,
        access: AccessLevel::DjRole,
        usage: "autoplay [on|off]",
        desc_en: "Toggle continuous YouTube Music-style Smart Radio playback when queue ends (24/7 mode).",
        desc_id: "Aktif/nonaktifkan mode Smart Radio otomatis ala YouTube Music saat antrian habis.",
    },
    CommandDoc {
        name: "remove",
        aliases: &["rm"],
        category: Category::QueueRadio,
        access: AccessLevel::DjRole,
        usage: "remove <position>",
        desc_en: "Remove a track from the queue by its 1-based position.",
        desc_id: "Menghapus lagu tertentu dari antrian berdasarkan nomor urut.",
    },
    CommandDoc {
        name: "clear",
        aliases: &["c"],
        category: Category::QueueRadio,
        access: AccessLevel::DjRole,
        usage: "clear",
        desc_en: "Remove all upcoming tracks from the queue without stopping the current song.",
        desc_id: "Menghapus seluruh antrian tanpa menghentikan lagu yang sedang berjalan.",
    },
    CommandDoc {
        name: "removedupes",
        aliases: &["rd"],
        category: Category::QueueRadio,
        access: AccessLevel::DjRole,
        usage: "removedupes",
        desc_en: "Remove duplicate tracks from the queue while keeping the first occurrence.",
        desc_id: "Menghapus lagu duplikat dari antrian.",
    },
    CommandDoc {
        name: "volume",
        aliases: &["vol"],
        category: Category::QueueRadio,
        access: AccessLevel::DjRole,
        usage: "volume <1-150>",
        desc_en: "Adjust bot playback volume (only active when `ENABLE_VOLUME=true` in `.env`).",
        desc_id: "Mengatur volume bot (hanya aktif jika `ENABLE_VOLUME=true` di `.env`).",
    },
    CommandDoc {
        name: "announce",
        aliases: &[],
        category: Category::ServerAdmin,
        access: AccessLevel::Admin,
        usage: "announce <on|off>",
        desc_en: "Toggle automatic `Started playing` announcements on track changes.",
        desc_id: "Aktif/nonaktifkan pengumuman `Started playing` otomatis saat berganti lagu.",
    },
    CommandDoc {
        name: "lang",
        aliases: &[],
        category: Category::ServerAdmin,
        access: AccessLevel::Admin,
        usage: "lang <en|id>",
        desc_en: "Switch bot response language for this server (`en` or `id`).",
        desc_id: "Mengubah bahasa balasan bot untuk server ini (`en` atau `id`).",
    },
    CommandDoc {
        name: "role",
        aliases: &[],
        category: Category::ServerAdmin,
        access: AccessLevel::Admin,
        usage: "role <set|add|remove|clear|list> [@Role]",
        desc_en: "Manage which Discord roles are allowed to control voice and music playback.",
        desc_id: "Mengatur role Discord mana saja yang diizinkan mengontrol musik & voice.",
    },
    CommandDoc {
        name: "bot",
        aliases: &[],
        category: Category::BotOwner,
        access: AccessLevel::Owner,
        usage: "bot <status|reload|update_ytdlp|shutdown>",
        desc_en: "Owner maintenance: check status, re-sync slash commands, update `yt-dlp`, or shut down.",
        desc_id: "Maintenance owner: cek status, re-sync slash command, update `yt-dlp`, atau matikan bot.",
    },
    CommandDoc {
        name: "help",
        aliases: &["h"],
        category: Category::General,
        access: AccessLevel::Everyone,
        usage: "help [command]",
        desc_en: "Show all commands and functions, or detailed help for a specific command.",
        desc_id: "Menampilkan daftar seluruh command & fungsinya, atau detail untuk 1 command.",
    },
];

/// Show all commands and functions, or detailed help for one command (`v!h`).
#[poise::command(slash_command, prefix_command, aliases("h"))]
pub async fn help(
    ctx: Context<'_>,
    #[description = "Optional command name or alias for detailed help"] command: Option<String>,
) -> Result<(), Error> {
    let state = ctx.data();
    let prefix = &state.config.bot_prefix;
    let lang = match ctx.guild_id() {
        Some(gid) => state
            .settings(gid)
            .map(|s| s.language)
            .unwrap_or(state.config.default_language),
        None => state.config.default_language,
    };

    if let Some(raw_query) = command.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let needle = raw_query
            .trim_start_matches('/')
            .trim_start_matches(prefix)
            .to_ascii_lowercase();
        let Some(doc) = find_doc(&needle) else {
            let msg = match lang {
                Lang::En => format!("Command `{raw_query}` not found. Use `/help` to view all commands."),
                Lang::Id => format!("Command `{raw_query}` tidak ditemukan. Ketik `/help` untuk lihat semua command."),
            };
            send_transient_error(ctx, &msg).await?;
            return Ok(());
        };

        let aliases_str = if doc.aliases.is_empty() {
            "-".to_owned()
        } else {
            doc.aliases
                .iter()
                .map(|a| format!("`{prefix}{a}`"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let desc = match lang {
            Lang::En => doc.desc_en,
            Lang::Id => doc.desc_id,
        };

        let embed = CreateEmbed::new()
            .colour(Colour::from_rgb(88, 101, 242))
            .title(format!("📖 Command: `/{}`", doc.name))
            .description(desc)
            .field("Slash", format!("`/{}`", doc.usage), true)
            .field("Prefix", format!("`{prefix}{}`", doc.usage), true)
            .field("Aliases", aliases_str, true)
            .field("Category", doc.category.title(lang), true)
            .field("Permission", doc.access.label(lang), true);

        ctx.send(CreateReply::default().embed(embed)).await?;
        return Ok(());
    }

    let mut embed = CreateEmbed::new()
        .colour(Colour::from_rgb(88, 101, 242))
        .title(match lang {
            Lang::En => "🎧 24/7 Discord Music Bot — Command Guide",
            Lang::Id => "🎧 Panduan Command — Discord Music Bot 24/7",
        })
        .description(match lang {
            Lang::En => format!(
                "Supports both **Slash (`/`)** and **Prefix (`{prefix}`)** commands.\nUse `/help <command>` for detailed usage and aliases."
            ),
            Lang::Id => format!(
                "Mendukung **Slash (`/`)** maupun **Prefix (`{prefix}`)**.\nKetik `/help <command>` untuk melihat detail cara pakai & alias."
            ),
        });

    for cat in [
        Category::VoicePlayback,
        Category::QueueRadio,
        Category::ServerAdmin,
        Category::BotOwner,
        Category::General,
    ] {
        let lines: Vec<String> = COMMAND_DOCS
            .iter()
            .filter(|d| std::mem::discriminant(&d.category) == std::mem::discriminant(&cat))
            .map(|d| {
                let alias_hint = if d.aliases.is_empty() {
                    String::new()
                } else {
                    format!(" (`{prefix}{}`)", d.aliases.join(&format!("`, `{prefix}")))
                };
                let summary = match lang {
                    Lang::En => d.desc_en,
                    Lang::Id => d.desc_id,
                };
                format!("• `/{}`{} — {summary}", d.name, alias_hint)
            })
            .collect();

        embed = embed.field(cat.title(lang), lines.join("\n"), false);
    }

    let buttons_note = match lang {
        Lang::En => "`⏯` Pause/Resume • `⏭` Skip • `⏹` Stop (stay 24/7) • `🔁` Loop • `🔀` Smart Radio Shuffle\n`Yes / No` Auto-Leave Prompt (ignored 60s = stay 24/7)",
        Lang::Id => "`⏯` Pause/Resume • `⏭` Skip • `⏹` Stop (tetap 24/7) • `🔁` Loop • `🔀` Smart Radio Shuffle\n`Yes / No` Prompt Auto-Leave (diabaikan 60d = stay 24/7)",
    };
    embed = embed
        .field(
            match lang {
                Lang::En => "🎛️ Inline Player Buttons",
                Lang::Id => "🎛️ Tombol Interaktif Player",
            },
            buttons_note,
            false,
        )
        .footer(CreateEmbedFooter::new(format!(
            "Prefix: {prefix} | Docs: /docs/commands.md"
        )));

    ctx.send(CreateReply::default().embed(embed)).await?;
    Ok(())
}

fn find_doc(needle: &str) -> Option<&'static CommandDoc> {
    COMMAND_DOCS.iter().find(|d| {
        d.name.eq_ignore_ascii_case(needle)
            || d.aliases.iter().any(|a| a.eq_ignore_ascii_case(needle))
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn all_registered_commands_have_help_docs() {
        let registered: HashSet<String> =
            crate::commands::all().into_iter().map(|c| c.name).collect();
        let documented: HashSet<String> = COMMAND_DOCS.iter().map(|d| d.name.to_owned()).collect();

        assert_eq!(
            registered, documented,
            "COMMAND_DOCS in help.rs must stay in sync with commands::all()"
        );
    }

    #[test]
    fn find_doc_matches_names_and_aliases() {
        assert_eq!(find_doc("play").map(|d| d.name), Some("play"));
        assert_eq!(find_doc("dc").map(|d| d.name), Some("leave"));
        assert_eq!(find_doc("ap").map(|d| d.name), Some("autoplay"));
        assert!(find_doc("nonexistent").is_none());
    }
}
