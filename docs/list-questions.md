# List Questions — Discovery & Spesifikasi Discord Music Bot 24/7 (Rust)

## Cara Pengisian
1. Pilih jawaban pada setiap pertanyaan dengan mengubah `- [ ]` menjadi `- [x]` (contoh: `- [x] A. ...`).
2. Anda boleh memilih **lebih dari satu** opsi jika memang ingin menggabungkan perilaku tertentu (jelaskan di notes bila perlu).
3. Isi baris `> **Notes / Keterangan:** ` di bawah masing-masing pertanyaan untuk menambahkan detail, contoh kalimat, pengecualian, atau preferensi khusus.

---

## Bagian 1: Scope Server, Skala & Mode 24/7 (Pertanyaan 1–10)

### 1. Di berapa banyak server Discord bot ini akan dijalankan?
- [ ] A. Hanya 1 server pribadi (single-guild, paling simpel & optimal)
- [ ] B. 2–5 server milik sendiri / teman dekat (multi-guild skala kecil)
- [ ] C. Publik / banyak server sekaligus (multi-guild skala besar)
- [x] D. Awalnya 1 server pribadi, tapi arsitektur dibuat siap multi-server

> **Notes / Keterangan: saya malah kepikiran klo ini itu utk server saya pribadi.. dimana ada 2 - 5 server discord. bukan utk public server** 

### 2. Apa perilaku utama bot saat idle (ketika antrian lagu sudah habis dan mode auto-leave tidak diaktifkan)?
- [ ] A. Tetap diam di Voice Channel (VC) 24/7 dalam keadaan hening sambil menunggu command berikutnya
- [ ] B. Tetap diam di VC sambil memutar silence frame minimal agar koneksi voice tetap hangat
- [x] C. Opsional bisa memutar suara ambient/radio lofi otomatis jika idle lebih dari X menit
- [ ] D. Mengikuti pilihan default stay-in-VC, namun kirim pengingat sekali saja bahwa antrian kosong

> **Notes / Keterangan: lebih dari 5 menit, tentu dengan pengingat sekali saja bahwa antrian kosong.** 

### 3. Bagaimana jika bot sedang 24/7 di VC, lalu semua user manusia keluar hingga VC benar-benar kosong?
- [x] A. Tetap stay 24/7 di VC meskipun tidak ada satu pun manusia di dalamnya (true 24/7)
- [ ] B. Pause playback (jika ada lagu berjalan), tetap stay di VC menunggu orang masuk lagi
- [ ] C. Keluar otomatis setelah VC kosong selama X menit (misal 15 atau 30 menit), kecuali sedang mode 24/7 lock
- [ ] D. Hanya keluar jika tombol auto-leave `Yes` sempat dipilih sebelumnya

> **Notes / Keterangan:** 

### 4. Jika bot mengalami restart (laptop restart, update Linux, atau container Docker reboot), apa yang harus dilakukan saat bot menyala kembali?
- [ ] A. Tunggu saja di standby offline-VC sampai ada user yang memanggil `/play` atau `!play`
- [x] B. Otomatis masuk kembali (*auto-rejoin*) ke VC terakhir yang ditempati sebelum restart
- [ ] C. Auto-rejoin ke 1 VC default yang ditentukan di config (`.env` / `config.toml`)
- [x] D. Auto-rejoin ke VC terakhir sekaligus melanjutkan lagu yang sempat terputus (jika memungkinkan)

> **Notes / Keterangan:** 

### 5. Bagaimana jika bot di-kick atau di-disconnect secara manual oleh Moderator/Admin melalui UI Discord?
- [x] A. Anggap itu perintah berhenti: bersihkan queue dan jangan masuk lagi sampai dipanggil ulang
- [x] B. Bersihkan queue, reset flag auto-leave, dan tetap standby menunggu `/play` baru
- [ ] C. Otomatis masuk kembali ke VC (anti-kick) jika fitur 24/7 lock aktif
- [x] D. Kirim log/notifikasi ke text channel terakhir lalu tetap berada di luar VC

> **Notes / Keterangan:** 

### 6. Bagaimana jika Moderator memindahkan (drag/move) bot ke Voice Channel lain secara manual?
- [x] A. Ikuti VC baru dan lanjutkan pemutaran musik tanpa menghentikan queue
- [ ] B. Pause sementara saat dipindah, lanjutkan setelah ada interaksi
- [ ] C. Keluar dan kembali ke VC asal jika VC tidak ada di daftar whitelist
- [x] D. Ikuti VC baru dan catat VC baru sebagai posisi standby 24/7 terkini

> **Notes / Keterangan:** 

### 7. Jika bot sedang memutar musik di VC A, lalu ada user di VC B yang mengirim command `play`:
- [x] A. Tolak dan balas pesan bahwa bot sedang aktif dipakai di VC A
- [ ] B. Hanya izinkan jika user tersebut punya role Admin/DJ untuk menarik bot ke VC B
- [ ] C. Pindah langsung ke VC B dan bawa antrian lama ke VC B
- [ ] D. Pindah ke VC B dan reset antrian lama

> **Notes / Keterangan:** 

### 8. Jika bot sedang **idle** (tidak ada lagu diputar, standby 24/7) di VC A, lalu ada user di VC B yang mengirim command `play`:
- [ ] A. Bot otomatis pindah dari VC A ke VC B untuk melayani user tersebut
- [x] B. Tolak dan minta user pindah ke VC A (atau ketik `leave` dulu)
- [ ] C. Pindah ke VC B hanya jika VC A sedang kosong tanpa manusia
- [ ] D. Pindah ke VC B jika user memiliki role DJ/Admin, selain itu tolak

> **Notes / Keterangan:** 

### 9. Saat bot masuk ke Voice Channel, apakah bot harus otomatis *self-deafen* (tuli mandiri)?
- [x] A. Ya, selalu *self-deafen* (hemat bandwidth & mencegah bot mendengar suara mic user)
- [ ] B. Tidak perlu *self-deafen*
- [ ] C. Dapat diatur lewat config (default aktif *self-deafen*)

> **Notes / Keterangan:** 

