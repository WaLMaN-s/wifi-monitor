# PRD: WiFi Monitoring Dashboard Rumah

Product Requirements Document, versi 0.1, 9 Desember 2026

## 1. Ringkasan

WiFi Monitoring Dashboard adalah aplikasi web untuk memantau situs (domain) yang dibuka oleh semua perangkat di jaringan WiFi rumah. Sistem mencatat perangkat mana membuka domain apa dan kapan, mengelompokkan domain ke dalam kategori (judi online, pornografi, malware, sosmed, game, streaming), menampilkannya di dashboard live, serta menampilkan notifikasi langsung di dashboard dan mengirim notifikasi Telegram ketika ada akses ke kategori yang dipantau.

Sistem berjalan di perangkat kecil di rumah yang berfungsi sebagai server DNS, bersebelahan dengan router ZTE F660 milik provider.

## 2. Latar belakang dan masalah

- Pemilik jaringan tidak punya gambaran apa yang diakses perangkat-perangkat di rumah, termasuk situs judol, porn, atau phishing.
- Router ZTE F660 bawaan provider tidak menyediakan log domain per perangkat, sehingga tidak bisa dipakai untuk pemantauan ini.
- Solusi komersial terlalu mahal atau terlalu rumit untuk kebutuhan rumahan, dan sebagian mengirim data ke cloud pihak ketiga.

## 3. Tujuan dan non-tujuan

### Tujuan

- Mencatat domain yang diakses per perangkat dengan akurasi tinggi.
- Mendeteksi dan memberi tahu akses ke kategori terlarang dalam waktu kurang dari 1 menit.
- URL lengkap, pesan, atau konten
- Menyajikan data dalam dashboard yang mudah dibaca oleh orang non-teknis.
- Berjalan stabil 24 jam di perangkat murah dan hemat listrik.
- Semua data disimpan lokal di rumah, tanpa dikirim ke cloud.

### Non-tujuan

- Tidak memantau perangkat di luar jaringan rumah, dan tidak memblokir apa pun pada MVP (hanya memantau).
- Tidak menjadi produk multi-tenant atau dijual ke publik (untuk versi ini).
- Tidak menggantikan komunikasi keluarga tentang penggunaan internet.

## 4. Pengguna

- **Admin (pemilik jaringan):** satu atau dua orang dewasa yang mengelola router dan dashboard. Bisa melihat semua data, mengubah aturan, dan menerima alert.
- **Penghuni rumah:** pemilik perangkat yang dipantau. Tidak memakai dashboard, tetapi perlu diberi tahu bahwa aktivitas domain dicatat.
- **Tamu:** tersambung lewat SSID terpisah dan tidak dipantau (jika router mendukung).

## 5. Lingkungan dan asumsi

- Router: ZTE F660 (GPON ONT dan WiFi bawaan provider; login memakai akun user bawaan yang haknya terbatas, bukan admin), alamat umum `192.168.1.1`.
- Server: satu perangkat yang menyala 24 jam di jaringan yang sama. Dua opsi:
  - **Opsi 1, hemat:** Raspberry Pi atau STB Android (misalnya B860H) dengan Armbian. RAM minimal 1 GB, penyimpanan minimal 16 GB.
  - **Opsi 2 (dipilih), fleksibel:** laptop Linux milik sendiri. Lebih bertenaga dari Raspberry Pi, tetapi listrik lebih boros, dan perlu diatur agar tidak tidur saat layar ditutup.
- Cara mengarahkan DNS ke server (tiga kemungkinan, yang dipilih Opsi C):
  - **A:** ubah DNS di DHCP F660 (paling mudah, tetapi akun user bawaan biasanya terbatas sehingga perlu diuji dulu).
  - **B:** matikan DHCP F660 dan aktifkan DHCP di AdGuard Home (nama perangkat lebih akurat, server harus stabil, dan biasanya butuh akses admin F660).
  - **C:** tambah router kedua ber-OpenWrt di belakang F660 (paling andal, tidak butuh akses admin F660, dan sekaligus memperbaiki WiFi; jalur yang dipilih, dengan syarat ada router kedua yang bisa diatur DNS dan DHCP-nya).
