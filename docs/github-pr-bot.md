# GitHub PR Guard Bot & Proteksi Branch `main`

Sistem ini memastikan **tidak ada yang bisa asal push langsung ke `main`** — semua perubahan harus lewat **branch baru → Pull Request → dicek otomatis oleh Bot → Merge**.

---

## Komponen yang Sudah Terpasang di Repo

1. **PR Guard Bot (`.github/workflows/pr-guard-bot.yml`)**
   - Berjalan otomatis setiap ada Pull Request ke `main`.
   - Menjalankan 3 pengecekan:
     - **Cek Kebijakan Branch & File PR** (`pr-policy-check`): menolak file rahasia/artefak (`.env`, `node_modules/`, `target/`, `*.db`) dan memvalidasi branch/judul PR.
     - **Cek Build Frontend** (`frontend-check`): menjalankan `npm ci` & `npm run build` (`tsc -b && vite build`).
     - **Cek Compile & Test Backend** (`backend-check`): menjalankan `cargo test` Rust.
   - Bot otomatis menulis/memperbarui **komentar laporan** pada PR beserta label `bot:siap-merge` atau `bot:perlu-perbaikan`.

2. **Audit Direct Push ke `main` (`.github/workflows/main-push-audit.yml`)**
   - Mendeteksi apabila ada commit yang masuk langsung ke `main` tanpa melalui Pull Request, lalu otomatis membuka **GitHub Issue peringatan**.

3. **Blokir Lokal Sebelum Push (`.githooks/pre-push`)**
   - Aktifkan di laptop/PC Anda dengan 1 perintah:
     ```bash
     bash scripts/install-git-hooks.sh
     ```
   - Setelah aktif, perintah `git push origin main` akan langsung ditolak di terminal lokal.

---

## Wajib Aktifkan 1 Kali di GitHub (Agar Push Langsung ke `main` Diblokir di Server GitHub)

Workflow bot hanya mengecek & mendeteksi — untuk **memblokir keras** tombol push langsung ke `main` dan mengunci tombol **Merge** sebelum Bot lulus, aktifkan **Branch Protection / Ruleset** di repo GitHub:

1. Buka repo GitHub Anda → **Settings → Rules → Rulesets → New ruleset → New branch ruleset** (atau **Settings → Branches → Add branch protection rule**).
2. Isi:
   - **Ruleset Name:** `Proteksi Main`
   - **Enforcement status:** `Active`
   - **Target branches:** pilih **Default branch** (`main`)
3. Centang aturan berikut:
   - ✅ **Restrict deletions** & **Block force pushes**
   - ✅ **Require a pull request before merging** (ini yang memblokir push langsung ke `main`)
   - ✅ **Require status checks to pass** → klik **Add checks** lalu tambahkan:
     - `Cek Kebijakan Branch & File PR`
     - `Cek Build Frontend`
     - `Cek Compile & Test Backend`
     - `Laporan Bot PR Guard`
4. Klik **Create / Save changes**.
5. Pastikan izin Bot aktif di **Settings → Actions → General → Workflow permissions → Read and write permissions**.

---

## Alur Kerja Harian Setelah Aktif

```bash
# 1. Buat branch baru dari main
git checkout main
git pull origin main
git checkout -b feat/nama-fitur

# 2. Edit, commit, dan push ke branch tersebut
git add .
git commit -m "feat: deskripsi perubahan"
git push -u origin feat/nama-fitur

# 3. Buka Pull Request ke main di GitHub
# 4. Tunggu PR Guard Bot memberi status ✅ SIAP DI-MERGE, lalu klik Merge Pull Request
```
