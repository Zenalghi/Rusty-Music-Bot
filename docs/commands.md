🌐 **Language:** **English** | [Bahasa Indonesia](./id/commands.md)

# Complete Command Reference — Rusty Music Bot (`rdm-bot`)

This bot uses a **Hybrid Command** framework, so nearly every command works via both:
- **Slash Commands:** `/play ...`
- **Prefix Commands:** `v!play ...` *(default prefix `v!`, configurable via `BOT_PREFIX` in `.env`)*

A concise version of this guide is also built directly into Discord via **`/help`** or **`v!h`** (and **`/help <command>`** for detailed help on any single command).

![Built-in Slash Commands](../assets/slash-builtin.png)

---

## Access Control (RBAC) Summary
1. **DJ Role Members** *(configured via `/role` or `DEFAULT_ALLOWED_ROLE_ID`)*: Can use all **Voice & Playback** and **Queue & Smart Radio** commands. Non-admin members must be in the **same Voice Channel** as the bot to control active playback or click player buttons.
2. **Administrator / Manage Server**: Automatically granted full access (including `/role`, `/lang`, `/announce`) without needing a DJ role.
3. **Bot Owner** *(`BOT_OWNER_ID` in `.env`)*: Full bypass of all checks plus exclusive access to `/bot` maintenance commands.
4. **Everyone**: Can run `/help`.

---

## 1. Voice & Music Playback

