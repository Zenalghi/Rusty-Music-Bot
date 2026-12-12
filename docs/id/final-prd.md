🌐 **Language:** [English](../final-prd.md) | **Bahasa Indonesia**

# Final PRD & Technical Architecture — Rusty Music Bot (`rdm-bot`)

> **Status:** Disetujui untuk Implementasi  
> **Sumber Keputusan:** Disintesis dari [raw-prd.md](../raw-prd.md) dan 85 jawaban pada [list-questions.md](../list-questions.md).

---

## 1. Ringkasan Eksekutif & Tujuan
Membangun **Discord Music Bot pribadi** berbasis **Rust** yang sangat ringan, stabil menyala **24/7**, mendukung **2–5 server Discord pribadi** dengan isolasi state & konfigurasi **per-guild**, dapat berjalan di laptop Windows, server Linux (`systemd`), maupun container **Docker** multi-arsitektur (`amd64` & `arm64`).

### Prioritas Utama (Urutan Trade-off)
1. **Stabilitas 24/7** — Anti-crash, isolasi error per-guild, auto-reconnect, auto-rejoin pasca restart, SQLite WAL crash-safe.
2. **UX & Tampilan Chat Rapi** — Hybrid command (`/play` & `v!play`), bilingual `en` / `id`, Rich Embed + tombol kontrol interaktif, pembersihan pesan `Started playing` sebelumnya.
3. **Kemudahan Maintenance & Deployment** — Desain modular bergaya `ponytail` (zero duplicate logic, reuse fungsi semaksimal mungkin), Docker multi-stage, script Windows/Linux, CI/CD GHCR, dokumentasi setup lengkap di `/docs`.
4. **Keringanan Resource** — Target < 50–100 MB RAM idle, < 200 MB streaming; Opus passthrough (volume software off by default) dan LRU disk cache terbatasi.

---

## 2. Spesifikasi Perilaku 24/7 & Voice Session (Per-Guild)

### 2.1 Mode Standby 24/7 & Idle
- **Default Standby:** Ketika antrian habis dan flag `auto_leave = false`, bot **tetap berada di Voice Channel (VC)** meskipun tidak ada manusia di dalam VC (true 24/7).
- **Self-Deafen:** Bot selalu masuk VC dalam kondisi *self-deafen*.
- **Pengingat Queue Kosong & Idle Ambient/Lofi:**
  - Ketika seluruh antrian selesai dan `auto_leave = false`, bot mengirim **1x pengingat** bahwa antrian kosong.
  - Jika bot tetap idle selama **> 5 menit** (`IDLE_AMBIENT_DELAY_SECS=300`) dan `IDLE_AMBIENT_URL` dikonfigurasi (atau diaktifkan di server), bot otomatis memutar audio ambient/lofi secara tenang (tanpa spam chat `Started playing`) hingga ada request `/play` baru yang langsung menggantikannya.
- **Auto-Reconnect:** Koneksi Gateway & Voice WebSocket otomatis melakukan reconnect dengan exponential backoff bila jaringan terputus sementara.

### 2.2 Restart, Kick, Move & Konflik VC
- **Bot Restart / Reboot:** State sesi VC terakhir (Guild ID, Channel ID, Text Channel ID, Track & posisi terakhir) disimpan di SQLite WAL. Saat bot menyala kembali, bot otomatis melakukan **auto-rejoin** ke VC terakhir dan melanjutkan track yang terputus jika memungkinkan.
- **Di-Kick / Disconnect Manual oleh Moderator:** Bersihkan antrian guild tersebut, reset `auto_leave = false`, hentikan tracking auto-rejoin untuk sesi itu, dan kirim notifikasi ke text channel terakhir.
- **Dipindah (Drag/Move) oleh Moderator:** Bot mengikuti VC baru tanpa menghentikan queue dan memperbarui VC standby 24/7 di SQLite.
- **Konflik Pemanggilan dari VC Berbeda:** Baik saat bot sedang **memutar musik** maupun saat **idle standby** di VC A, jika user di VC B memanggil `play`, bot **menolak** dan meminta user bergabung ke VC A atau menjalankan `leave` terlebih dahulu.

---

## 3. Command Interface, UX Chat & Prompt Auto-Leave

