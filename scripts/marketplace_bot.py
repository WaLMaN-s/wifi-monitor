#!/usr/bin/env python3
"""
Monitor WiFi Marketplace Bot CLI (stdlib-only).

Digunakan oleh GitHub Actions Bot dan developer lokal untuk:
1. Validasi manifest pack di `marketplace/packs/*.json`
2. Membangun `marketplace/index.json` secara otomatis
3. Mem-parsing GitHub Issue form (`submit-marketplace-pack.yml`) menjadi file pack baru
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
PACKS_DIR = REPO_ROOT / "marketplace" / "packs"
INDEX_PATH = REPO_ROOT / "marketplace" / "index.json"
DEFAULT_REPO_URL = "https://github.com/WaLMaN-s/wifi-monitor"

VALID_CATEGORIES = {
    "pornografi",
    "judi_online",
    "malware_phishing",
    "sosmed",
    "game",
    "streaming",
    "lainnya",
}
VALID_PACK_TYPES = {"blocklist", "rule_pack"}
VALID_RULE_TYPES = {"whitelist", "blacklist", "custom"}
ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]{2,60}$")
SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+$")
DOMAIN_RE = re.compile(r"^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$")

PROTECTED_DOMAINS = {
    "google.com",
    "github.com",
    "raw.githubusercontent.com",
    "cloudflare.com",
    "localhost",
    "localhost.localdomain",
    "pool.ntp.org",
    "time.google.com",
}


def utc_now_iso() -> str:
    return dt.datetime.now(dt.timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def normalize_domain(raw: str) -> str:
    d = raw.strip().lower().rstrip(".")
    if d.startswith("http://"):
        d = d[7:]
    elif d.startswith("https://"):
        d = d[8:]
    d = d.split("/")[0].split(":")[0]
    if d.startswith("*."):
        d = d[2:]
    return d


def is_valid_domain(dom: str) -> bool:
    if len(dom) < 4 or len(dom) > 253 or "." not in dom:
        return False
    return bool(DOMAIN_RE.match(dom))


def count_blocklist_domains(text: str) -> int:
    count = 0
    for line in text.splitlines():
        no_comment = line.split("#", 1)[0].strip()
        if not no_comment or no_comment.startswith("!") or no_comment.startswith("[") or no_comment.startswith("@@"):
            continue
        if no_comment.startswith("||"):
            cand = no_comment[2:].split("^", 1)[0].split("$", 1)[0]
        else:
            parts = no_comment.split()
            if len(parts) >= 2 and parts[0] in {"0.0.0.0", "127.0.0.1", "::1", "::"}:
                cand = parts[1]
            elif len(parts) == 1:
                cand = parts[0]
            else:
                continue
        dom = cand.strip().rstrip(".").lower()
        if is_valid_domain(dom) and dom not in {"localhost", "localhost.localdomain"}:
            count += 1
    return count


def check_remote_url(url: str, timeout: int = 15) -> tuple[bool, int | None, str | None]:
    req = urllib.request.Request(
        url,
        headers={"User-Agent": "wifi-monitor-marketplace-bot/1.0"},
        method="GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            status = getattr(resp, "status", 200)
            if status < 200 or status >= 300:
                return False, None, f"HTTP {status}"
            # Baca hingga 4 MB untuk estimasi jumlah domain tanpa menghabiskan RAM runner
            sample = resp.read(4 * 1024 * 1024).decode("utf-8", errors="ignore")
            return True, count_blocklist_domains(sample), None
    except urllib.error.HTTPError as e:
        return False, None, f"HTTP {e.code}"
    except Exception as e:
        return False, None, str(e)


def validate_pack_data(
    data: dict[str, Any],
    expected_filename_id: str | None = None,
    check_urls: bool = False,
) -> tuple[list[str], list[str], dict[str, Any]]:
    errors: list[str] = []
    warnings: list[str] = []
    meta: dict[str, Any] = {}

    pack_id = str(data.get("id", "")).strip()
    if not ID_RE.match(pack_id):
        errors.append("`id` harus lowercase slug 3-61 karakter (huruf kecil, angka, tanda hubung `-`).")
    if expected_filename_id and pack_id != expected_filename_id:
        errors.append(f"Nama file `{expected_filename_id}.json` tidak cocok dengan field `id` (`{pack_id}`).")

    name = str(data.get("name", "")).strip()
    if len(name) < 3 or len(name) > 80:
        errors.append("`name` wajib diisi (3-80 karakter).")

    version = str(data.get("version", "")).strip()
    if not SEMVER_RE.match(version):
        errors.append("`version` wajib format SemVer, contoh: `1.0.0`.")

    pack_type = str(data.get("type", "")).strip()
    if pack_type not in VALID_PACK_TYPES:
        errors.append(f"`type` harus salah satu dari: {', '.join(sorted(VALID_PACK_TYPES))}.")

    category = str(data.get("category", "")).strip()
    if category not in VALID_CATEGORIES:
        errors.append(f"`category` harus salah satu dari: {', '.join(sorted(VALID_CATEGORIES))}.")

    author = str(data.get("author", "")).strip()
    if not author:
        errors.append("`author` wajib diisi (username GitHub atau nama pembuat).")

    description = str(data.get("description", "")).strip()
    if len(description) < 10 or len(description) > 300:
        errors.append("`description` wajib diisi (10-300 karakter).")

    tags = data.get("tags", [])
    if not isinstance(tags, list) or any(not isinstance(t, str) or not t.strip() for t in tags):
        errors.append("`tags` harus berupa array string non-kosong.")
    elif len(tags) > 8:
        warnings.append("Disarankan maksimal 8 tag agar kartu Marketplace tetap rapi.")

    homepage = data.get("homepage")
    if homepage is not None and homepage != "":
        if not isinstance(homepage, str) or not homepage.startswith(("https://", "http://")):
            errors.append("`homepage` harus URL http(s) yang valid.")

    if pack_type == "blocklist":
        source_url = str(data.get("source_url", "")).strip()
        if not source_url.startswith("https://"):
            errors.append("Pack tipe `blocklist` wajib memiliki `source_url` berbasis `https://`.")
        elif check_urls:
            ok, dom_count, err = check_remote_url(source_url)
            if not ok:
                errors.append(f"`source_url` tidak dapat diakses: {err}")
            else:
                meta["sampled_domains"] = dom_count
                if dom_count == 0:
                    warnings.append("Tidak ada domain valid yang terdeteksi pada 4MB pertama `source_url`.")

    elif pack_type == "rule_pack":
        rule_type = str(data.get("rule_type", "")).strip()
        if rule_type not in VALID_RULE_TYPES:
            errors.append(f"Pack tipe `rule_pack` wajib memiliki `rule_type`: {', '.join(sorted(VALID_RULE_TYPES))}.")
        domains = data.get("domains")
        if not isinstance(domains, list) or len(domains) == 0:
            errors.append("Pack tipe `rule_pack` wajib memiliki array `domains` (minimal 1 domain).")
        else:
            seen: set[str] = set()
            invalid: list[str] = []
            duplicates: list[str] = []
            protected_hits: list[str] = []
            for raw in domains:
                if not isinstance(raw, str):
                    invalid.append(str(raw))
                    continue
                dom = normalize_domain(raw)
                if not is_valid_domain(dom):
                    invalid.append(raw)
                    continue
                if dom in seen:
                    duplicates.append(dom)
                seen.add(dom)
                if rule_type != "whitelist" and dom in PROTECTED_DOMAINS:
                    protected_hits.append(dom)
            if invalid:
                errors.append(f"Terdapat {len(invalid)} domain tidak valid: {', '.join(invalid[:5])}")
            if duplicates:
                warnings.append(f"Terdapat {len(duplicates)} domain duplikat: {', '.join(duplicates[:5])}")
            if protected_hits:
                errors.append(
                    f"Domain kritikal tidak boleh diblokir/dikategorikan di luar whitelist: {', '.join(protected_hits)}"
                )
            meta["domain_count"] = len(seen)

    return errors, warnings, meta


def load_all_packs(packs_dir: Path = PACKS_DIR) -> list[tuple[Path, dict[str, Any]]]:
    if not packs_dir.exists():
        return []
    files = sorted(packs_dir.glob("*.json"))
    out: list[tuple[Path, dict[str, Any]]] = []
    for path in files:
        with path.open("r", encoding="utf-8") as f:
            out.append((path, json.load(f)))
    return out


def cmd_validate(args: argparse.Namespace) -> int:
    packs_dir = Path(args.packs_dir)
    files = sorted(packs_dir.glob("*.json")) if packs_dir.exists() else []
    if not files:
        print("Tidak ada file pack di", packs_dir)
        return 1

    all_errors: dict[str, list[str]] = {}
    all_warnings: dict[str, list[str]] = {}
    summaries: list[dict[str, Any]] = []
    seen_ids: set[str] = set()
    categories: set[str] = set()

    for path in files:
        stem = path.stem
        try:
            with path.open("r", encoding="utf-8") as f:
                data = json.load(f)
        except Exception as e:
            all_errors[path.name] = [f"JSON tidak valid: {e}"]
            continue

        if not isinstance(data, dict):
            all_errors[path.name] = ["Root JSON harus berupa objek."]
            continue

        errors, warnings, meta = validate_pack_data(
            data,
            expected_filename_id=stem,
            check_urls=args.check_urls,
        )
        pack_id = str(data.get("id", stem))
        if pack_id in seen_ids:
            errors.append(f"Duplikat `id`: `{pack_id}` sudah dipakai pack lain.")
        seen_ids.add(pack_id)

        if data.get("category") in VALID_CATEGORIES:
            categories.add(data["category"])

        if errors:
            all_errors[path.name] = errors
        if warnings:
            all_warnings[path.name] = warnings

        summaries.append(
            {
                "file": path.name,
                "id": pack_id,
                "name": data.get("name", "-"),
                "type": data.get("type", "-"),
                "category": data.get("category", "-"),
                "version": data.get("version", "-"),
                "author": data.get("author", "-"),
                "valid": len(errors) == 0,
                "domain_count": meta.get("domain_count", meta.get("sampled_domains")),
                "errors": errors,
                "warnings": warnings,
            }
        )

    passed = len(all_errors) == 0
    md_lines = [
        "<!-- wifi-monitor-marketplace-bot -->",
        "## 🤖 Monitor WiFi Marketplace Bot — Laporan Validasi",
        "",
        f"**Status:** {'✅ LULUS VALIDASI' if passed else '❌ PERLU PERBAIKAN'}",
        f"**Total Pack Diperiksa:** {len(summaries)}",
        "",
        "| Pack | Tipe | Kategori | Versi | Author | Status |",
        "|---|---|---|---|---|---|",
    ]
    for s in summaries:
        icon = "✅" if s["valid"] else "❌"
        extra = f" ({s['domain_count']} domain)" if s.get("domain_count") is not None else ""
        md_lines.append(
            f"| `{s['id']}` — {s['name']} | `{s['type']}` | `{s['category']}` | `v{s['version']}` | @{s['author']} | {icon}{extra} |"
        )

    if all_errors:
        md_lines.extend(["", "### ❌ Error yang Harus Diperbaiki"])
        for fname, errs in all_errors.items():
            md_lines.append(f"- **{fname}**")
            for e in errs:
                md_lines.append(f"  - {e}")

    if all_warnings:
        md_lines.extend(["", "### ⚠️ Catatan / Peringatan"])
        for fname, warns in all_warnings.items():
            md_lines.append(f"- **{fname}**")
            for w in warns:
                md_lines.append(f"  - {w}")

    md_lines.extend(
        [
            "",
            "_Setelah PR ini di-merge ke `main`, Marketplace Bot akan otomatis memperbarui `marketplace/index.json` sehingga pack langsung muncul di Dashboard Monitor WiFi pengguna._",
        ]
    )
    report_md = "\n".join(md_lines) + "\n"

    if args.report_md:
        Path(args.report_md).write_text(report_md, encoding="utf-8")
    if args.report_json:
        Path(args.report_json).write_text(
            json.dumps(
                {
                    "passed": passed,
                    "total_packs": len(summaries),
                    "categories": sorted(categories),
                    "packs": summaries,
                },
                indent=2,
                ensure_ascii=False,
            )
            + "\n",
            encoding="utf-8",
        )

    print(report_md)
    return 0 if passed else 1


def cmd_build_index(args: argparse.Namespace) -> int:
    packs_dir = Path(args.packs_dir)
    output_path = Path(args.output)
    loaded = load_all_packs(packs_dir)
    normalized_packs: list[dict[str, Any]] = []
    seen_ids: set[str] = set()

    for path, data in loaded:
        errors, _, meta = validate_pack_data(data, expected_filename_id=path.stem, check_urls=False)
        if errors:
            print(f"[ERROR] {path.name}: {'; '.join(errors)}", file=sys.stderr)
            return 1
        pack_id = data["id"].strip()
        if pack_id in seen_ids:
            print(f"[ERROR] Duplikat id: {pack_id}", file=sys.stderr)
            return 1
        seen_ids.add(pack_id)

        entry: dict[str, Any] = {
            "id": pack_id,
            "name": data["name"].strip(),
            "version": data["version"].strip(),
            "type": data["type"].strip(),
            "category": data["category"].strip(),
            "author": data["author"].strip(),
            "description": data["description"].strip(),
            "tags": [t.strip().lower() for t in data.get("tags", []) if t.strip()],
            "verified": bool(data.get("verified", False)),
            "updated_at": data.get("updated_at") or utc_now_iso(),
        }
        if data.get("homepage"):
            entry["homepage"] = data["homepage"].strip()
        if entry["type"] == "blocklist":
            entry["source_url"] = data["source_url"].strip()
            if data.get("domain_count") is not None:
                entry["domain_count"] = int(data["domain_count"])
        else:
            entry["rule_type"] = data["rule_type"].strip()
            unique_domains = sorted({normalize_domain(d) for d in data.get("domains", []) if normalize_domain(d)})
            entry["domains"] = unique_domains
            entry["domain_count"] = len(unique_domains)

        normalized_packs.append(entry)

    normalized_packs.sort(key=lambda p: (not p["verified"], p["category"], p["name"].lower()))

    repo_url = args.repository or os.environ.get("GITHUB_REPOSITORY_URL") or DEFAULT_REPO_URL
    if os.environ.get("GITHUB_REPOSITORY") and not args.repository:
        repo_url = f"https://github.com/{os.environ['GITHUB_REPOSITORY']}"

    # Pertahankan generated_at lama jika isi `packs` sama persis agar bot tidak membuat commit kosong
    generated_at = utc_now_iso()
    if output_path.exists():
        try:
            existing = json.loads(output_path.read_text(encoding="utf-8"))
            if existing.get("packs") == normalized_packs and existing.get("repository") == repo_url:
                generated_at = existing.get("generated_at", generated_at)
        except Exception:
            pass

    index_payload = {
        "schema_version": 1,
        "generated_at": generated_at,
        "repository": repo_url,
        "total_packs": len(normalized_packs),
        "packs": normalized_packs,
    }
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(json.dumps(index_payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"Berhasil membangun {output_path} ({len(normalized_packs)} pack).")
    return 0


def parse_issue_sections(body: str) -> dict[str, str]:
    sections: dict[str, str] = {}
    current_key: str | None = None
    buf: list[str] = []

    for line in body.splitlines():
        if line.startswith("### "):
            if current_key is not None:
                sections[current_key] = "\n".join(buf).strip()
            current_key = line[4:].strip().lower()
            buf = []
        else:
            buf.append(line)
    if current_key is not None:
        sections[current_key] = "\n".join(buf).strip()

    cleaned: dict[str, str] = {}
    for k, v in sections.items():
        if v.strip().lower() in {"_no response_", "none", "-"}:
            cleaned[k] = ""
        else:
            cleaned[k] = v.strip()
    return cleaned


def cmd_from_issue(args: argparse.Namespace) -> int:
    body = Path(args.issue_body_file).read_text(encoding="utf-8")
    sections = parse_issue_sections(body)

    def pick(*keys: str) -> str:
        for k in keys:
            for sk, sv in sections.items():
                if k in sk and sv:
                    return sv
        return ""

    pack_id = pick("pack id", "id pack").lower().strip()
    name = pick("nama pack", "name")
    pack_type = pick("tipe pack", "type").lower().strip()
    category = pick("kategori", "category").lower().strip()
    rule_type = pick("tipe aturan", "rule type").lower().strip()
    description = pick("deskripsi", "description")
    tags_raw = pick("tags", "tag")
    source_url = pick("url sumber", "source url")
    domains_raw = pick("daftar domain", "domains")
    homepage = pick("homepage", "url referensi")
    author = (args.author or "community").lstrip("@").strip()

    tags = [t.strip().lower() for t in re.split(r"[,\n]+", tags_raw) if t.strip()]

    manifest: dict[str, Any] = {
        "id": pack_id,
        "name": name,
        "version": "1.0.0",
        "type": pack_type,
        "category": category,
        "author": author,
        "description": description,
        "tags": tags or [category],
        "verified": False,
        "updated_at": utc_now_iso(),
    }
    if homepage:
        manifest["homepage"] = homepage
    if pack_type == "blocklist":
        manifest["source_url"] = source_url
    elif pack_type == "rule_pack":
        manifest["rule_type"] = rule_type or "custom"
        domains = [
            normalize_domain(line)
            for line in re.split(r"[\n,]+", domains_raw)
            if line.strip() and not line.strip().startswith("#")
        ]
        manifest["domains"] = sorted({d for d in domains if d})

    errors, warnings, _ = validate_pack_data(manifest, expected_filename_id=pack_id or None, check_urls=args.check_urls)

    pack_path = PACKS_DIR / f"{pack_id}.json"
    if not errors and pack_path.exists():
        errors.append(f"Pack dengan ID `{pack_id}` sudah terdaftar di Marketplace.")

    result = {
        "ok": len(errors) == 0,
        "pack_id": pack_id,
        "pack_name": name,
        "category": category,
        "pack_path": str(pack_path.relative_to(REPO_ROOT)) if pack_id else "",
        "errors": errors,
        "warnings": warnings,
    }

    if result["ok"] and args.write:
        PACKS_DIR.mkdir(parents=True, exist_ok=True)
        pack_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    out_json = json.dumps(result, indent=2, ensure_ascii=False)
    if args.result_json:
        Path(args.result_json).write_text(out_json + "\n", encoding="utf-8")
    print(out_json)
    return 0 if result["ok"] else 1


def main() -> int:
    parser = argparse.ArgumentParser(description="Monitor WiFi Marketplace Bot CLI")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_val = sub.add_parser("validate", help="Validasi semua pack di marketplace/packs")
    p_val.add_argument("--packs-dir", default=str(PACKS_DIR))
    p_val.add_argument("--check-urls", action="store_true", help="Uji aksesibilitas HTTP source_url blocklist")
    p_val.add_argument("--report-md", help="Simpan laporan Markdown ke path ini")
    p_val.add_argument("--report-json", help="Simpan laporan JSON ke path ini")
    p_val.set_defaults(func=cmd_validate)

    p_idx = sub.add_parser("build-index", help="Bangun marketplace/index.json dari semua pack valid")
    p_idx.add_argument("--packs-dir", default=str(PACKS_DIR))
    p_idx.add_argument("--output", default=str(INDEX_PATH))
    p_idx.add_argument("--repository", help="Override URL repository GitHub")
    p_idx.set_defaults(func=cmd_build_index)

    p_iss = sub.add_parser("from-issue", help="Konversi GitHub Issue form menjadi manifest pack")
    p_iss.add_argument("--issue-body-file", required=True)
    p_iss.add_argument("--author", default="community")
    p_iss.add_argument("--check-urls", action="store_true")
    p_iss.add_argument("--write", action="store_true", help="Tulis file manifest ke marketplace/packs/<id>.json")
    p_iss.add_argument("--result-json", help="Simpan hasil parsing/validasi JSON")
    p_iss.set_defaults(func=cmd_from_issue)

    args = parser.parse_args()
    return args.func(args)


if __name__ == "__main__":
    raise SystemExit(main())