### 10. Jika koneksi internet laptop/server sempat putus sebentar atau Discord Voice server drop, bagaimana bot merespons?
- [x] A. Auto-reconnect otomatis dengan exponential backoff dan lanjutkan standby/playback di VC
- [ ] B. Auto-reconnect ke Gateway Discord saja, masuk VC hanya saat dipanggil ulang
- [ ] C. Auto-reconnect maksimal X kali percobaan, lalu kirim pesan error ke channel log/text terakhir

> **Notes / Keterangan:** 

---

## Bagian 2: Command Interface — Prefix, Slash & Interaksi (Pertanyaan 11–20)

### 11. Jenis command apa saja yang ingin Anda dukung sejak awal?
- [x] A. Keduanya (*Hybrid*): Slash command (`/play`) dan Prefix command (`!play`) berfungsi penuh
- [ ] B. Utamakan Slash command (`/play`), Prefix hanya sebagai cadangan sederhana
- [ ] C. Utamakan Prefix command (`!play`), Slash hanya untuk setting/admin
- [ ] D. Hybrid penuh, tapi admin bisa mematikan mode prefix atau slash per server

> **Notes / Keterangan:** 

### 12. Untuk mode Prefix command, simbol prefix default apa yang Anda inginkan?
- [ ] A. `!` (contoh: `!play`)
- [ ] B. `.` (contoh: `.play`)
- [ ] C. `?` (contoh: `?play`)
- [ ] D. `m!` atau custom lain (tulis di Notes)

> **Notes / Keterangan:`v!`** 

### 13. Apakah prefix perlu bisa diubah secara dinamis per server lewat command?
- [x] A. Cukup statis lewat `.env` / file config saja
- [ ] B. Ya, bisa diubah langsung lewat command (misal `/setprefix <simbol>`) dan disimpan persisten
- [ ] C. Bisa diubah lewat command sekaligus mendukung mention bot (`@NamaBot play ...`) sebagai prefix alternatif

> **Notes / Keterangan:** 

### 14. Apakah Anda ingin command singkat (*aliases*) untuk prefix command?
- [x] A. Ya, alias lengkap standar bot musik (`!p` = play, `!s` = skip, `!q` = queue, `!dc` = leave, `!np` = nowplaying)
- [ ] B. Alias minimal saja (`!p` dan `!s`)
- [ ] C. Tidak perlu alias, cukup nama command utuh agar rapi

> **Notes / Keterangan:** 

### 15. Bahasa utama apa yang dipakai bot untuk membalas chat, tombol, dan pesan error?
- [ ] A. Bahasa Inggris penuh (konsisten dengan `You are not in a voice channel` & `Started playing ...`)
- [ ] B. Campuran natural (pesan wajib pakai Inggris, pesan tambahan/kreatif pakai Bahasa Indonesia atau bilingual)
- [ ] C. Bahasa Indonesia penuh (kecuali teks wajib yang Anda minta dalam Bahasa Inggris)
- [x] D. Dapat diganti lewat setting bahasa (`en` / `id`)

> **Notes / Keterangan:default en** 

### 16. Bagaimana format tampilan balasan utama `Started playing [nama music](link music)` yang Anda sukai?
- [ ] A. Plain text persis seperti contoh: `Started playing [Prom Queen by Beach Bunny](https://open.spotify.com/track/3frZl6bno6us1TLjr6PZ4h)`
- [ ] B. Embed minimalis berisi teks persis `Started playing [Title](URL)` tanpa banyak field tambahan
- [x] C. Embed lengkap dengan thumbnail cover lagu, durasi, dan info siapa yang request
- [ ] D. Plain text untuk status `Started playing ...`, tapi tetap rapi dengan tombol kontrol/auto-leave di bawahnya

> **Notes / Keterangan:** 

### 17. Jika memakai format plain text dengan link Markdown `[Nama](https://...)`, Discord sering memunculkan kotak preview link (OG embed) otomatis di bawah teks. Bagaimana sikap Anda?
- [ ] A. Matikan/suppress link preview otomatis (`MessageFlags::SUPPRESS_EMBEDS`) agar chat bersih dan fokus ke teks + tombol
- [ ] B. Biarkan preview link Discord muncul apa adanya
- [ ] C. Gunakan Embed bot sendiri saja supaya rapi dan terstruktur

> **Notes / Keterangan:*saya belum mengerti.. best practice nya sepertinya C.. jika iya maka C* 

### 18. Untuk prompt di bawah pesan `Started playing ...`, teks kreatif mana yang paling sesuai selera Anda?
- [ ] A. `"Should I leave the voice channel after the music / playlist ends? (Ignore to keep me chilling 24/7)"`
- [ ] B. `"Leave after music / playlist ends? Ignore this if you want me to stay in voice 24/7."`
- [ ] C. `"Auto-leave once the queue finishes? Leave untouched to keep the 24/7 vibe going."`
- [ ] D. `"Keluar otomatis setelah lagu / playlist habis? Abaikan pesan ini agar bot tetap stay di voice 24/7."`
- [ ] E. Punya ide kalimat sendiri (tulis persis di Notes)

> **Notes / Keterangan:random, pakai semuanya berdasarkan bahasa yg sedang digunakan** 

### 19. Bagaimana cara user menjawab pilihan `Yes` / `No` pada prompt auto-leave tersebut?
- [x] A. Tombol interaktif Discord (Button `Yes` berwarna hijau/merah & `No` abu-abu) — paling modern & cepat
- [ ] B. Emoji reaction pada pesan (`✅` / `❌`)
- [ ] C. Tombol interaktif Discord + opsional command teks `/autoleave on|off` sebagai cadangan
- [ ] D. Select menu dropdown

> **Notes / Keterangan:** 

### 20. Kapan prompt *"leave after music / playlist end"* ini harus dimunculkan oleh bot?
- [ ] A. Setiap kali `play` dipanggil saat bot baru masuk VC atau memulai sesi/lagu baru dari kondisi idle
- [ ] B. Setiap kali command `play` berhasil menambahkan lagu/playlist (termasuk saat antrian sudah berjalan)
- [ ] C. Hanya muncul 1 kali per sesi VC (ketika status auto-leave belum pernah diset atau baru mulai main)
- [ ] D. Selalu muncul tepat di bawah pesan `Started playing ...` dengan status tombol yang mencerminkan kondisi aktif saat ini

> **Notes / Keterangan:best practicenya seperti apa? pilih best practicenya** 

---

## Bagian 3: Perilaku Prompt Auto-Leave & Notifikasi Chat (Pertanyaan 21–28)

