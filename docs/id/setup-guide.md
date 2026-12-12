🌐 **Language:** [English](../setup-guide.md) | **Bahasa Indonesia**

# Panduan Setup & Deployment Lengkap — Rusty Music Bot (`rdm-bot`)

Panduan ini disusun langkah demi langkah agar Anda (atau pengguna lain yang melakukan clone repository ini) dapat membuat aplikasi bot di Discord Developer Portal, mengundang bot ke server, mengatur Role DJ, serta menjalankan bot di **Windows**, **Linux (`systemd`)**, atau **Docker**.

---

## 1. Setup Aplikasi di Discord Developer Portal (Berurutan dari Atas ke Bawah)

Buka [Discord Developer Portal](https://discord.com/developers/applications) dan login dengan akun Discord Anda, lalu ikuti menu sidebar kiri secara berurutan agar tidak perlu bolak-balik:

### 1.1 General Information
1. Klik **New Application**, masukkan **Name** (misalnya `Vibe 24/7`), centang persetujuan, lalu klik **Create**.
2. Di halaman **General Information**:
   - **Name:** Isi/sesuaikan nama bot yang ingin tampil di Discord.
   - **Description (Opsional):** Isi deskripsi singkat bot (misalnya `24/7 personal music bot`), atau kosongkan saja.
   - *(Opsional)* Tambahkan App Icon jika mau, lalu klik **Save Changes** jika ada perubahan.

### 1.2 Installation
1. Buka menu **Installation** di sidebar kiri.
2. Pada **Installation Contexts**, pastikan **Guild Install** aktif *(karena bot musik harus masuk ke Voice Channel server)*.
3. Pada **Install Link**, ubah dari `Discord Provided Link` menjadi **`None`**.
   - *Mengapa penting?* Agar pada langkah berikutnya Anda bisa mematikan **Public Bot** tanpa terkena error `Private application cannot have a default authorization link`.
4. Klik **Save Changes**.

### 1.3 Bot
1. Buka menu **Bot** di sidebar kiri.
2. **Token:** Klik **Reset Token** (atau **Copy**) untuk menyalin **Bot Token**, lalu simpan ke file `.env` pada `DISCORD_TOKEN=...`. *(Jangan pernah membagikan atau meng-commit token ini.)*
3. **Authorization Flow:**
   - ❌ **Public Bot:** **Matikan (`OFF`)** agar orang asing tidak bisa mengundang bot pribadi ini ke server mereka. *(Jika teman/admin lain perlu mengundang bot sendiri ke server lain, Anda boleh menyalakannya dengan `Install Link` default, namun untuk pribadi lebih aman `OFF`.)*
   - ❌ **Requires OAuth2 Code Grant:** **Matikan (`OFF`)** — bot ini tidak memakai web callback OAuth2; jika dinyalakan, invite link tidak akan berfungsi.
4. **Privileged Gateway Intents:**
   - ✅ **Message Content Intent:** **Nyalakan (`ON`)** *(wajib agar prefix command seperti `v!play` dapat terbaca oleh bot)*.
   - *(Opsional)* **Server Members Intent:** Boleh dibiarkan mati atau dinyalakan bila ingin memperluas fitur lookup member.
5. Klik **Save Changes**.

---

## 2. Mengundang Bot ke Server Discord (`OAuth2 → URL Generator`)

1. Buka menu **OAuth2 → URL Generator** di sidebar kiri.
2. Pada **SCOPES**, centang:
   - ✅ `bot`
   - ✅ `applications.commands` *(wajib agar slash command `/play` muncul)*
3. Pada **BOT PERMISSIONS**, centang izin berikut:
   - **General:** `View Channels`
   - **Text:** `Send Messages`, `Embed Links`, `Read Message History`, `Manage Messages` *(untuk auto-hapus pesan `Started playing` sebelumnya)*
   - **Voice:** `Connect`, `Speak`, `Use Voice Activity`
4. Copy **Generated URL** di bagian paling bawah, buka di browser, lalu pilih server Discord pribadi Anda dan klik **Authorize**.

---

## 3. Mendapatkan Bot Owner ID & Role ID

1. Di aplikasi Discord Anda, buka **User Settings → Advanced**, lalu aktifkan **Developer Mode**.
2. **Bot Owner ID:** Klik kanan profil Discord Anda sendiri → **Copy User ID** → masukkan ke `.env` pada `BOT_OWNER_ID=...`.
3. **DJ Role ID (opsional via `.env` atau langsung lewat command):**
   - **Permission Role DJ di Discord:** Role DJ **tidak memerlukan permission khusus apa pun** di *Server Settings → Roles* (cukup biarkan default/kosong—pengecekan dilakukan langsung berdasarkan Role ID oleh bot, bukan dari permission Discord). Member cukup punya izin dasar dari `@everyone` untuk masuk Voice Channel (`Connect`) dan kirim pesan/command (`Send Messages` & `Use Application Commands`).
   - Cara 1 (via command): Masuk ke server, lalu ketik `/role set @NamaRole` (bisa langsung oleh Administrator server atau Bot Owner).
   - Cara 2 (via `.env`): Klik kanan Role di **Server Settings → Roles** → **Copy Role ID** → masukkan ke `DEFAULT_ALLOWED_ROLE_ID=...`.

---

## 4. (Opsional) Konfigurasi Spotify Developer API

Bot ini memakai mode **Hybrid** untuk Spotify:
- **Tanpa API Key:** Bot tetap bisa memutar track dan playlist Spotify melalui ekstraksi metadata embed publik.
- **Dengan Spotify API (Direkomendasikan untuk playlist besar >100 lagu):**
  1. Buka [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) → **Create app**.
  2. Isi nama & redirect URI apa saja (misal `http://localhost:8888/callback`), centang **Web API**.
  3. Masuk ke **Settings** aplikasi, salin **Client ID** dan **Client Secret** ke `.env`:
     ```env
     SPOTIFY_CLIENT_ID=...
     SPOTIFY_CLIENT_SECRET=...
     ```

---

## 5. Menjalankan di Windows (Native)

### Prasyarat
- **Git**, **Rust (`rustup` / `cargo`)**, **FFmpeg**, dan **`yt-dlp`** sudah terpasang di `PATH`.
- Jika belum terpasang, instal cepat via `winget`:
  ```powershell
  winget install Git.Git Rustlang.Rustup yt-dlp.yt-dlp Gyan.FFmpeg
  ```

### Clone, Konfigurasi & Jalankan
```powershell
# 1. Clone repository
git clone https://github.com/Zenalghi/Rusty-Music-Bot.git
cd Rusty-Music-Bot

# 2. Salin .env.example menjadi .env dan isi DISCORD_TOKEN (+ BOT_OWNER_ID)
Copy-Item .env.example .env
notepad .env

# 3. Build & jalankan (atau klik dua kali scripts\start-windows.bat)
.\scripts\start-windows.ps1
```

Contoh output terminal saat bot berhasil terhubung ke Discord Gateway dan `/health`:

![Output Terminal Windows Native](../../assets/bat-terminal.png)

---

## 6. Menjalankan di Docker (Lokal atau VPS Linux)

Cocok untuk menyala **24/7** dengan `restart: unless-stopped`, memory limit `256m`, dan healthcheck otomatis. Berjalan di Ubuntu 24.04 / 26.04 (`amd64` dan `arm64`).

### Cara A — Docker Compose via GHCR (Direkomendasikan, Tanpa `git clone`)
```bash
mkdir -p rusty-music-bot && cd rusty-music-bot
curl -fsSL https://raw.githubusercontent.com/Zenalghi/Rusty-Music-Bot/main/docker-compose.yml -o docker-compose.yml
curl -fsSL https://raw.githubusercontent.com/Zenalghi/Rusty-Music-Bot/main/.env.example -o .env

nano .env   # Isi DISCORD_TOKEN (+ BOT_OWNER_ID)

docker compose pull
docker compose up -d
```
*(Jika package GHCR masih Private, ubah visibilitasnya menjadi Public di GitHub Packages atau lakukan `docker login ghcr.io` dulu.)*

### Cara B — Build Lokal dari Source (`git clone`)
```bash
git clone https://github.com/Zenalghi/Rusty-Music-Bot.git
cd Rusty-Music-Bot

cp .env.example .env
nano .env   # Isi DISCORD_TOKEN (+ BOT_OWNER_ID)

docker compose up -d --build
```

Cek log, status kesehatan, dan cara update:
```bash
docker compose logs -f
curl http://127.0.0.1:8080/health

# Update ke image GHCR terbaru kapan saja:
docker compose pull && docker compose up -d
```

---

## 7. Menjalankan di Linux Server Native (`systemd`)

1. Instal dependency build & runtime di Ubuntu 24.04 / 26.04 / Debian:
   ```bash
   sudo apt update && sudo apt install -y git cmake pkg-config libopus-dev ffmpeg libopus0 python3 curl
   sudo curl -fSL https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux -o /usr/local/bin/yt-dlp
   sudo chmod a+rx /usr/local/bin/yt-dlp
   ```
2. Clone dan build binary release (memerlukan Rust `rustup`):
   ```bash
   git clone https://github.com/Zenalghi/Rusty-Music-Bot.git
   cd Rusty-Music-Bot
   cargo build --release
   ```
3. Siapkan direktori `/opt/rdm-bot`, salin binary `target/release/rdm-bot` dan file `.env` ke sana, lalu aktifkan service:
   ```bash
   sudo mkdir -p /opt/rdm-bot
   sudo cp target/release/rdm-bot /opt/rdm-bot/
   sudo cp .env.example /opt/rdm-bot/.env
   sudo nano /opt/rdm-bot/.env   # Isi DISCORD_TOKEN

   sudo useradd -r -s /bin/false rdmbot
   sudo chown -R rdmbot:rdmbot /opt/rdm-bot
   sudo cp deploy/rdm-bot.service /etc/systemd/system/rdm-bot.service
   sudo systemctl daemon-reload
   sudo systemctl enable --now rdm-bot
   sudo systemctl status rdm-bot
   ```

---

## 8. Troubleshooting Umum

| Masalah | Penyebab & Solusi |
|---|---|
| `v!play` tidak merespons, padahal `/play` jalan | **Message Content Intent** belum diaktifkan di Discord Developer Portal → menu **Bot**. |
| Slash command `/play` belum muncul | Pastikan link invite menyertakan scope `applications.commands`. Tunggu beberapa menit atau jalankan `v!bot reload`. |
| Error YouTube *"Sign in to confirm you're not a bot"* di VPS | Export cookies YouTube (dari browser mode Incognito yang login akun dummy) ke `cookies.txt`, mount ke container, dan isi `YTDLP_COOKIES_FILE=/app/cookies.txt` di `.env`. |
| Pemutaran YouTube tiba-tiba gagal setelah beberapa bulan | Extractor YouTube berubah. Jalankan `/bot update_ytdlp` (khusus Bot Owner) atau `yt-dlp -U`. |
| Error `CMake Error: Could not create named generator Visual Studio 18 2026` atau `CMake < 3.5` saat compile di Windows | Jalankan lewat `scripts\start-windows.ps1`, atau set `$env:CMAKE_GENERATOR="NMake Makefiles"` dan `$env:CMAKE_POLICY_VERSION_MINIMUM="3.5"` di Developer Command Prompt (`vcvars64.bat`), lalu gunakan `--release`. |
| Suara putus-putus atau tidak terdengar di VC | Pastikan bot punya permission `Connect` + `Speak`, dan firewall VPS mengizinkan trafik UDP keluar untuk Discord Voice. |