- Jumlah perangkat diperkirakan 5 sampai 30, dengan puluhan ribu query DNS per hari.

## 6. Arsitektur

Alur data:

1. Perangkat (HP, laptop, TV) bertanya domain ke DNS server rumah.
2. **AdGuard Home** menjawab query, mencatat IP, domain, waktu, dan memblokir jika sesuai aturan.
3. **Collector** (bagian backend) membaca query log AdGuard Home secara berkala atau streaming.
4. **Classifier** mencocokkan domain dengan daftar kategori dan aturan kustom.
5. Hasil disimpan di database, dan **Alert engine** mengirim notifikasi Telegram bila ada pelanggaran.
6. **Dashboard web** menampilkan data live lewat WebSocket atau polling.

Komponen:

- **AdGuard Home:** DNS server, pencatatan query, pemblokiran, dan opsional DHCP.
- **Backend:** Python (FastAPI) atau Node.js. Berisi collector, classifier, alert engine, dan REST API.
- **Database:** SQLite untuk skala rumah. Bisa dinaikkan ke PostgreSQL jika perlu.
- **Frontend:** React atau halaman HTML ringan dengan grafik (Chart.js atau ECharts).
- **Notifikasi:** Telegram Bot API.
- **Deployment:** Docker Compose agar mudah dipasang ulang dan dicadangkan.

## 7. Kebutuhan fungsional

Prioritas: **P0** wajib untuk MVP, **P1** penting, **P2** tambahan.

### 7.1 Pencatatan DNS (P0)

- FR-01: Sistem mengambil semua query DNS dari AdGuard Home dengan jeda maksimal 5 detik.
- FR-02: Setiap catatan menyimpan waktu, IP klien, MAC (jika tersedia), domain, tipe query, dan status (diizinkan atau diblokir).
- FR-03: Query yang sama berulang dalam waktu singkat digabung agar feed tidak penuh noise (misalnya domain CDN dan iklan).

### 7.2 Manajemen perangkat (P0)

- FR-04: Perangkat dikenali lewat MAC address, dengan IP sebagai data pendukung karena IP bisa berubah.
- FR-05: Admin dapat memberi nama pada perangkat, misalnya "HP Ayah" atau "iPad Adik".
- FR-06: Perangkat baru yang belum dikenal ditandai "Belum diberi nama" dan memicu notifikasi.
- FR-07: Sistem menangani perangkat dengan MAC acak, dengan peringatan agar fitur MAC acak dimatikan untuk WiFi rumah.

### 7.3 Dashboard live (P0)

- FR-08: Feed live menampilkan perangkat, domain, kategori, dan waktu, dengan filter per perangkat, kategori, dan rentang waktu.
- FR-09: Halaman ringkasan menampilkan jumlah perangkat aktif, total query hari ini, dan jumlah pelanggaran hari ini.
- FR-10: Halaman detail perangkat menampilkan riwayat domain, grafik aktivitas per jam, dan kategori teratas.
- FR-11: Pencarian domain di seluruh riwayat.

### 7.4 Klasifikasi kategori (P0 untuk pornografi, P1 untuk lainnya)

- FR-12: Kategori bawaan: judi online, pornografi, malware dan phishing, sosmed, game, streaming, lainnya.
- FR-13: Sumber daftar: blocklist publik (misalnya StevenBlack, OISD, daftar judol dan porn dari komunitas) ditambah daftar kustom admin.
- FR-14: Daftar diperbarui otomatis minimal sekali sehari.
- FR-15: Admin dapat menambah, menghapus, atau mengubah kategori sebuah domain secara manual (daftar putih dan daftar hitam).
- FR-16: Deteksi tambahan berbasis pola kata kunci pada domain (misalnya kata yang lazim dipakai situs judol) untuk menangkap domain baru yang belum masuk daftar. Hasilnya diberi label "dugaan".