### 21. Berapa lama tombol `Yes` / `No` pada prompt auto-leave tetap aktif dan bisa diklik?
- [ ] A. Aktif terus selama sesi pemutaran berlangsung (bisa diubah kapan saja sebelum lagu habis)
- [ ] B. Aktif selama 5 menit; jika diabaikan setelah 5 menit dianggap `No` (tetap stay 24/7) dan tombol dinonaktifkan
- [x] C. Aktif selama 1 menit; jika diabaikan dianggap `No` dan prompt dihapus/di-disable
- [ ] D. Aktif hingga lagu yang bersangkutan selesai

> **Notes / Keterangan:** 

### 22. Apa yang terjadi pada pesan prompt setelah user mengklik `Yes` atau `No`?
- [ ] A. Pesan di-edit untuk menampilkan status pilihan terbaru (misal: *"Auto-leave enabled — I'll leave when the music ends"*) dan tombol bisa di-toggle ulang
- [x] B. Pesan di-edit menampilkan konfirmasi pilihan lalu kedua tombol di-disable/dihapus
- [ ] C. Bot mempertahankan pesan asli dan mengirim balasan ephemeral (hanya terlihat oleh pengklik) sebagai konfirmasi
- [ ] D. Pesan prompt dihapus dan diganti notifikasi singkat

> **Notes / Keterangan:** 

### 23. Siapa saja yang boleh menekan tombol `Yes` / `No` pada prompt auto-leave?
- [ ] A. Siapa saja yang memiliki Role yang diizinkan (dan berada di VC yang sama)
- [x] B. Hanya user yang mengirim command `play` tersebut (ditambah Admin/Owner)
- [ ] C. Hanya user dengan Role DJ / Admin
- [ ] D. Siapa saja yang ada di VC yang sama

> **Notes / Keterangan:** 

### 24. Misalkan user sempat klik `Yes` (bot akan keluar setelah lagu habis), lalu sebelum lagu habis ada user lain menambahkan lagu baru via `play`. Bagaimana status auto-leave-nya?
- [ ] A. Status `Yes` tetap aktif (bot akan keluar setelah lagu baru/seluruh antrian benar-benar habis), kecuali diubah lagi ke `No`
- [x] B. Status auto-leave otomatis di-reset ke default `No` (tetap 24/7) setiap ada penambahan lagu baru
- [x] C. Memunculkan prompt baru lagi untuk konfirmasi ulang
- [ ] D. Mengikuti status tombol terakhir yang ditekan di pesan terbaru

> **Notes / Keterangan: Status auto-leave otomatis di-reset ke default `No` (tetap 24/7) dan Memunculkan prompt baru lagi untuk konfirmasi ulang** 

### 25. Untuk pesan error seperti `You are not in a voice channel` atau akses role ditolak, bagaimana visibilitasnya di chat?
- [x] A. Untuk slash command pakai *ephemeral* (hanya dilihat pengirim); untuk prefix command balas normal lalu auto-delete setelah beberapa detik
- [ ] B. Selalu balas normal di channel (terlihat semua orang) dan biarkan di riwayat chat
- [ ] C. Selalu balas normal di channel dan auto-delete setelah 10–15 detik agar channel tidak kotor
- [ ] D. Sama seperti B untuk `You are not in a voice channel`, tapi *ephemeral* untuk error lainnya

> **Notes / Keterangan:** 

### 26. Saat bot berpindah otomatis ke lagu berikutnya di dalam antrian/playlist, apakah bot harus mengirim pesan `Started playing ...` lagi di chat?
- [ ] A. Ya, selalu kirim `Started playing [Nama](Link)` setiap lagu baru mulai diputar
- [ ] B. Kirim hanya saat lagu pertama dimulai atau dipanggil manual via `play`, lagu lanjutan playlist cukup sunyi atau edit pesan sebelumnya
- [x] C. Ya, kirim pesan baru setiap ganti lagu, dan otomatis hapus pesan `Started playing` lagu sebelumnya agar tidak spam
- [x] D. Dapat di-toggle lewat setting server (`/announce on|off`)

> **Notes / Keterangan:** 

### 27. Apakah pesan status `Started playing` atau `Queue` lama sebaiknya dibersihkan otomatis?
- [ ] A. Tidak usah dihapus, biarkan sebagai riwayat lagu yang pernah diputar
- [x] B. Hapus pesan `Started playing` sebelumnya saat lagu baru mulai (keep channel clean)
- [ ] C. Hapus otomatis setelah seluruh queue selesai

> **Notes / Keterangan:** 

### 28. Apakah bot boleh dipanggil di text channel mana saja, atau perlu pembatasan text channel?
- [x] A. Bebas di text channel mana saja tempat bot punya izin membaca & mengirim pesan
- [ ] B. Bisa dibatasi hanya ke text channel tertentu lewat konfigurasi (misal `#music-commands`)
- [ ] C. Bebas di mana saja, kecuali fitur admin yang dibatasi ke channel khusus

> **Notes / Keterangan:** 

---

## Bagian 4: Sumber Musik — YouTube, Spotify & Pencarian (Pertanyaan 29–40)

### 29. Selain paste link YouTube/Spotify, apakah command `play` juga perlu mendukung pencarian teks/judul lagu?
- [x] A. Ya, `play` bisa terima link URL maupun kata kunci judul lagu (contoh: `/play prom queen beach bunny`)
- [ ] B. Cukup link URL YouTube & Spotify saja dulu (jika bukan URL, tolak dengan pesan error)
- [ ] C. URL di `play`, dan buat command terpisah `/search` untuk pencarian kata kunci

> **Notes / Keterangan:** 

### 30. Jika pencarian kata kunci didukung, bagaimana cara kerjanya?
- [ ] A. Langsung ambil hasil teratas #1 dan putar otomatis (seperti Jockie/FredBoat)
- [ ] B. Tampilkan 5 hasil teratas dalam select menu / tombol agar user memilih dulu
- [x] C. Default langsung putar hasil #1 di `play`, sementara `search` menampilkan 5 pilihan

> **Notes / Keterangan:** 

