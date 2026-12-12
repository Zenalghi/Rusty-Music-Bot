🌐 **Language:** **English** | [Bahasa Indonesia](./id/final-prd.md)

# Final PRD & Technical Architecture — Rusty Music Bot (`rdm-bot`)

> **Status:** Approved & Implemented  
> **Discovery Sources:** Synthesized from [raw-prd.md](./raw-prd.md) and 85 answers in [list-questions.md](./list-questions.md) *(original Indonesian discovery logs)*.

---

## 1. Executive Summary & Goals
Build a lightweight, personal **Rust Discord Music Bot** capable of running **24/7** across **2–5 private Discord servers** with isolated **per-guild** state and configuration, deployable on Windows laptops, Linux servers (`systemd`), and multi-arch **Docker** containers (`amd64` & `arm64`).

### Trade-Off Priorities (Ordered)
1. **24/7 Stability** — Crash resilience, per-guild error isolation, exponential-backoff reconnect, restart auto-rejoin, SQLite WAL crash-safety.
2. **Clean Chat UX** — Hybrid commands (`/play` & `v!play`), bilingual `en` / `id`, Rich Embeds + inline buttons, automatic cleanup of prior `Started playing` messages.
3. **Maintainability & Deployment** — Lean `ponytail`-style modular design (zero duplicate logic, maximum helper reuse), multi-stage Docker, Windows/Linux scripts, GHCR CI/CD, full docs in `/docs`.
4. **Low Resource Footprint** — Target < 50–100 MB idle RAM, < 200 MB streaming; Opus passthrough (software volume disabled by default) and bounded LRU disk cache.

---

## 2. 24/7 Voice Session Behavior (Per-Guild)

### 2.1 24/7 Standby & Idle Handling
- **Default Standby:** When the queue empties and `auto_leave = false`, the bot **remains in the Voice Channel (VC)** even if zero humans are present (true 24/7).
- **Self-Deafen:** Always self-deafens upon joining a VC.
- **Queue Empty Reminder & Idle Ambient/Lofi:**
  - Sends a single reminder when the queue finishes with `auto_leave = false`.
  - If idle for **> 5 minutes** (`IDLE_AMBIENT_DELAY_SECS=300`) and `IDLE_AMBIENT_URL` is configured, quietly starts an ambient/lofi stream without spamming `Started playing` until replaced by a new `/play`.
- **Auto-Reconnect:** Automatic Gateway and Voice reconnection with exponential backoff on transient network drops.

### 2.2 Restart, Kick, Move & VC Conflicts
- **Bot Restart / Reboot:** Active voice state (Guild ID, Channel ID, Text Channel ID, last track & playback position) is stored in SQLite WAL. On boot, the bot **auto-rejoins** the last VC and resumes the interrupted track when possible.
- **Manual Moderator Kick / Disconnect:** Clears that guild's queue, resets `auto_leave = false`, removes its restart-recovery record, and notifies the last text channel.
- **Manual Moderator Drag / Move:** Follows the new VC without interrupting the queue and persists the new standby VC ID in SQLite.
- **Different-VC Conflict:** Whether actively playing or idle-standby in VC A, a `play` or `join` request from VC B is rejected with instructions to join VC A or run `leave` first.

---

## 3. Command Interface, Chat UX & Auto-Leave Prompt

### 3.1 Hybrid Commands & Languages
- **Hybrid:** Supports Slash (`/play`) and Prefix (`v!play`, static prefix via `BOT_PREFIX=v!` in `.env`).
- **Prefix Aliases:** `v!j` (`join`), `v!p` (`play`), `v!pn` (`playnext`), `v!s` (`skip`), `v!q` (`queue`), `v!np` (`nowplaying`), `v!dc` (`leave`), `v!pa` (`pause`), `v!r` (`resume`), `v!st` (`stop`), `v!l` (`loop`), `v!sh` (`shuffle`), `v!ap`/`v!radio` (`autoplay`), `v!rm` (`remove`), `v!c` (`clear`), `v!rd` (`removedupes`), `v!vol` (`volume`), `v!h` (`help`).
- **Bilingual (`en` / `id`):** Defaults to `en`, configurable per server via `/lang <en|id>`.

### 3.2 Message Formatting & Interactive Buttons
- **Not in VC:** Replies with `You are not in a voice channel` (ephemeral for slash, auto-deleted after 12s for prefix).
- **Now Playing (`Started playing`):**
  - Uses a **Rich Embed** (`Started playing [Title](Original URL)`, cover thumbnail, duration, requester) to avoid raw OG preview clutter.
  - Deletes the previous `Started playing` message on track changes (toggleable via `/announce on|off`).
  - Enqueueing while playing replies with `Added to queue [Title](URL)`.
