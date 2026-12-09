# Monitor WiFi

Aplikasi pemantauan aktivitas DNS per perangkat di jaringan WiFi secara lokal (tanpa mengirim data ke cloud), dibangun menggunakan **AdGuard Home** + **Backend Rust (Axum + SQLx SQLite)** + **Frontend React (Vite + TypeScript)** + **Bot Telegram Interaktif**.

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
  - Notifikasi ke admin dengan pembatasan frekuensi (dedup 10 menit per perangkat/kategori) dan tombol cepat **Lihat detail**, **Tandai aman** (langsung masuk whitelist), & **Menu**.
  - Menu tombol inline interaktif (`/menu`) untuk navigasi 1 klik (`Status`, `Perangkat`, `Hari Ini`, `Alert`, `Cari Domain`) serta perintah `/status`, `/perangkat`, `/hariini`, `/alert`, `/cari <domain>` (khusus Chat ID admin yang terdaftar).
- **Marketplace Blocklist & Rule Pack + GitHub Bot:**
  - Halaman **Marketplace** di dashboard untuk memasang/menghapus paket blocklist & rule pack (whitelist edukasi/bank ID, pantau sosmed/game/streaming, anti-bypass DoH/VPN, judol Indonesia) dalam 1 klik.
  - Ditenagai **GitHub Marketplace Bot** (`.github/workflows/marketplace-bot.yml` & `marketplace-issue-bot.yml`) yang otomatis mengubah pengajuan lewat GitHub Issue menjadi Pull Request, memvalidasi URL/domain, memberi komentar laporan di PR, dan mem-publish ulang `marketplace/index.json`.
- **Laporan & Retensi Otomatis:** Ringkasan per perangkat, ekspor CSV, dan pembersihan otomatis data lebih lama dari 30 hari (dapat diatur).

---

## Cara Kerja & Arsitektur (Dengan Hardware Tambahan)

![Cara Kerja Monitor WiFi dengan Router OpenWrt dan Raspberry Pi](docs/images/cara-kerja-monitor-wifi.jpg)

1. **Modem ISP (`ZTE F660`) → Router Kedua (`OpenWrt`):** Terhubung lewat kabel LAN ke port WAN router OpenWrt. Router OpenWrt menjadi WiFi utama dan membagikan konfigurasi DHCP dengan alamat DNS diarahkan ke server pemantau.
2. **Trafik Internet vs Query DNS:** Trafik internet utama (YouTube, streaming, game, unduhan) tetap mengalir **langsung** lewat Router OpenWrt sehingga kecepatan internet tidak terbebani. Hanya **query DNS (port 53)** yang mampir ke **Raspberry Pi / Laptop Server**.
3. **Di dalam Server (24 Jam):** **AdGuard Home** menjawab query DNS dan mencatat log, lalu **Backend Rust + SQLite** mengambil log setiap beberapa detik, mencocokkan IP/MAC perangkat, mengklasifikasikan domain, dan mendeteksi pelanggaran.
4. **Pemantauan Admin:** Hasilnya langsung tampil secara real-time di **Dashboard Web (`:8090`)** (feed live, grafik, pop-up merah) dan dikirim ke **Bot Telegram Admin** lengkap dengan tombol menu interaktif (`/menu`).

---

## Panduan Setup Lengkap (`docs/`)

| Panduan | Keterangan |
|---|---|
| [docs/setup-raspberry-pi.md](docs/setup-raspberry-pi.md) | Instalasi server hemat listrik 24 jam di **Raspberry Pi** (OS 64-bit, Docker, IP statis, swap 2 GB, optimasi microSD) |
| [docs/setup-router-opsi-c.md](docs/setup-router-opsi-c.md) | Setup **Router Kedua OpenWrt** di belakang ZTE F660, DHCP DNS Option 6, redirect DNS port 53, dan blokir DoT/DoH |
| [docs/setup-telegram-bot.md](docs/setup-telegram-bot.md) | Cara buat **Bot Telegram** di `@BotFather`, ambil Chat ID admin, tes notifikasi, dan pakai menu tombol `/menu` |
| [docs/marketplace-bot.md](docs/marketplace-bot.md) | Cara kerja **Marketplace Blocklist/Rule Pack**, pengajuan pack via **GitHub Bot**, dan pengaturan registry |

---

## Prasyarat

- Server Linux 24 jam di jaringan lokal: **Laptop Linux** (Ubuntu 24.04) **atau** **Raspberry Pi** (Pi 3B+/4/5 dengan Raspberry Pi OS Lite 64-bit, lihat [docs/setup-raspberry-pi.md](docs/setup-raspberry-pi.md)).
- Docker & Docker Compose v2 terpasang.
- Router kedua ber-OpenWrt di belakang modem ZTE F660 (lihat [docs/setup-router-opsi-c.md](docs/setup-router-opsi-c.md)), atau router dengan pengaturan DNS DHCP yang bisa diubah.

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
- `TELEGRAM_BOT_TOKEN` & `TELEGRAM_ADMIN_CHAT_IDS` (jika memakai notifikasi & menu Bot Telegram — lihat [docs/setup-telegram-bot.md](docs/setup-telegram-bot.md))