### 31. Jenis link YouTube apa saja yang harus didukung?
- [x] A. Semua: Video standar (`youtube.com/watch`, `youtu.be`), `music.youtube.com`, Shorts, Playlist, dan Live Stream
- [ ] B. Video standar, `music.youtube.com`, dan Playlist saja (tanpa Shorts/Live)
- [ ] C. Video standar dan `music.youtube.com` saja (single track dulu)
- [ ] D. Semua di opsi A, dengan opsi membatasi durasi/live stream di config

> **Notes / Keterangan:** 

### 32. Jenis link Spotify apa saja yang harus didukung?
- [ ] A. Track tunggal saja (`open.spotify.com/track/...`)
- [ ] B. Track, Playlist, dan Album (`track`, `playlist`, `album`)
- [ ] C. Track, Playlist, Album, dan Artist Top Tracks
- [x] D. Semua termasuk Podcast Episode (jika tersedia di YouTube)

> **Notes / Keterangan:** 

### 33. Untuk membaca metadata link Spotify (judul, artis, daftar lagu playlist), pendekatan mana yang Anda inginkan?
- [ ] A. Gunakan **Spotify Developer API** resmi (`Client ID` & `Client Secret` di `.env`) — paling stabil dan mendukung playlist besar
- [ ] B. Tanpa API key (*scraping* metadata/embed halaman Spotify) — lebih praktis tapi rawan berubah & terbatas jumlah lagu playlist
- [x] C. **Hybrid**: gunakan Spotify API jika kredensial diisi di `.env`, dan fallback ke metadata scraper jika belum diisi

> **Notes / Keterangan:** 

### 34. Saat memutar track Spotify melalui audio YouTube, preferensi pencocokan seperti apa yang paling Anda inginkan?
- [x] A. Utamakan hasil YouTube Music / video "Topic" / Audio resmi agar tidak ada suara intro/outro video klip
- [ ] B. Hasil pencarian YouTube standar (`ytsearch1:<artist> - <title>`)
- [ ] C. Utamakan pencarian audio resmi (`<artist> - <title> official audio`), fallback ke hasil teratas jika tidak ada

> **Notes / Keterangan:** 

### 35. Bagaimana penanganan jika user memasukkan link Playlist YouTube/Spotify yang sangat besar (misal 100–500 lagu)?
- [ ] A. Masukkan lagu pertama segera agar langsung bunyi, lalu muat sisa lagu di background secara *lazy/async*
- [ ] B. Batasi maksimal jumlah lagu per playlist (misal maks 50 atau 100 lagu) agar RAM & proses resolve tetap ringan
- [x] C. Kombinasi A + B (lagu pertama langsung jalan, sisanya dimuat bertahap sampai batas maksimal yang bisa dikonfigurasi)
- [ ] D. Muat semua lagu tanpa batas

> **Notes / Keterangan:sepertinya best practicenya yg c** 

### 36. Apakah Anda butuh sumber audio tambahan selain YouTube & Spotify?
- [x] A. Tidak, fokus ke YouTube & Spotify saja agar stabil dan ringan
- [ ] B. Tambahkan SoundCloud
- [ ] C. Tambahkan Direct Audio URL / Radio Stream (`.mp3`, `.ogg`, `.m3u8`, Icecast)
- [ ] D. Ya, butuh SoundCloud + Direct Audio URL / Radio Stream

> **Notes / Keterangan:** 

### 37. YouTube sering memblokir IP server VPS/Cloud ("Sign in to confirm you're not a bot"). Bagaimana Anda ingin menangani ini?
- [ ] A. Sediakan dukungan opsional file `cookies.txt` & PO-token di konfigurasi `yt-dlp` sejak awal
- [ ] B. Belum perlu sekarang karena dijalankan di laptop lokal dulu, tambahkan nanti jika pindah VPS
- [ ] C. Cukup sediakan mekanisme argumen ekstra `yt-dlp` di `.env` / config

> **Notes / Keterangan:saya belum mengerti hal ini.. saya mengikuti best practicenya dari kamu saja** 

### 38. Jika ada link yang private, region-locked, dihapus, atau gagal di-resolve saat diputar di tengah antrian, apa yang harus dilakukan bot?
- [x] A. Kirim pesan error singkat di chat lalu otomatis skip ke lagu berikutnya di antrian
- [ ] B. Skip diam-diam tanpa spam chat (kecuali jika satu-satunya lagu yang diminta gagal)
- [ ] C. Hentikan seluruh antrian dan tunggu perintah user

> **Notes / Keterangan:** 

### 39. Apakah perlu batas durasi maksimal per lagu (untuk mencegah orang memasukkan video 10 jam tanpa sengaja)?
- [ ] A. Tidak ada batas durasi (bebas putar lagu/mix berapapun panjangnya)
- [x] B. Ya, batasi maksimal durasi lagu (misal 1 jam atau 2 jam) yang bisa diatur di config
- [ ] C. Hanya batasi untuk non-Admin; Admin/Owner boleh memutar durasi bebas

> **Notes / Keterangan:** 

### 40. Apakah bot harus mencegah penambahan lagu yang sama persis (*duplicate track*) ke dalam antrian yang sedang aktif?
- [ ] A. Boleh duplikat (user mungkin memang ingin memutar lagu yang sama dua kali)
- [ ] B. Cegah duplikat secara default dan beri pesan pemberitahuan
- [x] C. Boleh duplikat, tapi sediakan command `/removedupes` untuk membersihkan antrian

> **Notes / Keterangan:** 

---

## Bagian 5: Kontrol Playback, Queue & Kualitas Audio (Pertanyaan 41–52)

### 41. Selain `play`, fitur kontrol musik dasar apa saja yang wajib ada di versi pertama (v1)?
- [ ] A. Minimalis: `play`, `pause`, `resume`, `skip`, `stop`, `leave`, `queue`
- [ ] B. Standar lengkap: semua di A + `nowplaying`, `loop`, `shuffle`, `clear`, `remove`
- [ ] C. Power user: semua di B + `volume`, `seek`, `move`, `skipto`, `replay`
- [ ] D. Cukup `play`, `skip`, `stop`, `leave` dulu

> **Notes / Keterangan:** 

