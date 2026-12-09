import React, { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Activity,
  CheckCircle2,
  Laptop,
  RefreshCw,
  Server,
  ShieldAlert,
} from 'lucide-react';
import { CategoryChart, HourlyChart } from '../components/Chart';
import {
  OverviewResponse,
  api,
  formatDateTime,
  getCategoryMeta,
} from '../lib/api';
import { wsClient } from '../lib/ws';

export const Beranda: React.FC = () => {
  const navigate = useNavigate();
  const [data, setData] = useState<OverviewResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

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
    const timer = window.setInterval(load, 15000);
    const unsub = wsClient.subscribe((msg) => {
      if (msg.type === 'alert_created' || msg.type === 'alert_updated') {
        load();
      }
    });
    return () => {
      window.clearInterval(timer);
      unsub();
    };
  }, [load]);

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
      <div className="py-16 text-center text-sm text-slate-400">
        Memuat ringkasan jaringan...
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-white">Ringkasan Jaringan Rumah</h2>
          <p className="text-xs text-slate-400">
            Pantau aktivitas domain seluruh perangkat secara lokal dan real-time
          </p>
        </div>
        <button
          onClick={load}
          className="inline-flex items-center gap-1.5 rounded-lg border border-slate-800 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800"
        >
          <RefreshCw className="h-3.5 w-3.5" />
          Muat Ulang
        </button>
      </div>

      {error && (
        <div className="rounded-xl border border-red-500/40 bg-red-500/10 p-4 text-sm text-red-300">
          {error}
        </div>
      )}

      {data && (
        <>
          {/* Summary Cards */}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <div
              onClick={() => navigate('/perangkat')}
              className="cursor-pointer rounded-xl border border-slate-800 bg-slate-900/70 p-4 transition hover:border-slate-700"
            >
              <div className="flex items-center justify-between text-xs text-slate-400">
                <span>Perangkat Aktif (15 mnt)</span>
                <Laptop className="h-4 w-4 text-sky-400" />
              </div>
              <p className="mt-2 text-2xl font-bold text-white">
                {data.active_devices}
              </p>
            </div>

            <div
              onClick={() => navigate('/feed')}
              className="cursor-pointer rounded-xl border border-slate-800 bg-slate-900/70 p-4 transition hover:border-slate-700"
            >
              <div className="flex items-center justify-between text-xs text-slate-400">
                <span>Total Query Hari Ini</span>
                <Activity className="h-4 w-4 text-emerald-400" />
              </div>
              <p className="mt-2 text-2xl font-bold text-white">
                {data.queries_today.toLocaleString('id-ID')}
              </p>
            </div>

            <div
              onClick={() => navigate('/alert')}
              className={`cursor-pointer rounded-xl border p-4 transition ${
                data.violations_today > 0
                  ? 'border-red-500/40 bg-red-950/25 hover:border-red-500/60'
                  : 'border-slate-800 bg-slate-900/70 hover:border-slate-700'
              }`}
            >
              <div className="flex items-center justify-between text-xs text-slate-400">
                <span>Pelanggaran Hari Ini</span>
                <ShieldAlert className="h-4 w-4 text-red-400" />
              </div>
              <p className="mt-2 text-2xl font-bold text-white">
                {data.violations_today.toLocaleString('id-ID')}
              </p>
            </div>

            <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
              <div className="flex items-center justify-between text-xs text-slate-400">
                <span>Status DNS & Collector</span>
                <Server className="h-4 w-4 text-violet-400" />
              </div>
              <p className="mt-2 text-base font-bold text-white">
                {data.health.adguard_ok && data.health.adguard_running
                  ? 'Normal'
                  : 'Gangguan'}
              </p>
              <p className="mt-0.5 truncate text-xs text-slate-400">
                {data.health.last_error
                  ? data.health.last_error
                  : `${data.health.adguard_version || 'AdGuard Home'} • ${data.health.total_processed} diproses`}
              </p>
            </div>
          </div>

          {/* Charts */}
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
            <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-5 lg:col-span-2">
              <h3 className="text-sm font-semibold text-white">
                Aktivitas Query DNS (24 Jam Terakhir)
              </h3>
              <HourlyChart data={data.hourly} />
            </div>

            <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-5">
              <h3 className="mb-4 text-sm font-semibold text-white">
                Distribusi Kategori Hari Ini
              </h3>
              <CategoryChart data={data.categories} />
            </div>
          </div>

          {/* Recent Violations */}
          <div className="overflow-hidden rounded-xl border border-slate-800 bg-slate-900/70">
            <div className="flex items-center justify-between border-b border-slate-800 px-5 py-3.5">
              <h3 className="text-sm font-semibold text-white">
                Pelanggaran Terbaru (Pornografi, Judol, Malware)
              </h3>
              <button
                onClick={() => navigate('/alert')}
                className="text-xs font-medium text-sky-400 hover:text-sky-300"
              >
                Lihat Semua Alert →
              </button>
            </div>

            {data.recent_violations.length === 0 ? (
              <div className="p-8 text-center text-sm text-slate-500">
                Tidak ada akses kategori berbahaya yang tercatat.
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-left text-sm">
                  <thead className="border-b border-slate-800 bg-slate-900 text-xs uppercase text-slate-400">
                    <tr>
                      <th className="px-4 py-2.5">Waktu</th>
                      <th className="px-4 py-2.5">Perangkat</th>
                      <th className="px-4 py-2.5">Domain</th>
                      <th className="px-4 py-2.5">Kategori</th>
                      <th className="px-4 py-2.5 text-right">Aksi</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {data.recent_violations.map((ev) => {
                      const meta = getCategoryMeta(ev.category);
                      return (
                        <tr key={ev.id} className="hover:bg-slate-800/40">
                          <td className="whitespace-nowrap px-4 py-2.5 text-xs text-slate-400">
                            {formatDateTime(ev.last_seen)}
                          </td>
                          <td className="px-4 py-2.5">
                            <button
                              onClick={() => navigate(`/perangkat/${ev.device_id}`)}
                              className="text-left font-medium text-sky-300 hover:underline"
                            >
                              {ev.device_name || 'Belum diberi nama'}
                            </button>
                            <div className="text-xs text-slate-500">{ev.client_ip}</div>
                          </td>
                          <td className="px-4 py-2.5 font-mono text-xs text-slate-200">
                            {ev.domain}{' '}
                            {ev.hit_count > 1 && (
                              <span className="text-slate-400">({ev.hit_count}x)</span>
                            )}
                          </td>
                          <td className="px-4 py-2.5">
                            <div className="flex items-center gap-1.5">
                              <span
                                className={`rounded border px-2 py-0.5 text-xs ${meta.badgeClass}`}
                              >
                                {meta.label}
                              </span>
                              {ev.category_source === 'keyword' && (
                                <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] text-amber-300">
                                  Dugaan
                                </span>
                              )}
                            </div>
                          </td>
                          <td className="px-4 py-2.5 text-right">
                            <button
                              onClick={() => markSafe(ev.domain)}
                              className="inline-flex items-center gap-1 rounded-lg bg-emerald-500/15 px-2.5 py-1 text-xs text-emerald-300 hover:bg-emerald-500/25"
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