### 7.5 Alert (P1)

- FR-17: Notifikasi Telegram ketika perangkat mengakses kategori yang dipantau, berisi nama perangkat, kategori, domain, dan waktu.
- FR-18: Pembatasan frekuensi agar tidak spam (misalnya satu alert per perangkat per kategori setiap 10 menit).
- FR-19: Alert untuk perangkat baru yang tersambung.
- FR-20: Alert jika server DNS atau collector berhenti bekerja.
- FR-21: Admin dapat memilih kategori mana yang memicu alert dan kepada siapa dikirim.

### 7.6 Pemblokiran (ditunda, tidak masuk MVP)

- FR-22: Admin dapat memblokir kategori tertentu di level DNS, global atau per perangkat.
- FR-23: Pemblokiran terjadwal, misalnya sosmed dan game diblokir pada jam belajar.
- FR-24: Halaman yang diblokir menampilkan pesan jelas, bukan error koneksi.

### 7.7 Laporan (P2)

- FR-25: Ringkasan harian dan mingguan per perangkat, dikirim lewat Telegram atau ditampilkan di dashboard.
- FR-26: Ekspor data ke CSV.

### 7.8 Deteksi bypass (P2)

- FR-27: Deteksi perangkat yang berhenti mengirim query DNS ke server kita (indikasi memakai DNS lain atau VPN).
- FR-28: Panduan dan konfigurasi untuk memblokir DoH/DoT di router agar DNS dipaksa lewat server kita.
- FR-29: Notifikasi jika ada perangkat yang terdeteksi memakai VPN atau DNS terenkripsi.

### 7.9 Notifikasi di dashboard (P0)

- FR-30: Ketika sebuah perangkat mengakses domain berkategori pornografi, dashboard menampilkan notifikasi pop-up berwarna merah dalam 10 detik, di halaman mana pun yang sedang dibuka.
- FR-31: Isi notifikasi: nama perangkat, IP, kategori, domain, dan waktu. Contoh: "HP Adik (192.168.1.45) membuka situs kategori Pornografi, 21.15."
- FR-32: Ikon lonceng di pojok atas menampilkan jumlah notifikasi yang belum dibaca dan membuka daftar notifikasi.
- FR-33: Notifikasi dapat ditandai sudah dibaca, difilter per perangkat dan kategori, dan bila diklik membuka halaman detail perangkat tersebut.
- FR-34: Notifikasi tetap tersimpan saat dashboard sedang ditutup, dan muncul sebagai belum dibaca ketika dashboard dibuka kembali.
- FR-35: Pornografi menjadi kategori notifikasi bawaan. Admin dapat menambah kategori lain (judol, malware, dan lainnya) atau mematikannya per kategori.
- FR-36: Akses berulang ke domain yang sama dari perangkat yang sama dalam 10 menit digabung menjadi satu notifikasi dengan jumlah akses, agar tidak membanjiri layar.
- FR-37: Hasil dari deteksi kata kunci diberi label "dugaan" agar dibedakan dari domain yang pasti ada di daftar.
- FR-38: Opsi suara singkat dan judul tab browser berkedip ketika ada notifikasi baru.

### 7.10 Bot Telegram interaktif (P1)

- FR-39: Selain mengirim notifikasi, bot Telegram dapat menerima perintah dari admin dan membalasnya.
- FR-40: Perintah dasar: /status (kondisi sistem dan jumlah perangkat online), /perangkat (daftar perangkat dan statusnya), /hariini (ringkasan pelanggaran hari ini), dan /cari diikuti nama domain (perangkat mana yang pernah membukanya).
- FR-41: Bot hanya membalas chat ID admin yang terdaftar. Pesan dari akun lain diabaikan.
- FR-42: Notifikasi Telegram menyertakan tombol cepat, misalnya "Lihat detail" dan "Tandai aman" (memasukkan domain ke daftar putih).