### 42. Apakah pesan `Started playing ...` perlu dilengkapi tombol kontrol pemutar (`⏯ Pause/Resume`, `⏭ Skip`, `⏹ Stop`, `🔁 Loop`) selain tombol `Yes/No` auto-leave?
- [ ] A. Jangan dicampur — hanya tombol `Yes` / `No` untuk auto-leave agar pesan bersih dan fokus ke alur Anda
- [x] B. Ya, gabungkan tombol kontrol musik dengan baris kedua khusus prompt auto-leave `Yes` / `No`
- [ ] C. Tombol kontrol musik hanya muncul lewat command `/panel` atau `/nowplaying`, bukan di pesan `Started playing`

> **Notes / Keterangan:** 

### 43. Apa perbedaan perilaku antara command `stop` dan `leave` yang Anda inginkan?
- [x] A. `stop` menghentikan lagu & mengosongkan antrian tetapi **tetap stay** di VC (kecuali auto-leave aktif); `leave` langsung keluar dari VC
- [ ] B. `stop` langsung menghentikan lagu dan keluar dari VC (sama seperti `leave`)
- [ ] C. `stop` hanya menghentikan lagu tanpa mengosongkan antrian

> **Notes / Keterangan:** 

### 44. Jika bot sedang memutar lagu dan user mengirim `/play <link baru>`, bagaimana perilakunya?
- [x] A. Masukkan lagu baru ke akhir antrian (*enqueue*) dan balas pesan `Added to queue [Nama](Link)`
- [ ] B. Masukkan ke akhir antrian, tapi tetap munculkan pesan konfirmasi dengan opsi auto-leave
- [ ] C. Langsung timpa/ganti lagu yang sedang diputar (*replace & play immediately*)

> **Notes / Keterangan:** 

### 45. Apakah perlu command khusus seperti `playnext` / `playtop` untuk menyelipkan lagu tepat setelah lagu yang sedang diputar?
- [x] A. Ya, sangat berguna (`playnext`)
- [ ] B. Tidak perlu di v1, cukup antrian FIFO biasa
- [ ] C. Tambahkan nanti di tahap P1

> **Notes / Keterangan:** 

### 46. Mode pengulangan (`loop`) apa saja yang perlu didukung?
- [x] A. Lengkap: `Off`, `Single Track` (ulang 1 lagu), dan `Queue` (ulang seluruh playlist terus-menerus 24/7)
- [ ] B. `Off` dan `Queue` saja
- [ ] C. Belum perlu `loop` di versi awal

> **Notes / Keterangan:** 

### 47. Apakah Anda membutuhkan fitur pengatur volume di bot (`/volume 1-100`)? *(Catatan: di `songbird`, mengubah volume lewat software membutuhkan decoding PCM yang memakai sedikit CPU ekstra dibanding passthrough Opus)*
- [ ] A. Tidak perlu — biarkan volume 100% default (user atur volume bot langsung dari klik-kanan Discord) agar CPU paling ringan
- [ ] B. Ya, tetap butuh command `/volume` dengan default volume tertentu (misal 50% atau 80%)
- [x] C. Opsional: sediakan fitur volume di config (bisa dimatikan jika ingin mode hemat CPU maksimum)

> **Notes / Keterangan:default nya adalah matikan fitur ini** 

### 48. Bagaimana preferensi kualitas audio (*bitrate*) untuk streaming ke Discord VC?
- [x] A. Standar tinggi & efisien: 96–128 kbps Opus (jernih untuk musik, ringan untuk CPU/bandwidth)
- [ ] B. Maksimum sesuai batas server Discord (hingga 96 kbps untuk server biasa / 128–384 kbps untuk boosted server)
- [ ] C. Hemat bandwidth: 64 kbps Opus

> **Notes / Keterangan:** 

### 49. Jika mengaktifkan mode `loop` lagu atau playlist 24/7, bagaimana cara pengelolaan cache audio agar tidak terus-terusan download ulang dari YouTube?
- [ ] A. Streaming langsung tiap putar (tidak menyimpan file lagu di disk, hemat storage)
- [x] B. Cache sementara di folder temp/RAM dengan batas ukuran maksimal (misal maks 500MB, auto-hapus LRU)
- [ ] C. Cache hanya untuk lagu yang sedang di-loop tunggal

> **Notes / Keterangan:batas sizenya kamu yg tentukan sesuai best practice** 

### 50. Untuk command `skip`, apakah langsung melewati lagu atau perlu voting (*vote-skip*) saat VC ramai?
- [x] A. Langsung skip (khusus untuk user yang lolos pengecekan Role)
- [ ] B. Vote-skip jika ada lebih dari X orang di VC, kecuali Role DJ/Admin bisa *force-skip*
- [ ] C. Peminta lagu (*requester*) & Role DJ bisa langsung skip; user lain perlu vote

> **Notes / Keterangan:** 

### 51. Apakah command `nowplaying` perlu menampilkan *progress bar* durasi lagu (contoh: `01:20 ▬▬▬🔘▬▬▬▬ 03:45`)?
- [x] A. Ya, tampilkan progress bar dan sisa waktu
- [ ] B. Cukup judul, link, requester, dan status loop/auto-leave
- [ ] C. Tidak terlalu penting untuk v1

> **Notes / Keterangan:** 

### 52. Apakah bot perlu fitur *saved custom playlist* internal (menyimpan daftar lagu di database bot untuk diputar cepat nanti)?
- [x] A. Tidak perlu — cukup pakai link playlist YouTube atau Spotify saja
- [ ] B. Ya, berguna untuk membuat daftar lagu favorit 24/7 milik server
- [ ] C. Simpan sebagai fitur opsional tahap lanjut (P1/P2)

> **Notes / Keterangan:** 

---

## Bagian 6: Role-Based Access Control (RBAC) & Keamanan Pemakaian (Pertanyaan 53–64)

### 53. Karena Anda ingin hanya role tertentu yang bisa memakai voice bot ini, model kontrol mana yang paling pas untuk Anda?
- [ ] A. **Whitelist Role Tunggal / Banyak Role:** Hanya user yang memiliki minimal 1 Role dari daftar `ALLOWED_ROLES` yang bisa memakai semua fitur musik
- [ ] B. **Tiered Roles (2 Tingkat):** Role *Member/Music* hanya bisa `play` & `queue`; Role *DJ/Admin* bisa `skip`, `stop`, `clear`, `leave`, dan ubah auto-leave
- [ ] C. **Semua Bisa Pakai, Kecuali Mode Lock:** Default siapa saja boleh, tapi Admin bisa mengunci akses ke role tertentu kapan saja
- [x] D. **Hanya 1 Role Khusus (misal `@DJ`):** Simpel, harus punya role tersebut untuk interaksi apa pun

