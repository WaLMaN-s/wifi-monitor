# Panduan Setup di Raspberry Pi

Panduan ini menjelaskan cara memasang **WiFi Monitoring Dashboard Rumah** pada **Raspberry Pi** (Pi 3B+, Pi 4, atau Pi 5) sebagai server DNS hemat listrik yang menyala 24 jam.

Semua image Docker yang digunakan proyek ini (`adguard/adguardhome`, `node:22-alpine`, `rust:bookworm`, `debian:bookworm-slim`) sudah mendukung arsitektur **ARM64**.

![Cara Kerja WiFi Monitor Rumah dengan Router OpenWrt dan Raspberry Pi](images/arsitektur-hardware.jpg)

---

## 1. Spesifikasi & Rekomendasi Perangkat

| Komponen | Minimal | Disarankan |
|---|---|---|
| **Board** | Raspberry Pi 3B+ / Zero 2 W (1 GB RAM) | Raspberry Pi 4 / Pi 5 (≥ 2 GB RAM) |
| **Sistem Operasi** | Raspberry Pi OS Lite **64-bit** (Bookworm) | Raspberry Pi OS Lite **64-bit** (headless/tanpa desktop) |
| **Penyimpanan** | microSD 16 GB Class 10 / A1 | microSD 32 GB **A2 / High Endurance** atau SSD USB |
| **Koneksi Jaringan** | WiFi | **Kabel LAN (Ethernet)** langsung ke router agar latensi DNS rendah & stabil |
| **Adaptor Daya** | 5V 2.5A | Adaptor resmi 5V 3A (Pi 4) / 5V 5A (Pi 5) untuk mencegah microSD korup |

---

## 2. Persiapan Awal OS & IP Statis

1. Flash **Raspberry Pi OS Lite (64-bit)** menggunakan Raspberry Pi Imager (aktifkan SSH pada pengaturan Imager agar bisa dikonfigurasi tanpa monitor).
2. Sambungkan Raspberry Pi ke port LAN router menggunakan kabel Ethernet, lalu login via SSH:
   ```bash
   ssh <user>@<IP-PI>
   ```
3. Perbarui paket sistem:
   ```bash
   sudo apt update && sudo apt upgrade -y
   sudo apt install -y git curl ca-certificates
   ```
4. **Tetapkan IP Statis untuk Raspberry Pi** (pilih salah satu):
   - **Cara termudah (disarankan):** Atur **DHCP Static Lease / DHCP Binding** di router agar MAC address Ethernet Raspberry Pi selalu mendapat IP yang sama (mis. `192.168.2.10` atau `192.168.1.15`).
   - **Lewat `nmcli` di Raspberry Pi OS Bookworm:**
     ```bash
     nmcli connection show
     # Ganti "Wired connection 1", IP, gateway sesuai jaringan rumah Anda
     sudo nmcli connection modify "Wired connection 1" \
       ipv4.method manual \
       ipv4.addresses 192.168.2.10/24 \
       ipv4.gateway 192.168.2.1 \
       ipv4.dns "1.1.1.1,9.9.9.9"
     sudo nmcli connection up "Wired connection 1"
     ```

---

## 3. Install Docker & Docker Compose v2

```bash
curl -fsSL https://get.docker.com | sh
sudo usermod -aG docker "$USER"
```

Logout lalu login SSH kembali agar hak akses grup `docker` aktif, lalu pastikan Docker berjalan:

```bash
docker --version
docker compose version
```

---

## 4. Cek & Bebaskan Port 53

AdGuard Home membutuhkan port `53` (UDP & TCP). Pastikan belum dipakai layanan lain:

```bash
sudo ss -tulpn | grep ':53 ' || echo "Port 53 bebas"
```

Di Raspberry Pi OS Lite umumnya port `53` sudah bebas. Jika ternyata dipakai oleh `systemd-resolved`, matikan stub listener-nya:

```bash
sudo mkdir -p /etc/systemd/resolved.conf.d
sudo tee /etc/systemd/resolved.conf.d/99-wifi-monitor-dns.conf >/dev/null <<'EOF'
[Resolve]
DNS=1.1.1.1 9.9.9.9
FallbackDNS=8.8.8.8
DNSStubListener=no
EOF
sudo ln -sf /run/systemd/resolve/resolv.conf /etc/resolv.conf
sudo systemctl restart systemd-resolved
```

---

## 5. Clone Proyek & Siapkan `.env`

```bash
git clone https://github.com/WaLMaN-s/wifi-monitor.git
cd wifi-monitor
cp .env.example .env
nano .env
```

