#!/usr/bin/env bash
set -euo pipefail

# ==============================================================================
# Backup aman database SQLite + konfigurasi AdGuard Home + config WiFi Monitor
# Contoh cron harian (jam 03:00):
#   0 3 * * * /home/man_s/wifi-monitor/scripts/backup.sh >/dev/null 2>&1
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "${SCRIPT_DIR}")"
BACKUP_DIR="${BACKUP_DIR:-${PROJECT_DIR}/backups}"
KEEP_DAYS="${KEEP_DAYS:-14}"
STAMP="$(date +%Y%m%d-%H%M%S)"
TMP_DIR="$(mktemp -d)"

cleanup() {
  rm -rf "${TMP_DIR}"
}
trap cleanup EXIT

mkdir -p "${BACKUP_DIR}"

DB_FILE="${PROJECT_DIR}/data/backend/wifi_monitor.db"
if [[ -f "${DB_FILE}" ]]; then
  if command -v sqlite3 >/dev/null 2>&1; then
    sqlite3 "${DB_FILE}" ".backup '${TMP_DIR}/wifi_monitor.db'"
  else
    cp "${DB_FILE}" "${TMP_DIR}/wifi_monitor.db"
  fi
fi

cp -a "${PROJECT_DIR}/config" "${TMP_DIR}/config"
if [[ -d "${PROJECT_DIR}/data/adguard/conf" ]]; then
  mkdir -p "${TMP_DIR}/adguard"
  cp -a "${PROJECT_DIR}/data/adguard/conf" "${TMP_DIR}/adguard/conf"
fi
if [[ -f "${PROJECT_DIR}/.env" ]]; then
  cp "${PROJECT_DIR}/.env" "${TMP_DIR}/.env"
fi

ARCHIVE="${BACKUP_DIR}/wifi-monitor-backup-${STAMP}.tar.gz"
tar -czf "${ARCHIVE}" -C "${TMP_DIR}" .

# Hapus backup lama melebihi KEEP_DAYS
find "${BACKUP_DIR}" -type f -name 'wifi-monitor-backup-*.tar.gz' -mtime +"${KEEP_DAYS}" -delete

echo "Backup berhasil dibuat: ${ARCHIVE}"
