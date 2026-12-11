import React, { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Activity,
  BatteryCharging,
  CheckCircle2,
  Cpu,
  HardDrive,
  Laptop,
  MemoryStick,
  RefreshCw,
  Server,
  ShieldAlert,
  Thermometer,
} from 'lucide-react';
import { CategoryChart, HourlyChart } from '../components/Chart';
import { WifiStatusCard } from '../components/WifiStatusCard';
import {
  NetworkStatusResponse,
  OverviewResponse,
  ServerMetricsSnapshot,
  api,
  formatDateTime,
  getCategoryMeta,
} from '../lib/api';
import { wsClient } from '../lib/ws';

interface BerandaProps {
  networkStatus: NetworkStatusResponse | null;
  onNetworkStatusUpdated: (next: NetworkStatusResponse) => void;
}

export const Beranda: React.FC<BerandaProps> = ({
  networkStatus,
  onNetworkStatusUpdated,
}) => {
  const navigate = useNavigate();
  const [data, setData] = useState<OverviewResponse | null>(null);
  const [serverSnap, setServerSnap] = useState<ServerMetricsSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [netLoading, setNetLoading] = useState(!networkStatus);
  const [error, setError] = useState<string | null>(null);

  const loadServer = useCallback(async () => {
    try {
      const res = await api.serverOverview();
      setServerSnap(res);
    } catch {
      // abaikan agar beranda tetap tampil
    }
  }, []);

  const loadNetwork = useCallback(async () => {
    try {
      const res = await api.networkStatus();
      onNetworkStatusUpdated(res);
    } catch {
      // abaikan agar beranda tetap tampil
    } finally {
      setNetLoading(false);
    }
  }, [onNetworkStatusUpdated]);

  const load = useCallback(async () => {
    try {
      const res = await api.overview();
      setData(res);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Gagal memuat ringkasan');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    load();
    loadNetwork();
    loadServer();
    const timer = window.setInterval(load, 15000);
    const netTimer = window.setInterval(loadNetwork, 5000);
    const srvTimer = window.setInterval(loadServer, 10000);
    const unsub = wsClient.subscribe((msg) => {
      if (msg.type === 'alert_created' || msg.type === 'alert_updated') {
        load();
      }
    });
    return () => {
      window.clearInterval(timer);
      window.clearInterval(netTimer);
      window.clearInterval(srvTimer);
      unsub();
    };
  }, [load, loadNetwork, loadServer]);

  const markSafe = async (domain: string) => {
    await api.addDomainRule({
      pattern: domain,
      rule_type: 'whitelist',
      note: 'Ditandai aman dari Beranda',
    });
    load();
  };

  if (loading && !data) {
    return (
      <div className="py-16 text-center text-sm text-[#59636e]">
        Memuat ringkasan jaringan...
      </div>
    );
  }

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#d0d7de] pb-3.5">
        <div>
          <h2 className="text-lg font-semibold text-[#1f2328]">Ringkasan Jaringan</h2>
          <p className="text-xs text-[#59636e]">
            Pantau aktivitas domain seluruh perangkat secara lokal dan real-time
          </p>
        </div>
        <button
          onClick={() => {
            load();
            loadNetwork();
            loadServer();
          }}
          className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-white px-3 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#f6f8fa]"
        >
          <RefreshCw className="h-3.5 w-3.5 text-[#59636e]" />
          Muat Ulang
        </button>
      </div>

      <WifiStatusCard
        status={networkStatus}
        loading={netLoading}
        onUpdated={onNetworkStatusUpdated}
        onRefresh={loadNetwork}
      />

      {serverSnap && (
        <div
          onClick={() => navigate('/server')}
          className="flex cursor-pointer flex-wrap items-center justify-between gap-2.5 rounded-md border border-[#d0d7de] bg-white px-4 py-2.5 text-xs transition hover:border-[#0969da]"
        >
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5">
            <span className="inline-flex items-center gap-1.5 font-semibold text-[#1f2328]">
              <Server className="h-3.5 w-3.5 text-[#0969da]" />
              Server {serverSnap.hostname || 'Lokal'}
            </span>
            <span className="inline-flex items-center gap-1 font-mono text-[#59636e]">
              <Cpu className="h-3.5 w-3.5 text-[#1a7f37]" />
              CPU <strong className="text-[#1f2328]">{serverSnap.cpu_percent.toFixed(0)}%</strong>
            </span>
            <span className="inline-flex items-center gap-1 font-mono text-[#59636e]">
              <MemoryStick className="h-3.5 w-3.5 text-[#8250df]" />
              RAM <strong className="text-[#1f2328]">{serverSnap.ram_percent.toFixed(0)}%</strong>
            </span>
            <span className="inline-flex items-center gap-1 font-mono text-[#59636e]">
              <HardDrive className="h-3.5 w-3.5 text-[#0969da]" />
              Disk <strong className="text-[#1f2328]">{serverSnap.disk.used_percent.toFixed(0)}%</strong>
            </span>
            {serverSnap.cpu_temp_c !== null && (
              <span className="inline-flex items-center gap-1 font-mono text-[#9a6700]">
                <Thermometer className="h-3.5 w-3.5" />
                {serverSnap.cpu_temp_c.toFixed(0)}°C
              </span>
            )}
            {serverSnap.battery.present && (
              <span className="inline-flex items-center gap-1 font-mono text-[#1a7f37]">
                <BatteryCharging className="h-3.5 w-3.5" />
                {serverSnap.battery.percent ?? '-'}%
              </span>
            )}
          </div>
          <div className="flex items-center gap-2 text-[11px]">
            <span className="rounded-full border border-[#4ac26b66] bg-[#dafbe1] px-2 py-0.5 font-medium text-[#1a7f37]">
              Layanan {serverSnap.services.filter((s) => s.running).length}/{serverSnap.services.length}
            </span>
            <span className="rounded-full border border-[#d0d7de] bg-[#eff1f3] px-2 py-0.5 font-medium text-[#1f2328]">
              Docker {serverSnap.docker.running} aktif
            </span>
            <span className="font-medium text-[#0969da]">Detail →</span>
          </div>
        </div>
      )}

      {error && (
        <div className="rounded-md border border-[#ff818266] bg-[#ffebe9] p-3.5 text-sm text-[#cf222e]">
          {error}
        </div>
      )}

      {data && (
        <>
          {/* Summary Cards */}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div
              onClick={() => navigate('/perangkat')}
              className="cursor-pointer rounded-md border border-[#d0d7de] bg-white p-4 transition hover:border-[#0969da]"
            >
              <div className="flex items-center justify-between text-xs text-[#59636e]">
                <span>Perangkat Aktif (15 mnt)</span>
                <Laptop className="h-4 w-4 text-[#0969da]" />
              </div>
              <p className="mt-1.5 font-mono text-2xl font-semibold text-[#1f2328]">
                {data.active_devices}
              </p>
            </div>

            <div
              onClick={() => navigate('/feed')}
              className="cursor-pointer rounded-md border border-[#d0d7de] bg-white p-4 transition hover:border-[#0969da]"
            >
              <div className="flex items-center justify-between text-xs text-[#59636e]">
                <span>Total Query Hari Ini</span>
                <Activity className="h-4 w-4 text-[#1a7f37]" />
              </div>
              <p className="mt-1.5 font-mono text-2xl font-semibold text-[#1f2328]">
                {data.queries_today.toLocaleString('id-ID')}
              </p>
            </div>

            <div
              onClick={() => navigate('/alert')}
              className={`cursor-pointer rounded-md border p-4 transition ${
                data.violations_today > 0
                  ? 'border-[#ff8182] bg-[#ffebe9]/50 hover:border-[#cf222e]'
                  : 'border-[#d0d7de] bg-white hover:border-[#0969da]'
              }`}
            >
              <div className="flex items-center justify-between text-xs text-[#59636e]">
                <span>Pelanggaran Hari Ini</span>
                <ShieldAlert className="h-4 w-4 text-[#cf222e]" />
              </div>
              <p className="mt-1.5 font-mono text-2xl font-semibold text-[#1f2328]">
                {data.violations_today.toLocaleString('id-ID')}
              </p>
            </div>

            <div className="rounded-md border border-[#d0d7de] bg-white p-4">
              <div className="flex items-center justify-between text-xs text-[#59636e]">
                <span>Status DNS &amp; Collector</span>
                <Server className="h-4 w-4 text-[#59636e]" />
              </div>
              <p className="mt-1.5 text-base font-semibold text-[#1f2328]">
                {data.health.adguard_ok && data.health.adguard_running
                  ? 'Normal'
                  : 'Gangguan'}
              </p>
              <p className="mt-0.5 truncate font-mono text-[11px] text-[#59636e]">
                {data.health.last_error
                  ? data.health.last_error
                  : `${data.health.adguard_version || 'AdGuard Home'} • ${data.health.total_processed} diproses`}
              </p>
            </div>
          </div>

          {/* Charts */}
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
            <div className="rounded-md border border-[#d0d7de] bg-white p-4 lg:col-span-2">
              <h3 className="text-sm font-semibold text-[#1f2328]">
                Aktivitas Query DNS (24 Jam Terakhir)
              </h3>
              <HourlyChart data={data.hourly} />
            </div>

            <div className="rounded-md border border-[#d0d7de] bg-white p-4">
              <h3 className="mb-3 text-sm font-semibold text-[#1f2328]">
                Distribusi Kategori Hari Ini
              </h3>
              <CategoryChart data={data.categories} />
            </div>
          </div>

          {/* Recent Violations */}
          <div className="overflow-hidden rounded-md border border-[#d0d7de] bg-white">
            <div className="flex items-center justify-between border-b border-[#d0d7de] bg-[#f6f8fa] px-4 py-2.5">
              <h3 className="text-sm font-semibold text-[#1f2328]">
                Pelanggaran Terbaru (Pornografi, Judol, Malware)
              </h3>
              <button
                onClick={() => navigate('/alert')}
                className="text-xs font-medium text-[#0969da] hover:underline"
              >
                Lihat Semua Alert →
              </button>
            </div>

            {data.recent_violations.length === 0 ? (
              <div className="p-8 text-center text-sm text-[#59636e]">
                Tidak ada akses kategori berbahaya yang tercatat.
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-left text-sm">
                  <thead className="border-b border-[#d0d7de] bg-[#f6f8fa] text-xs font-semibold text-[#59636e]">
                    <tr>
                      <th className="px-4 py-2">Waktu</th>
                      <th className="px-4 py-2">Perangkat</th>
                      <th className="px-4 py-2">Domain</th>
                      <th className="px-4 py-2">Kategori</th>
                      <th className="px-4 py-2 text-right">Aksi</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[#d0d7de]">
                    {data.recent_violations.map((ev) => {
                      const meta = getCategoryMeta(ev.category);
                      return (
                        <tr key={ev.id} className="hover:bg-[#f6f8fa]">
                          <td className="whitespace-nowrap px-4 py-2.5 font-mono text-xs text-[#59636e]">
                            {formatDateTime(ev.last_seen)}
                          </td>
                          <td className="px-4 py-2.5">
                            <button
                              onClick={() => navigate(`/perangkat/${ev.device_id}`)}
                              className="text-left font-medium text-[#0969da] hover:underline"
                            >
                              {ev.device_name || 'Belum diberi nama'}
                            </button>
                            <div className="font-mono text-[11px] text-[#59636e]">
                              {ev.client_ip}
                            </div>
                          </td>
                          <td className="px-4 py-2.5 font-mono text-xs text-[#1f2328]">
                            {ev.domain}{' '}
                            {ev.hit_count > 1 && (
                              <span className="text-[#59636e]">({ev.hit_count}x)</span>
                            )}
                          </td>
                          <td className="px-4 py-2.5">
                            <div className="flex items-center gap-1.5">
                              <span
                                className={`rounded-full border px-2 py-0.5 text-xs font-medium ${meta.badgeClass}`}
                              >
                                {meta.label}
                              </span>
                              {ev.category_source === 'keyword' && (
                                <span className="rounded-full border border-[#d4a72c66] bg-[#fff8c5] px-1.5 py-0.5 text-[10px] font-medium text-[#9a6700]">
                                  Dugaan
                                </span>
                              )}
                            </div>
                          </td>
                          <td className="px-4 py-2.5 text-right">
                            <button
                              onClick={() => markSafe(ev.domain)}
                              className="inline-flex items-center gap-1 rounded-md border border-[#4ac26b66] bg-[#dafbe1] px-2.5 py-1 text-xs font-medium text-[#116329] hover:bg-[#aceebb]"
                            >
                              <CheckCircle2 className="h-3 w-3" />
                              Tandai Aman
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </>
      )}
    </div>
  );
};
