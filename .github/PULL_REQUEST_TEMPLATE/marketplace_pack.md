## Pengajuan / Pembaruan Pack Marketplace

- **Pack ID:** `...`
- **Tipe:** `blocklist` / `rule_pack`
- **Kategori:** `judi_online` / `pornografi` / `malware_phishing` / `sosmed` / `game` / `streaming` / `lainnya`

### Checklist
- [ ] File manifest berada di `marketplace/packs/<pack-id>.json`
- [ ] Sudah menjalankan `python3 scripts/marketplace_bot.py validate` secara lokal
- [ ] Tidak memblokir domain kritikal (`google.com`, `github.com`, `cloudflare.com`, dll.)
- [ ] URL sumber blocklist menggunakan `https://` dan dapat diakses publik

> 🤖 **Marketplace Bot** akan otomatis memeriksa PR ini, menuliskan laporan validasi, dan memperbarui `marketplace/index.json` setelah di-merge ke `main`.
