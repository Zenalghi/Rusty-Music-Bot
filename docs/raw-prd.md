# Raw PRD — Discord Music Bot 24/7 (Rust)

> **Status:** Draft Awal (Raw PRD) — menunggu hasil pengisian [list-questions.md](./list-questions.md) untuk difinalisasi menjadi Final PRD & Technical Architecture.

---

## 1. Ringkasan Proyek (Overview & Problem Statement)

### Latar Belakang Masalah
Banyak bot musik publik (seperti Jockie Music) memiliki mekanisme otomatis keluar (*auto-leave*) dari *voice channel* (VC) setelah antrian lagu selesai atau saat dianggap idle. Bagi pengguna yang ingin mempertahankan kehadiran bot 24/7 di VC—baik saat laptop lokal menyala maupun saat dijalankan di Linux server atau Docker—perilaku tersebut menyulitkan dan memerlukan perintah ulang terus-menerus.

### Tujuan Utama
Membangun **Discord Music Bot pribadi** menggunakan bahasa pemrograman **Rust** yang:
1. **Sangat ringan & stabil 24/7**: konsumsi RAM/CPU minimal, tahan terhadap putus-nyambung jaringan (*auto-reconnect*), dan siap dijalankan di laptop Windows, server Linux (`systemd`), maupun container **Docker**.
2. **Memutar musik dari link YouTube & Spotify**: mendukung pemutaran melalui *slash command* (`/play`) maupun *prefix command* (misal `!play`).
3. **Mode Standby 24/7 sebagai default**: ketika lagu atau *playlist* habis, bot **tetap berada di dalam voice channel**, kecuali pengguna secara eksplisit memilih agar bot keluar setelah musik selesai.
4. **Kontrol akses berbasis Role (RBAC)**: hanya role tertentu yang diizinkan mengendalikan fitur voice/musik.

---

## 2. Kelayakan Teknis Rust & Realita Ekosistem

### Mengapa Rust Sangat Cocok?
- **Ringan (Low Memory Footprint):** Binary Rust tidak membutuhkan *runtime* VM berat (seperti JVM atau Node.js V8). Saat idle di *voice channel*, pemakaian RAM bot Rust umumnya hanya puluhan MB.
- **Stabil untuk 24/7:** Menggunakan *async runtime* `tokio` dengan manajemen memori yang aman tanpa *garbage collection pauses*, cocok untuk proses *long-running* di Linux VPS maupun Docker multi-stage image yang kecil.
- **Single Binary:** Mudah di-build dan dipindahkan antara lingkungan development Windows dan deployment Linux/Docker.

### Rekomendasi Stack Utama
- **Discord & Command Framework:** `serenity` + `poise` (mendukung *hybrid command* bawaan: satu definisi fungsi bisa dipanggil sebagai *slash command* `/play` sekaligus *prefix command* `!play`).
- **Voice Engine:** `songbird` (library voice resmi di ekosistem Serenity untuk koneksi WebRTC/UDP, Opus audio, dan *track queue*).
- **Media Resolver & Transcoding:**
  - `yt-dlp` (eksternal CLI yang dipanggil secara aman tanpa shell injection) untuk ekstraksi stream YouTube yang selalu up-to-date terhadap perubahan proteksi YouTube.
  - `ffmpeg` / `symphonia` untuk decoding dan konversi audio ke format yang siap dikirim ke `songbird`.
  - *(Alternatif arsitektur)*: Bot Rust sebagai controller yang terhubung ke **Lavalink / NodeLink** bila ingin memisahkan proses audio node, meski sedikit menambah konsumsi RAM dibanding `songbird` langsung.

### Realita Teknis YouTube & Spotify
1. **YouTube:** Sering mengubah *signature*, enkripsi stream, dan pengecekan anti-bot (khususnya di IP datacenter/VPS). Menggunakan `yt-dlp` memudahkan pembaruan resolver tanpa harus compile ulang binary Rust, dan bisa mendukung `cookies.txt` / PO-token jika dibutuhkan di VPS.
2. **Spotify (Penting):** Spotify **tidak menyediakan audio stream mentah** untuk bot pihak ketiga karena aturan DRM & lisensi. Oleh karena itu, standar industri untuk bot musik (termasuk Jockie dan bot sejenis) adalah:
   - Membaca **metadata Spotify** (judul lagu, artis, durasi, serta link asli Spotify).
   - Mencari lagu yang paling cocok di **YouTube / YouTube Music** lalu memutar audionya dari sumber tersebut.
   - Di chat Discord, bot tetap menampilkan identitas dan link Spotify asli, misalnya:
     `Started playing [Prom Queen by Beach Bunny](https://open.spotify.com/track/3frZl6bno6us1TLjr6PZ4h)`

