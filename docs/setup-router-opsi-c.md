# Panduan Setup Router — Opsi C (Router Kedua OpenWrt di Belakang ZTE F660)

Sesuai keputusan arsitektur pada PRD, **Opsi C** digunakan karena akun user bawaan pada modem/ONT **ZTE F660** milik provider umumnya memiliki hak terbatas untuk mengubah server DNS DHCP.

---

## 1. Topologi Jaringan yang Disarankan

![Cara Kerja WiFi Monitor Rumah dengan Router OpenWrt dan Raspberry Pi](images/arsitektur-hardware.jpg)

```text
[Internet / ISP]
       │
  [ZTE F660]  (192.168.1.1 — matikan WiFi F660 jika tidak dipakai)
       │  (kabel LAN F660 ──► port WAN Router OpenWrt)
       ▼
[Router OpenWrt] (LAN: 192.168.2.1/24, DHCP aktif)
       ├──► Laptop Server DNS + WiFi Monitor (IP Statis: 192.168.2.10)
       ├──► HP Ayah / HP Ibu / HP Adik / TV / Laptop
       └──► Semua perangkat bertanya DNS ke 192.168.2.10:53
```

> **Catatan Penting tentang Lokasi Laptop Server:**
> Letakkan laptop server di jaringan LAN **OpenWrt** (bukan di jaringan F660) agar AdGuard Home menerima **IP asli masing-masing HP/perangkat** (bukan IP NAT router) dan dapat membaca **MAC address** perangkat melalui ARP!

*(Jika laptop Anda saat ini masih tersambung ke ZTE F660 `192.168.1.15`, sambungkan laptop ke WiFi/LAN router OpenWrt atau sesuaikan subnet OpenWrt agar laptop berada satu subnet dengan perangkat yang dipantau.)*

---

## 2. Pengaturan di Laptop Server

1. Jalankan script setup laptop (matikan stub resolver port 53 + matikan sleep saat layar ditutup + atur IP statis):
   ```bash
   sudo bash scripts/setup-laptop.sh
   ```
2. Pastikan IP statis laptop tercatat (misalnya `192.168.2.10`).
3. Jalankan Docker Compose (`docker compose up -d`).
4. Uji DNS lokal dari laptop:
   ```bash
   dig @127.0.0.1 google.com +short
   ```

---

## 3. Pengaturan DHCP & DNS di Router OpenWrt (LuCI)

1. Masuk ke halaman admin OpenWrt (`http://192.168.2.1`).
2. **Arahkan DNS DHCP ke Server Kita (Option 6):**
   - Buka menu **Network → Interfaces → LAN → Edit**.
   - Masuk ke tab **DHCP Server → Advanced Settings**.
   - Pada kolom **DHCP-Options**, tambahkan:
     ```text
     6,192.168.2.10
     ```
     *(Ganti `192.168.2.10` dengan IP statis laptop server Anda).*
3. **Matikan Pengumuman DNS IPv6 (agar HP tidak bocor lewat DNSv6 ISP):**
   - Masih di **Network → Interfaces → LAN → Edit → DHCP Server → IPv6 Settings**.
   - Atur **RA-Service**, **DHCPv6-Service**, dan **NDP-Proxy** menjadi `disabled` (atau kosongkan *Announced DNS servers*).
   - Klik **Save & Apply**.
4. **DHCP Static Lease untuk Laptop Server (opsional tapi disarankan):**
   - Buka **Network → DHCP and DNS → Static Leases**.
   - Tambahkan MAC address laptop server → `192.168.2.10`.

---

## 4. Paksa Semua Query DNS Melewati Server Kita & Blokir Bypass (DoT / DoH)

Beberapa HP Android/browser mencoba melewati DNS lokal menggunakan DNS publik (`8.8.8.8`), **DNS over TLS (port 853)**, atau **DNS over HTTPS (DoH)**. Di OpenWrt (fw4 / nftables):

### A. Redirect Paksa DNS Port 53 dari Klien ke Laptop Server
Di OpenWrt, masuk ke **Network → Firewall → Port Forwards** (atau via SSH edit `/etc/config/firewall`):
```uci
config redirect
    option name 'Intercept-DNS-LAN'
    option src 'lan'
    option src_ip '!192.168.2.10'
    option src_dport '53'
    option dest_ip '192.168.2.10'
    option dest_port '53'
    option proto 'tcp udp'
    option target 'DNAT'
```
*(Pengecualian `!192.168.2.10` wajib ada agar AdGuard Home sendiri tetap bisa bertanya ke DNS upstream!)*

### B. Blokir DNS over TLS (Port 853)
Masuk ke **Network → Firewall → Traffic Rules → Add**:
- **Name:** `Block-DoT-853`
- **Protocol:** `TCP`, `UDP`
- **Source zone:** `lan`
- **Destination zone:** `wan`
- **Destination port:** `853`
- **Action:** `drop` atau `reject`

### C. Blokir DNS over HTTPS (DoH) Populer
Di AdGuard Home atau OpenWrt `dnsmasq`, blokir domain kanari / bootstrap DoH agar browser/Android kembali memakai DNS biasa:
- `use-application-dns.net` (Firefox DoH canary — jika diblokir/NXDOMAIN, Firefox otomatis mematikan DoH!)
- `mask.icloud.com` dan `mask-h2.icloud.com` (iCloud Private Relay canary)
- `dns.google`, `cloudflare-dns.com`, `dns.quad9.net`, `doh.opendns.com`

---

## 5. Pengaturan Perangkat Penghuni Rumah

1. **Matikan Private DNS / DNS Pribadi:**
   - **Android:** Setelan → Jaringan & Internet → DNS Pribadi → pilih **Mati (Off)**.
   - **Browser Chrome / Edge:** Setelan → Privasi & Keamanan → Gunakan DNS Aman → **Matikan**.
2. **Matikan MAC Acak khusus untuk WiFi Rumah (FR-07):**
   - **Android:** Setelan WiFi → ketuk ikon gerigi pada SSID rumah → Privasi → pilih **Gunakan MAC perangkat** (*Device MAC*).
   - **iPhone / iPad:** Pengaturan → Wi-Fi → ketuk ikon `(i)` pada SSID rumah → matikan **Alamat Wi-Fi Pribadi** (*Private Wi-Fi Address*).
   - **Windows 11:** Settings → Network & Internet → Wi-Fi → pilih SSID rumah → **Random hardware addresses: Off**.

---

## 6. Verifikasi

1. Sambungkan ulang WiFi di salah satu HP agar mendapat DHCP option DNS baru.
2. Buka beberapa situs di browser HP.
3. Cek halaman **Feed Live** dan **Perangkat** di dashboard WiFi Monitor — perangkat harus muncul dengan IP LAN dan query domainnya dalam hitungan detik (< 5 detik).