> **Notes / Keterangan:** 

### 54. Bagaimana cara Anda ingin mengatur/mendaftarkan Role yang diizinkan tersebut?
- [ ] A. Cukup isi daftar **Role ID** di `.env` atau file konfigurasi lokal (`ALLOWED_ROLE_IDS=123,456`)
- [ ] B. Melalui command Discord langsung oleh Admin/Owner (misal `/role add @Music`, `/role remove @Music`, `/role list`) yang tersimpan permanen
- [x] C. **Kombinasi A + B:** Bisa baca default dari `.env`/config saat startup, dan bisa ditambah/hapus dinamis via command
- [ ] D. Mengandalkan menu bawaan Discord (*Server Settings → Integrations*) untuk slash command saja

> **Notes / Keterangan:** 

### 55. Apakah user dengan permission `Administrator` atau `Manage Server` di Discord otomatis boleh memakai bot meskipun tidak punya Role Musik khusus?
- [x] A. Ya, Administrator/Manage Server otomatis punya akses penuh
- [ ] B. Tidak — tetap wajib memiliki Role yang didaftarkan agar aturan benar-benar ketat
- [ ] C. Hanya `Server Owner` dan `Bot Owner` yang otomatis bypass, Admin lain tetap harus punya Role

> **Notes / Keterangan:** 

### 56. Apakah Anda sebagai **Bot Owner** (pemilik Discord App / ID user Anda di `.env`) harus selalu mendapat akses bypass penuh?
- [ ] A. Ya, selalu bypass semua pembatasan role & cooldown
- [x] B. Ya, termasuk akses ke command maintenance khusus owner (misal `/bot status`, `/bot reload`, `/bot shutdown`)
- [ ] C. Tidak perlu perlakuan khusus, ikuti role di server saja

> **Notes / Keterangan:** 

### 57. Command apa saja yang harus dikunci oleh pengecekan Role?
- [x] A. **Semua command musik & interaksi** (`play`, `queue`, `nowplaying`, `skip`, `stop`, tombol `Yes/No`, dll)
- [ ] B. Hanya command yang mengubah state VC/audio (`play`, `skip`, `pause`, `stop`, `leave`, tombol `Yes/No`); command baca seperti `queue` / `nowplaying` bebas untuk semua
- [ ] C. Hanya `play` & `leave` yang butuh role; jika sudah diputar, orang di VC boleh `skip`/`pause`

> **Notes / Keterangan:** 

### 58. Jika user yang **tidak memiliki Role yang diizinkan** mencoba memakai command bot, pesan apa yang harus diberikan?
- [ ] A. Pesan jelas: `"You don't have permission to use this music bot (required role missing)."`
- [ ] B. Pesan singkat Bahasa Indonesia: `"Kamu tidak memiliki role yang diizinkan untuk mengontrol musik bot."`
- [ ] C. Pesan tanpa menyebut detail role: `"Access denied."`
- [ ] D. Abaikan diam-diam untuk prefix command; balas ephemeral untuk slash command

> **Notes / Keterangan:sesuai dnegan bahasa en / in, bikin multiple answer 3-5 jawaban** 

### 59. Jika user **sudah punya Role yang diizinkan**, apakah untuk mengontrol playback (`skip`, `pause`, `stop`, `leave`, tombol `Yes/No`) mereka juga wajib berada di Voice Channel yang **sama** dengan bot?
- [x] A. Ya, wajib berada di VC yang sama dengan bot (mencegah orang di luar VC mengganggu yang sedang dengar lagu), kecuali Admin/Owner
- [ ] B. Tidak perlu di VC yang sama selama memiliki Role yang diizinkan
- [ ] C. Khusus command `leave` oleh Admin boleh dari luar VC, lainnya harus di VC yang sama

> **Notes / Keterangan:** 

### 60. Jika bot sudah berada di VC A dan user yang punya Role sedang berada di VC B (berbeda), lalu user mengirim `skip` atau `pause`:
- [x] A. Tolak dengan pesan `"You must be in the same voice channel as the bot."`
- [ ] B. Izinkan jika user punya Role Admin/DJ
- [ ] C. Tetap izinkan selama punya Role

> **Notes / Keterangan:** 

### 61. Apakah Anda ingin membatasi bot agar hanya mau masuk ke Voice Channel tertentu (VC Whitelist), bukan semua VC di server?
- [x] A. Bebas masuk ke VC mana saja selama user punya Role yang diizinkan
- [ ] B. Ya, sediakan opsi whitelist VC ID tertentu (misal hanya boleh di VC `#Music Lounge` & `#AFK Radio`)
- [ ] C. Bisa dibatasi lewat setting per server (default bebas semua VC)

> **Notes / Keterangan:** 

### 62. Apakah perlu *rate-limiting / cooldown* per user (misal maksimal 1 command setiap 3 detik atau antrian maksimal X lagu per user)?
- [x] A. Ya, berikan cooldown ringan (misal 2–3 detik) untuk mencegah spam command
- [ ] B. Tidak perlu cooldown karena hanya dipakai oleh role tertentu/teman sendiri
- [ ] C. Cooldown hanya untuk non-Admin, dan batasi maks lagu per user di queue jika perlu

> **Notes / Keterangan:** 

### 63. Apakah perlu fitur *blacklist user* (memblokir user tertentu meski dia punya Role yang diizinkan)?
- [ ] A. Tidak perlu
- [ ] B. Ya, sediakan daftar user blacklist via config atau command Admin
- [x] C. Cukup nanti di tahap lanjutan

> **Notes / Keterangan:** 

### 64. Jika bot dipakai di lebih dari 1 server, apakah konfigurasi Role dan Prefix disimpan per server (*per-guild*) atau global?
- [ ] A. Per-guild (setiap server punya daftar Role ID & prefix sendiri)
- [x] B. Global 1 config saja (karena hanya dipakai di 1 server)
- [ ] C. Per-guild di database/file, dengan nilai fallback global dari `.env`

> **Notes / Keterangan:** 

---

## Bagian 7: Arsitektur Teknis Rust, Audio Engine & Storage (Pertanyaan 65–74)