---

## 3. Alur Utama Pengguna (Core User Flow)

```mermaid
flowchart TD
    A["User kirim /play <link> atau !play <link>"] --> B{"Apakah User punya Role yang diizinkan?"}
    B -- Tidak --> C["Balas error akses ditolak"]
    B -- Ya --> D{"Apakah User sedang berada di Voice Channel?"}
    D -- Tidak --> E["Balas: 'You are not in a voice channel'"]
    D -- Ya --> F["Resolve link YouTube / Spotify & join VC user"]
    F --> G["Putar audio & kirim balasan:\nStarted playing [Judul](Link)"]
    G --> H["Tampilkan prompt interaktif auto-leave:\nTombol [Yes] / [No]"]
    H --> I{"Pilihan User?"}
    I -- "Klik [Yes]" --> J["Set flag auto_leave = true;\nKeluar VC otomatis saat lagu/playlist habis"]
    I -- "Klik [No] atau Diabaikan (Ignored)" --> K["Set flag auto_leave = false;\nTetap standby 24/7 di VC saat lagu habis"]
```

### Detail Teks & Respons Wajib
1. **User belum berada di Voice Channel:**
   - Bot membalas persis: `You are not in a voice channel`
2. **Bot berhasil masuk VC dan mulai memutar lagu:**
   - Bot membalas dengan format Markdown link:
     `Started playing [nama music](link music)`
   - Contoh nyata:
     `Started playing [Prom Queen by Beach Bunny](https://open.spotify.com/track/3frZl6bno6us1TLjr6PZ4h)`
3. **Prompt Interaktif Auto-Leave di bawahnya:**
   - Muncul pesan/komponen interaktif dengan tombol `[Yes]` dan `[No]`.
   - Beberapa opsi variasi teks kreatif yang bisa dipilih nanti di `list-questions.md`:
     - *Opsi A (Santai EN):* `"Should I leave the voice channel once the music ends? (Ignore to keep me chilling 24/7)"`
     - *Opsi B (Ringkas EN):* `"Leave after music / playlist ends? Ignore this message to keep me in voice 24/7."`
     - *Opsi C (Playful EN):* `"Want me to dip when the queue is over? Leave me untouched to stay on 24/7 vibes."`
     - *Opsi D (Indonesia):* `"Keluar otomatis setelah lagu/playlist habis? Abaikan pesan ini agar bot tetap stay 24/7."`
   - **Logika hasil:**
     - Jika **Yes** diklik → setelah seluruh lagu/playlist di antrian habis, bot otomatis keluar dari VC.
     - Jika **No** diklik **atau diabaikan (tidak ditekan sama sekali)** → bot tetap berada di dalam VC 24/7 menunggu perintah berikutnya.

---

## 4. Ruang Lingkup Fitur (Draft Scope)

### P0 — MVP (Wajib Ada di Versi Pertama)
- **Hybrid Commands (`poise`):** Mendukung `/play <url>` (*slash command*) dan `<prefix>play <url>` (*prefix command*).
- **Link Support:** Link lagu/playlist YouTube & link track/playlist/album Spotify.
- **Voice Channel Validation:** Menolak dengan pesan `You are not in a voice channel` jika pengirim belum masuk VC.
- **Playback Response & Auto-Leave Prompt:** Format `Started playing [Title](URL)` disertai prompt tombol `[Yes]` / `[No]` untuk perilaku setelah lagu/antrian selesai.
- **24/7 Standby & Voice Resilience:** Default tetap stay di VC saat antrian kosong, auto *self-deafen*, serta *auto-reconnect* jika koneksi Discord Gateway atau Voice WebSocket terputus.
- **Kontrol Dasar:** `pause`, `resume`, `skip`, `stop` (berhenti tanpa langsung keluar kecuali mode auto-leave), `leave`/`disconnect`, `queue`.
- **Role-Based Access Control (RBAC):** Pembatasan pemakaian fitur voice hanya untuk Role yang terdaftar.
- **Deployment Ready:** Bisa dijalankan di Windows lokal, Linux server, dan Docker (`Dockerfile` + `docker-compose.yml`).