## 8. Kebutuhan non-fungsional

- **Performa:** feed live tampil dengan tunda maksimal 5 detik. Dashboard terasa lancar pada perangkat sekelas Raspberry Pi 3.
- **Ketersediaan:** DNS server harus tetap berjalan meski backend atau dashboard mati. Layanan otomatis hidup kembali setelah listrik mati atau restart.
- **Keamanan:** dashboard wajib login dengan password kuat dan hanya bisa diakses dari jaringan rumah. Tidak membuka port ke internet. Token Telegram disimpan di file konfigurasi terpisah, tidak di dalam kode. Password akun bawaan F660 sebaiknya diganti, dan kredensial router tidak ditulis di dokumen ini.
- **Privasi:** retensi log default 30 hari, bisa diatur, dan data lama dihapus otomatis. Semua data disimpan lokal.
- **Keandalan data:** pencadangan konfigurasi dan database secara berkala ke penyimpanan lain.
- **Kemudahan pasang:** satu perintah Docker Compose untuk memasang seluruh sistem, disertai panduan setup yang runtut.
- **Tampilan:** responsif agar nyaman dibuka dari HP.

## 9. Model data (garis besar)

- **devices:** id, mac, nama, ip\_terakhir, vendor, pertama\_terlihat, terakhir\_terlihat, dipantau (ya/tidak)
- **dns\_events:** id, waktu, device\_id, domain, kategori, status (diizinkan/diblokir), sumber\_kategori (daftar/kata kunci/manual)
- **categories:** id, nama, dipantau, memicu\_alert, diblokir
- **domain\_rules:** id, domain atau pola, kategori, tipe (putih/hitam/kustom)
- **blocklist\_sources:** id, nama, url, kategori, terakhir\_diperbarui
- **alerts:** id, waktu, device\_id, kategori, domain, terkirim\_telegram, dibaca
- **schedules:** id, kategori, device\_id (opsional), hari, jam\_mulai, jam\_selesai
- **settings:** retensi\_hari, token\_telegram, penerima\_alert, dan lainnya

## 10. Rancangan halaman dashboard

1. **Beranda:** kartu ringkasan, grafik query per jam, daftar pelanggaran terbaru, serta ikon lonceng notifikasi yang tampil di semua halaman.
2. **Feed live:** aliran domain real-time dengan filter dan pencarian.
3. **Perangkat:** daftar perangkat, status online, jumlah query, kategori teratas. Detail per perangkat saat diklik.
4. **Kategori dan aturan:** atur kategori yang dipantau, diblokir, jadwal, dan daftar putih/hitam.
5. **Alert:** riwayat alert dan pengaturan penerima Telegram.
6. **Laporan:** ringkasan harian dan mingguan, ekspor CSV.
7. **Pengaturan:** retensi data, sumber blocklist, akun admin, status sistem.

## 11. Risiko dan mitigasi

- **Private DNS Android, iCloud Private Relay, dan Secure DNS di browser** melewati server kita. Mitigasi: matikan fitur itu di perangkat penghuni rumah, blokir DoH/DoT di router, dan deteksi perangkat yang "menghilang" dari log DNS.
- **VPN** menyembunyikan seluruh aktivitas. Mitigasi: hanya dapat dideteksi, tidak dapat dilihat isinya.
- **HTTPS** membatasi data pada domain saja. Ini cukup untuk tujuan project, dan harus dijelaskan kepada pengguna dashboard.
- **Domain judol sering berganti.** Mitigasi: pembaruan blocklist harian, deteksi kata kunci, dan penambahan manual.
- **Salah klasifikasi (false positive).** Mitigasi: label "dugaan" untuk hasil kata kunci, daftar putih, dan kemudahan mengubah kategori.
- **Firmware F660 terkunci.** Mitigasi: uji Opsi A dengan akun user, dan jika kolom DNS terkunci, pakai Opsi C yang tidak butuh akses admin.
- **Server mati membuat internet terasa putus.** Mitigasi: baterai laptop sebagai cadangan listrik singkat (UPS kecil lebih baik), restart otomatis, dan DNS cadangan pada konfigurasi router bila memungkinkan.
- **MAC acak membuat perangkat sulit dikenali.** Mitigasi: matikan MAC acak khusus untuk WiFi rumah.

