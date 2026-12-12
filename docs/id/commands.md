🌐 **Language:** [English](../commands.md) | **Bahasa Indonesia**

# Daftar Lengkap Command & Fungsinya — Rusty Music Bot (`rdm-bot`)

Bot ini mendukung sistem **Hybrid Command**, sehingga hampir semua perintah dapat dipanggil melalui:
- **Slash Command:** `/play ...`
- **Prefix Command:** `v!play ...` *(prefix default `v!`, bisa diubah di `.env` via `BOT_PREFIX`)*

Dokumentasi ringkas yang sama juga tersedia langsung di dalam Discord lewat **`/help`** atau **`v!h`** (serta **`/help <nama_command>`** untuk detail 1 command).

![Daftar Slash Command Bawaan Discord](../../assets/slash-builtin.png)

---

## Ringkasan Hak Akses (RBAC)
1. **Member dengan DJ Role** *(diset lewat `/role` atau `DEFAULT_ALLOWED_ROLE_ID`)*: Boleh memakai semua command **Voice & Playback** serta **Queue & Smart Radio**. Untuk kontrol playback/tombol saat bot berada di VC, user wajib berada di **Voice Channel yang sama** dengan bot.
2. **Administrator / Manage Server**: Otomatis punya akses penuh (termasuk mengatur `/role`, `/lang`, `/announce`) tanpa harus punya DJ Role.
3. **Bot Owner** *(`BOT_OWNER_ID` di `.env`)*: Bypass penuh semua pembatasan + akses eksklusif ke command `/bot`.
4. **Semua Member**: Boleh menjalankan `/help`.

---

## 1. Voice & Pemutaran Musik

