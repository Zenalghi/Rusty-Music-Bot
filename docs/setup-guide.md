🌐 **Language:** **English** | [Bahasa Indonesia](./id/setup-guide.md)

# Complete Setup & Deployment Guide — Rusty Music Bot (`rdm-bot`)

This step-by-step guide walks you through creating the Discord bot application in the Discord Developer Portal, inviting it to your server, configuring DJ roles, and running the bot 24/7 on **Windows**, **Linux (`systemd`)**, or **Docker**.

---

## 1. Discord Developer Portal Setup (Top-to-Bottom Order)

Open the [Discord Developer Portal](https://discord.com/developers/applications) and sign in, then follow the left sidebar items from top to bottom so you don't have to jump back and forth:

### 1.1 General Information
1. Click **New Application**, enter a **Name** (e.g., `Rusty Music Bot`), accept the terms, and click **Create**.
2. Under **General Information**:
   - **Name:** Customize your bot's display name.
   - **Description (Optional):** Add a short description (e.g., `24/7 personal music bot`), or leave blank.
   - *(Optional)* Upload an App Icon, then click **Save Changes** if modified.

### 1.2 Installation
1. Open **Installation** in the left sidebar.
2. Under **Installation Contexts**, keep **Guild Install** enabled *(music bots must join server voice channels)*.
3. Under **Install Link**, change `Discord Provided Link` to **`None`**.
   - *Why?* Discord requires **Install Link** to be `None` before you can disable **Public Bot** in the next step; otherwise saving fails with `Private application cannot have a default authorization link`.
4. Click **Save Changes**.

### 1.3 Bot
1. Open **Bot** in the left sidebar.
2. **Token:** Click **Reset Token** (or **Copy**) to copy your **Bot Token**, and paste it into `.env` as `DISCORD_TOKEN=...`. *(Never share or commit this token.)*
3. **Authorization Flow:**
   - ❌ **Public Bot:** Turn **OFF** so strangers cannot invite your personal bot to their servers. *(Only enable this if other admins need to invite it independently.)*
   - ❌ **Requires OAuth2 Code Grant:** Keep **OFF** — this bot does not use a web OAuth2 callback; enabling it breaks standard invite links.
4. **Privileged Gateway Intents:**
   - ✅ **Message Content Intent:** Turn **ON** *(required for prefix commands like `v!play`)*.
   - *(Optional)* **Server Members Intent:** Leave off or enable if you later extend member lookup features.
5. Click **Save Changes**.

---

## 2. Inviting the Bot to Your Server (`OAuth2 → URL Generator`)

1. Open **OAuth2 → URL Generator** in the left sidebar.
2. Under **SCOPES**, select:
   - ✅ `bot`
   - ✅ `applications.commands` *(required for slash commands like `/play`)*
3. Under **BOT PERMISSIONS**, select:
   - **General:** `View Channels`
   - **Text:** `Send Messages`, `Embed Links`, `Read Message History`, `Manage Messages` *(used to auto-delete previous `Started playing` announcements)*
   - **Voice:** `Connect`, `Speak`, `Use Voice Activity`
4. Copy the **Generated URL** at the bottom, open it in your browser, select your private Discord server, and click **Authorize**.

---

## 3. Finding Your Bot Owner ID & DJ Role ID

1. In Discord, open **User Settings → Advanced** and enable **Developer Mode**.
2. **Bot Owner ID:** Right-click your own Discord profile → **Copy User ID** → paste into `.env` as `BOT_OWNER_ID=...`.
3. **DJ Role ID (optional via `.env` or set directly in Discord):**
   - **Discord Permissions for the DJ Role:** The DJ role **does not require any special Discord permissions** under *Server Settings → Roles* (you may leave all permission toggles default/off—the bot checks the Role ID directly in code). Members only need standard `@everyone` permissions to enter voice channels (`Connect`) and send messages/commands (`Send Messages` & `Use Application Commands`).
   - Option 1 (via command): Inside your server, run `/role set @RoleName` (available to Server Admins and Bot Owner).
   - Option 2 (via `.env`): Right-click the role under **Server Settings → Roles** → **Copy Role ID** → set `DEFAULT_ALLOWED_ROLE_ID=...`.

---

## 4. (Optional) Spotify Developer API Setup

The bot uses a **Hybrid** Spotify resolver:
- **Without API Keys:** Single tracks and playlists still work via public Spotify embed metadata extraction.
- **With Spotify API (Recommended for large playlists > 100 tracks):**
  1. Open the [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) → **Create app**.
  2. Enter any app name and redirect URI (e.g. `http://localhost:8888/callback`), and check **Web API**.
  3. Open **Settings**, copy **Client ID** and **Client Secret**, and add them to `.env`:
     ```env
     SPOTIFY_CLIENT_ID=...
     SPOTIFY_CLIENT_SECRET=...
     ```

---

## 5. Running on Windows (Native)

### Prerequisites
- **Git**, **Rust (`rustup` / `cargo`)**, **FFmpeg**, and **`yt-dlp`** available on your `PATH`.
- Install them quickly via `winget`:
  ```powershell
  winget install Git.Git Rustlang.Rustup yt-dlp.yt-dlp Gyan.FFmpeg
  ```

### Clone, Configure & Start
```powershell
# 1. Clone the repository
git clone https://github.com/Zenalghi/Rusty-Music-Bot.git
cd Rusty-Music-Bot

# 2. Copy .env.example to .env and fill in DISCORD_TOKEN (+ BOT_OWNER_ID)
Copy-Item .env.example .env
notepad .env

# 3. Build & start (or double-click scripts\start-windows.bat)
.\scripts\start-windows.ps1
```

Expected output once connected to Discord Gateway and `/health`:

![Windows Terminal Startup Output](../assets/bat-terminal.png)

---

## 6. Running with Docker (Local or Linux VPS)

Ideal for **24/7** operation with `restart: unless-stopped`, a `256m` memory cap, and built-in healthchecks. Works on Ubuntu 24.04 / 26.04 (`amd64` and `arm64`).

### Option A — Docker Compose via GHCR (Recommended, No `git clone`)
```bash
mkdir -p rusty-music-bot && cd rusty-music-bot
curl -fsSL https://raw.githubusercontent.com/Zenalghi/Rusty-Music-Bot/main/docker-compose.yml -o docker-compose.yml
curl -fsSL https://raw.githubusercontent.com/Zenalghi/Rusty-Music-Bot/main/.env.example -o .env

nano .env   # Fill in DISCORD_TOKEN (+ BOT_OWNER_ID)

docker compose pull
docker compose up -d
```
*(If the GHCR package is still Private, set its visibility to Public in GitHub Packages or run `docker login ghcr.io` first.)*

### Option B — Build Locally from Source (`git clone`)
```bash
git clone https://github.com/Zenalghi/Rusty-Music-Bot.git
cd Rusty-Music-Bot

cp .env.example .env
nano .env   # Fill in DISCORD_TOKEN (+ BOT_OWNER_ID)

docker compose up -d --build
```

Check logs, health status, and update later:
```bash
docker compose logs -f
curl http://127.0.0.1:8080/health

# Update to latest GHCR image anytime:
docker compose pull && docker compose up -d
```

---

## 7. Running Natively on Linux (`systemd`)

1. Install build & runtime dependencies on Ubuntu 24.04 / 26.04 / Debian:
   ```bash
   sudo apt update && sudo apt install -y git cmake pkg-config libopus-dev ffmpeg libopus0 python3 curl
   sudo curl -fSL https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux -o /usr/local/bin/yt-dlp
   sudo chmod a+rx /usr/local/bin/yt-dlp
   ```
2. Clone and build the release binary (requires Rust `rustup`):
   ```bash
   git clone https://github.com/Zenalghi/Rusty-Music-Bot.git
   cd Rusty-Music-Bot
   cargo build --release
   ```
3. Prepare `/opt/rdm-bot`, copy `target/release/rdm-bot` and `.env` there, and enable the service:
   ```bash
   sudo mkdir -p /opt/rdm-bot
   sudo cp target/release/rdm-bot /opt/rdm-bot/
   sudo cp .env.example /opt/rdm-bot/.env
   sudo nano /opt/rdm-bot/.env   # Fill in DISCORD_TOKEN

   sudo useradd -r -s /bin/false rdmbot
   sudo chown -R rdmbot:rdmbot /opt/rdm-bot
   sudo cp deploy/rdm-bot.service /etc/systemd/system/rdm-bot.service
   sudo systemctl daemon-reload
   sudo systemctl enable --now rdm-bot
   sudo systemctl status rdm-bot
   ```

---

## 8. Troubleshooting

| Issue | Cause & Solution |
|---|---|
| `v!play` does not respond while `/play` works | **Message Content Intent** is not enabled under Developer Portal → **Bot**. |
| Slash commands like `/play` don't appear | Ensure `applications.commands` was checked in the OAuth2 invite URL. Wait a few minutes or run `v!bot reload`. |
| YouTube *"Sign in to confirm you're not a bot"* error on a VPS | Export YouTube cookies (from a clean incognito session) to `cookies.txt`, mount it into the container, and set `YTDLP_COOKIES_FILE=/app/cookies.txt` in `.env`. |
| YouTube playback breaks after a few months | YouTube changed its extractor. Run `/bot update_ytdlp` (Bot Owner) or `yt-dlp -U`. |
| `CMake Error: Could not create named generator Visual Studio 18 2026` or `CMake < 3.5` on Windows | Run via `scripts\start-windows.ps1`, or set `$env:CMAKE_GENERATOR="NMake Makefiles"` and `$env:CMAKE_POLICY_VERSION_MINIMUM="3.5"` in a VS Developer Prompt (`vcvars64.bat`) with `--release`. |
| Choppy or silent audio in VC | Verify the bot has `Connect` + `Speak` permissions and outbound UDP traffic for Discord Voice is allowed on your firewall. |