| Slash Command | Prefix Aliases | Access | Description & Behavior |
|---|---|---|---|
| `/join` | `v!j`, `v!summon` | DJ Role | Joins your current Voice Channel **without playing music** (24/7 standby) and shows the **Yes / No** auto-leave prompt. |
| `/play <query/url>` | `v!p` | DJ Role | Plays or enqueues a **YouTube** link (video, YT Music, Shorts, Playlist, Live), **Spotify** link (Track, Playlist, Album, Artist, Podcast via YouTube audio), or search query (top #1 result). Resets auto-leave to `No` (24/7) and posts a fresh confirmation prompt when adding tracks. |
| `/playnext <query/url>` | `v!pn`, `v!playtop` | DJ Role | Same as `/play`, but inserts the track/playlist **immediately after the current song**. |
| `/search <query>` | `v!search` | DJ Role | Searches YouTube and shows the **top 5 results** with interactive buttons `1`–`5` so you can pick before playing. |
| `/pause` | `v!pa` | DJ Role *(same VC)* | Pauses the currently playing track. |
| `/resume` | `v!r` | DJ Role *(same VC)* | Resumes a paused track. |
| `/skip` | `v!s` | DJ Role *(same VC)* | Skips the current track and advances to the next queued song (or Smart Radio if enabled). |
| `/stop` | `v!st` | DJ Role *(same VC)* | Stops playback and clears the queue **while staying 24/7 in the Voice Channel** (unless auto-leave was armed with `Yes`). |
| `/leave` | `v!dc`, `v!disconnect` | DJ Role *(same VC)* | Clears the queue, clears restart auto-rejoin state, and disconnects from the Voice Channel immediately. |

![Spotify Album & Playlist Queue Example](../assets/by-spotify-playlist.png)

---

## 2. Queue, Loop, Smart Radio & Audio

| Slash Command | Prefix Aliases | Access | Description & Behavior |
|---|---|---|---|
| `/queue` | `v!q` | DJ Role | Displays the current track, up to 15 upcoming songs, plus **Loop**, **Smart Shuffle**, and **Auto-Leave** status. |
| `/nowplaying` | `v!np` | DJ Role | Shows the active track with a live **playback progress bar** (`01:20 ▬▬▬🔘▬▬▬▬ 03:45`). |
| `/loop [off\|track\|queue]` | `v!l` | DJ Role *(same VC)* | Sets repeat mode: `off`, `track` (repeat current song), or `queue` (repeat full queue). Omit the argument to cycle modes. |
| `/shuffle` | `v!sh` | DJ Role *(same VC)* | Shuffles queued tracks when `>= 2` are queued; if the queue is **empty** while a song plays, fetches and shuffles **10 popular same-genre tracks** via YouTube Music Mix. |
| `/autoplay [on\|off]` | `v!ap`, `v!radio` | DJ Role *(same VC)* | Toggles continuous **Smart Radio Shuffle**. When enabled and the queue empties (with `auto_leave = false`), automatically queues batches of 10 popular/viral same-genre tracks from YouTube Music Mix while avoiding recent history. |
| `/remove <position>` | `v!rm` | DJ Role *(same VC)* | Removes a single track from the queue by its 1-based position. |
| `/clear` | `v!c` | DJ Role *(same VC)* | Clears all upcoming tracks without stopping the current song. |
| `/removedupes` | `v!rd` | DJ Role *(same VC)* | Removes duplicate tracks from the queue, keeping the first occurrence. |
| `/volume <1-150>` | `v!vol` | DJ Role *(same VC)* | Adjusts bot volume (`1`–`150%`). *Disabled by default (`ENABLE_VOLUME=false`) for lowest CPU via Opus passthrough.* |

---

## 3. Server Admin Settings

| Slash Command | Prefix Aliases | Access | Description & Behavior |
|---|---|---|---|
| `/announce <on\|off>` | `v!announce` | Admin / Manage Server | Toggles automatic `Started playing` announcements on track transitions. |
| `/lang <en\|id>` | `v!lang` | Admin / Manage Server | Switches the bot's response language for this server (`en` = English, `id` = Indonesian). |
| `/role` | `v!role` | Admin / Manage Server | Views configured DJ roles. Subcommands: `/role set @Role`, `/role add @Role`, `/role remove @Role`, `/role clear`, `/role list`. |

---

## 4. Bot Owner Maintenance

*(Restricted to the Discord user ID configured in `BOT_OWNER_ID` in `.env`.)*

| Slash Command | Prefix Aliases | Description & Behavior |
|---|---|---|
| `/bot status` | `v!bot status` | Displays online status, guild count, active voice guild count, volume mode, and LRU cache cap. |
| `/bot reload` | `v!bot reload` | Clears cooldown state and re-registers all slash commands globally with Discord. |
| `/bot update_ytdlp` | `v!bot update_ytdlp` | Runs `yt-dlp -U` directly from Discord to update the YouTube extractor without restarting. |
| `/bot shutdown` | `v!bot shutdown` | Gracefully shuts down all Discord shards (auto-restarted if supervised by Docker/`systemd`). |

---

## 5. Help

| Slash Command | Prefix Aliases | Access | Description & Behavior |
|---|---|---|---|
| `/help [command]` | `v!h` | Everyone | Displays the full command overview and button guide, or detailed usage, aliases, and permissions for a specific command (e.g., `/help play`, `/help shuffle`). |

![Integrated Help Embed](../assets/help.png)

---

## 6. Inline Interactive Buttons on `Started playing`

### Row 1 — Player Controls
- **`⏯ Pause` / `▶ Resume`:** Pauses or resumes the active track.
- **`⏭ Skip`:** Skips immediately to the next track.
- **`⏹ Stop`:** Stops playback and clears the queue while staying 24/7 in VC.
- **`🔁 Loop: Off/Track/Queue`:** Cycles repeat mode inline.
- **`🔀 Shuffle: Off/On`:** Toggles **Smart Radio Shuffle** (default `Off`). Turning it `On` while the queue is empty immediately queues 10 same-genre YouTube Music Radio tracks.

### Row 2 — Auto-Leave Prompt (`Yes / No`)
- **`Yes, leave after`:** Bot leaves the Voice Channel automatically once the queue finishes.
- **`No, stay 24/7` *(or ignored for 60 seconds)*:** Bot remains connected 24/7 in the Voice Channel even after the queue finishes.
- *Note: Only the user who invoked `play`/`join`, a server Admin, or the Bot Owner can click `Yes` / `No`.*

| Initial Prompt (`Yes / No` Active) | After Clicking `No, stay 24/7` |
| :---: | :---: |
| ![Initial Auto-Leave Prompt](../assets/Play.png) | ![After Clicking No Stay 24/7](../assets/Play-clicked-noButton.png) |
