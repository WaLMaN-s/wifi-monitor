# Marketplace Blocklist & Rule Pack + GitHub Bot

Monitor WiFi kini dilengkapi halaman **Marketplace** yang terhubung langsung ke katalog di repository GitHub dan dikelola otomatis oleh **GitHub Marketplace Bot**.

---

## Cara Kerja Sistem

1. **Registry Katalog (`marketplace/`)**
   - Setiap paket disimpan sebagai file manifest terpisah di `marketplace/packs/<pack-id>.json` agar kontributor tidak mengalami merge conflict.
   - Mendukung 2 tipe paket:
     - `blocklist`: menambahkan sumber blocklist HTTPS ke `blocklist_sources` dan langsung mengunduh daftar domainnya.
     - `rule_pack`: memasang kumpulan aturan domain (`whitelist`, `blacklist`, atau `custom`) secara langsung ke `domain_rules` dengan label `[marketplace:<pack-id>]` agar mudah diperbarui dan dihapus bersih.
   - File `marketplace/index.json` adalah indeks gabungan yang dibaca oleh Dashboard Monitor WiFi (dengan fallback lokal otomatis jika server sedang offline).

2. **GitHub Bot Otomatis (`.github/workflows/`)**
   - **Submission Bot via Issue (`marketplace-issue-bot.yml`)**
     - Pengguna cukup klik tombol **Submit Pack via GitHub Bot** di Dashboard (atau buka tab **Issues → New Issue → Submit Pack ke Marketplace**).
     - Setelah form dikirim, bot otomatis memvalidasi format/URL/domain, membuat branch baru, meng-generate `marketplace/packs/<id>.json` + `marketplace/index.json`, lalu membuka **Pull Request** dan membalas Issue dengan link PR tersebut.
   - **PR Validator & Index Publisher Bot (`marketplace-bot.yml`)**
     - Setiap Pull Request yang mengubah `marketplace/**` akan divalidasi otomatis (schema, slug ID unik, versi SemVer, proteksi domain kritikal seperti `google.com`/`github.com`, serta pengecekan HTTP URL blocklist).
     - Bot menuliskan/memperbarui tabel laporan validasi di komentar PR dan memasang label `marketplace:valid` atau `marketplace:needs-fix`.
     - Setelah PR di-merge ke `main` (atau pada jadwal harian), bot otomatis membangun ulang dan mem-push `marketplace/index.json`.

---

## Pengaturan Izin GitHub Actions (Wajib 1 Kali di Repo GitHub)

Agar bot dapat membuka Pull Request dari Issue dan memperbarui `marketplace/index.json`:

1. Buka repo GitHub Anda → **Settings → Actions → General**.
2. Pada bagian **Workflow permissions**, aktifkan:
   - **Read and write permissions**
   - Centang **Allow GitHub Actions to create and approve pull requests**
3. Klik **Save**.

---

## Menjalankan Validator & Builder Secara Lokal

```bash
# Validasi semua pack di marketplace/packs/
python3 scripts/marketplace_bot.py validate

# Validasi sekaligus cek HTTP URL blocklist
python3 scripts/marketplace_bot.py validate --check-urls

# Bangun ulang marketplace/index.json
python3 scripts/marketplace_bot.py build-index
```

---

## Menggunakan Repo Fork / Registry Sendiri

Jika Anda mem-fork repo ini, arahkan Dashboard Monitor WiFi ke URL raw `index.json` repo Anda melalui salah satu cara:

- Langsung dari halaman **Marketplace → tombol Registry** di dashboard web, atau
- Setel di `.env`:
  ```env
  MARKETPLACE_REGISTRY_URL=https://raw.githubusercontent.com/<username-anda>/<nama-repo>/main/marketplace/index.json
  ```
