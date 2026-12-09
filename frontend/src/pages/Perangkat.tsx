import React, { useCallback, useEffect, useRef, useState } from 'react';
import { useNavigate, useParams, useSearchParams } from 'react-router-dom';
import {
  AlertTriangle,
  ArrowLeft,
  Calendar,
  Check,
  Copy,
  Download,
  HardDrive,
  Save,
  Search,
  Trash2,
} from 'lucide-react';
import { CategoryChart, HourlyChart } from '../components/Chart';
import { DeviceTable } from '../components/DeviceTable';
import {
  CATEGORY_META,
  DeviceDetailResponse,
  DeviceSummary,
  api,
  copyToClipboard,
  formatBytes,
  formatDateTime,
  getCategoryMeta,
} from '../lib/api';

export const Perangkat: React.FC = () => {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();

  if (id) {
    return <DeviceDetailView deviceId={Number(id)} onBack={() => navigate('/perangkat')} />;
  }

  return (
    <DeviceListView
      onSelect={(devId, cat) =>
        navigate(cat ? `/perangkat/${devId}?category=${encodeURIComponent(cat)}` : `/perangkat/${devId}`)
      }
    />
  );
};

const DeviceListView: React.FC<{ onSelect: (id: number, category?: string) => void }> = ({
  onSelect,
}) => {
  const [devices, setDevices] = useState<DeviceSummary[]>([]);
  const [filter, setFilter] = useState<'all' | 'unnamed' | 'randmac'>('all');
  const [loading, setLoading] = useState(true);
  const [togglingId, setTogglingId] = useState<number | null>(null);

  const load = useCallback(async () => {
    try {
      const list = await api.devices();
      setDevices(list);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    load();
    const timer = window.setInterval(load, 15000);
    return () => window.clearInterval(timer);
  }, [load]);

  const handleRename = async (id: number, newName: string) => {
    await api.updateDevice(id, { name: newName });
    await load();
  };

  const handleToggleMonitor = async (id: number, nextState: boolean) => {
    setTogglingId(id);
    try {
      await api.updateDevice(id, { is_monitored: nextState });
      setDevices((prev) =>
        prev.map((d) => (d.id === id ? { ...d, is_monitored: nextState ? 1 : 0 } : d)),
      );
    } finally {
      setTogglingId(null);
    }
  };

  const handleSetAllMonitor = async (enable: boolean) => {
    setTogglingId(-1);
    try {
      await Promise.all(
        devices
          .filter((d) => (enable ? d.is_monitored === 0 : d.is_monitored === 1))
          .map((d) => api.updateDevice(d.id, { is_monitored: enable })),
      );
      setDevices((prev) => prev.map((d) => ({ ...d, is_monitored: enable ? 1 : 0 })));
    } finally {
      setTogglingId(null);
    }
  };

  const activeCount = devices.filter((d) => d.is_monitored === 1).length;
  const hasRandMac = devices.some((d) => d.is_randomized_mac === 1);
  const filtered = devices.filter((d) => {
    if (filter === 'unnamed') return !d.is_named || d.is_custom_name === 0;
    if (filter === 'randmac') return d.is_randomized_mac === 1;
    return true;
  });

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-white">Perangkat Jaringan</h2>
          <p className="text-xs text-slate-400">
            Total {devices.length} perangkat ({activeCount} target ON • klik baris untuk riwayat 24 jam / 1 minggu / 1 bulan)
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="flex items-center gap-1.5 text-xs">
            <button
              type="button"
              disabled={togglingId !== null}
              onClick={() => handleSetAllMonitor(true)}
              className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1.5 font-medium text-emerald-300 hover:bg-emerald-500/20 disabled:opacity-50"
            >
              Semua ON
            </button>
            <button
              type="button"
              disabled={togglingId !== null}
              onClick={() => handleSetAllMonitor(false)}
              className="rounded-lg border border-slate-700 bg-slate-900 px-2.5 py-1.5 font-medium text-slate-300 hover:bg-slate-800 disabled:opacity-50"
            >
              Semua OFF
            </button>
          </div>

          <div className="flex gap-1.5 rounded-lg border border-slate-800 bg-slate-900 p-1 text-xs">
            {[
              { id: 'all', label: 'Semua' },
              { id: 'unnamed', label: 'Otomatis / Belum Dinamai' },
              { id: 'randmac', label: 'MAC Acak' },
            ].map((tab) => (
              <button
                key={tab.id}
                onClick={() => setFilter(tab.id as typeof filter)}
                className={`rounded-md px-2.5 py-1 transition ${
                  filter === tab.id
                    ? 'bg-sky-500/20 font-semibold text-sky-300'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>
        </div>
      </div>

      {hasRandMac && (
        <div className="flex items-start gap-3 rounded-xl border border-amber-500/40 bg-amber-500/10 p-3.5 text-xs text-amber-200">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
          <div>
            <p className="font-semibold">Perangkat dengan MAC Acak Terdeteksi</p>
            <p className="mt-0.5 text-amber-200/80">
              Agar perangkat mudah dikenali secara konsisten, matikan fitur &quot;Private / Randomized MAC Address&quot; khusus untuk WiFi rumah di pengaturan WiFi HP penghuni.
            </p>
          </div>
        </div>
      )}

      {loading && devices.length === 0 ? (
        <div className="py-12 text-center text-sm text-slate-400">Memuat perangkat...</div>
      ) : (
        <DeviceTable
          devices={filtered}
          onOpenDevice={onSelect}
          onRenameDevice={handleRename}
          onToggleMonitor={handleToggleMonitor}
          togglingId={togglingId}
        />
      )}
    </div>
  );
};

const RANGE_OPTIONS = [
  { days: 1, label: '24 Jam' },
  { days: 7, label: '1 Minggu' },
  { days: 30, label: '1 Bulan' },
];

const DeviceDetailView: React.FC<{ deviceId: number; onBack: () => void }> = ({
  deviceId,
  onBack,
}) => {
  const [searchParams, setSearchParams] = useSearchParams();
  const initialCat = searchParams.get('category') || 'all';
  const historyRef = useRef<HTMLDivElement>(null);

  const [detail, setDetail] = useState<DeviceDetailResponse | null>(null);
  const [days, setDays] = useState<number>(7);
  const [search, setSearch] = useState('');
  const [category, setCategory] = useState(initialCat);

  const [name, setName] = useState('');
  const [monitored, setMonitored] = useState(true);
  const [notes, setNotes] = useState('');
  const [saving, setSaving] = useState(false);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);

  const [includeAlerts, setIncludeAlerts] = useState(true);
  const [clearing, setClearing] = useState(false);
  const [actionMsg, setActionMsg] = useState<string | null>(null);
  const [initializedForm, setInitializedForm] = useState(false);
  const [copiedDomainKey, setCopiedDomainKey] = useState<string | null>(null);

  const handleCopyDomain = async (domain: string, key: string) => {
    const ok = await copyToClipboard(domain);
    if (ok) {
      setCopiedDomainKey(key);
      window.setTimeout(() => {
        setCopiedDomainKey((cur) => (cur === key ? null : cur));
      }, 1500);
    }
  };

  const load = useCallback(async () => {
    const res = await api.deviceDetail(deviceId, {
      days,
      search: search.trim() || undefined,
      category,
    });
    setDetail(res);
    if (!initializedForm) {
      setName(res.device.name || '');
      setMonitored(res.device.is_monitored === 1);
      setNotes(res.device.notes || '');
      setInitializedForm(true);
    }
  }, [deviceId, days, search, category, initializedForm]);

  useEffect(() => {
    setInitializedForm(false);
  }, [deviceId]);

  useEffect(() => {
    const t = window.setTimeout(load, 150);
    return () => window.clearTimeout(t);
  }, [load]);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setSavedMsg(null);
    try {
      await api.updateDevice(deviceId, { name, is_monitored: monitored, notes });
      await load();
      setSavedMsg('Perubahan perangkat disimpan.');
    } finally {
      setSaving(false);
    }
  };

  const handleClearHistory = async (olderThanDays?: number) => {
    if (!detail) return;
    const label = olderThanDays
      ? `semua history ${detail.display_name} yang lebih lama dari ${olderThanDays} hari`
      : `SEMUA history ${detail.display_name}`;
    if (!window.confirm(`Hapus ${label}? Tindakan ini tidak bisa dibatalkan.`)) {
      return;
    }
    setClearing(true);
    setActionMsg(null);
    try {
      const res = await api.clearDeviceHistory(deviceId, {
        older_than_days: olderThanDays,
        include_alerts: includeAlerts,
      });
      await load();
      setActionMsg(
        `Berhasil menghapus ${res.deleted_events} log DNS dan ${res.deleted_alerts} alert. Ukuran DB sekarang: ${formatBytes(res.db_size_bytes)}.`,
      );
    } catch (err) {
      setActionMsg(err instanceof Error ? err.message : 'Gagal menghapus history');
    } finally {
      setClearing(false);
    }
  };

  const handleDeleteDevice = async () => {
    if (!detail) return;
    if (
      !window.confirm(
        `Hapus perangkat "${detail.display_name}" beserta seluruh history dan alert-nya?`,
      )
    ) {
      return;
    }
    setClearing(true);
    try {
      await api.deleteDevice(deviceId);
      onBack();
    } catch (err) {
      setActionMsg(err instanceof Error ? err.message : 'Gagal menghapus perangkat');
      setClearing(false);
    }
  };

  const selectCategory = (cat: string, scrollToHistory = false) => {
    const next = category === cat && cat !== 'all' ? 'all' : cat;
    setCategory(next);
    if (next === 'all') {
      searchParams.delete('category');
    } else {
      searchParams.set('category', next);
    }
    setSearchParams(searchParams, { replace: true });
    if (scrollToHistory) {
      window.setTimeout(() => {
        historyRef.current?.scrollIntoView({ behavior: 'smooth', block: 'start' });
      }, 60);
    }
  };

  if (!detail) {
    return (
      <div className="py-12 text-center text-sm text-slate-400">
        Memuat detail perangkat...
      </div>
    );
  }

  const rangeLabel =
    days <= 1 ? '24 Jam Terakhir' : days === 7 ? '1 Minggu Terakhir' : `${days} Hari Terakhir`;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <button
            onClick={onBack}
            className="inline-flex items-center gap-1 rounded-lg border border-slate-800 bg-slate-900 px-3 py-1.5 text-xs text-slate-300 hover:bg-slate-800"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            Kembali
          </button>
          <div>
            <div className="flex items-center gap-2">
              <h2 className="text-xl font-bold text-white">{detail.display_name}</h2>
              <span
                className={`rounded-full px-2 py-0.5 text-xs ${
                  detail.is_online
                    ? 'bg-emerald-500/20 text-emerald-300'
                    : 'bg-slate-800 text-slate-400'
                }`}
              >
                {detail.is_online ? 'Online' : 'Offline'}
              </span>
            </div>
            <p className="font-mono text-xs text-slate-400">
              IP: {detail.device.last_ip} • MAC: {detail.device.mac || 'Belum diketahui'} • Pertama terlihat: {formatDateTime(detail.device.first_seen)}
            </p>
          </div>
        </div>

        {/* Range Switcher */}
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex items-center gap-1 rounded-lg border border-slate-800 bg-slate-900 p-1 text-xs">
            <Calendar className="ml-1.5 mr-1 h-3.5 w-3.5 text-slate-400" />
            {RANGE_OPTIONS.map((opt) => (
              <button
                key={opt.days}
                onClick={() => setDays(opt.days)}
                className={`rounded-md px-2.5 py-1 transition ${
                  days === opt.days
                    ? 'bg-sky-500/20 font-semibold text-sky-300'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {opt.label}
              </button>
            ))}
          </div>

          <button
            onClick={() =>
              api.downloadCsv({
                device_id: deviceId,
                category,
                search: search.trim() || undefined,
                days,
              })
            }
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800"
          >
            <Download className="h-3.5 w-3.5" />
            CSV
          </button>
        </div>
      </div>

      {/* Edit Device */}
      <form
        onSubmit={handleSave}
        className="grid grid-cols-1 gap-4 rounded-xl border border-slate-800 bg-slate-900/70 p-4 md:grid-cols-4"
      >
        <div>
          <label className="mb-1 block text-xs text-slate-400">Nama Perangkat</label>
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Mis: HP Ayah, iPad Adik"
            className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm text-white outline-none focus:border-sky-500"
          />
        </div>
        <div>
          <label className="mb-1 block text-xs text-slate-400">Catatan</label>
          <input
            type="text"
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            placeholder="Opsional"
            className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm text-white outline-none focus:border-sky-500"
          />
        </div>
        <div className="flex items-end pb-1">
          <label className="flex cursor-pointer items-center gap-2 text-sm text-slate-200">
            <input
              type="checkbox"
              checked={monitored}
              onChange={(e) => setMonitored(e.target.checked)}
              className="h-4 w-4 rounded border-slate-700 bg-slate-950"
            />
            Pantau & Kirim Alert
          </label>
        </div>
        <div className="flex items-end justify-end gap-2">
          {savedMsg && <span className="text-xs text-emerald-400">{savedMsg}</span>}
          <button
            type="submit"
            disabled={saving}
            className="inline-flex items-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-xs font-semibold text-white hover:bg-sky-500"
          >
            <Save className="h-3.5 w-3.5" />
            Simpan
          </button>
        </div>
      </form>

      {/* Storage & Cleanup Bar */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-4 text-xs text-slate-300">
            <span className="inline-flex items-center gap-1.5">
              <HardDrive className="h-4 w-4 text-sky-400" />
              Query ({rangeLabel}):{' '}
              <strong className="text-white">
                {detail.total_queries.toLocaleString('id-ID')}
              </strong>
            </span>
            <span>
              Baris log perangkat:{' '}
              <strong className="text-white">
                {detail.stored_rows.toLocaleString('id-ID')}
              </strong>
            </span>
            <span>
              Ukuran DB server:{' '}
              <strong className="text-white">{formatBytes(detail.db_size_bytes)}</strong>
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <label className="mr-1 flex cursor-pointer items-center gap-1.5 text-xs text-slate-400">
              <input
                type="checkbox"
                checked={includeAlerts}
                onChange={(e) => setIncludeAlerts(e.target.checked)}
                className="rounded border-slate-700 bg-slate-950"
              />
              Ikut hapus alert
            </label>
            <button
              type="button"
              disabled={clearing}
              onClick={() => handleClearHistory(7)}
              className="inline-flex items-center gap-1 rounded-lg border border-amber-500/40 bg-amber-500/10 px-2.5 py-1.5 text-xs font-medium text-amber-200 hover:bg-amber-500/20 disabled:opacity-50"
            >
              <Trash2 className="h-3.5 w-3.5" />
              Hapus &gt; 7 Hari
            </button>
            <button
              type="button"
              disabled={clearing}
              onClick={() => handleClearHistory(undefined)}
              className="inline-flex items-center gap-1 rounded-lg border border-red-500/40 bg-red-500/15 px-2.5 py-1.5 text-xs font-medium text-red-200 hover:bg-red-500/25 disabled:opacity-50"
            >
              <Trash2 className="h-3.5 w-3.5" />
              Hapus Semua History
            </button>
            <button
              type="button"
              disabled={clearing}
              onClick={handleDeleteDevice}
              className="inline-flex items-center gap-1 rounded-lg border border-slate-700 bg-slate-800 px-2.5 py-1.5 text-xs text-slate-300 hover:border-red-500/50 hover:text-red-300 disabled:opacity-50"
            >
              Hapus Perangkat
            </button>
          </div>
        </div>
        {actionMsg && (
          <p className="mt-2.5 text-xs text-emerald-300">{actionMsg}</p>
        )}
      </div>

      {/* Charts */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-5 lg:col-span-2">
          <h3 className="text-sm font-semibold text-white">
            {days <= 1
              ? 'Aktivitas per Jam (24 Jam)'
              : `Aktivitas Harian (${rangeLabel})`}
          </h3>
          <HourlyChart data={detail.hourly} />
        </div>
        <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-5">
          <div className="mb-3 flex items-center justify-between gap-2">
            <h3 className="text-sm font-semibold text-white">
              Kategori Teratas ({rangeLabel})
            </h3>
            {category !== 'all' && (
              <button
                type="button"
                onClick={() => selectCategory('all')}
                className="text-xs text-sky-400 hover:text-sky-300"
              >
                Reset
              </button>
            )}
          </div>
          <CategoryChart
            data={detail.categories}
            selectedCategory={category}
            onSelectCategory={(cat) => selectCategory(cat, true)}
          />
        </div>
      </div>

      {/* Domain History */}
      <div
        ref={historyRef}
        className="overflow-hidden rounded-xl border border-slate-800 bg-slate-900/70"
      >
        <div className="space-y-3 border-b border-slate-800 px-5 py-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <h3 className="text-sm font-semibold text-white">
              Riwayat Domain ({rangeLabel})
              {category !== 'all' && ` • ${getCategoryMeta(category).label}`} —{' '}
              {detail.top_domains.length} domain
            </h3>
            <div className="flex flex-wrap items-center gap-2">
              <div className="relative">
                <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-slate-500" />
                <input
                  type="text"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="Cari domain..."
                  className="w-44 rounded-lg border border-slate-700 bg-slate-950 py-1 pl-8 pr-2.5 text-xs text-white outline-none focus:border-sky-500"
                />
              </div>
            </div>
          </div>
          <div className="flex flex-wrap gap-1.5">
            <button
              type="button"
              onClick={() => selectCategory('all')}
              className={`rounded-md border px-2.5 py-1 text-xs font-medium transition ${
                category === 'all'
                  ? 'border-sky-500/60 bg-sky-500/20 text-sky-200'
                  : 'border-slate-700 bg-slate-950 text-slate-400 hover:text-slate-200'
              }`}
            >
              Semua
            </button>
            {Object.entries(CATEGORY_META).map(([key, meta]) => {
              const count = detail.categories.find((c) => c.category === key)?.count ?? 0;
              const active = category === key;
              return (
                <button
                  key={key}
                  type="button"
                  onClick={() => selectCategory(key)}
                  className={`rounded-md border px-2.5 py-1 text-xs font-medium transition ${
                    active
                      ? `${meta.badgeClass} ring-1 ring-white/40`
                      : 'border-slate-800 bg-slate-950 text-slate-400 hover:border-slate-700 hover:text-slate-200'
                  }`}
                >
                  {meta.label}
                  {count > 0 && <span className="ml-1 opacity-75">({count})</span>}
                </button>
              );
            })}
          </div>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-slate-800 bg-slate-900 text-xs uppercase text-slate-400">
              <tr>
                <th className="px-4 py-2.5">Domain</th>
                <th className="px-4 py-2.5">Kategori</th>
                <th className="px-4 py-2.5">Jumlah Akses</th>
                <th className="px-4 py-2.5">Terakhir Diakses</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {detail.top_domains.length === 0 ? (
                <tr>
                  <td colSpan={4} className="px-4 py-8 text-center text-slate-500">
                    Belum ada riwayat domain pada rentang ini.
                  </td>
                </tr>
              ) : (
                detail.top_domains.map((item, idx) => {
                  const meta = getCategoryMeta(item.category);
                  const rowKey = `${item.domain}-${idx}`;
                  const isCopied = copiedDomainKey === rowKey;
                  return (
                    <tr key={rowKey} className="hover:bg-slate-800/40">
                      <td className="max-w-xs px-4 py-2.5 font-mono text-xs text-slate-100">
                        <div className="flex items-center gap-1.5">
                          <span className="truncate" title={item.domain}>
                            {item.domain}
                          </span>
                          <button
                            type="button"
                            onClick={() => handleCopyDomain(item.domain, rowKey)}
                            title={isCopied ? 'Domain tersalin' : 'Salin domain'}
                            aria-label={`Salin domain ${item.domain}`}
                            className={`shrink-0 rounded p-1 transition ${
                              isCopied
                                ? 'bg-emerald-500/20 text-emerald-300'
                                : 'text-slate-400 hover:bg-slate-800 hover:text-sky-300'
                            }`}
                          >
                            {isCopied ? (
                              <Check className="h-3.5 w-3.5" />
                            ) : (
                              <Copy className="h-3.5 w-3.5" />
                            )}
                          </button>
                        </div>
                      </td>
                      <td className="px-4 py-2.5">
                        <span className={`rounded border px-2 py-0.5 text-xs ${meta.badgeClass}`}>
                          {meta.label}
                        </span>
                        {item.category_source === 'keyword' && (
                          <span className="ml-1.5 rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] text-amber-300">
                            Dugaan
                          </span>
                        )}
                      </td>
                      <td className="px-4 py-2.5 text-slate-300">{item.hits}x</td>
                      <td className="px-4 py-2.5 text-xs text-slate-400">
                        {formatDateTime(item.last_seen)}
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