- **Two Button Rows:**
  - **Row 1 (Player Controls):** `⏯ Pause/Resume`, `⏭ Skip`, `⏹ Stop`, `🔁 Loop`, `🔀 Shuffle` (default `Off`; toggles Smart Radio).
  - **Row 2 (Auto-Leave Prompt):** Randomized creative prompt in the active language (`en` / `id`) + **`Yes`** and **`No`** buttons.
- **Auto-Leave Prompt Rules:**
  - Appears when starting playback from idle, on `/join`, and when adding new tracks mid-session (resetting `auto_leave` back to `No` / stay 24/7).
  - **60s Timeout:** Ignored prompts default to `No` (stay 24/7) and disable/clear the auto-leave buttons.
  - **On Click:** Edits the message with the confirmed state and disables/removes the auto-leave buttons.
  - **Button Authorization:** Restricted to the original requester, Server Admins, or Bot Owner (and same VC for non-Admins).

---

## 4. Music Sources, Smart Radio & Audio Engine

### 4.1 YouTube, Spotify & Smart Shuffle
- **YouTube (`yt-dlp`):** Standard videos, `youtu.be`, `music.youtube.com`, Shorts, Playlists, Live Streams.
- **Spotify (Hybrid Resolver):**
  - Uses official **Spotify Web API** (`Client Credentials`) when `SPOTIFY_CLIENT_ID` & `SPOTIFY_CLIENT_SECRET` are set in `.env` (Tracks, Playlists, Albums, Artist Top Tracks, Podcast Episodes).
  - Falls back to public Spotify embed JSON extraction when credentials are omitted.
  - Resolves audio via YouTube Music / Topic / Official Audio searches while displaying original Spotify titles & links.
- **Smart Shuffle Radio:** Uses YouTube Music's `RDAMVM` Mix playlist seeded from the active track to queue 10 popular same-genre tracks (including cross-language matches), excluding a rolling 60-item recent history.
- **Keyword Search & Large Playlists:** `/play <text>` auto-picks #1; `/search <text>` shows 5 interactive picks. Large playlists start track #1 immediately and load remaining tracks up to `MAX_PLAYLIST_TRACKS` (`100`).
- **Resilience & Limits:** Optional `YTDLP_COOKIES_FILE` & `YTDLP_EXTRA_ARGS`, auto-skip on private/unavailable tracks, configurable `MAX_TRACK_DURATION_SECS` (`7200`), and `/removedupes`.

### 4.2 Controls, Bitrate & Cache
- **Audio Engine:** `serenity` (0.12) + `poise` (0.6) + `songbird` (0.6 + DAVE E2EE) + `symphonia` (0.5) + `yt-dlp` + `ffmpeg`, targeting 96–128 kbps Opus.
- **Volume:** Disabled by default (`ENABLE_VOLUME=false`) to preserve zero-decode Opus passthrough.
- **LRU Disk Cache (`./cache/`):** Bounded cache (default `512 MB`) populated asynchronously so looped/replayed tracks avoid re-downloading.

---

## 5. Role-Based Access Control (RBAC) & Security
- **Role Model:** Configured DJ roles per guild (`.env` fallback `DEFAULT_ALLOWED_ROLE_ID` + dynamic `/role set|add|remove|clear|list`).
- **Full Bypass:** `Administrator`, `Manage Server`, and `BOT_OWNER_ID` (`.env`) bypass role & cooldown checks.
- **Owner Maintenance:** `/bot status`, `/bot reload`, `/bot update_ytdlp`, `/bot shutdown`.
- **Same-VC Guard & Cooldown:** Non-admin DJ members must share the bot's VC (`"You must be in the same voice channel as the bot."`), with a 3s per-user cooldown and 4 randomized refusal messages (`en`/`id`).
- **Subprocess Safety:** `yt-dlp` and `ffmpeg` are invoked via argument arrays with no shell interpolation.

---

## 6. Storage, Observability & Deployment
- **Storage:** Embedded **SQLite (`rusqlite` bundled + WAL mode)** at `./data/bot.db`.
- **HTTP Healthcheck:** Lightweight `GET /health` listener on `HEALTH_PORT` (`8080`) returning JSON readiness & active VC count.
- **Logging & Alerts:** `tracing` to `stdout` + daily rotating log files in `./logs/` + optional critical error DM alerts to `BOT_OWNER_ID`.
- **Rich Presence:** Dynamic activity updates (`Listening to <Track>`) and varied 24/7 idle status rotation.
- **Deployment & CI/CD:** Windows (`scripts/start-windows.ps1` & `.bat`), Linux (`deploy/rdm-bot.service`), multi-stage multi-arch `Dockerfile` (`amd64`/`arm64`) + `docker-compose.yml`, and `.github/workflows/ci-docker.yml` (fmt, clippy, test, GHCR image publish).
