<div align="center">

<img src="./assets/ico/waa.png" alt="Logo Rusty Music Bot" width="140" />

# 🎵 Rusty Music Bot — 24/7 Discord Music Bot (Rust)

**Ringan • Stabil 24/7 • YouTube & Spotify Hybrid • Smart Radio Shuffle • Role-Based Access Control**

🌐 **Language:** [English](./README.md) | **Bahasa Indonesia**

[![Rust](https://img.shields.io/badge/Rust-1.81%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Serenity + Poise](https://img.shields.io/badge/Discord-Serenity%200.12%20%2B%20Poise%200.6-5865F2?logo=discord&logoColor=white)](https://github.com/serenity-rs/poise)
[![Songbird + DAVE](https://img.shields.io/badge/Voice-Songbird%200.6%20%2B%20DAVE%20E2EE-1DB954)](https://github.com/serenity-rs/songbird)
[![Docker Multi-Arch](https://img.shields.io/badge/Docker-amd64%20%7C%20arm64-2496ED?logo=docker&logoColor=white)](./Dockerfile)
[![SQLite WAL](https://img.shields.io/badge/Storage-SQLite%20WAL-003B57?logo=sqlite&logoColor=white)](./src/storage.rs)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20%7C%20Apache--2.0-blue)](#lisensi)

[Panduan Setup](./docs/id/setup-guide.md) • [Daftar Command](./docs/id/commands.md) • [Arsitektur & PRD](./docs/id/final-prd.md) • [Lisensi](#lisensi)

</div>

---

## Mengapa Rusty Music Bot?

Sebagian besar bot musik publik otomatis keluar dari *voice channel* saat antrian lagu habis. **Rusty Music Bot** dirancang khusus untuk server pribadi agar **tetap standby di voice channel 24/7 secara default**, dengan konsumsi resource minimal berkat bahasa **Rust**—cukup menyala di laptop Windows, server Linux (`systemd`), maupun container **Docker**.

Saat musik dimulai (atau saat memakai `/join`), bot menampilkan prompt interaktif **Yes / No**:
- Klik **`Yes`** → bot keluar otomatis setelah lagu/antrian selesai.
- Klik **`No`** atau **abaikan (timeout 60 detik)** → bot tetap berada di dalam voice channel **24/7**.

---

## Alur Kerja Utama

```mermaid
flowchart LR
    U["User: /play, v!p, atau /join"] --> R{"Punya DJ Role / Admin?"}
    R -- Tidak --> D["Tolak (Access Denied)"]
    R -- Ya --> V{"User ada di Voice Channel?"}
    V -- Tidak --> NV["Balas: You are not in a voice channel"]
    V -- Ya --> J["Join VC (Self-Deafen + DAVE E2EE)"]
    J --> P["Putar Musik + Rich Embed + 2 Baris Tombol"]
    P --> Q{"Prompt Auto-Leave (60s)"}
    Q -- "Klik [Yes]" --> L["Keluar otomatis saat queue habis"]
    Q -- "Klik [No] / Diabaikan" --> S["Tetap Standby 24/7 di VC"]
    S --> SR{"Smart Shuffle On?"}
    SR -- Ya --> RM["Ambil 10 lagu se-genre via YouTube Music Mix"]
    SR -- Tidak --> ID["Kirim pengingat 1x (+ opsional Ambient > 5 menit)"]
```

---

## Tangkapan Layar (Screenshots)

| Pemutaran & Prompt Auto-Leave 24/7 | Setelah Klik `No, stay 24/7` |
| :---: | :---: |
| ![Pemutaran & Prompt Auto-Leave](./assets/Play.png) | ![Konfirmasi Stay 24/7](./assets/Play-clicked-noButton.png) |

| Pemutaran Album / Playlist Spotify | Command `/help` Terintegrasi |
| :---: | :---: |
| ![Pemutaran Album Spotify](./assets/by-spotify-playlist.png) | ![Tampilan Embed Help](./assets/help.png) |

| Slash Command Bawaan Discord | Startup Windows Native (`rdm-bot.exe`) |
| :---: | :---: |
| ![Menu Slash Command Discord](./assets/slash-builtin.png) | ![Terminal Windows Native](./assets/bat-terminal.png) |

---

## Fitur Utama

### 🔊 24/7 True Standby & Ketahanan Koneksi
- **Tetap di VC 24/7:** Tidak keluar meskipun voice channel kosong dari manusia.
- **DAVE Voice Encryption:** Menggunakan `songbird` 0.6 (`davey`) yang mendukung protokol enkripsi voice wajib Discord.
- **Auto-Rejoin & Resume Pasca Restart:** Menyimpan posisi VC dan lagu terakhir di **SQLite WAL** (`./data/bot.db`) sehingga bot otomatis masuk kembali setelah restart/reboot.
- **Moderator Awareness:** Mengikuti VC baru jika di-*drag/move*, atau membersihkan queue dan melapor ke chat jika di-*kick*.
- **Opsional Auto-Ambient:** Jika `IDLE_AMBIENT_URL` diisi di `.env`, bot otomatis memutar radio ambient/lofi setelah idle > 5 menit.

### 🎶 YouTube, Spotify Hybrid & Smart Radio Shuffle
- **YouTube Lengkap:** Video, `youtu.be`, `music.youtube.com`, Shorts, Live Stream, pencarian `/search` (5 pilihan), serta lazy-loading playlist besar.
- **Spotify Hybrid:** Mendukung Track, Playlist, Album, Artist Top Tracks, dan Podcast Episode—memakai **Spotify Web API** jika kredensial diisi di `.env` dan otomatis *fallback* ke metadata embed publik jika kosong, lalu memutar audionya dari YouTube Music / Official Audio.
- **Smart Shuffle Radio (`🔀 Shuffle` / `/autoplay`):** Memanfaatkan algoritma **YouTube Music Mix (`RDAMVM`)** untuk mencari lagu populer/viral se-genre (termasuk lintas bahasa) secara otomatis tanpa mengulang riwayat lagu terbaru.

### 🎛️ Hybrid UX, Multi-Bahasa & Kontrol Inline
- **Hybrid Commands (`en` / `id`):** Mendukung Slash (`/play`) dan Prefix (`v!play`, `v!p`, `v!j`, `v!s`, `v!q`, `v!np`, `v!dc`, dll.), lengkap dengan `/help` langsung di Discord.
- **Rich Embed & 2 Baris Tombol:**
  - Baris 1: `⏯ Pause/Resume` • `⏭ Skip` • `⏹ Stop` *(tetap stay 24/7)* • `🔁 Loop` • `🔀 Shuffle`
  - Baris 2: `Yes, leave after` • `No, stay 24/7`
- **Channel Tetap Bersih:** Auto-hapus pesan `Started playing` sebelumnya saat berganti lagu (`/announce on|off`), error slash bersifat *ephemeral*, dan error prefix otomatis terhapus setelah 12 detik.

### 🛡️ Role-Based Access Control (RBAC) & Efisiensi
- **Isolasi Per-Server (2–5 Server Pribadi):** Pengaturan DJ Role (`/role`), bahasa (`/lang`), dan pengumuman (`/announce`) tersimpan terpisah per server.
- **Same-VC Guard & Bypass:** User dengan DJ Role wajib berada di VC yang sama untuk kontrol pemutaran; `Administrator`, `Manage Server`, dan `BOT_OWNER_ID` mendapat bypass penuh.
- **Hemat CPU & Bandwidth:** Volume software nonaktif by default (`ENABLE_VOLUME=false`) untuk *Opus passthrough*, plus **bounded LRU disk cache** (default `512 MB` di `./cache/`).
- **Observability Siap VPS:** Endpoint `GET /health`, log terstruktur harian di `./logs/`, alert DM ke Owner saat error kritis, serta GitHub Actions CI + Docker multi-arch GHCR.

---

## Quick Start

### Opsi 1 — Docker Compose via GHCR (Tanpa `git clone` — Direkomendasikan untuk VPS 24/7)

Langsung berjalan di **`amd64`** dan **`arm64`** (Ubuntu 24.04 / 26.04, Debian, dll.) tanpa perlu compile Rust di server:

```bash
# 1. Buat folder lalu unduh docker-compose.yml & .env.example
mkdir -p rusty-music-bot && cd rusty-music-bot
curl -fsSL https://raw.githubusercontent.com/Zenalghi/Rusty-Music-Bot/main/docker-compose.yml -o docker-compose.yml
curl -fsSL https://raw.githubusercontent.com/Zenalghi/Rusty-Music-Bot/main/.env.example -o .env

# 2. Isi DISCORD_TOKEN (+ BOT_OWNER_ID)
nano .env

# 3. Pull image multi-arch dari GHCR lalu jalankan 24/7 di background
docker compose pull
docker compose up -d

# 4. Cek status kesehatan bot
curl http://127.0.0.1:8080/health
```

> **Tips:** Untuk update ke versi terbaru nanti, cukup jalankan `docker compose pull && docker compose up -d`. *(Jika package GHCR masih Private, ubah ke Public di GitHub Packages atau lakukan `docker login ghcr.io` terlebih dahulu.)*

### Opsi 2 — Windows (Native dari Source)

Prasyarat: **Git**, **Rust (`rustup`)**, **`yt-dlp`**, dan **`ffmpeg`** (lihat [docs/id/setup-guide.md](./docs/id/setup-guide.md) untuk perintah install via `winget`).

```powershell
# 1. Clone repository
git clone https://github.com/Zenalghi/Rusty-Music-Bot.git
cd Rusty-Music-Bot

# 2. Salin konfigurasi dan isi DISCORD_TOKEN (+ BOT_OWNER_ID)
Copy-Item .env.example .env
notepad .env

# 3. Build & jalankan (atau klik dua kali scripts\start-windows.bat)
.\scripts\start-windows.ps1
```

### Opsi 3 — Linux (`systemd`) atau Build Docker Lokal

Lihat **[docs/id/setup-guide.md](./docs/id/setup-guide.md)** untuk panduan lengkap instalasi native via [`deploy/rdm-bot.service`](./deploy/rdm-bot.service) atau build Docker lokal dari source (`docker compose up -d --build`).

---

## Ringkasan Command

> 📖 Dokumentasi lengkap semua 23 command, subcommand, parameter, dan izin tersedia di **[docs/id/commands.md](./docs/id/commands.md)** atau dengan mengetik **`/help`** di Discord.

| Kategori | Command Utama | Alias Prefix |
|---|---|---|
| **Voice & Playback** | `/join`, `/play`, `/playnext`, `/search`, `/pause`, `/resume`, `/skip`, `/stop`, `/leave` | `v!j`, `v!p`, `v!pn`, `v!pa`, `v!r`, `v!s`, `v!st`, `v!dc` |
| **Queue & Smart Radio** | `/queue`, `/nowplaying`, `/loop`, `/shuffle`, `/autoplay`, `/remove`, `/clear`, `/removedupes`, `/volume` | `v!q`, `v!np`, `v!l`, `v!sh`, `v!ap`, `v!rm`, `v!c`, `v!rd`, `v!vol` |
| **Admin Server** | `/role <set\|add\|remove\|clear\|list>`, `/lang <en\|id>`, `/announce <on\|off>` | `v!role`, `v!lang`, `v!announce` |
| **Bot Owner** | `/bot <status\|reload\|update_ytdlp\|shutdown>` | `v!bot` |
| **Bantuan** | `/help [command]` | `v!h` |

---

## Struktur Proyek

```text
Rusty-Music-Bot/
├── src/
│   ├── main.rs            # Entrypoint, Poise framework, Songbird init & graceful shutdown
│   ├── config.rs          # Loader konfigurasi .env (dengan redaksi token pada Debug)
│   ├── i18n.rs            # Pesan bilingual (en/id), variasi prompt, progress bar
│   ├── storage.rs         # SQLite WAL persistence (per-guild settings & 24/7 auto-rejoin)
│   ├── rbac.rs            # Validasi DJ Role, Admin/Owner bypass, same-VC & cooldown guard
│   ├── health.rs          # Endpoint GET /health, daily rotating log & Owner DM alert
│   ├── media/
│   │   ├── mod.rs         # MediaResolver & TrackRequest
│   │   ├── parser.rs      # Klasifikasi URL, yt-dlp extractor & YouTube Music Mix radio
│   │   ├── spotify.rs     # Hybrid Spotify API + public embed metadata fallback
│   │   └── cache.rs       # Bounded LRU audio disk cache
│   ├── player/
│   │   ├── mod.rs         # Per-guild player state, 24/7 idle timer & event handlers
│   │   └── ui.rs          # Rich Embeds & 2 baris tombol interaktif
│   └── commands/
│       ├── mod.rs         # Command registry & shared access guard
│       ├── music.rs       # Hybrid playback, queue & Smart Radio commands
│       ├── admin.rs       # Server admin & Bot Owner commands
│       └── help.rs        # Command /help terintegrasi
├── docs/
│   ├── setup-guide.md     # Panduan setup Discord Portal, Spotify & Deployment (EN)
│   ├── commands.md        # Referensi lengkap seluruh command & tombol (EN)
│   ├── final-prd.md       # Spesifikasi & arsitektur final (EN)
│   ├── id/                # Terjemahan Bahasa Indonesia (setup-guide, commands, final-prd)
│   ├── raw-prd.md         # Draft awal PRD
│   └── list-questions.md  # Hasil discovery 85 pertanyaan
├── scripts/               # Script startup Windows (.ps1 / .bat)
├── deploy/                # Unit file systemd Linux
├── .github/workflows/     # CI (fmt, clippy, test) & Docker multi-arch push ke GHCR
├── Dockerfile             # Multi-stage image (amd64 / arm64)
├── docker-compose.yml     # Konfigurasi 24/7 + volume persisten + healthcheck
├── LICENSE-APACHE         # Lisensi Apache 2.0
├── LICENSE-MIT            # Lisensi MIT
└── .env.example           # Template environment variables
```

---

## Dokumentasi Lengkap
- **[Panduan Setup & Deployment](./docs/id/setup-guide.md)** — Mulai dari membuat Bot di Discord Developer Portal (`General Information` → `Installation` → `Bot` → `OAuth2`), setup DJ Role, Spotify API, hingga deploy Docker & VPS.
- **[Daftar Lengkap Command & Fungsinya](./docs/id/commands.md)** — Detail lengkap seluruh command, parameter, alias, dan tombol interaktif.
- **[Final PRD & Technical Architecture](./docs/id/final-prd.md)** — Keputusan arsitektur, alur teknis, dan batasan desain.

---

## Lisensi

Proyek ini berlisensi ganda (*dual-licensed*) — Anda bebas memilih salah satu dari:
- **[Apache License, Version 2.0](./LICENSE-APACHE)**
- **[MIT License](./LICENSE-MIT)**