### 3.1 Hybrid Commands & Bahasa
- **Hybrid:** Mendukung penuh Slash (`/play`) dan Prefix (`v!play`, default prefix dari `BOT_PREFIX=v!`, statis via `.env`/config).
- **Prefix Aliases:** `v!p` (`play`), `v!pn` (`playnext`), `v!s` (`skip`), `v!q` (`queue`), `v!np` (`nowplaying`), `v!dc` (`leave`), `v!pa` (`pause`), `v!r` (`resume`), `v!st` (`stop`), `v!l` (`loop`), `v!sh` (`shuffle`), `v!rm` (`remove`), `v!c` (`clear`), `v!rd` (`removedupes`).
- **Multi-Bahasa (`en` / `id`):** Default `en`, dapat diubah per server lewat `/lang <en|id>`.

### 3.2 Format Pesan Utama & Tombol Interaktif
- **Belum masuk VC:** Membalas tepat `You are not in a voice channel` (saat `en`) atau versi `id` jika diset `id` (catatan: slash pakai *ephemeral*, prefix balas di channel dan auto-delete setelah 12 detik).
- **Mulai Memutar Lagu (`Started playing`):**
  - Menggunakan **Rich Embed** agar rapi tanpa OG link preview liar.
  - Memuat teks/judul link Markdown: `Started playing [Nama Musik](Link Asli)`, cover thumbnail, durasi, dan info requester.
  - Saat lagu berpindah otomatis, bot mengirim embed baru dan **otomatis menghapus pesan `Started playing` sebelumnya** (dapat di-toggle lewat `/announce on|off`).
  - Jika sedang memutar lagu lalu ada `play` baru: lagu masuk antrian dan membalas `Added to queue [Nama Musik](Link)`.
- **2 Baris Tombol di Bawah Pesan `Started playing`:**
  - **Baris 1 (Kontrol Pemutar):** `⏯ Pause/Resume`, `⏭ Skip`, `⏹ Stop`, `🔁 Loop`
  - **Baris 2 (Prompt Auto-Leave):** Teks pertanyaan kreatif **dipilih acak** sesuai bahasa aktif (`en` / `id`) + tombol **`Yes`** dan **`No`**.
- **Aturan Prompt Auto-Leave:**
  - Muncul saat memulai musik dari idle **dan** ketika lagu baru ditambahkan (memastikan konfirmasi selalu segar).
  - Setiap ada lagu baru ditambahkan via `play`, flag `auto_leave` otomatis **di-reset ke `No` (stay 24/7)** dan prompt baru dimunculkan.
  - **Timeout 60 detik:** Jika tidak diklik dalam 60 detik, dianggap `No` (tetap stay 24/7) dan tombol `Yes`/`No` di-disable/dihapus.
  - **Saat diklik `Yes` atau `No`:** Pesan di-edit menampilkan konfirmasi pilihan terbaru, dan tombol `Yes`/`No` di-disable/dihapus.
  - **Hak klik tombol `Yes`/`No`:** Hanya user yang mengirim `play` tersebut, Administrator/Manage Server, atau Bot Owner (dan harus di VC yang sama untuk non-Admin).

---

## 4. Sumber Musik, Pencarian & Audio Engine

### 4.1 YouTube & Spotify
- **YouTube (`yt-dlp`):** Mendukung video standar, `youtu.be`, `music.youtube.com`, Shorts, Playlist, dan Live Stream.
- **Spotify (Hybrid Resolver):**
  - Jika `SPOTIFY_CLIENT_ID` & `SPOTIFY_CLIENT_SECRET` tersedia di `.env`, gunakan **Spotify Web API** (`Client Credentials`) untuk mengambil metadata akurat (Track, Playlist, Album, Artist Top Tracks, Podcast Episode).
  - Jika tidak tersedia / gagal, fallback ke metadata embed/page scraper Spotify.
  - Audio diputar dari pencarian YouTube dengan prioritas **YouTube Music / Topic / Official Audio** sambil tetap menampilkan judul & link asli Spotify di chat.
- **Pencarian Kata Kunci:** `/play <teks>` langsung memutar hasil #1; `/search <teks>` menampilkan 5 pilihan teratas untuk dipilih user.
- **Playlist Besar:** Lagu #1 langsung di-resolve & diputar segera; sisa track dimuat bertahap (*lazy/async*) di background hingga batas `MAX_PLAYLIST_TRACKS` (default `100`).
- **Ketahanan & Batas:**
  - Mendukung opsional `YTDLP_COOKIES_FILE` & `YTDLP_EXTRA_ARGS` di `.env` untuk mengantisipasi bot-check di VPS.
  - Track private/region-locked/error dikirim pesan singkat di chat lalu otomatis skip ke lagu berikutnya.
  - Batas durasi maksimal per track via `MAX_TRACK_DURATION_SECS` (default `7200` / 2 jam; `0` = tanpa batas).
  - Duplikat diperbolehkan di queue, tersedia `/removedupes`.

