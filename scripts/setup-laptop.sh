#!/usr/bin/env bash
set -euo pipefail

# ==============================================================================
# Setup Laptop Linux (Ubuntu 24.04) sebagai Server DNS Rumah 24 Jam
# - Mematikan systemd-resolved DNSStubListener agar port 53 bebas untuk AdGuard Home
# - Mengatur agar laptop tidak tidur saat tutup layar ditutup (lid switch)
# - Opsional: Mengatur IP statis pada interface LAN/WiFi aktif
# ==============================================================================

if [[ "${EUID}" -ne 0 ]]; then
  echo "Harap jalankan script ini dengan sudo: sudo bash $0"
  exit 1
fi

echo "=== 1. Memeriksa konflik port 53 (systemd-resolved) ==="
mkdir -p /etc/systemd/resolved.conf.d
cat >/etc/systemd/resolved.conf.d/99-wifi-monitor-dns.conf <<'EOF'
[Resolve]
DNS=1.1.1.1 9.9.9.9
FallbackDNS=8.8.8.8
DNSStubListener=no
EOF

if [[ -L /etc/resolv.conf ]] && [[ "$(readlink -f /etc/resolv.conf)" == *stub-resolv.conf* ]]; then
  ln -sf /run/systemd/resolve/resolv.conf /etc/resolv.conf
fi

systemctl restart systemd-resolved
echo "✓ systemd-resolved DNSStubListener dimatikan. Status port 53:"
ss -tulpn | grep ':53 ' || echo "  Port 53 sekarang bebas."

echo ""
echo "=== 2. Menonaktifkan mode sleep saat tutup laptop ditutup ==="
mkdir -p /etc/systemd/logind.conf.d
cat >/etc/systemd/logind.conf.d/99-wifi-monitor-lid.conf <<'EOF'
[Login]
HandleLidSwitch=ignore
HandleLidSwitchExternalPower=ignore
HandleLidSwitchDocked=ignore
EOF
systemctl restart systemd-logind || true
echo "✓ Laptop tetap menyala saat layar ditutup."

echo ""
echo "=== 3. Konfigurasi IP Statis (NetworkManager / nmcli) ==="
echo "Daftar koneksi NetworkManager yang tersedia:"
nmcli -t -f NAME,TYPE,DEVICE connection show || true
echo ""
read -r -p "Apakah Anda ingin mengatur IP statis sekarang lewat nmcli? (y/N): " SET_IP
if [[ "${SET_IP,,}" == "y" ]]; then
  read -r -p "Nama koneksi NetworkManager (contoh: OpungToba): " CONN_NAME
  read -r -p "IP Statis + prefix (contoh: 192.168.1.15/24): " STATIC_CIDR
  read -r -p "Gateway router (contoh: 192.168.1.1): " GATEWAY_IP
  read -r -p "Upstream DNS sementara untuk laptop (contoh: 1.1.1.1,9.9.9.9): " DNS_LIST

  nmcli connection modify "${CONN_NAME}" \
    ipv4.method manual \
    ipv4.addresses "${STATIC_CIDR}" \
    ipv4.gateway "${GATEWAY_IP}" \
    ipv4.dns "${DNS_LIST}"
  nmcli connection up "${CONN_NAME}"
  echo "✓ IP statis ${STATIC_CIDR} diterapkan pada ${CONN_NAME}."
else
  echo "• Dilewati. Pastikan router Anda melakukan DHCP reservation ke IP laptop saat ini."
fi

echo ""
echo "=== 4. Firewall Lokal (UFW) ==="
if command -v ufw >/dev/null 2>&1 && ufw status | grep -q "Status: active"; then
  read -r -p "UFW aktif. Izinkan port 53 (DNS) & 8090 (Dashboard) hanya dari subnet 192.168.0.0/16? (y/N): " ALLOW_UFW
  if [[ "${ALLOW_UFW,,}" == "y" ]]; then
    ufw allow from 192.168.0.0/16 to any port 53 proto udp comment "AdGuard DNS LAN"
    ufw allow from 192.168.0.0/16 to any port 53 proto tcp comment "AdGuard DNS TCP LAN"
    ufw allow from 192.168.0.0/16 to any port 8090 proto tcp comment "WiFi Monitor Dashboard LAN"
    echo "✓ Aturan UFW ditambahkan khusus jaringan lokal."
  fi
else
  echo "• UFW tidak aktif, melewati aturan firewall."
fi

echo ""
echo "Selesai! Langkah berikutnya:"
echo "  1. Pastikan file .env sudah diisi (cp .env.example .env)"
echo "  2. Jalankan: docker compose up -d"
