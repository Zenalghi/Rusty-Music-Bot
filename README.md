<div align="center">

<img src="./assets/ico/waa.png" alt="Rusty Music Bot Logo" width="140" />

# 🎵 Rusty Music Bot — 24/7 Discord Music Bot

**Lightweight • True 24/7 Standby • YouTube & Spotify Hybrid • Smart Radio Shuffle • Role-Based Access Control**

🌐 **Language:** **English** | [Bahasa Indonesia](./README.id.md)

[![Rust](https://img.shields.io/badge/Rust-1.81%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Serenity + Poise](https://img.shields.io/badge/Discord-Serenity%200.12%20%2B%20Poise%200.6-5865F2?logo=discord&logoColor=white)](https://github.com/serenity-rs/poise)
[![Songbird + DAVE](https://img.shields.io/badge/Voice-Songbird%200.6%20%2B%20DAVE%20E2EE-1DB954)](https://github.com/serenity-rs/songbird)
[![Docker Multi-Arch](https://img.shields.io/badge/Docker-amd64%20%7C%20arm64-2496ED?logo=docker&logoColor=white)](./Dockerfile)
[![SQLite WAL](https://img.shields.io/badge/Storage-SQLite%20WAL-003B57?logo=sqlite&logoColor=white)](./src/storage.rs)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20%7C%20Apache--2.0-blue)](#license)

[Setup Guide](./docs/setup-guide.md) • [Command Reference](./docs/commands.md) • [Architecture & PRD](./docs/final-prd.md) • [License](#license)

</div>

---

## Why Rusty Music Bot?

Most public Discord music bots automatically leave the voice channel as soon as the queue ends. **Rusty Music Bot** is built for private servers to **stay connected 24/7 in your voice channel by default**, with minimal CPU and memory overhead in **Rust**—running smoothly on a Windows laptop, a Linux server (`systemd`), or **Docker**.

Whenever music starts (or when calling `/join`), the bot displays an interactive **Yes / No** prompt:
- Click **`Yes`** → the bot automatically leaves after the current track or queue ends.
- Click **`No`** or **ignore it (60s timeout)** → the bot remains in the voice channel **24/7**.

---

## Core Flow

```mermaid
flowchart LR
    U["User: /play, v!p, or /join"] --> R{"Has DJ Role / Admin?"}
    R -- No --> D["Reject (Access Denied)"]
    R -- Yes --> V{"User in a Voice Channel?"}
    V -- No --> NV["Reply: You are not in a voice channel"]
    V -- Yes --> J["Join VC (Self-Deafen + DAVE E2EE)"]
    J --> P["Play Music + Rich Embed + 2 Button Rows"]
    P --> Q{"Auto-Leave Prompt (60s)"}
    Q -- "Click [Yes]" --> L["Leave automatically when queue finishes"]
    Q -- "Click [No] / Ignored" --> S["Stay 24/7 in Voice Channel"]
    S --> SR{"Smart Shuffle On?"}
    SR -- Yes --> RM["Fetch 10 same-genre tracks via YouTube Music Mix"]
    SR -- No --> ID["Send 1x reminder (+ optional Ambient > 5 min idle)"]
```

---

## Screenshots

| Playback & 24/7 Auto-Leave Prompt | After Clicking `No, stay 24/7` |
| :---: | :---: |
| ![Playback & Auto-Leave Prompt](./assets/Play.png) | ![24/7 Confirmed After Clicking No](./assets/Play-clicked-noButton.png) |

| Spotify Album / Playlist Playback | Integrated `/help` Command |
| :---: | :---: |
| ![Spotify Album Playback](./assets/by-spotify-playlist.png) | ![Integrated Help Embed](./assets/help.png) |

| Built-in Discord Slash Commands | Windows Native Startup (`rdm-bot.exe`) |
| :---: | :---: |
| ![Built-in Slash Commands](./assets/slash-builtin.png) | ![Windows Terminal Startup](./assets/bat-terminal.png) |

---

## Key Features

### 🔊 24/7 True Standby & Resilience
- **Always-On Presence:** Stays in the voice channel 24/7 even when no human listeners remain.
- **DAVE Voice Encryption:** Built on `songbird` 0.6 (`davey`) for Discord's mandatory end-to-end encrypted voice protocol.
- **Auto-Rejoin & Resume After Restart:** Persists the active voice channel and last track in **SQLite WAL** (`./data/bot.db`) to rejoin automatically on startup.
- **Moderator-Aware:** Follows when dragged/moved to another VC, or clears the queue and notifies chat when manually kicked.
- **Optional Idle Ambient:** If `IDLE_AMBIENT_URL` is set in `.env`, quietly starts an ambient/lofi stream after > 5 minutes of idle time.

### 🎶 YouTube, Spotify Hybrid & Smart Radio Shuffle
- **Full YouTube Support:** Standard videos, `youtu.be`, `music.youtube.com`, Shorts, Live Streams, interactive `/search` (top 5 results), and lazy-loaded large playlists.
- **Hybrid Spotify Resolver:** Supports Tracks, Playlists, Albums, Artist Top Tracks, and Podcast Episodes—uses the **Spotify Web API** when credentials are set in `.env`, falling back to public embed metadata extraction when unconfigured, and streams matched audio from YouTube Music / Official Audio.
- **Smart Shuffle Radio (`🔀 Shuffle` / `/autoplay`):** Powered by **YouTube Music Mix (`RDAMVM`)** to queue popular/viral same-genre tracks (including cross-language matches) automatically while avoiding recent history repeats.

### 🎛️ Hybrid UX, Bilingual & Inline Controls
- **Hybrid Commands (`en` / `id`):** Full support for Slash (`/play`) and Prefix (`v!play`, `v!p`, `v!j`, `v!s`, `v!q`, `v!np`, `v!dc`, etc.), plus an integrated `/help` command.
- **Rich Embed & Two Button Rows:**
  - Row 1: `⏯ Pause/Resume` • `⏭ Skip` • `⏹ Stop` *(stays 24/7)* • `🔁 Loop` • `🔀 Shuffle`
  - Row 2: `Yes, leave after` • `No, stay 24/7`
- **Clean Channels:** Automatically deletes previous `Started playing` messages on track transitions (`/announce on|off`), uses ephemeral replies for slash errors, and auto-deletes prefix errors after 12 seconds.

### 🛡️ Role-Based Access Control (RBAC) & Efficiency
- **Per-Guild Isolation (2–5 Private Servers):** DJ roles (`/role`), language (`/lang`), and announcements (`/announce`) are stored independently per guild.
- **Same-VC Guard & Bypass:** DJ role members must be in the same voice channel as the bot to control playback; `Administrator`, `Manage Server`, and `BOT_OWNER_ID` bypass all restrictions.
- **Low CPU & Bandwidth:** Software volume is disabled by default (`ENABLE_VOLUME=false`) for zero-decode Opus passthrough, paired with a **bounded LRU disk cache** (default `512 MB` in `./cache/`).
- **Production-Ready Observability:** Lightweight `GET /health` endpoint, daily rotating logs in `./logs/`, Owner DM critical alerts, and GitHub Actions CI + multi-arch GHCR Docker builds.

---

## Quick Start

### Option 1 — Docker Compose via GHCR (No `git clone` Needed — Recommended for 24/7 VPS)

Works out of the box on **`amd64`** and **`arm64`** (Ubuntu 24.04 / 26.04, Debian, etc.) with zero Rust compilation on your server:

```bash
# 1. Create a folder and download docker-compose.yml + .env.example
mkdir -p rusty-music-bot && cd rusty-music-bot
curl -fsSL https://raw.githubusercontent.com/Zenalghi/Rusty-Music-Bot/main/docker-compose.yml -o docker-compose.yml
curl -fsSL https://raw.githubusercontent.com/Zenalghi/Rusty-Music-Bot/main/.env.example -o .env

# 2. Fill in DISCORD_TOKEN (+ BOT_OWNER_ID)
nano .env

# 3. Pull the pre-built multi-arch image and start 24/7 in the background
docker compose pull
docker compose up -d

# 4. Verify the health endpoint
curl http://127.0.0.1:8080/health
```

> **Tip:** To update to the latest release later, simply run `docker compose pull && docker compose up -d`. *(If the GHCR package is still Private, set it to Public in GitHub Packages or run `docker login ghcr.io` first.)*

### Option 2 — Windows (Native from Source)

Prerequisites: **Git**, **Rust (`rustup`)**, **`yt-dlp`**, and **`ffmpeg`** (see [docs/setup-guide.md](./docs/setup-guide.md) for `winget` install commands).

```powershell
# 1. Clone the repository
git clone https://github.com/Zenalghi/Rusty-Music-Bot.git
cd Rusty-Music-Bot

# 2. Create .env and fill in DISCORD_TOKEN (+ BOT_OWNER_ID)
Copy-Item .env.example .env
notepad .env

# 3. Build & start (or double-click scripts\start-windows.bat)
.\scripts\start-windows.ps1
```

### Option 3 — Linux (`systemd`) or Local Docker Build

See **[docs/setup-guide.md](./docs/setup-guide.md)** for full instructions on running natively via [`deploy/rdm-bot.service`](./deploy/rdm-bot.service) or building locally from source (`docker compose up -d --build`).

---

## Command Summary

> 📖 Full documentation for all 23 commands, subcommands, parameters, and permissions is available in **[docs/commands.md](./docs/commands.md)** or by typing **`/help`** in Discord.

| Category | Commands | Prefix Aliases |
|---|---|---|
| **Voice & Playback** | `/join`, `/play`, `/playnext`, `/search`, `/pause`, `/resume`, `/skip`, `/stop`, `/leave` | `v!j`, `v!p`, `v!pn`, `v!pa`, `v!r`, `v!s`, `v!st`, `v!dc` |
| **Queue & Smart Radio** | `/queue`, `/nowplaying`, `/loop`, `/shuffle`, `/autoplay`, `/remove`, `/clear`, `/removedupes`, `/volume` | `v!q`, `v!np`, `v!l`, `v!sh`, `v!ap`, `v!rm`, `v!c`, `v!rd`, `v!vol` |
| **Server Admin** | `/role <set\|add\|remove\|clear\|list>`, `/lang <en\|id>`, `/announce <on\|off>` | `v!role`, `v!lang`, `v!announce` |
| **Bot Owner** | `/bot <status\|reload\|update_ytdlp\|shutdown>` | `v!bot` |
| **Help** | `/help [command]` | `v!h` |

---

## Project Structure

```text
rusty-music-bot/
├── src/
│   ├── main.rs            # Entrypoint, Poise framework, Songbird init & graceful shutdown
│   ├── config.rs          # .env configuration loader (redacts secrets in Debug output)
│   ├── i18n.rs            # Bilingual strings (en/id), randomized prompts & progress bar
│   ├── storage.rs         # SQLite WAL persistence (per-guild settings & 24/7 auto-rejoin)
│   ├── rbac.rs            # DJ role checks, Admin/Owner bypass, same-VC & cooldown guards
│   ├── health.rs          # GET /health HTTP server, daily rotating logs & Owner DM alerts
│   ├── media/
│   │   ├── mod.rs         # MediaResolver & TrackRequest
│   │   ├── parser.rs      # URL classifier, yt-dlp extractor & YouTube Music Mix radio
│   │   ├── spotify.rs     # Hybrid Spotify Web API + public embed metadata fallback
│   │   └── cache.rs       # Bounded LRU audio disk cache
│   ├── player/
│   │   ├── mod.rs         # Per-guild player state, 24/7 idle timer & voice event handlers
│   │   └── ui.rs          # Rich Embeds & two-row interactive buttons
│   └── commands/
│       ├── mod.rs         # Command registry & shared access guard
│       ├── music.rs       # Hybrid playback, queue & Smart Radio commands
│       ├── admin.rs       # Server admin & Bot Owner commands
│       └── help.rs        # Integrated /help command
├── docs/
│   ├── setup-guide.md     # Step-by-step Discord Portal, Spotify & Deployment guide (EN)
│   ├── commands.md        # Complete command & button reference (EN)
│   ├── final-prd.md       # Final specification & technical architecture (EN)
│   ├── id/                # Bahasa Indonesia translations (setup-guide, commands, final-prd)
│   ├── raw-prd.md         # Initial discovery PRD (ID)
│   └── list-questions.md  # Discovery questionnaire (ID)
├── scripts/               # Windows startup scripts (.ps1 / .bat)
├── deploy/                # Linux systemd unit file
├── .github/workflows/     # CI (fmt, clippy, test) & multi-arch Docker push to GHCR
├── Dockerfile             # Multi-stage image (amd64 / arm64)
├── docker-compose.yml     # 24/7 setup with persistent volumes & healthcheck
├── LICENSE-APACHE         # Apache License 2.0
├── LICENSE-MIT            # MIT License
└── .env.example           # Environment variables template
```

---

## Documentation
- **[Setup & Deployment Guide](./docs/setup-guide.md)** — Discord Developer Portal walkthrough (`General Information` → `Installation` → `Bot` → `OAuth2`), DJ Role permissions, Spotify API, Docker, and VPS setup.
- **[Command Reference](./docs/commands.md)** — Complete list of commands, parameters, aliases, permissions, and inline buttons.
- **[Final PRD & Technical Architecture](./docs/final-prd.md)** — Architecture decisions, voice state lifecycle, and design constraints.

---

## License

This project is dual-licensed under either of the following, at your option:
- **[Apache License, Version 2.0](./LICENSE-APACHE)**
- **[MIT License](./LICENSE-MIT)**