### 65. Pilihan arsitektur audio Rust mana yang paling Anda preferensikan?
- [ ] A. **All-in-One Rust (`songbird` + `yt-dlp` + `ffmpeg`)** — 1 proses bot utama yang ringan, tanpa perlu menjalankan server Java/Lavalink terpisah (sangat ideal untuk laptop & VPS kecil)
- [ ] B. **Bot Rust + Lavalink / NodeLink terpisah** — manajemen filter/Spotify plugin terpusat di Lavalink, tetapi butuh RAM lebih besar untuk runtime Lavalink
- [x] C. Serahkan keputusan teknis terbaik ke AI berdasarkan target RAM paling ringan dan kemudahan 24/7

> **Notes / Keterangan:** 

### 66. Untuk library Discord Rust-nya, mana yang Anda pilih?
- [x] A. `serenity` + `poise` (paling matang, dokumentasi lengkap, hybrid slash+prefix bawaan, integrasi resmi dengan `songbird`)
- [ ] B. `twilight` + `songbird` (lebih low-level dan modular, lebih banyak boilerplate)
- [x] C. Ikuti rekomendasi `serenity` + `poise`

> **Notes / Keterangan:** 

### 67. Untuk menyimpan setting persisten (daftar Role, prefix, state auto-leave/rejoin, playlist), teknologi storage apa yang paling Anda inginkan?
- [ ] A. **File config lokal (`config.toml` / `data.json`) + `.env`** — tidak butuh setup database sama sekali, mudah dibaca/edit manusia
- [ ] B. **SQLite embedded (`sqlx` / `rusqlite`)** — 1 file database lokal, sangat cepat, aman dari korupsi data saat listrik mati/crash
- [ ] C. **`.env` saja (stateless)** — tidak ada state yang disimpan ke disk, semua setting di `.env`
- [ ] D. PostgreSQL eksternal

> **Notes / Keterangan:local / pakai internal.. tapi saya belum tahu lebih best practice yg a atau b.. kamu yg tentukan** 

### 68. Karena YouTube sering mematahkan versi `yt-dlp` lama, bagaimana strategi pembaruan `yt-dlp` yang Anda inginkan?
- [ ] A. Update otomatis saat container Docker dibangun atau lewat cron/jadwal berkala (`yt-dlp -U`)
- [ ] B. Tambahkan command khusus Bot Owner di Discord (misal `/update-ytdlp`) untuk update langsung tanpa restart bot
- [ ] C. Update manual saja oleh Anda di laptop/server saat pemutaran YouTube mulai error
- [ ] D. Kombinasi A + B

> **Notes / Keterangan:saya belum tahu lebih best practice. kamu yg tentukan** 

### 69. Apakah di laptop Windows Anda saat ini sudah terpasang Rust (`cargo`/`rustc`), `ffmpeg`, dan `yt-dlp`, atau belum?
- [ ] A. Sudah terpasang semua dan siap compile langsung di Windows
- [ ] B. Baru ada sebagian / belum terpasang semua — perlu panduan instalasi singkat di Windows
- [ ] C. Saya rencananya ingin build & run langsung lewat Docker Desktop di Windows agar tidak mengotori sistem
- [x] D. Belum dicek, tolong bantu cek nanti saat masuk fase implementasi

> **Notes / Keterangan:** 

### 70. Berapa target anggaran RAM maksimum yang ideal menurut Anda saat bot berjalan 24/7?
- [x] A. Serendah mungkin (< 50–100 MB saat idle, < 200 MB saat aktif streaming)
- [x] B. Cukup di bawah 300–500 MB (aman untuk VPS murah 512MB–1GB RAM)
- [x] C. Bebas di bawah 1 GB selama sangat stabil dan tidak pernah memory leak

> **Notes / Keterangan:saya setuju pada semua jawaban** 

### 71. Apakah Anda membutuhkan endpoint HTTP `/health` (atau port monitoring kecil) untuk pengecekan status container Docker / Uptime Kuma?
- [x] A. Ya, buat endpoint HTTP super ringan (misal `GET /health` mengembalikan `200 OK` + status koneksi Discord)
- [ ] B. Tidak perlu HTTP server; cukup healthcheck via proses CLI / log saja
- [ ] C. Opsional bisa diaktifkan/matikan lewat `.env`

> **Notes / Keterangan:** 

### 72. Kebutuhan logging & debugging apa yang Anda inginkan?
- [ ] A. Console log terstruktur (`tracing`) dengan level yang bisa diatur via `RUST_LOG` (`info`, `debug`, `error`)
- [ ] B. Console log + tulis ke file log harian (rotating log file) agar mudah dicek saat bot ditinggal semalaman
- [ ] C. Log standar ke stdout/stderr saja (cocok untuk `docker logs` dan `journalctl`)
- [ ] D. Log ke stdout sekaligus kirim alert error kritis ke channel Discord khusus / DM Owner

> **Notes / Keterangan:saya belum tahu lebih best practice. kamu yg tentukan** 

### 73. Apakah bot perlu mengubah status aktivitas Discord (*Rich Presence*, misal `"Listening to Prom Queen"` atau `"24/7 Ready"`) secara otomatis?
- [x] A. Ya, tampilkan judul lagu yang sedang diputar, dan kembali ke status idle (misal `"Listening to 24/7 requests"`) saat antrian kosong
- [ ] B. Status statis saja (misal `"Playing /play | 24/7"`)
- [ ] C. Tidak usah atur status aktivitas

> **Notes / Keterangan:buat variasi sebanyak mungkin agar menarik dan takmembosankan** 

### 74. Bagaimana penanganan jika terjadi error fatal / panic pada thread pemutar audio?
- [ ] A. Task audio yang gagal diisolasi per guild agar tidak mematikan seluruh bot, lalu kirim pesan error ke channel
- [ ] B. Bot otomatis restart bersih melalui supervisor (Docker `restart: unless-stopped` / `systemd`)
- [x] C. Kombinasi A + B (isolasi panic di Rust + supervisor auto-restart sebagai jaring pengaman)

> **Notes / Keterangan:** 

---

## Bagian 8: Deployment, Operasional & Workflow Pengembangan (Pertanyaan 75–85)

