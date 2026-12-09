# Panduan Setup Bot Telegram

Panduan ini menjelaskan cara membuat dan menghubungkan **Bot Telegram** ke **WiFi Monitoring Dashboard Rumah** untuk menerima notifikasi peringatan real-time serta memantau jaringan langsung lewat menu tombol inline (`/menu`).

---

## 1. Buat Bot Baru di `@BotFather`

1. Buka aplikasi Telegram, cari akun resmi **`@BotFather`** (centang biru).
2. Kirim perintah:
   ```text
   /newbot
   ```
3. Masukkan **nama tampilan bot** (contoh: `WiFi Monitor Rumah`).
4. Masukkan **username bot** yang diakhiri kata `bot` (contoh: `wifimonitor_rumah_bot`).
5. `@BotFather` akan membalas dengan **HTTP API Token**, misalnya:
   ```text
   1234567890:AAHxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
   ```
   Simpan token ini secara rahasia — jangan dibagikan ke publik atau di-commit ke GitHub.

---

## 2. Dapatkan Chat ID Admin

Bot hanya akan mengirim notifikasi dan membalas perintah dari **Chat ID admin yang terdaftar** (pesan dari akun lain diabaikan otomatis).

1. Cari bot **`@userinfobot`** di Telegram, lalu tekan **Start**.
2. Catat angka pada baris **Id** (contoh: `123456789`).
3. Jika ada lebih dari satu admin (misalnya Ayah & Ibu), ulangi langkah di atas di akun Telegram masing-masing lalu gabungkan dengan koma:
   ```text
   123456789,987654321
   ```
4. **Penting:** Buka chat bot yang baru Anda buat di Langkah 1, lalu tekan tombol **Start** (`/start`) minimal sekali agar bot diizinkan mengirim pesan kepada Anda.

---

## 3. Pasang Token & Chat ID di `.env`

Buka file `.env` di folder proyek server:

```bash
cd /home/man_s/wifi-monitor
nano .env
```

Isi bagian Telegram:

```env
TELEGRAM_BOT_TOKEN=1234567890:AAHxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
TELEGRAM_ADMIN_CHAT_IDS=123456789
DASHBOARD_PUBLIC_URL=http://192.168.2.10:8090
```

Simpan file, lalu muat ulang container backend:

```bash
docker compose up -d backend
```

*(Anda juga bisa menambah atau mengubah daftar Chat ID admin langsung lewat dashboard di menu **Aturan & Laporan → Pengaturan Sistem** tanpa perlu restart container).*

---

## 4. Uji Koneksi Bot

1. Buka dashboard web (`http://<IP-SERVER>:8090`).
2. Masuk ke menu **Aturan & Laporan → Pengaturan Sistem**.
3. Pastikan status **Token Bot Telegram** bertuliskan `Terpasang di .env` dan centang **Aktifkan notifikasi Telegram**.
4. Klik tombol **Kirim Tes Telegram**.
5. Jika berhasil, bot akan mengirim pesan konfirmasi:
   > `✅ Tes Notifikasi WiFi Monitor Berhasil`

Anda juga bisa mengecek log backend untuk memastikan polling dan menu perintah terdaftar:

```bash
docker logs --tail 20 wifi-monitor-backend
```

Akan muncul baris:
- `Bot Telegram aktif mendengarkan perintah admin`
- `Menu perintah bot Telegram berhasil didaftarkan`

---

## 5. Cara Menggunakan Menu Tombol Telegram

Buka chat bot Anda lalu kirim `/menu` (atau klik tombol **Menu (☰)** di pojok kiri bawah Telegram → pilih `/menu`).

Bot akan menampilkan **Menu Utama** berupa tombol inline langsung di chat:

| Tombol | Fungsi |
|---|---|
| **📊 Status** | Status AdGuard Home, collector, jumlah perangkat online, query & pelanggaran hari ini, serta jumlah alert belum dibaca |
| **📱 Perangkat** | Daftar seluruh perangkat beserta tombol cepat untuk melihat detail aktivitas & domain terbaru per perangkat |
| **🚨 Hari Ini** | Ringkasan pelanggaran kategori terpantau hari ini |
| **🔔 Alert** | Daftar alert yang belum dibaca + tombol **✅ Tandai Semua Dibaca** (sinkron otomatis dengan lonceng dashboard) |
| **🔎 Cari Domain** | Masuk mode pencarian — cukup kirim nama domain/kata kunci (mis. `youtube.com` atau `slot`) tanpa mengetik `/cari` |

Setiap halaman dilengkapi tombol **`🔄 Refresh`** (memperbarui data di pesan yang sama) dan **`🏠 Menu`** (kembali ke menu utama dengan 1 klik).

### Tombol Cepat pada Notifikasi Alert
Saat perangkat mengakses domain kategori terlarang (mis. Pornografi, Judi Online, Malware & Phishing), bot mengirim peringatan berisi nama perangkat, IP, kategori, domain, waktu, dan tombol cepat:
- **🔍 Lihat detail** — menampilkan ringkasan aktivitas 24 jam perangkat tersebut.
- **✅ Tandai aman** — langsung memasukkan domain ke *whitelist* (daftar putih) & menandai alert sudah dibaca agar tidak memicu false positive lagi.
- **🏠 Menu** — membuka menu utama bot.

### Perintah Slash Alternatif
Semua fitur tetap bisa diakses lewat perintah slash jika diinginkan:
- `/menu` — buka menu tombol utama
- `/status` — kondisi sistem & perangkat online
- `/perangkat` — daftar perangkat & tombol detail
- `/hariini` — ringkasan pelanggaran hari ini
- `/alert` — alert yang belum dibaca
- `/cari <domain>` — cari perangkat yang pernah mengakses domain tertentu

---

## 6. Troubleshooting Singkat

- **Bot tidak membalas sama sekali:**
  - Pastikan Chat ID Anda sudah benar di `TELEGRAM_ADMIN_CHAT_IDS` (`.env` atau Pengaturan Sistem).
  - Pastikan centang **Aktifkan notifikasi Telegram** aktif di Dashboard → **Aturan & Laporan → Pengaturan Sistem**.
  - Pastikan server memiliki akses internet keluar ke `api.telegram.org`.
- **Tes Telegram gagal (`Forbidden: bot was blocked` / `chat not found`):**
  - Anda belum menekan **Start** di chat bot yang baru dibuat. Buka bot di Telegram, klik **Start**, lalu ulangi tes.
- **Notifikasi kategori tidak masuk ke Telegram:**
  - Cek menu **Aturan & Laporan → Kategori & Notifikasi** dan pastikan kolom **Notifikasi Telegram** dicentang pada kategori yang diinginkan.
  - Ingat ada jeda dedup default **10 menit** per perangkat per kategori untuk mencegah spam (bisa diubah di Pengaturan Sistem).
