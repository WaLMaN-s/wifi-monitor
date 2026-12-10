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
        navigate(
          cat
            ? `/perangkat/${devId}?category=${encodeURIComponent(cat)}`
            : `/perangkat/${devId}`,
        )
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
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#d0d7de] pb-3.5">
        <div>
          <h2 className="text-lg font-semibold text-[#1f2328]">Perangkat Jaringan</h2>
          <p className="text-xs text-[#59636e]">
            Total {devices.length} perangkat ({activeCount} target ON • klik baris untuk riwayat 24 jam / 1 minggu / 1 bulan)
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="flex items-center gap-1.5 text-xs">
            <button
              type="button"
              disabled={togglingId !== null}
              onClick={() => handleSetAllMonitor(true)}
              className="rounded-md border border-[#4ac26b66] bg-[#dafbe1] px-2.5 py-1.5 font-medium text-[#116329] hover:bg-[#aceebb] disabled:opacity-50"
            >
              Semua ON
            </button>
            <button
              type="button"
              disabled={togglingId !== null}
              onClick={() => handleSetAllMonitor(false)}
              className="rounded-md border border-[#d0d7de] bg-white px-2.5 py-1.5 font-medium text-[#1f2328] hover:bg-[#f6f8fa] disabled:opacity-50"
            >
              Semua OFF
            </button>
          </div>

          <div className="flex gap-1 rounded-md border border-[#d0d7de] bg-white p-0.5 text-xs">
            {[
              { id: 'all', label: 'Semua' },
              { id: 'unnamed', label: 'Otomatis / Belum Dinamai' },
              { id: 'randmac', label: 'MAC Acak' },
            ].map((tab) => (
              <button
                key={tab.id}
                onClick={() => setFilter(tab.id as typeof filter)}
                className={`rounded px-2.5 py-1 transition ${
                  filter === tab.id
                    ? 'bg-[#eff1f3] font-semibold text-[#1f2328]'
                    : 'text-[#59636e] hover:text-[#1f2328]'
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>
        </div>
      </div>

      {hasRandMac && (
        <div className="flex items-start gap-2.5 rounded-md border border-[#d4a72c66] bg-[#fff8c5] p-3 text-xs text-[#1f2328]">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-[#9a6700]" />
          <div>
            <p className="font-semibold text-[#9a6700]">Perangkat dengan MAC Acak Terdeteksi</p>
            <p className="mt-0.5 text-[#59636e]">
              Agar perangkat mudah dikenali secara konsisten, matikan fitur &quot;Private / Randomized MAC Address&quot; khusus untuk WiFi rumah di pengaturan WiFi HP penghuni.
            </p>
          </div>
        </div>
      )}

      {loading && devices.length === 0 ? (
        <div className="py-12 text-center text-sm text-[#59636e]">Memuat perangkat...</div>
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
      <div className="py-12 text-center text-sm text-[#59636e]">
        Memuat detail perangkat...
      </div>
    );
  }

  const rangeLabel =
    days <= 1 ? '24 Jam Terakhir' : days === 7 ? '1 Minggu Terakhir' : `${days} Hari Terakhir`;

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#d0d7de] pb-3.5">
        <div className="flex items-center gap-3">
          <button
            onClick={onBack}
            className="inline-flex items-center gap-1 rounded-md border border-[#d0d7de] bg-white px-2.5 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#f6f8fa]"
          >
            <ArrowLeft className="h-3.5 w-3.5 text-[#59636e]" />
            Kembali
          </button>
          <div>
            <div className="flex items-center gap-2">
              <h2 className="text-lg font-semibold text-[#1f2328]">{detail.display_name}</h2>
              <span
                className={`rounded-full border px-2 py-0.5 text-xs font-medium ${
                  detail.is_online
                    ? 'border-[#4ac26b66] bg-[#dafbe1] text-[#116329]'
                    : 'border-[#d0d7de] bg-[#eff1f3] text-[#59636e]'
                }`}
              >
                {detail.is_online ? 'Online' : 'Offline'}
              </span>
            </div>
            <p className="font-mono text-xs text-[#59636e]">
              IP: {detail.device.last_ip} • MAC: {detail.device.mac || 'Belum diketahui'} • Pertama terlihat: {formatDateTime(detail.device.first_seen)}
            </p>
          </div>
        </div>

        {/* Range Switcher */}
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex items-center gap-0.5 rounded-md border border-[#d0d7de] bg-white p-0.5 text-xs">
            <Calendar className="ml-1.5 mr-1 h-3.5 w-3.5 text-[#59636e]" />
            {RANGE_OPTIONS.map((opt) => (
              <button
                key={opt.days}
                onClick={() => setDays(opt.days)}
                className={`rounded px-2.5 py-1 transition ${
                  days === opt.days
                    ? 'bg-[#eff1f3] font-semibold text-[#1f2328]'
                    : 'text-[#59636e] hover:text-[#1f2328]'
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
            className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-white px-3 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#f6f8fa]"
          >
            <Download className="h-3.5 w-3.5 text-[#59636e]" />
            CSV
          </button>
        </div>
      </div>

      {/* Edit Device */}
      <form
        onSubmit={handleSave}
        className="grid grid-cols-1 gap-3 rounded-md border border-[#d0d7de] bg-white p-4 md:grid-cols-4"
      >
        <div>
          <label className="mb-1 block text-xs font-medium text-[#59636e]">Nama Perangkat</label>
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Mis: HP Ayah, iPad Adik"
            className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
          />
        </div>
        <div>
          <label className="mb-1 block text-xs font-medium text-[#59636e]">Catatan</label>
          <input
            type="text"
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            placeholder="Opsional"
            className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
          />
        </div>
        <div className="flex items-end pb-1">
          <label className="flex cursor-pointer items-center gap-2 text-xs font-medium text-[#1f2328]">
            <input
              type="checkbox"
              checked={monitored}
              onChange={(e) => setMonitored(e.target.checked)}
              className="h-4 w-4 rounded border-[#d0d7de]"
            />
            Pantau &amp; Kirim Alert
          </label>
        </div>
        <div className="flex items-end justify-end gap-2">
          {savedMsg && <span className="text-xs text-[#1a7f37]">{savedMsg}</span>}
          <button
            type="submit"
            disabled={saving}
            className="inline-flex items-center gap-1.5 rounded-md bg-[#1f883d] px-3.5 py-1.5 text-xs font-medium text-white hover:bg-[#1a7f37]"
          >
            <Save className="h-3.5 w-3.5" />
            Simpan
          </button>
        </div>
      </form>

      {/* Storage & Cleanup Bar */}
      <div className="rounded-md border border-[#d0d7de] bg-white p-3.5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-4 text-xs text-[#59636e]">
            <span className="inline-flex items-center gap-1.5">
              <HardDrive className="h-4 w-4 text-[#0969da]" />
              Query ({rangeLabel}):{' '}
              <strong className="font-mono text-[#1f2328]">
                {detail.total_queries.toLocaleString('id-ID')}
              </strong>
            </span>
            <span>
              Baris log perangkat:{' '}
              <strong className="font-mono text-[#1f2328]">
                {detail.stored_rows.toLocaleString('id-ID')}
              </strong>{' '}
              <span className="text-[11px] text-[#6e7781]">/ 500 (auto-hapus)</span>
            </span>
            <span>
              Ukuran DB server:{' '}
              <strong className="font-mono text-[#1f2328]">
                {formatBytes(detail.db_size_bytes)}
              </strong>
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <label className="mr-1 flex cursor-pointer items-center gap-1.5 text-xs text-[#59636e]">
              <input
                type="checkbox"
                checked={includeAlerts}
                onChange={(e) => setIncludeAlerts(e.target.checked)}
                className="rounded border-[#d0d7de]"
              />
              Ikut hapus alert
            </label>
            <button
              type="button"
              disabled={clearing}
              onClick={() => handleClearHistory(7)}
              className="inline-flex items-center gap-1 rounded-md border border-[#d4a72c66] bg-[#fff8c5] px-2.5 py-1.5 text-xs font-medium text-[#9a6700] hover:bg-[#fae17d] disabled:opacity-50"
            >
              <Trash2 className="h-3.5 w-3.5" />
              Hapus &gt; 7 Hari
            </button>
            <button
              type="button"
              disabled={clearing}
              onClick={() => handleClearHistory(undefined)}
              className="inline-flex items-center gap-1 rounded-md border border-[#ff818266] bg-[#ffebe9] px-2.5 py-1.5 text-xs font-medium text-[#cf222e] hover:bg-[#ffd8d3] disabled:opacity-50"
            >
              <Trash2 className="h-3.5 w-3.5" />
              Hapus Semua History
            </button>
            <button
              type="button"
              disabled={clearing}
              onClick={handleDeleteDevice}
              className="inline-flex items-center gap-1 rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-xs font-medium text-[#59636e] hover:border-[#cf222e] hover:text-[#cf222e] disabled:opacity-50"
            >
              Hapus Perangkat
            </button>
          </div>
        </div>
        {actionMsg && <p className="mt-2 text-xs text-[#1a7f37]">{actionMsg}</p>}
      </div>

      {/* Charts */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="rounded-md border border-[#d0d7de] bg-white p-4 lg:col-span-2">
          <h3 className="text-sm font-semibold text-[#1f2328]">
            {days <= 1 ? 'Aktivitas per Jam (24 Jam)' : `Aktivitas Harian (${rangeLabel})`}
          </h3>
          <HourlyChart data={detail.hourly} />
        </div>
        <div className="rounded-md border border-[#d0d7de] bg-white p-4">
          <div className="mb-3 flex items-center justify-between gap-2">
            <h3 className="text-sm font-semibold text-[#1f2328]">
              Kategori Teratas ({rangeLabel})
            </h3>
            {category !== 'all' && (
              <button
                type="button"
                onClick={() => selectCategory('all')}
                className="text-xs font-medium text-[#0969da] hover:underline"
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
        className="overflow-hidden rounded-md border border-[#d0d7de] bg-white"
      >
        <div className="space-y-2.5 border-b border-[#d0d7de] bg-[#f6f8fa] px-4 py-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <h3 className="text-sm font-semibold text-[#1f2328]">
              Riwayat Domain ({rangeLabel})
              {category !== 'all' && ` • ${getCategoryMeta(category).label}`} —{' '}
              {detail.top_domains.length} domain
            </h3>
            <div className="relative">
              <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-[#59636e]" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Cari domain..."
                className="w-48 rounded-md border border-[#d0d7de] bg-white py-1 pl-8 pr-2.5 text-xs text-[#1f2328] outline-none focus:border-[#0969da]"
              />
            </div>
          </div>
          <div className="flex flex-wrap gap-1.5">
            <button
              type="button"
              onClick={() => selectCategory('all')}
              className={`rounded-full border px-2.5 py-0.5 text-xs font-medium transition ${
                category === 'all'
                  ? 'border-[#0969da] bg-[#ddf4ff] text-[#0969da]'
                  : 'border-[#d0d7de] bg-white text-[#59636e] hover:text-[#1f2328]'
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
                  className={`rounded-full border px-2.5 py-0.5 text-xs font-medium transition ${
                    active
                      ? `${meta.badgeClass} ring-1 ring-[#1f2328]/30`
                      : 'border-[#d0d7de] bg-white text-[#59636e] hover:text-[#1f2328]'
                  }`}
                >
                  {meta.label}
                  {count > 0 && <span className="ml-1 font-mono opacity-80">({count})</span>}
                </button>
              );
            })}
          </div>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-[#d0d7de] bg-[#f6f8fa] text-xs font-semibold text-[#59636e]">
              <tr>
                <th className="px-4 py-2">Domain</th>
                <th className="px-4 py-2">Kategori</th>
                <th className="px-4 py-2">Jumlah Akses</th>
                <th className="px-4 py-2">Terakhir Diakses</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#d0d7de]">
              {detail.top_domains.length === 0 ? (
                <tr>
                  <td colSpan={4} className="px-4 py-8 text-center text-[#59636e]">
                    Belum ada riwayat domain pada rentang ini.
                  </td>
                </tr>
              ) : (
                detail.top_domains.map((item, idx) => {
                  const meta = getCategoryMeta(item.category);
                  const rowKey = `${item.domain}-${idx}`;
                  const isCopied = copiedDomainKey === rowKey;
                  return (
                    <tr key={rowKey} className="hover:bg-[#f6f8fa]">
                      <td className="max-w-xs px-4 py-2 font-mono text-xs text-[#1f2328]">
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
                                ? 'bg-[#dafbe1] text-[#1a7f37]'
                                : 'text-[#59636e] hover:bg-[#eff1f3] hover:text-[#1f2328]'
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
                      <td className="px-4 py-2">
                        <span
                          className={`rounded-full border px-2 py-0.5 text-xs font-medium ${meta.badgeClass}`}
                        >
                          {meta.label}
                        </span>
                        {item.category_source === 'keyword' && (
                          <span className="ml-1.5 rounded-full border border-[#d4a72c66] bg-[#fff8c5] px-1.5 py-0.5 text-[10px] font-medium text-[#9a6700]">
                            Dugaan
                          </span>
                        )}
                      </td>
                      <td className="px-4 py-2 font-mono text-xs text-[#1f2328]">
                        {item.hits}x
                      </td>
                      <td className="px-4 py-2 font-mono text-xs text-[#59636e]">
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
