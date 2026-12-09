import React, { useCallback, useEffect, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { AlertTriangle, ArrowLeft, Save } from 'lucide-react';
import { CategoryChart, HourlyChart } from '../components/Chart';
import { DeviceTable } from '../components/DeviceTable';
import {
  DeviceDetailResponse,
  DeviceSummary,
  api,
  formatDateTime,
  getCategoryMeta,
} from '../lib/api';

export const Perangkat: React.FC = () => {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();

  if (id) {
    return <DeviceDetailView deviceId={Number(id)} onBack={() => navigate('/perangkat')} />;
  }

  return <DeviceListView onSelect={(devId) => navigate(`/perangkat/${devId}`)} />;
};

const DeviceListView: React.FC<{ onSelect: (id: number) => void }> = ({ onSelect }) => {
  const [devices, setDevices] = useState<DeviceSummary[]>([]);
  const [filter, setFilter] = useState<'all' | 'unnamed' | 'randmac'>('all');
  const [loading, setLoading] = useState(true);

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

  const hasRandMac = devices.some((d) => d.is_randomized_mac === 1);
  const filtered = devices.filter((d) => {
    if (filter === 'unnamed') return !d.is_named;
    if (filter === 'randmac') return d.is_randomized_mac === 1;
    return true;
  });

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-white">Perangkat Jaringan</h2>
          <p className="text-xs text-slate-400">
            Total {devices.length} perangkat dikenali (klik baris untuk riwayat detail)
          </p>
        </div>

        <div className="flex gap-1.5 rounded-lg border border-slate-800 bg-slate-900 p-1 text-xs">
          {[
            { id: 'all', label: 'Semua' },
            { id: 'unnamed', label: 'Belum Diberi Nama' },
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
        />
      )}
    </div>
  );
};

const DeviceDetailView: React.FC<{ deviceId: number; onBack: () => void }> = ({
  deviceId,
  onBack,
}) => {
  const [detail, setDetail] = useState<DeviceDetailResponse | null>(null);
  const [name, setName] = useState('');
  const [monitored, setMonitored] = useState(true);
  const [notes, setNotes] = useState('');
  const [saving, setSaving] = useState(false);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);

  const load = useCallback(async () => {
    const res = await api.deviceDetail(deviceId);
    setDetail(res);
    setName(res.device.name || '');
    setMonitored(res.device.is_monitored === 1);
    setNotes(res.device.notes || '');
  }, [deviceId]);

  useEffect(() => {
    load();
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

  if (!detail) {
    return (
      <div className="py-12 text-center text-sm text-slate-400">
        Memuat detail perangkat...
      </div>
    );
  }

  return (
    <div className="space-y-6">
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

      {/* Charts */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-5 lg:col-span-2">
          <h3 className="text-sm font-semibold text-white">Aktivitas per Jam (24 Jam)</h3>
          <HourlyChart data={detail.hourly} />
        </div>
        <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-5">
          <h3 className="mb-4 text-sm font-semibold text-white">Kategori Teratas</h3>
          <CategoryChart data={detail.categories} />
        </div>
      </div>

      {/* Domain History */}
      <div className="overflow-hidden rounded-xl border border-slate-800 bg-slate-900/70">
        <div className="border-b border-slate-800 px-5 py-3">
          <h3 className="text-sm font-semibold text-white">Riwayat Domain Terbaru</h3>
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
                    Belum ada riwayat domain untuk perangkat ini.
                  </td>
                </tr>
              ) : (
                detail.top_domains.map((item, idx) => {
                  const meta = getCategoryMeta(item.category);
                  return (
                    <tr key={`${item.domain}-${idx}`} className="hover:bg-slate-800/40">
                      <td className="px-4 py-2.5 font-mono text-xs text-slate-100">
                        {item.domain}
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