## 12. Privasi dan etika

- Pemantauan hanya untuk jaringan yang dimiliki dan dikelola sendiri.
- Penghuni rumah sebaiknya diberi tahu bahwa domain yang dibuka dicatat. Ini lebih sehat untuk hubungan keluarga dan menghindari penyalahgunaan.
- Tamu memakai SSID terpisah yang tidak dipantau, atau diberi pemberitahuan jika tersambung ke jaringan utama.
- Akses dashboard dibatasi dengan login, log tidak disimpan lebih lama dari yang dibutuhkan (default 30 hari), dan data tidak dibagikan ke pihak lain.
- Data riwayat browsing adalah data pribadi, jadi perlakukan dengan hati-hati sesuai prinsip UU Pelindungan Data Pribadi.

## 13. Rencana rilis

### MVP (fase 1)

- Pasang AdGuard Home di server, arahkan DNS ke server (uji Opsi A dengan akun user, jika terkunci pakai Opsi C).
- Collector, database, dan feed live domain per perangkat.
- Pemberian nama perangkat, login dashboard, klasifikasi dasar kategori pornografi lewat blocklist, dan notifikasi di dashboard.
- **Kriteria selesai:** semua perangkat rumah muncul di dashboard dengan nama yang benar dan domain tercatat, dan akses ke situs pornografi memunculkan notifikasi di dashboard dalam 10 detik.

### Versi 2 (fase 2)

- Klasifikasi kategori lengkap (judol, malware, sosmed, game, streaming) dengan blocklist dan daftar kustom.
- Alert Telegram, bot Telegram interaktif, retensi otomatis, dan halaman detail perangkat.
- **Kriteria selesai:** akses ke situs judol atau porn memicu alert Telegram dalam kurang dari 1 menit.

### Versi 3 (fase 3)

- Pemblokiran kategori, jadwal blokir, laporan mingguan.
- Deteksi bypass (VPN, DoH, perangkat menghilang dari log).
- **Kriteria selesai:** upaya melewati pemantauan terdeteksi dan dilaporkan.

## 14. Metrik keberhasilan

- Lebih dari 95% perangkat rumah mengirim query DNS lewat server kita.
- Waktu dari akses situs hingga alert Telegram kurang dari 60 detik.
- Tingkat salah klasifikasi (false positive) pada alert kurang dari 10% setelah penyesuaian awal.
- Uptime server DNS di atas 99% dalam sebulan.
- Dashboard dibuka dan dipahami tanpa penjelasan teknis oleh pengguna admin.

## 15. Keputusan

1. Perangkat server: laptop Linux (Opsi 2), menyala 24 jam di jaringan rumah.
2. Pengarahan DNS: memakai Opsi C (router kedua). Pengecekan kolom DNS di F660 dilewati karena akun user bawaan terbatas.
3. Penamaan perangkat: nama perangkat saja, tanpa data pemilik.
4. Kategori alert awal: pornografi, judi online, dan malware atau phishing. Sosmed, game, dan streaming hanya dicatat untuk statistik.
5. Telegram: bot mengirim notifikasi ke admin dan bisa ditanya langsung lewat perintah (status, daftar perangkat, ringkasan hari ini).
6. SSID tamu: tidak diperlukan.
7. Pemblokiran otomatis: tidak ada di MVP, sistem hanya memantau.
