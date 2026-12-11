# Discord Music Bot 24/7 (Rust)

Bot musik Discord pribadi berbasis **Rust** (`serenity` + `poise` + `songbird`) yang ringan dan dirancang untuk menyala **24/7** di Windows, Linux (`systemd`), maupun **Docker** (`amd64` / `arm64`).

Berbeda dengan bot musik publik yang otomatis keluar saat antrian kosong, bot ini **tetap standby di voice channel 24/7 secara default** dan menampilkan tombol interaktif **Yes / No** agar pengguna dapat memilih apakah bot harus keluar setelah lagu/playlist selesai.

---

## Fitur Utama
- **24/7 True Standby & Auto-Rejoin:** Tetap di voice channel meski kosong, otomatis *self-deafen*, *auto-reconnect* saat jaringan terputus, dan *auto-rejoin* + resume lagu pasca restart melalui SQLite WAL.
- **Hybrid Commands (`en` / `id`):** Mendukung `/play` dan prefix `v!play` beserta alias (`v!p`, `v!pn`, `v!s`, `v!q`, `v!np`, `v!dc`, `v!l`, `v!sh`, `v!rd`, dll).
- **YouTube & Spotify Hybrid:** Mendukung link & playlist YouTube, pencarian kata kunci (`/play` & `/search`), serta link Spotify (Track, Playlist, Album, Artist, Podcast) melalui Spotify API atau embed fallback dengan audio dari YouTube Music/Official Audio.
- **Prompt Auto-Leave Interaktif & Kontrol Inline:** Rich Embed `Started playing [Nama](Link)` dengan 2 baris tombol (`⏯`, `⏭`, `⏹`, `🔁` dan `Yes` / `No` auto-leave timeout 60 detik).
- **Role-Based Access Control (RBAC):** Pembatasan akses per server (`/role set|add|remove|list`), same-VC guard, cooldown 3 detik, admin bypass, dan command khusus Bot Owner (`/bot status|reload|update_ytdlp|shutdown`).
- **Hemat Resource & Operasional Siap Pakai:** Opus passthrough (volume software nonaktif by default), bounded LRU disk cache (`512 MB`), HTTP `GET /health`, daily rotating log, dan CI/CD multi-arch GHCR.

---

## Quick Start

```powershell
# 1. Salin template konfigurasi dan isi DISCORD_TOKEN
Copy-Item .env.example .env

# 2. Jalankan langsung di Windows (memerlukan rustc/cargo, yt-dlp, ffmpeg)
.\scripts\start-windows.ps1
```

Atau jalankan via Docker Compose (24/7):
```bash
cp .env.example .env
docker compose up -d --build
```

👉 **Panduan lengkap setup & deployment** tersedia di **[docs/setup-guide.md](./docs/setup-guide.md)**.  
👉 **Daftar lengkap seluruh command, alias, tombol & fungsinya** tersedia di **[docs/commands.md](./docs/commands.md)** (atau ketik **`/help`** langsung di Discord).

---

## Daftar Command Utama

| Command | Alias Prefix | Deskripsi |
|---|---|---|
| `/join` | `v!j`, `v!summon` | Masuk ke Voice Channel tanpa memutar musik (+ prompt Yes/No 24/7) |
| `/play <query/url>` | `v!p` | Putar link YouTube/Spotify atau cari lagu (#1) |
| `/playnext <query/url>` | `v!pn` | Sisipkan lagu tepat setelah lagu yang sedang diputar |
| `/search <query>` | `v!search` | Pilih dari 5 hasil pencarian teratas |
| `/pause` / `/resume` | `v!pa` / `v!r` | Jeda / lanjutkan musik |
| `/skip` / `/stop` / `/leave` | `v!s` / `v!st` / `v!dc` | Skip lagu / stop tanpa keluar / keluar VC |
| `/queue` / `/nowplaying` | `v!q` / `v!np` | Lihat antrian / progress bar lagu aktif |
| `/loop [off\|track\|queue]` | `v!l` | Atur mode pengulangan |
| `/shuffle` / `/autoplay` | `v!sh` / `v!ap`, `v!radio` | Acak antrian atau isi otomatis lagu populer se-genre ala YouTube Music Radio |
| `/remove` / `/clear` / `/removedupes` | `v!rm`, `v!c`, `v!rd` | Kelola antrian lagu |
| `/role` / `/lang` / `/announce` | `v!role`, `v!lang`, `v!announce` | Pengaturan Admin per-server |
| `/bot <status\|reload\|update_ytdlp\|shutdown>` | `v!bot` | Maintenance khusus Bot Owner |
| `/help [command]` | `v!h` | Lihat seluruh daftar command & fungsinya langsung di Discord |

---

## Dokumentasi Proyek
- [Daftar Lengkap Command & Fungsinya](./docs/commands.md)
- [Panduan Setup & Deployment](./docs/setup-guide.md)
- [Final PRD & Technical Architecture](./docs/final-prd.md)
- [Raw PRD (Draft Awal)](./docs/raw-prd.md)
- [Discovery Questions](./docs/list-questions.md)