| Slash Command | Alias Prefix | Akses | Fungsi & Cara Pakai |
|---|---|---|---|
| `/join` | `v!j`, `v!summon` | DJ Role | Masuk ke Voice Channel Anda saat ini **tanpa memutar musik apa pun** (standby 24/7) lalu memunculkan prompt **Yes / No** auto-leave. |
| `/play <query/url>` | `v!p` | DJ Role | Memutar link **YouTube** (video, YT Music, Shorts, Playlist, Live), link **Spotify** (Track, Playlist, Album, Artist, Podcast via audio YouTube), atau mencari judul lagu (otomatis pilih hasil #1). Jika lagu sedang berjalan, lagu baru masuk ke akhir antrian; flag auto-leave di-reset ke `No` (24/7) dan prompt konfirmasi baru dimunculkan. |
| `/playnext <query/url>` | `v!pn`, `v!playtop` | DJ Role | Sama seperti `/play`, tetapi menyelipkan lagu/playlist **tepat setelah lagu yang sedang diputar** (posisi teratas antrian). |
| `/search <query>` | `v!search` | DJ Role | Mencari lagu di YouTube dan menampilkan **5 hasil teratas** dengan tombol `1`–`5` agar Anda bisa memilih sebelum diputar. |
| `/pause` | `v!pa` | DJ Role *(same VC)* | Menjeda pemutaran lagu yang sedang berjalan. |
| `/resume` | `v!r` | DJ Role *(same VC)* | Melanjutkan lagu yang sedang dijeda. |
| `/skip` | `v!s` | DJ Role *(same VC)* | Melewati lagu saat ini dan memutar lagu berikutnya di antrian (atau memuat lagu Smart Radio jika aktif). |
| `/stop` | `v!st` | DJ Role *(same VC)* | Menghentikan musik dan mengosongkan antrian, **tetapi tetap stay 24/7 di Voice Channel** (kecuali prompt auto-leave sempat diset ke `Yes`). |
| `/leave` | `v!dc`, `v!disconnect` | DJ Role *(same VC)* | Mengosongkan antrian, membatalkan auto-rejoin sesi ini, dan langsung mengeluarkan bot dari Voice Channel. |

![Contoh Pemutaran Album & Playlist Spotify](../../assets/by-spotify-playlist.png)

---

## 2. Antrian, Loop, Smart Radio & Audio

| Slash Command | Alias Prefix | Akses | Fungsi & Cara Pakai |
|---|---|---|---|
| `/queue` | `v!q` | DJ Role | Menampilkan lagu yang sedang diputar, hingga 15 lagu berikutnya di antrian, serta status **Loop**, **Smart Shuffle**, dan **Auto-Leave**. |
| `/nowplaying` | `v!np` | DJ Role | Menampilkan detail lagu yang sedang diputar lengkap dengan **progress bar durasi** (`01:20 ▬▬▬🔘▬▬▬▬ 03:45`). |
| `/loop [off\|track\|queue]` | `v!l` | DJ Role *(same VC)* | Mengatur mode pengulangan: `off` (mati), `track` (ulang 1 lagu terus), `queue` (ulang seluruh antrian). Jika argumen dikosongkan, mode akan berputar otomatis. |
| `/shuffle` | `v!sh` | DJ Role *(same VC)* | Jika antrian berisi `>= 2` lagu, mengacak urutan antrian. Jika antrian **kosong** (saat sedang memutar lagu), otomatis mencari & mengacak **10 lagu populer se-genre** ala YouTube Music Mix ke dalam antrian. |
| `/autoplay [on\|off]` | `v!ap`, `v!radio` | DJ Role *(same VC)* | Mengaktifkan/mematikan mode **Smart Radio Shuffle** secara terus-menerus. Ketika aktif dan antrian habis (dengan `auto_leave = false`), bot otomatis mencari batch 10 lagu populer/viral se-genre dari YouTube Music Mix tanpa mengulang lagu yang baru diputar. |
| `/remove <nomor>` | `v!rm` | DJ Role *(same VC)* | Menghapus 1 lagu dari antrian berdasarkan nomor urutnya (mulai dari `1`). |
| `/clear` | `v!c` | DJ Role *(same VC)* | Menghapus semua lagu di antrian mendatang tanpa menghentikan lagu yang sedang berputar. |
| `/removedupes` | `v!rd` | DJ Role *(same VC)* | Menghapus lagu duplikat di dalam antrian (mempertahankan kemunculan pertama). |
| `/volume <1-150>` | `v!vol` | DJ Role *(same VC)* | Mengatur persentase volume bot (`1`–`150%`). *Default nonaktif (`ENABLE_VOLUME=false`) demi konsumsi CPU paling hemat via Opus passthrough.* |

---

## 3. Pengaturan Server (Admin)

| Slash Command | Alias Prefix | Akses | Fungsi & Cara Pakai |
|---|---|---|---|
| `/announce <on\|off>` | `v!announce` | Admin / Manage Server | Mengaktifkan atau mematikan pesan otomatis `Started playing` di chat setiap kali berganti lagu. |
| `/lang <en\|id>` | `v!lang` | Admin / Manage Server | Mengganti bahasa balasan bot khusus untuk server ini (`en` = Inggris, `id` = Indonesia). |
| `/role` | `v!role` | Admin / Manage Server | Melihat daftar DJ Role saat ini. Subcommand: `/role set @Role`, `/role add @Role`, `/role remove @Role`, `/role clear`, `/role list`. |

---

## 4. Maintenance Bot Owner

*(Hanya bisa dijalankan oleh user dengan ID yang tercantum pada `BOT_OWNER_ID` di `.env`.)*

| Slash Command | Alias Prefix | Fungsi & Cara Pakai |
|---|---|---|
| `/bot status` | `v!bot status` | Melihat status online bot, jumlah server, jumlah VC aktif, status volume, dan kapasitas LRU cache. |
| `/bot reload` | `v!bot reload` | Membersihkan cache cooldown dan mendaftarkan ulang seluruh slash command secara global ke Discord. |
| `/bot update_ytdlp` | `v!bot update_ytdlp` | Menjalankan `yt-dlp -U` langsung dari Discord untuk memperbarui extractor YouTube tanpa restart bot. |
| `/bot shutdown` | `v!bot shutdown` | Mematikan proses bot secara bersih (*graceful shutdown*). Jika dijalankan lewat Docker/systemd, supervisor akan otomatis me-restart. |

---

## 5. Bantuan

| Slash Command | Alias Prefix | Akses | Fungsi & Cara Pakai |
|---|---|---|---|
| `/help [command]` | `v!h` | Semua Member | Menampilkan ringkasan semua command beserta tombol player, atau informasi lengkap (usage, alias, izin) untuk 1 command tertentu (contoh: `/help play`, `/help shuffle`). |

![Tampilan Embed Command Help](../../assets/help.png)

---

## 6. Tombol Interaktif pada Pesan `Started playing`

### Baris 1 — Kontrol Pemutar
- **`⏯ Pause` / `▶ Resume`:** Menjeda atau melanjutkan lagu aktif.
- **`⏭ Skip`:** Langsung melewati lagu saat ini ke antrian berikutnya.
- **`⏹ Stop`:** Menghentikan musik & mengosongkan antrian sambil tetap stay 24/7 di VC.
- **`🔁 Loop: Off/Track/Queue`:** Mengganti mode pengulangan secara langsung.
- **`🔀 Shuffle: Off/On`:** Toggle **Smart Radio Shuffle** (default `Off`). Saat diubah ke `On` ketika antrian kosong, bot langsung mengisi 10 lagu populer se-genre ala YouTube Music Radio ke `/queue`.

### Baris 2 — Prompt Auto-Leave (`Yes / No`)
- **`Yes, leave after`:** Bot otomatis keluar dari Voice Channel setelah seluruh lagu/antrian selesai.
- **`No, stay 24/7` *(atau diabaikan selama 60 detik)*:** Bot tetap standby 24/7 di dalam Voice Channel meskipun antrian lagu habis.
- *Catatan: Hanya pengirim command `play`/`join`, Admin server, atau Bot Owner yang dapat menekan tombol `Yes` / `No`.*

| Prompt Awal (`Yes / No` Aktif) | Setelah Klik `No, stay 24/7` |
| :---: | :---: |
| ![Prompt Auto-Leave Awal](../../assets/Play.png) | ![Setelah Klik No Stay 24/7](../../assets/Play-clicked-noButton.png) |