### P1 — Nice-to-Have (Pengembangan Tahap Berikutnya)
- Pencarian berdasarkan judul/kata kunci (tanpa harus paste link).
- Kontrol lanjutan: `loop` (track/queue/off), `shuffle`, `volume`, `seek`, `remove`, `clear`, `nowplaying`.
- Penyimpanan konfigurasi persisten (TOML/JSON atau SQLite) untuk daftar role, prefix per server, dan status *auto-rejoin* VC setelah bot restart.
- Perintah admin/owner untuk menambah/menghapus role secara dinamis dan memicu update `yt-dlp` atau melihat status sistem.

### P2 — Future (Opsional Jangka Panjang)
- HTTP `/health` endpoint untuk monitoring Docker / Uptime Kuma.
- Dukungan sumber audio tambahan (SoundCloud, radio stream URL).
- Skalabilitas multi-server penuh dengan isolasi konfigurasi dan queue per guild.

---

## 5. Gambaran Awal Kontrol Akses Role (RBAC Concepts)

Karena Anda belum memiliki gambaran final tentang cara mengatur dan memakai pembatasan role ini, berikut 4 pola yang umum dipakai (akan Anda pilih/kombinasikan di `list-questions.md`):

1. **Pola A — Role ID Statis di Config (`.env` / `config.toml`):**
   - Paling simpel untuk server pribadi: Anda menaruh 1 atau beberapa Discord Role ID di file konfigurasi.
   - Setiap command musik mengecek apakah pengirim memiliki salah satu Role ID tersebut.
2. **Pola B — Konfigurasi Role Dinamis via Command Admin:**
   - Administrator server / Bot Owner cukup mengetik `/dj add @NamaRole` atau `/dj remove @NamaRole` langsung di Discord tanpa perlu edit file config atau restart bot.
3. **Pola C — Tiered Roles (Bertingkat):**
   - **Allowed/Listener Role:** boleh `/play`, `/queue`, `/nowplaying`.
   - **DJ/Moderator Role:** boleh `skip` paksa, `stop`, `clear`, `leave`, dan menekan tombol `Yes/No` auto-leave.
   - **Server Admin / Bot Owner:** *bypass* semua batasan dan bisa mengubah pengaturan bot.
4. **Pola D — Discord Native Slash Permissions + Bot-Level Guard:**
   - Untuk *slash command*, Discord sebenarnya punya menu *Server Settings → Integrations* untuk menyembunyikan command dari role tertentu.
   - Namun karena Anda juga memakai **prefix command** (`!play`), bot **tetap wajib** melakukan pengecekan Role secara internal di kode Rust agar akses prefix dan tombol interaktif tetap terlindungi.

---

## 6. Non-Functional Requirements & Rencana Deployment

- **Efisiensi Resource:** Target konsumsi RAM serendah mungkin saat idle dan tetap hemat CPU saat transcoding audio aktif agar nyaman menyala 24 jam di laptop maupun VPS spesifikasi kecil.
- **Keandalan 24/7:**
  - *Auto-reconnect* pada Discord Gateway & Voice session.
  - Docker restart policy `restart: unless-stopped`.
  - Graceful shutdown (menutup koneksi voice dengan rapi saat container/proses dihentikan).
- **Keamanan:**
  - Token bot dan API secret hanya disimpan di `.env` (tidak pernah di-commit ke Git).
  - Sanitasi input URL dan pemanggilan subprocess `yt-dlp` secara aman (menggunakan argumen array, bukan shell string) untuk mencegah *command injection*.
- **Target Lingkungan Eksekusi:**
  1. **Laptop Windows (Local Run):** Binary `.exe` atau `cargo run --release` dengan `yt-dlp.exe` dan `ffmpeg.exe`.
  2. **Linux Server:** Binary native Linux dengan `systemd` service agar otomatis menyala setelah server reboot.
  3. **Docker / Docker Compose:** Multi-stage build image ringan berisi binary Rust + `ffmpeg` + `yt-dlp` + runtime dependencies (`libopus`), siap jalan dengan `docker compose up -d`.

---

## 7. Langkah Selanjutnya

Silakan buka dan isi kuesioner di [list-questions.md](./list-questions.md) (85 pertanyaan pilihan ganda beserta kolom `Notes / Keterangan:` di setiap nomor). Setelah Anda selesai mengisi, saya akan menyusun **Final PRD** serta **Technical Architecture & Implementation Plan** sebelum mulai menulis kode Rust.
