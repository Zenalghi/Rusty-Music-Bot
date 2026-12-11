# Discord Music Bot 24/7 (Rust)

> **Status Proyek:** 🚧 **Tahap Discovery & Perencanaan**  
> README ini bersifat sementara. Panduan instalasi lengkap, konfigurasi `.env`, Docker, dan daftar command akan diperbarui setelah kuesioner discovery selesai diisi dan aplikasi selesai dibangun.

---

## Tentang Proyek
Bot musik Discord pribadi berbasis **Rust** yang ringan dan dirancang untuk menyala **24/7** (di laptop Windows, Linux server, maupun Docker).

Berbeda dengan bot musik publik yang otomatis keluar dari *voice channel* saat antrian kosong, bot ini secara default **tetap standby di voice channel 24/7** dan menyediakan prompt interaktif (*Yes/No*) bagi pengguna yang ingin bot keluar otomatis setelah lagu/playlist selesai.

### Rencana Fitur Utama
- **Ringan & Stabil 24/7:** Dibangun dengan Rust (`serenity` + `poise` + `songbird`) dengan konsumsi RAM/CPU minimal dan *auto-reconnect*.
- **Hybrid Commands:** Mendukung *slash command* (`/play`) dan *prefix command* (`!play`).
- **YouTube & Spotify:** Mendukung pemutaran link YouTube dan Spotify (metadata Spotify + audio stream via YouTube).
- **24/7 Standby + Prompt Auto-Leave:** Tetap stay di voice channel secara default, atau keluar otomatis jika user memilih **Yes** pada prompt setelah lagu dimulai.
- **Role-Based Access Control (RBAC):** Pembatasan akses voice/musik hanya untuk Role tertentu.

---

## Dokumentasi Saat Ini
- [Raw PRD (Draft Awal)](./docs/raw-prd.md)
- [List Questions (Discovery Kuesioner)](./docs/list-questions.md)

---

## Roadmap Singkat
- [x] Draft awal PRD & kuesioner discovery
- [ ] Finalisasi jawaban kuesioner & Final PRD
- [ ] Implementasi bot Rust + integrasi `yt-dlp` / `ffmpeg`
- [ ] Setup Docker (`Dockerfile` & `docker-compose.yml`) dan panduan instalasi lengkap di README ini
