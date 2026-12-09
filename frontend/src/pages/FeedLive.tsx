import React, { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Check,
  CheckCircle2,
  Copy,
  Download,
  Pause,
  Play,
  Search,
  Trash2,
} from 'lucide-react';
import {
  CATEGORY_META,
  DeviceSummary,
  DnsEventWithDevice,
  api,
  copyToClipboard,
  formatBytes,
  formatTime,
  getCategoryMeta,
} from '../lib/api';
import { wsClient } from '../lib/ws';

export const FeedLive: React.FC = () => {
  const navigate = useNavigate();
  const [events, setEvents] = useState<DnsEventWithDevice[]>([]);
  const [total, setTotal] = useState(0);
  const [devices, setDevices] = useState<DeviceSummary[]>([]);
  const [paused, setPaused] = useState(false);

  const [deviceId, setDeviceId] = useState<string>('all');
  const [category, setCategory] = useState<string>('all');
  const [status, setStatus] = useState<string>('all');
  const [search, setSearch] = useState<string>('');
  const [loading, setLoading] = useState(true);
  const [copiedId, setCopiedId] = useState<number | null>(null);
  const [clearing, setClearing] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);

  const loadDevices = useCallback(async () => {
    try {
      const list = await api.devices();
      setDevices(list);
    } catch {
      // abaikan
    }
  }, []);

  const loadEvents = useCallback(async () => {
    setLoading(true);
    try {
      const res = await api.events({
        device_id: deviceId === 'all' ? undefined : Number(deviceId),
        category,
        status,
        search: search.trim() || undefined,
        monitored_only: deviceId === 'all',
        limit: 120,
      });
      setEvents(res.items);
      setTotal(res.total);
    } finally {
      setLoading(false);
    }
  }, [deviceId, category, status, search]);

  useEffect(() => {
    loadDevices();
  }, [loadDevices]);

  useEffect(() => {
    const t = window.setTimeout(loadEvents, 180);
    return () => window.clearTimeout(t);
  }, [loadEvents]);

  useEffect(() => {
    const unsub = wsClient.subscribe((msg) => {
      if (msg.type !== 'dns_event' || paused) return;
      const ev = msg.payload;

      if (deviceId !== 'all' && ev.device_id !== Number(deviceId)) return;
      if (deviceId === 'all') {
        const target = devices.find((d) => d.id === ev.device_id);
        if (target && target.is_monitored === 0) return;
      }
      if (category !== 'all' && ev.category !== category) return;
      if (status !== 'all' && ev.status !== status) return;
      if (
        search.trim() &&
        !ev.domain.toLowerCase().includes(search.trim().toLowerCase()) &&
        !(ev.device_name || '').toLowerCase().includes(search.trim().toLowerCase()) &&
        !ev.client_ip.includes(search.trim())
      ) {
        return;
      }

      setEvents((prev) => {
        const idx = prev.findIndex((x) => x.id === ev.id);
        if (idx >= 0) {
          const copy = [...prev];
          copy.splice(idx, 1);
          return [ev, ...copy].slice(0, 200);
        }
        return [ev, ...prev].slice(0, 200);
      });
      setTotal((t) => t + 1);
    });
    return unsub;
  }, [paused, deviceId, category, status, search, devices]);

  const showToastMsg = (msg: string) => {
    setFeedback(msg);
    window.setTimeout(() => setFeedback(null), 4000);
  };

  const handleClearHistory = async () => {
    const selectedDev =
      deviceId !== 'all' ? devices.find((d) => d.id === Number(deviceId)) : undefined;
    const confirmText = selectedDev
      ? `Hapus semua history DNS untuk target "${selectedDev.display_name}"?`
      : 'Hapus SEMUA history DNS di Feed Live untuk seluruh perangkat?';
    if (!window.confirm(confirmText)) return;

    setClearing(true);
    try {
      const res = selectedDev
        ? await api.clearDeviceHistory(selectedDev.id, { include_alerts: false })
        : await api.clearAllHistory({ include_alerts: false });
      showToastMsg(
        `Berhasil menghapus ${res.deleted_events} log DNS. Ukuran DB: ${formatBytes(res.db_size_bytes)}.`,
      );
      await Promise.all([loadEvents(), loadDevices()]);
    } catch (err) {
      showToastMsg(err instanceof Error ? err.message : 'Gagal menghapus history');
    } finally {
      setClearing(false);
    }
  };

  const handleWhitelist = async (domain: string) => {
    await api.addDomainRule({
      pattern: domain,
      rule_type: 'whitelist',
      note: 'Ditandai aman dari Feed Live',
    });
    loadEvents();
  };

  const handleCopyDomain = async (domain: string, rowId: number) => {
    const copied = await copyToClipboard(domain);
    if (copied) {
      setCopiedId(rowId);
      window.setTimeout(() => {
        setCopiedId((cur) => (cur === rowId ? null : cur));
      }, 1500);
    }
  };

  const handleExport = () => {
    api.downloadCsv({
      device_id: deviceId === 'all' ? undefined : Number(deviceId),
      category,
      search: search.trim() || undefined,
      days: 7,
    });
  };

  const activeTargetCount = devices.filter((d) => d.is_monitored === 1).length;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-white">Feed Live DNS</h2>
          <p className="text-xs text-slate-400">
            Aliran query domain real-time ({total.toLocaleString('id-ID')} catatan cocok •{' '}
            <button
              type="button"
              onClick={() => navigate('/perangkat')}
              className="text-sky-400 hover:underline"
            >
              {activeTargetCount}/{devices.length} target ON (atur di Perangkat)
            </button>
            )
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={() => setPaused((p) => !p)}
            className={`inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition ${
              paused
                ? 'border-amber-500/40 bg-amber-500/15 text-amber-300'
                : 'border-emerald-500/40 bg-emerald-500/15 text-emerald-300'
            }`}
          >
            {paused ? <Play className="h-3.5 w-3.5" /> : <Pause className="h-3.5 w-3.5" />}
            {paused ? 'Lanjutkan Live' : 'Live Aktif'}
          </button>

          <button
            onClick={handleExport}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800"
          >
            <Download className="h-3.5 w-3.5" />
            Ekspor CSV
          </button>

          <button
            onClick={handleClearHistory}
            disabled={clearing}
            className="inline-flex items-center gap-1.5 rounded-lg border border-red-500/40 bg-red-500/15 px-3 py-1.5 text-xs font-medium text-red-200 hover:bg-red-500/25 disabled:opacity-50"
          >
            <Trash2 className="h-3.5 w-3.5" />
            {deviceId === 'all' ? 'Hapus History' : 'Hapus History Target'}
          </button>
        </div>
      </div>

      {feedback && (
        <div className="rounded-lg border border-sky-500/40 bg-sky-500/10 px-3.5 py-2 text-xs text-sky-200">
          {feedback}
        </div>
      )}

      {/* Filters */}
      <div className="grid grid-cols-1 gap-2.5 rounded-xl border border-slate-800 bg-slate-900/70 p-3 sm:grid-cols-2 lg:grid-cols-4">
        <div className="relative">
          <Search className="absolute left-3 top-2.5 h-4 w-4 text-slate-500" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Cari domain, nama perangkat, IP..."
            className="w-full rounded-lg border border-slate-700 bg-slate-950 py-1.5 pl-9 pr-3 text-sm text-white outline-none focus:border-sky-500"
          />
        </div>

        <select
          value={deviceId}
          onChange={(e) => setDeviceId(e.target.value)}
          className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm text-white outline-none focus:border-sky-500"
        >
          <option value="all">Semua Target Aktif (ON)</option>
          {devices.map((d) => (
            <option key={d.id} value={d.id}>
              {d.display_name} ({d.last_ip}) {d.is_monitored === 0 ? '[OFF]' : ''}
            </option>
          ))}
        </select>

        <select
          value={category}
          onChange={(e) => setCategory(e.target.value)}
          className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm text-white outline-none focus:border-sky-500"
        >
          <option value="all">Semua Kategori</option>
          {Object.entries(CATEGORY_META).map(([key, meta]) => (
            <option key={key} value={key}>
              {meta.label}
            </option>
          ))}
        </select>

        <select
          value={status}
          onChange={(e) => setStatus(e.target.value)}
          className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm text-white outline-none focus:border-sky-500"
        >
          <option value="all">Semua Status</option>
          <option value="allowed">Diizinkan</option>
          <option value="blocked">Diblokir AdGuard</option>
        </select>
      </div>

      {/* Table */}
      <div className="overflow-hidden rounded-xl border border-slate-800 bg-slate-900/70">
        <div className="overflow-x-auto">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-slate-800 bg-slate-900 text-xs uppercase text-slate-400">
              <tr>
                <th className="px-4 py-2.5">Waktu</th>
                <th className="px-4 py-2.5">Perangkat</th>
                <th className="px-4 py-2.5">Domain</th>
                <th className="px-4 py-2.5">Kategori</th>
                <th className="px-4 py-2.5">Status</th>
                <th className="px-4 py-2.5 text-right">Aksi</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {loading && events.length === 0 ? (
                <tr>
                  <td colSpan={6} className="px-4 py-10 text-center text-slate-400">
                    Memuat data DNS...
                  </td>
                </tr>
              ) : events.length === 0 ? (
                <tr>
                  <td colSpan={6} className="px-4 py-10 text-center text-slate-500">
                    Belum ada query DNS yang cocok dengan filter atau target aktif.
                  </td>
                </tr>
              ) : (
                events.map((ev) => {
                  const meta = getCategoryMeta(ev.category);
                  const isRisky = ['pornografi', 'judi_online', 'malware_phishing'].includes(
                    ev.category,
                  );
                  return (
                    <tr
                      key={ev.id}
                      className={isRisky ? 'bg-red-950/15 hover:bg-red-950/25' : 'hover:bg-slate-800/40'}
                    >
                      <td className="whitespace-nowrap px-4 py-2.5 font-mono text-xs text-slate-400">
                        {formatTime(ev.last_seen)}
                      </td>
                      <td className="px-4 py-2.5">
                        <button
                          onClick={() => navigate(`/perangkat/${ev.device_id}`)}
                          className="font-medium text-sky-300 hover:underline"
                        >
                          {ev.device_name || 'Belum diberi nama'}
                        </button>
                        <div className="text-[11px] text-slate-500">{ev.client_ip}</div>
                      </td>
                      <td className="max-w-xs px-4 py-2.5 font-mono text-xs text-slate-100">
                        <div className="flex items-center gap-1.5">
                          <span className="truncate" title={ev.domain}>
                            {ev.domain}
                          </span>
                          {ev.hit_count > 1 && (
                            <span className="shrink-0 rounded bg-slate-800 px-1.5 py-0.5 text-[10px] text-slate-300">
                              {ev.hit_count}x
                            </span>
                          )}
                          <button
                            type="button"
                            onClick={() => handleCopyDomain(ev.domain, ev.id)}
                            title={copiedId === ev.id ? 'Domain tersalin' : 'Salin domain'}
                            aria-label={`Salin domain ${ev.domain}`}
                            className={`shrink-0 rounded p-1 transition ${
                              copiedId === ev.id
                                ? 'bg-emerald-500/20 text-emerald-300'
                                : 'text-slate-400 hover:bg-slate-800 hover:text-sky-300'
                            }`}
                          >
                            {copiedId === ev.id ? (
                              <Check className="h-3.5 w-3.5" />
                            ) : (
                              <Copy className="h-3.5 w-3.5" />
                            )}
                          </button>
                        </div>
                      </td>
                      <td className="px-4 py-2.5">
                        <div className="flex flex-wrap items-center gap-1">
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
                      <td className="px-4 py-2.5 text-xs">
                        <span
                          className={
                            ev.status === 'blocked' ? 'text-red-400' : 'text-emerald-400'
                          }
                        >
                          {ev.status === 'blocked' ? 'Diblokir' : 'Diizinkan'}
                        </span>
                      </td>
                      <td className="px-4 py-2.5 text-right">
                        {isRisky && (
                          <button
                            onClick={() => handleWhitelist(ev.domain)}
                            className="inline-flex items-center gap-1 rounded bg-emerald-500/15 px-2 py-1 text-xs text-emerald-300 hover:bg-emerald-500/30"
                          >
                            <CheckCircle2 className="h-3 w-3" />
                            Aman
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};