> **Catatan Port di Server:** Default Compose memakai port `3053` untuk AdGuard Web UI dan `8090` untuk Dashboard Monitor WiFi agar tidak bentrok dengan layanan web lain di port `80` atau `3000`.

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
4. Buka Dashboard Monitor WiFi di `http://<IP-LAPTOP>:8090`.

### 5. Arahkan DNS dari Router OpenWrt (Opsi C)

Ikuti panduan lengkap di [docs/setup-router-opsi-c.md](docs/setup-router-opsi-c.md).

---

## Pemasangan di Raspberry Pi

Jika Anda ingin menjalankan server 24 jam yang hemat listrik menggunakan **Raspberry Pi (3B+ / 4 / 5)** dengan Raspberry Pi OS Lite 64-bit, ikuti panduan langkah demi langkah (persiapan OS, IP statis Ethernet, Docker, swap 2 GB untuk build Rust, optimasi microSD, dan troubleshooting) di:

👉 **[Panduan Setup Raspberry Pi (docs/setup-raspberry-pi.md)](docs/setup-raspberry-pi.md)**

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

---

## Adaptasi untuk Skala Lab Kampus / Perusahaan (Daftar Tugas)

Secara bawaan, proyek ini dirancang untuk jaringan WiFi rumah (~5–30 perangkat pada satu subnet LAN). Jika ingin mengadopsi atau mengembangkan proyek ini untuk **lab komputer kampus** atau **jaringan perusahaan**, berikut daftar tugas yang perlu dikerjakan sesuai skalanya:

### Tahap 1 — Skala 1 Lab Komputer / Kantor Kecil (~30–100 PC, 1 subnet)

Fondasi saat ini (AdGuard Home + Rust Axum + SQLite + React) masih dapat digunakan dengan beberapa peningkatan berikut:

- [ ] **Tingkatkan kapasitas Collector:** Naikkan `batch_limit` di `config/config.toml` atau ubah collector dari polling API menjadi pembacaan *streaming* file query log AdGuard agar tidak ada query terlewat saat puluhan PC aktif bersamaan.
- [ ] **Optimasi agregasi statistik di SQL:** Pindahkan perhitungan grafik 24 jam (di `backend/src/db/events.rs`) dari pemrosesan di memori menjadi `GROUP BY` langsung di query SQL.
- [ ] **Aktifkan pemblokiran & jadwal (mis. jam ujian/kuliah):** Skema tabel `schedules` dan kolom `categories.is_blocked` sudah tersedia di migrasi `0004_rules_settings.sql`; sambungkan ke API filtering AdGuard Home serta tambahkan UI pengaturan jadwal di frontend.
- [ ] **Perketat keamanan akses web:** Pasang reverse proxy **HTTPS** (Nginx/Caddy), batasi `CorsLayer` ke origin dashboard (ganti `CorsLayer::permissive()`), dan tambahkan *rate limiting* pada endpoint `/api/auth/login`.
- [ ] **Paksa DNS di router/firewall lab:** Terapkan aturan DNAT/redirect semua trafik port `53` ke server DNS lokal serta blokir DoT (port `853`), domain DoH populer, dan VPN di router lab (MikroTik/OpenWrt/pfSense).

### Tahap 2 — Skala Seluruh Kampus / Perusahaan (200+ perangkat, multi-VLAN)

Untuk skala institusi penuh dengan banyak gedung/VLAN, diperlukan perubahan arsitektur lebih lanjut:

- [ ] **Migrasi database ke PostgreSQL (+ TimescaleDB) atau ClickHouse:** Menggantikan SQLite agar sanggup menampung jutaan query DNS per hari dan banyak akses dashboard secara bersamaan.
- [ ] **Resolusi perangkat & identitas pengguna lintas VLAN:** Karena `/proc/net/arp` hanya bekerja pada 1 subnet yang sama dan PC lab dipakai bergantian, integrasikan pemetaan IP/MAC/User dengan **DHCP Server, MikroTik API, RADIUS, Captive Portal, atau Active Directory/LDAP**.
- [ ] **High Availability (HA) DNS:** Siapkan minimal **2 server DNS** (Primary + Secondary) dengan sinkronisasi konfigurasi agar koneksi internet kampus/kantor tidak lumpuh jika satu server bermasalah.
- [ ] **Multi-Admin & RBAC + Audit Log:** Tambahkan manajemen banyak akun admin dengan hak akses berbeda (mis. Admin IT pusat, Asisten Lab khusus ruangan tertentu, Auditor *read-only*) beserta catatan perubahan aturan.
- [ ] **Kanal notifikasi & integrasi eksternal:** Tambahkan opsi alert ke Email, Slack, Microsoft Teams, Webhook, atau ekspor log ke SIEM/Syslog.
- [ ] **Kebijakan privasi & tata kelola (UU PDP):** Sediakan kebijakan penggunaan jaringan tertulis (*Acceptable Use Policy*) dan pengaturan retensi log yang disetujui pihak kampus/perusahaan.
