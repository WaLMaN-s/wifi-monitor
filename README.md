# WiFi Monitoring Dashboard Rumah

Aplikasi pemantauan aktivitas DNS per perangkat di jaringan WiFi rumah secara lokal (tanpa mengirim data ke cloud), dibangun menggunakan **AdGuard Home** + **Backend Rust (Axum + SQLx SQLite)** + **Frontend React (Vite + TypeScript)** + **Bot Telegram Interaktif**.

---

## Fitur Utama

- **Pencatatan DNS Real-time (< 5 detik):** Polling query log AdGuard Home, penggabungan query berulang yang identik agar feed bersih, serta stream WebSocket ke dashboard.
- **Identifikasi Perangkat via MAC & IP:** Mengenali perangkat otomatis dari AdGuard Clients, DHCP leases, dan tabel ARP host, deteksi otomatis **MAC acak**, serta penamaan perangkat (mis. *HP Ayah*, *iPad Adik*).
- **Klasifikasi Kategori Otomatis + Label "Dugaan":**
  - Kategori bawaan: `Pornografi`, `Judi Online`, `Malware & Phishing`, `Media Sosial`, `Game`, `Streaming`, dan `Lainnya`.
  - Mendukung blocklist publik (pembaruan otomatis harian), daftar putih/hitam manual, serta deteksi kata kunci domain dengan label **Dugaan** (`config/custom/porn_keywords.txt` & `judol_keywords.txt`).
- **Notifikasi Pop-up Merah di Dashboard & Lonceng Alert:**
  - Pop-up langsung saat kategori terlarang diakses, penggabungan akses berulang 10 menit, opsi suara & tab browser berkedip, serta status belum dibaca persisten.
- **Alert & Bot Telegram Interaktif:**
  - Notifikasi ke admin dengan pembatasan frekuensi (dedup 10 menit per perangkat/kategori) dan tombol cepat **Lihat detail** & **Tandai aman** (langsung masuk whitelist).
  - Perintah bot: `/status`, `/perangkat`, `/hariini`, `/cari <domain>` (khusus Chat ID admin yang terdaftar).
- **Laporan & Retensi Otomatis:** Ringkasan per perangkat, ekspor CSV, dan pembersihan otomatis data lebih lama dari 30 hari (dapat diatur).

---

## Prasyarat

- Laptop/server Linux (Ubuntu 24.04) yang menyala 24 jam di jaringan rumah.
- Docker & Docker Compose v2 terpasang.
- Router kedua ber-OpenWrt di belakang modem ZTE F660 (lihat [docs/setup-router-opsi-c.md](docs/setup-router-opsi-c.md)).

---

## Cara Pasang Cepat

### 1. Siapkan Konfigurasi `.env`

```bash
cd /home/man_s/wifi-monitor
cp .env.example .env
nano .env
```

Isi minimal:
- `ADMIN_PASSWORD` (password login dashboard)
- `JWT_SECRET` (buat dengan `openssl rand -hex 32`)
- `ADGUARD_USERNAME` & `ADGUARD_PASSWORD` (sama dengan akun AdGuard Home yang akan Anda buat pada langkah wizard)
- `TELEGRAM_BOT_TOKEN` & `TELEGRAM_ADMIN_CHAT_IDS` (jika memakai notifikasi Telegram)

> **Catatan Port di Server:** Default Compose memakai port `3053` untuk AdGuard Web UI dan `8090` untuk Dashboard WiFi Monitor agar tidak bentrok dengan layanan web lain di port `80` atau `3000`.

### 2. Siapkan Laptop Server (Bebaskan Port 53 & Matikan Sleep)

```bash
sudo bash scripts/setup-laptop.sh
```

Script ini akan:
1. Mematikan `DNSStubListener` pada `systemd-resolved` sehingga port `53` bisa dipakai AdGuard Home.
2. Mengatur laptop tetap aktif walau tutup layar ditutup.
3. Membantu mengatur IP statis lewat `nmcli` dan aturan firewall lokal `ufw` (opsional).

### 3. Jalankan AdGuard Home & Backend Dashboard

```bash
docker compose up -d --build
```

### 4. Setup Awal AdGuard Home

1. Buka `http://<IP-LAPTOP>:3053` di browser.
2. Pada wizard AdGuard Home:
   - **Admin Web Interface:** biarkan port `3053`, dengarkan di semua interface (`0.0.0.0`).
   - **DNS Server:** port `53`, dengarkan di semua interface (`0.0.0.0`).
   - Buat username & password yang **sama persis** dengan `ADGUARD_USERNAME` & `ADGUARD_PASSWORD` di file `.env`.
3. Setelah selesai, jalankan ulang backend agar langsung login ke API AdGuard:
   ```bash
   docker compose restart backend
   ```
4. Buka Dashboard WiFi Monitor di `http://<IP-LAPTOP>:8090`.

### 5. Arahkan DNS dari Router OpenWrt (Opsi C)

Ikuti panduan lengkap di [docs/setup-router-opsi-c.md](docs/setup-router-opsi-c.md).

---

## Pencadangan (Backup)

Jalankan secara manual atau jadwalkan lewat `cron`:

```bash
bash scripts/backup.sh
```

File `.tar.gz` berisi snapshot SQLite, konfigurasi, `.env`, dan AdGuard Home akan disimpan di folder `backups/` (otomatis menyimpan 14 hari terakhir).

---

## Pengembangan Lokal (Tanpa Docker)

- **Backend (Rust):**
  ```bash
  cd backend
  cargo test
  cargo run
  ```
- **Frontend (Vite + React + TS):**
  ```bash
  cd frontend
  npm install
  npm run dev
  ```
# wifi-monitor