### 75. Di mana bot ini akan paling pertama Anda jalankan & uji coba?
- [x] A. Di laptop Windows secara langsung (native `.exe` / `cargo run`) terlebih dahulu
- [ ] B. Di Docker (Docker Desktop di Windows atau Docker Engine di Linux) sejak awal
- [ ] C. Langsung di Linux server / VPS (`systemd` atau Docker)
- [ ] D. Lokal Windows untuk testing, lalu langsung dipindahkan ke Docker Linux server untuk 24/7

> **Notes / Keterangan:** 

### 76. Jika nanti dijalankan di Linux server / VPS, arsitektur CPU apa yang kemungkinan dipakai?
- [x] A. `x86_64` / `amd64` (VPS standar Intel/AMD)
- [ ] B. `aarch64` / `arm64` (misal Oracle Cloud ARM, Raspberry Pi, atau AWS Graviton)
- [x] C. Keduanya / belum pasti (buat `Dockerfile` multi-arch friendly)

> **Notes / Keterangan:valid pertama saya jawab A, tapi pilihan C juga bagus** 

### 77. Kelengkapan Docker apa saja yang perlu kami buatkan di repository ini?
- [ ] A. `Dockerfile` multi-stage build (image hasil kecil & aman) + `docker-compose.yml` + `.dockerignore`
- [ ] B. Cukup `Dockerfile` dan `docker-compose.yml` standar
- [x] C. Lengkap dengan konfigurasi `restart: unless-stopped`, volume persisten untuk data/config/cookies, dan memory limit

> **Notes / Keterangan:** 

### 78. Apakah Anda juga ingin file/script pendukung untuk dijalankan tanpa Docker (Windows & Linux native)?
- [x] A. Ya, buatkan contoh unit file `systemd` untuk Linux dan script start `.ps1`/`.bat` untuk Windows
- [ ] B. Cukup `README.md` berisi perintah manual (`cargo run --release` / `./rdm-bot`)
- [ ] C. Hanya fokus ke Docker + perintah dasar Windows

> **Notes / Keterangan:** 

### 79. Terkait Discord Bot Token & konfigurasi di `.env`: apakah Anda sudah membuat aplikasi Bot di Discord Developer Portal?
- [ ] A. Sudah buat dan Token sudah dimasukkan ke `.env`
- [ ] B. Sudah buat aplikasinya, tapi belum cek setting *Intents* dan *Invite Permissions*
- [x] C. Belum buat sama sekali — nanti butuh panduan langkah demi langkah

> **Notes / Keterangan:bikin documentasi lengkap juga pada /docs agar kedepannya user lain bisa membuat secara mandiri dengan repo ini** 

### 80. Untuk mendukung **prefix command** (`!play`), Discord mewajibkan mengaktifkan `Message Content Intent` di Discord Developer Portal. Apakah Anda sudah mengaktifkannya?
- [ ] A. Sudah aktif
- [x] B. Belum tahu / belum aktif (ingatkan cara mengaktifkannya di panduan setup)
- [ ] C. Jika terlalu ribet, saya mau fokus ke Slash Command `/play` saja tanpa Message Content Intent

> **Notes / Keterangan:bikin documentasi lengkap juga pada /docs agar kedepannya user lain bisa membuat secara mandiri dengan repo ini** 

### 81. Apakah Anda membutuhkan dokumentasi panduan setup lengkap (`README.md`) mulai dari Discord Developer Portal, invite URL bot (Voice + Slash permissions), Spotify API, hingga cara deploy Docker?
- [x] A. Ya, wajib lengkap step-by-step agar mudah diikuti kapan saja
- [ ] B. Cukup ringkasan teknis singkat dan daftar variabel `.env`
- [ ] C. Ya, sertakan juga troubleshooting error umum (misal error YouTube bot check / Opus / firewall UDP)

> **Notes / Keterangan:** 

### 82. Bagaimana preferensi workflow Git & CI/CD pada repository ini?
- [ ] A. Tidak perlu GitHub Actions/CI dulu — cukup `.gitignore` yang aman (melindungi `.env`, `target/`, `cookies.txt`)
- [ ] B. Sertakan `.gitignore` + GitHub Actions dasar (`cargo check`, `cargo clippy`, `cargo test`)
- [x] C. Lengkap dengan GitHub Actions build & push Docker image ke GHCR

> **Notes / Keterangan:** 

### 83. Seberapa ketat cakupan *automated testing* yang Anda harapkan dalam kode Rust-nya nanti?
- [ ] A. Unit test untuk logika inti (parsing URL YouTube/Spotify, state flag auto-leave, queue, validasi Role RBAC)
- [ ] B. Test lengkap termasuk integration test & mocking Discord/media resolver
- [ ] C. Fokus ke fitur berjalan lancar dulu + test minimal pada bagian kritis

> **Notes / Keterangan:saya belum tahu lebih best practice. kamu yg tentukan** 

### 84. Bagaimana pendekatan pengerjaan kode yang Anda inginkan setelah Final PRD disetujui?
- [ ] A. **MVP dulu (P0):** fokus agar `/play`, `!play`, validasi VC, `Started playing`, prompt `Yes/No` 24/7, dan RBAC Role langsung bisa dites secepatnya, baru tambah fitur P1
- [ ] B. **Langsung lengkap (P0 + P1):** bangun semua kontrol musik, storage, loop, dan docker sekaligus baru dites
- [ ] C. Bertahap per milestone (Milestone 1: Core Bot & Voice → Milestone 2: Spotify & Auto-leave UI → Milestone 3: RBAC & Docker)

> **Notes / Keterangan:saya belum tahu lebih best practice. kamu yg tentukan** 

### 85. Jika harus memilih satu prioritas tertinggi ketika terjadi *trade-off* teknis selama pengembangan, mana yang paling penting bagi Anda?
- [1] A. **Stabilitas 24/7** (anti-crash, anti-disconnect, auto-reconnect kuat)
- [4] B. **Keringanan Resource** (RAM & CPU sekecil mungkin agar laptop/VPS tetap adem)
- [2] C. **Kemudahan Pemakaian & Tampilan Chat** (UX rapi, cepat merespons, mudah diatur oleh user/admin)
- [3] D. **Kemudahan Maintenance & Deployment** (kode rapi, gampang di-update dan dijalankan di Windows/Linux/Docker)

> **Notes / Keterangan:pembuatan kode pakai skill ponytail ya agar tak ada fungsi yg kurang digunakan.. jadi 1 fungsi semaksimal mungkin dipakai dalam fitur2** 