### 4.2 Kontrol Queue, Bitrate & Cache
- **Daftar Command Lengkap:** `play`, `playnext`, `search`, `pause`, `resume`, `skip`, `stop` (berhenti & clear queue, tetap stay di VC kecuali auto-leave), `leave` (keluar VC langsung), `queue`, `nowplaying` (dengan *progress bar* `01:20 ▬▬▬🔘▬▬▬▬ 03:45`), `loop` (`Off`/`Track`/`Queue`), `shuffle`, `remove`, `clear`, `removedupes`, `announce`, `lang`, `role`, `bot` (owner only), dan `volume` (hanya aktif bila `ENABLE_VOLUME=true`, **off by default** untuk efisiensi CPU).
- **Audio Engine:** `serenity` (0.12) + `poise` (0.6) + `songbird` (0.6 + DAVE) + `symphonia` (0.5) + `yt-dlp` + `ffmpeg`, target bitrate 96–128 kbps Opus.
- **LRU Disk Cache (`./cache/`):** Track audio yang sudah diunduh disimpan sementara hingga batas `AUDIO_CACHE_MAX_MB` (default `512 MB`), otomatis menghapus file terlama (LRU) ketika penuh agar mode `loop` tidak boros bandwidth/CPU.

---

## 5. Role-Based Access Control (RBAC) & Keamanan
- **Model Role:** 1 Role DJ/Music per guild (dapat diset via `.env` fallback `DEFAULT_ALLOWED_ROLE_ID` maupun diubah dinamis dengan `/role set|add|remove|clear|list`).
- **Bypass Penuh:** `Administrator`, `Manage Server`, dan `BOT_OWNER_ID` (`.env`) selalu mendapat akses penuh tanpa cooldown.
- **Command Khusus Owner:** `/bot status`, `/bot reload`, `/bot update-ytdlp`, `/bot shutdown`.
- **Cakupan Kunci:** Semua command musik & interaksi tombol dilindungi pemeriksaan Role. Jika ditolak, tampilkan 1 dari 4 variasi pesan penolakan sesuai bahasa (`en`/`id`).
- **Same-VC Guard:** User non-Admin dengan Role DJ wajib berada di VC yang **sama** dengan bot untuk kontrol playback & tombol (`"You must be in the same voice channel as the bot."`).
- **Cooldown:** 3 detik per user pada command musik.
- **Keamanan Input:** Subprocess `yt-dlp` & `ffmpeg` dipanggil dengan argument array (tanpa shell interpolation) untuk mencegah command injection.

---

## 6. Arsitektur Teknis, Storage, Observability & Deployment
- **Storage:** **SQLite embedded (`rusqlite` dengan `bundled` + WAL mode)** di `./data/bot.db` untuk menyimpan konfigurasi per-guild (`allowed_role_ids`, `language`, `announce_enabled`) dan state 24/7 (`last_vc_id`, `last_text_channel_id`, `last_track_json`, `was_connected`).
- **Healthcheck HTTP:** Endpoint ringan `GET /health` via `tokio::net::TcpListener` pada `HEALTH_PORT` (default `8080`) mengembalikan JSON `200 OK` + status koneksi Discord & jumlah guild aktif.
- **Logging & Alert:** `tracing` + `tracing-subscriber` + `tracing-appender` menulis log ke `stdout` dan rotating log harian di `./logs/`, disertai hook alert error kritis ke DM Bot Owner (jika `BOT_OWNER_ID` diisi).
- **Rich Presence:** Status Discord bervariasi otomatis saat memutar lagu (`Listening to <Judul>`) dan berotasi kreatif saat standby idle 24/7.
- **Isolasi Error:** Error playback/resolver diisolasi per-guild agar tidak menjatuhkan guild lain maupun proses utama; didukung supervisor Docker `restart: unless-stopped` & Linux `systemd`.
- **Deployment & CI/CD:**
  - Native Windows: `scripts/start-windows.ps1` & `scripts/start-windows.bat`
  - Linux Server: `deploy/rdm-bot.service` (`systemd`)
  - Docker: Multi-stage `Dockerfile` (multi-arch `linux/amd64`, `linux/arm64`), `docker-compose.yml`, `.dockerignore`
  - GitHub Actions: `.github/workflows/ci-docker.yml` (`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, dan build/push image ke GHCR).
  - Dokumentasi lengkap di `docs/setup-guide.md` & `README.md` (Discord Developer Portal, `Message Content Intent`, OAuth2 Invite URL, Spotify API, Windows/Linux/Docker, dan troubleshooting).
