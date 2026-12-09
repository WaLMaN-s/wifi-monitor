import React, { useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  Check,
  Copy,
  Cpu,
  Eye,
  EyeOff,
  Gauge,
  Globe,
  Loader2,
  Pencil,
  Radio,
  RotateCcw,
  Server,
  Thermometer,
  X,
} from 'lucide-react';
import {
  NetworkStatusResponse,
  PublicIpResponse,
  api,
  copyToClipboard,
  formatDateTime,
} from '../lib/api';
import { WifiLogo } from './WifiLogo';

interface WifiStatusCardProps {
  status: NetworkStatusResponse | null;
  loading: boolean;
  onUpdated: (next: NetworkStatusResponse) => void;
  onRefresh: () => void;
}

function formatByteRate(bytesPerSec: number): string {
  if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) return '0 B/s';
  if (bytesPerSec < 1024) return `${Math.round(bytesPerSec)} B/s`;
  const kb = bytesPerSec / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB/s`;
  const mb = kb / 1024;
  return `${mb.toFixed(2)} MB/s`;
}

function formatUptime(seconds: number): string {
  if (!seconds || seconds < 60) return '< 1 mnt';
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const mins = Math.floor((seconds % 3600) / 60);
  if (days > 0) return `${days} hari ${hours} jam`;
  if (hours > 0) return `${hours} jam ${mins} mnt`;
  return `${mins} mnt`;
}

function formatRamGb(mb: number): string {
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
  return `${mb} MB`;
}

function latencyTone(ms: number | null): string {
  if (ms === null) return 'text-[#cf222e]';
  if (ms < 40) return 'text-[#1a7f37]';
  if (ms < 100) return 'text-[#9a6700]';
  return 'text-[#cf222e]';
}

export const WifiStatusCard: React.FC<WifiStatusCardProps> = ({
  status,
  loading,
  onUpdated,
  onRefresh,
}) => {
  const [testingSpeed, setTestingSpeed] = useState(false);
  const [speedError, setSpeedError] = useState<string | null>(null);

  const [publicIpVisible, setPublicIpVisible] = useState(false);
  const [publicIpLoading, setPublicIpLoading] = useState(false);
  const [publicIpData, setPublicIpData] = useState<PublicIpResponse | null>(null);
  const [publicIpError, setPublicIpError] = useState<string | null>(null);
  const [copiedIp, setCopiedIp] = useState<string | null>(null);

  const [editingSsid, setEditingSsid] = useState(false);
  const [ssidDraft, setSsidDraft] = useState('');
  const [savingSsid, setSavingSsid] = useState(false);

  const handleSpeedtest = async () => {
    if (testingSpeed) return;
    setTestingSpeed(true);
    setSpeedError(null);
    try {
      const res = await api.runSpeedtest();
      if (status) {
        onUpdated({ ...status, last_speedtest: res });
      } else {
        onRefresh();
      }
    } catch (err) {
      setSpeedError(err instanceof Error ? err.message : 'Gagal menjalankan tes kecepatan');
    } finally {
      setTestingSpeed(false);
    }
  };

  const handleTogglePublicIp = async () => {
    if (publicIpVisible) {
      setPublicIpVisible(false);
      return;
    }
    setPublicIpVisible(true);
    if (publicIpData) return;
    setPublicIpLoading(true);
    setPublicIpError(null);
    try {
      const res = await api.publicIp();
      setPublicIpData(res);
    } catch (err) {
      setPublicIpError(err instanceof Error ? err.message : 'Gagal memuat IP publik');
    } finally {
      setPublicIpLoading(false);
    }
  };

  const handleRefreshPublicIp = async () => {
    setPublicIpLoading(true);
    setPublicIpError(null);
    try {
      const res = await api.publicIp();
      setPublicIpData(res);
    } catch (err) {
      setPublicIpError(err instanceof Error ? err.message : 'Gagal memuat IP publik');
    } finally {
      setPublicIpLoading(false);
    }
  };

  const handleCopy = async (value: string) => {
    await copyToClipboard(value);
    setCopiedIp(value);
    window.setTimeout(() => setCopiedIp((cur) => (cur === value ? null : cur)), 1500);
  };

  const startEditSsid = () => {
    setSsidDraft(status?.wifi.custom_ssid || status?.wifi.ssid || '');
    setEditingSsid(true);
  };

  const saveSsid = async (value: string) => {
    setSavingSsid(true);
    try {
      await api.updateWifiName(value);
      setEditingSsid(false);
      onRefresh();
    } finally {
      setSavingSsid(false);
    }
  };

  if (!status && loading) {
    return (
      <div className="rounded-md border border-[#d0d7de] bg-white p-4 text-xs text-[#59636e]">
        Memuat status WiFi &amp; jaringan server...
      </div>
    );
  }

  if (!status) {
    return null;
  }

  const { wifi, traffic, latency, dns_perf, ip_info, server, last_speedtest } = status;

  const signalBadgeClass = !wifi.connected
    ? 'border-[#ff818266] bg-[#ffebe9] text-[#cf222e]'
    : wifi.signal_bars >= 3
      ? 'border-[#4ac26b66] bg-[#dafbe1] text-[#1a7f37]'
      : 'border-[#d4a72c66] bg-[#fff8c5] text-[#9a6700]';

  return (
    <section className="overflow-hidden rounded-md border border-[#d0d7de] bg-white">
      {/* Header Bar: Logo WiFi + Nama WiFi + Badges + Tombol Tes Kecepatan */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#d0d7de] bg-[#f6f8fa] px-4 py-3">
        <div className="flex min-w-0 items-center gap-3">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md border border-[#d0d7de] bg-white">
            <WifiLogo bars={wifi.signal_bars} connected={wifi.connected} className="h-5 w-5" />
          </div>

          <div className="min-w-0">
            {editingSsid ? (
              <div className="flex flex-wrap items-center gap-1.5">
                <input
                  type="text"
                  value={ssidDraft}
                  onChange={(e) => setSsidDraft(e.target.value)}
                  placeholder="Nama WiFi kustom"
                  maxLength={64}
                  autoFocus
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') saveSsid(ssidDraft);
                    if (e.key === 'Escape') setEditingSsid(false);
                  }}
                  className="h-7 w-44 rounded-md border border-[#0969da] bg-white px-2 text-xs font-medium text-[#1f2328] outline-none"
                />
                <button
                  type="button"
                  disabled={savingSsid}
                  onClick={() => saveSsid(ssidDraft)}
                  className="inline-flex h-7 items-center gap-1 rounded-md bg-[#1f883d] px-2 text-xs font-medium text-white hover:bg-[#1a7f37] disabled:opacity-50"
                >
                  <Check className="h-3.5 w-3.5" />
                  Simpan
                </button>
                {wifi.custom_ssid && (
                  <button
                    type="button"
                    disabled={savingSsid}
                    onClick={() => saveSsid('')}
                    title="Gunakan nama SSID otomatis dari router"
                    className="inline-flex h-7 items-center gap-1 rounded-md border border-[#d0d7de] bg-white px-2 text-xs text-[#59636e] hover:bg-[#eff1f3]"
                  >
                    <RotateCcw className="h-3 w-3" />
                    Otomatis
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => setEditingSsid(false)}
                  className="inline-flex h-7 w-7 items-center justify-center rounded-md border border-[#d0d7de] bg-white text-[#59636e] hover:bg-[#eff1f3]"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            ) : (
              <div className="flex flex-wrap items-center gap-2">
                <h3 className="truncate text-sm font-semibold text-[#1f2328]">{wifi.ssid}</h3>
                <button
                  type="button"
                  onClick={startEditSsid}
                  title="Ubah nama tampilan WiFi"
                  className="rounded p-0.5 text-[#59636e] hover:bg-[#eff1f3] hover:text-[#1f2328]"
                >
                  <Pencil className="h-3 w-3" />
                </button>
                <span
                  className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium ${signalBadgeClass}`}
                >
                  {wifi.signal_percent !== null
                    ? `${wifi.signal_percent}% • ${wifi.signal_label}`
                    : wifi.signal_label}
                </span>
                {wifi.band && (
                  <span className="inline-flex items-center gap-1 rounded-full border border-[#d0d7de] bg-white px-2 py-0.5 font-mono text-[11px] text-[#59636e]">
                    <Radio className="h-3 w-3 text-[#0969da]" />
                    {wifi.band}
                  </span>
                )}
              </div>
            )}

            <div className="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-0.5 font-mono text-[11px] text-[#59636e]">
              <span>Interface: {wifi.interface}</span>
              {wifi.signal_dbm !== null && <span>Sinyal: {wifi.signal_dbm} dBm</span>}
              {wifi.link_speed_mbps !== null && <span>Link: {wifi.link_speed_mbps} Mb/s</span>}
              {wifi.bssid && <span className="hidden sm:inline">AP: {wifi.bssid}</span>}
            </div>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={testingSpeed}
            onClick={handleSpeedtest}
            className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-white px-3 py-1.5 text-xs font-medium text-[#1f2328] transition hover:bg-[#eff1f3] disabled:opacity-60"
          >
            {testingSpeed ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin text-[#0969da]" />
            ) : (
              <Gauge className="h-3.5 w-3.5 text-[#0969da]" />
            )}
            {testingSpeed ? 'Mengukur kecepatan...' : 'Tes Kecepatan'}
          </button>
        </div>
      </div>

      {speedError && (
        <div className="border-b border-[#ff818266] bg-[#ffebe9] px-4 py-2 text-xs text-[#cf222e]">
          {speedError}
        </div>
      )}

      {/* 4-Column Metric Grid */}
      <div className="grid grid-cols-1 divide-y divide-[#d0d7de] sm:grid-cols-2 lg:grid-cols-4 lg:divide-x lg:divide-y-0">
        {/* 1. Kecepatan WiFi & Internet */}
        <div className="p-3.5">
          <div className="flex items-center justify-between text-[11px] font-medium uppercase tracking-wide text-[#59636e]">
            <span>Kecepatan WiFi</span>
            <Gauge className="h-3.5 w-3.5 text-[#0969da]" />
          </div>

          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono text-lg font-semibold text-[#1f2328]">
              {wifi.link_speed_mbps !== null ? `${wifi.link_speed_mbps} Mb/s` : '—'}
            </span>
            <span className="text-[11px] text-[#59636e]">link rate</span>
          </div>

          <div className="mt-1.5 flex items-center gap-3 font-mono text-[11px] text-[#59636e]">
            <span className="inline-flex items-center gap-0.5 text-[#1a7f37]">
              <ArrowDown className="h-3 w-3" />
              {formatByteRate(traffic.rx_bytes_per_sec)}
            </span>
            <span className="inline-flex items-center gap-0.5 text-[#0969da]">
              <ArrowUp className="h-3 w-3" />
              {formatByteRate(traffic.tx_bytes_per_sec)}
            </span>
          </div>

          <div className="mt-2.5 border-t border-[#d0d7de] pt-2 text-[11px]">
            {last_speedtest ? (
              <div>
                <div className="flex items-center justify-between font-mono text-[#1f2328]">
                  <span>
                    ↓ <strong>{last_speedtest.download_mbps}</strong> Mbps
                  </span>
                  <span>
                    ↑ <strong>{last_speedtest.upload_mbps}</strong> Mbps
                  </span>
                </div>
                <p className="mt-0.5 text-[10px] text-[#59636e]">
                  Speedtest {last_speedtest.provider} • {formatDateTime(last_speedtest.tested_at)}
                </p>
              </div>
            ) : (
              <p className="text-[#59636e]">
                Internet belum dites — klik <strong>Tes Kecepatan</strong>
              </p>
            )}
          </div>
        </div>

        {/* 2. Ping Router, Internet & Performa DNS AdGuard */}
        <div className="p-3.5">
          <div className="flex items-center justify-between text-[11px] font-medium uppercase tracking-wide text-[#59636e]">
            <span>Ping &amp; Performa DNS</span>
            <Radio className="h-3.5 w-3.5 text-[#1a7f37]" />
          </div>

          <div className="mt-2 space-y-1.5 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-[#59636e]">
                Router {latency.gateway_ip ? `(${latency.gateway_ip})` : ''}
              </span>
              <span className={`font-mono font-semibold ${latencyTone(latency.gateway_ms)}`}>
                {latency.gateway_ms !== null ? `${latency.gateway_ms} ms` : 'Putus'}
              </span>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-[#59636e]">Internet ({latency.internet_target})</span>
              <span className={`font-mono font-semibold ${latencyTone(latency.internet_ms)}`}>
                {latency.internet_ms !== null ? `${latency.internet_ms} ms` : 'Offline'}
              </span>
            </div>
          </div>

          <div className="mt-2.5 border-t border-[#d0d7de] pt-2 text-[11px]">
            <div className="flex items-center justify-between">
              <span className="text-[#59636e]">Respon DNS AdGuard</span>
              <span className="font-mono font-medium text-[#1f2328]">
                {dns_perf.avg_processing_ms !== null ? `${dns_perf.avg_processing_ms} ms` : '—'}
              </span>
            </div>
            <div className="mt-0.5 flex items-center justify-between text-[10px] text-[#59636e]">
              <span>Diblokir (24 jam)</span>
              <span className="font-mono">
                {dns_perf.blocked_percent}% ({dns_perf.blocked_24h.toLocaleString('id-ID')}/
                {dns_perf.queries_24h.toLocaleString('id-ID')})
              </span>
            </div>
          </div>
        </div>

        {/* 3. Info IP & Jaringan Server */}
        <div className="p-3.5">
          <div className="flex items-center justify-between text-[11px] font-medium uppercase tracking-wide text-[#59636e]">
            <span>IP &amp; Jaringan Server</span>
            <Globe className="h-3.5 w-3.5 text-[#0969da]" />
          </div>

          <div className="mt-2 space-y-1.5 text-xs">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[#59636e]">IP LAN</span>
              <span className="font-mono font-medium text-[#1f2328]">{ip_info.lan_ip || '—'}</span>
            </div>
            <div className="flex items-center justify-between gap-2">
              <span className="text-[#59636e]">Tailscale</span>
              <span className="font-mono font-medium text-[#1f2328]">
                {ip_info.tailscale_ip || '—'}
              </span>
            </div>
          </div>

          <div className="mt-2.5 border-t border-[#d0d7de] pt-2 text-[11px]">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[#59636e]">IP Publik ISP</span>
              <div className="flex items-center gap-1">
                {publicIpVisible && publicIpData && (
                  <button
                    type="button"
                    onClick={() => handleCopy(publicIpData.ip)}
                    title="Salin IP Publik"
                    className="rounded p-0.5 text-[#59636e] hover:bg-[#eff1f3] hover:text-[#1f2328]"
                  >
                    {copiedIp === publicIpData.ip ? (
                      <Check className="h-3 w-3 text-[#1a7f37]" />
                    ) : (
                      <Copy className="h-3 w-3" />
                    )}
                  </button>
                )}
                {publicIpVisible && (
                  <button
                    type="button"
                    onClick={handleRefreshPublicIp}
                    disabled={publicIpLoading}
                    title="Muat ulang IP Publik"
                    className="rounded p-0.5 text-[#59636e] hover:bg-[#eff1f3] hover:text-[#1f2328]"
                  >
                    <RotateCcw
                      className={`h-3 w-3 ${publicIpLoading ? 'animate-spin' : ''}`}
                    />
                  </button>
                )}
                <button
                  type="button"
                  onClick={handleTogglePublicIp}
                  className="inline-flex items-center gap-1 rounded border border-[#d0d7de] bg-[#f6f8fa] px-1.5 py-0.5 text-[10px] font-medium text-[#1f2328] hover:bg-[#eff1f3]"
                >
                  {publicIpVisible ? (
                    <>
                      <EyeOff className="h-3 w-3 text-[#59636e]" />
                      Tutup
                    </>
                  ) : (
                    <>
                      <Eye className="h-3 w-3 text-[#59636e]" />
                      Lihat
                    </>
                  )}
                </button>
              </div>
            </div>

            {publicIpVisible ? (
              publicIpLoading ? (
                <p className="mt-1 font-mono text-[11px] text-[#59636e]">Mengambil IP publik...</p>
              ) : publicIpError ? (
                <p className="mt-1 text-[10px] text-[#cf222e]">{publicIpError}</p>
              ) : publicIpData ? (
                <div className="mt-1">
                  <p className="font-mono font-medium text-[#1f2328]">{publicIpData.ip}</p>
                  {(publicIpData.org || publicIpData.city) && (
                    <p className="truncate text-[10px] text-[#59636e]">
                      {[publicIpData.org, publicIpData.city].filter(Boolean).join(' • ')}
                    </p>
                  )}
                </div>
              ) : null
            ) : (
              <p className="mt-1 font-mono text-[11px] text-[#59636e]">•••.•••.•••.•••</p>
            )}
          </div>
        </div>

        {/* 4. Kesehatan Server */}
        <div className="p-3.5">
          <div className="flex items-center justify-between text-[11px] font-medium uppercase tracking-wide text-[#59636e]">
            <span>Kesehatan Server</span>
            <Server className="h-3.5 w-3.5 text-[#59636e]" />
          </div>

          <div className="mt-2 grid grid-cols-2 gap-2 text-xs">
            <div className="flex items-center gap-1.5">
              <Cpu className="h-3.5 w-3.5 shrink-0 text-[#0969da]" />
              <div>
                <span className="font-mono font-semibold text-[#1f2328]">
                  {server.cpu_percent !== null ? `${server.cpu_percent}%` : '—'}
                </span>
                <span className="ml-1 text-[10px] text-[#59636e]">CPU</span>
              </div>
            </div>
            <div className="flex items-center justify-end gap-1">
              <Thermometer className="h-3.5 w-3.5 shrink-0 text-[#9a6700]" />
              <span className="font-mono font-semibold text-[#1f2328]">
                {server.temp_celsius !== null ? `${server.temp_celsius}°C` : '—'}
              </span>
            </div>
          </div>

          <div className="mt-2">
            <div className="flex items-center justify-between text-[11px]">
              <span className="text-[#59636e]">RAM ({server.ram_percent}%)</span>
              <span className="font-mono text-[#1f2328]">
                {formatRamGb(server.ram_used_mb)} / {formatRamGb(server.ram_total_mb)}
              </span>
            </div>
            <div className="mt-1 h-1.5 w-full overflow-hidden rounded-full bg-[#eff1f3]">
              <div
                className={`h-full rounded-full transition-all ${
                  server.ram_percent >= 85
                    ? 'bg-[#cf222e]'
                    : server.ram_percent >= 70
                      ? 'bg-[#9a6700]'
                      : 'bg-[#1a7f37]'
                }`}
                style={{ width: `${Math.min(100, Math.max(0, server.ram_percent))}%` }}
              />
            </div>
          </div>

          <div className="mt-2 flex items-center justify-between border-t border-[#d0d7de] pt-1.5 text-[10px] text-[#59636e]">
            <span>Uptime: {formatUptime(server.uptime_seconds)}</span>
            {server.load_1m !== null && <span className="font-mono">Load {server.load_1m}</span>}
          </div>
        </div>
      </div>
    </section>
  );
};