Isi minimal variabel berikut:
- `ADMIN_PASSWORD`: password kuat untuk login dashboard.
- `JWT_SECRET`: hasil dari `openssl rand -hex 32`.
- `ADGUARD_USERNAME` & `ADGUARD_PASSWORD`: akun yang sama dengan yang akan dibuat di wizard AdGuard Home.
- `TELEGRAM_BOT_TOKEN` & `TELEGRAM_ADMIN_CHAT_IDS`: jika memakai notifikasi & menu bot Telegram (lihat [setup-telegram-bot.md](setup-telegram-bot.md)).
- `DASHBOARD_PUBLIC_URL`: misalnya `http://192.168.2.10:8090`.

---

## 6. Tambah Swap (Wajib untuk Pi RAM 1–2 GB)

Kompilasi Rust (`cargo build --release`) pada build pertama membutuhkan memori cukup besar. Agar proses build tidak gagal karena kehabisan RAM (*Out of Memory*):

```bash
sudo dphys-swapfile swapoff
sudo sed -i 's/^CONF_SWAPSIZE=.*/CONF_SWAPSIZE=2048/' /etc/dphys-swapfile
sudo dphys-swapfile setup
sudo dphys-swapfile swapon
free -h
```

> **Perkiraan waktu build pertama:**
> - Raspberry Pi 5 / Pi 4 (4–8 GB): ~5–15 menit.
> - Raspberry Pi 3B+ / Zero 2 W (1 GB): ~25–45 menit.
>
> *(Build berikutnya jauh lebih cepat karena layer dependensi Rust & Node sudah ter-cache. Setelah selesai compile, penggunaan RAM saat runtime ringan.)*

---

## 7. Jalankan Layanan & Setup AdGuard Home

1. Bangun dan jalankan container:
   ```bash
   docker compose up -d --build
   ```
2. Pantau status container hingga sehat:
   ```bash
   docker compose ps
   ```
3. Buka wizard AdGuard Home di `http://<IP-PI>:3053`:
   - **Admin Web Interface:** port `3053`, dengarkan di semua interface (`0.0.0.0`).
   - **DNS Server:** port `53`, dengarkan di semua interface (`0.0.0.0`).
   - Buat username & password yang **sama persis** dengan `ADGUARD_USERNAME` dan `ADGUARD_PASSWORD` di `.env`.
4. Restart backend agar langsung terhubung ke API AdGuard Home:
   ```bash
   docker compose restart backend
   ```
5. Uji DNS lokal langsung dari Raspberry Pi:
   ```bash
   dig @127.0.0.1 google.com +short
   ```
6. Buka dashboard web di `http://<IP-PI>:8090`.

---

## 8. Arahkan DNS Perangkat Rumah ke Raspberry Pi

Agar semua perangkat di jaringan WiFi rumah (HP, TV, laptop) terpantau otomatis, arahkan server DNS DHCP di router ke `<IP-PI>`:

- Jika router utama mendukung ubah DNS DHCP, isi **Primary DNS** = `<IP-PI>` (dan matikan DNS IPv6 bila tersedia).
- Jika memakai modem provider yang terkunci (mis. ZTE F660), gunakan router kedua ber-OpenWrt sesuai panduan lengkap di [setup-router-opsi-c.md](setup-router-opsi-c.md).

---

## 9. Optimasi & Perawatan di Raspberry Pi

- **Hemat RAM untuk Pi 1 GB:** Semua daftar blocklist aktif (~900 ribu domain) dimuat ke RAM. Jika RAM terasa penuh, buka menu **Aturan → Sumber Blocklist** lalu nonaktifkan 1–2 sumber blocklist berukuran paling besar.
- **Menjaga usia microSD:**
  - SQLite pada aplikasi ini sudah memakai mode **WAL** (`synchronous=NORMAL`) agar penulisan disk lebih efisien.
  - Sesuaikan **Retensi Data** (menu **Aturan → Pengaturan Sistem**) misalnya `14` atau `30` hari sesuai kapasitas microSD.
- **Backup Otomatis Harian (Cron):**
  Jalankan `crontab -e` dan tambahkan jadwal backup jam 03.00 setiap hari:
  ```cron
  0 3 * * * /home/<user>/wifi-monitor/scripts/backup.sh >/dev/null 2>&1
  ```
  Disarankan menyalin isi folder `backups/` secara berkala ke penyimpanan lain (flashdisk/NAS/PC).

---

## 10. Troubleshooting Singkat

- **Build Rust terhenti (`exit code 137` / killed):** RAM habis saat kompilasi. Pastikan swap `2048` MB aktif (Langkah 6) dan tidak ada layanan berat lain yang berjalan saat build.
- **Container `adguardhome` gagal start (`bind: address already in use` pada port 53):** Cek layanan yang memakai port 53 dengan `sudo ss -tulpn | grep ':53 '` lalu matikan (Langkah 4).
- **Raspberry Pi sering restart / database korup:** Cek tegangan daya dengan `vcgencmd get_throttled`. Jika nilainya bukan `0x0`, ganti adaptor daya dengan yang lebih stabil.
