import React, { useState } from 'react';
import { AlertTriangle, Check, Edit2, Laptop, ShieldAlert, X } from 'lucide-react';
import { DeviceSummary, formatDateTime, getCategoryMeta } from '../lib/api';

interface DeviceTableProps {
  devices: DeviceSummary[];
  onOpenDevice: (id: number, category?: string) => void;
  onRenameDevice: (id: number, newName: string) => Promise<void>;
  onToggleMonitor?: (id: number, nextState: boolean) => Promise<void>;
  togglingId?: number | null;
}

export const DeviceTable: React.FC<DeviceTableProps> = ({
  devices,
  onOpenDevice,
  onRenameDevice,
  onToggleMonitor,
  togglingId,
}) => {
  const [editingId, setEditingId] = useState<number | null>(null);
  const [draftName, setDraftName] = useState('');
  const [saving, setSaving] = useState(false);

  const startEdit = (e: React.MouseEvent, dev: DeviceSummary) => {
    e.stopPropagation();
    setEditingId(dev.id);
    setDraftName(dev.name || '');
  };

  const submitRename = async (e: React.FormEvent, id: number) => {
    e.preventDefault();
    e.stopPropagation();
    setSaving(true);
    try {
      await onRenameDevice(id, draftName);
      setEditingId(null);
    } finally {
      setSaving(false);
    }
  };

  if (devices.length === 0) {
    return (
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-8 text-center text-sm text-slate-400">
        Belum ada perangkat yang terdeteksi. Pastikan perangkat di rumah mengarahkan DNS ke server ini.
      </div>
    );
  }

  return (
    <div className="overflow-hidden rounded-xl border border-slate-800 bg-slate-900/70">
      <div className="overflow-x-auto">
        <table className="w-full text-left text-sm">
          <thead className="border-b border-slate-800 bg-slate-900/90 text-xs uppercase text-slate-400">
            <tr>
              <th className="px-4 py-3">Perangkat</th>
              <th className="px-4 py-3">IP & MAC</th>
              <th className="px-4 py-3">Status</th>
              {onToggleMonitor && <th className="px-4 py-3">Pantau</th>}
              <th className="px-4 py-3">Query Hari Ini</th>
              <th className="px-4 py-3">Kategori Teratas</th>
              <th className="px-4 py-3">Terakhir Aktif</th>
              <th className="px-4 py-3 text-right">Aksi</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-800/80">
            {devices.map((dev) => {
              const catMeta = dev.top_category ? getCategoryMeta(dev.top_category) : null;
              return (
                <tr
                  key={dev.id}
                  onClick={() => onOpenDevice(dev.id)}
                  className="cursor-pointer transition hover:bg-slate-800/50"
                >
                  <td className="px-4 py-3">
                    {editingId === dev.id ? (
                      <form
                        onSubmit={(e) => submitRename(e, dev.id)}
                        onClick={(e) => e.stopPropagation()}
                        className="flex items-center gap-1.5"
                      >
                        <input
                          type="text"
                          autoFocus
                          value={draftName}
                          onChange={(e) => setDraftName(e.target.value)}
                          placeholder="Contoh: HP Ayah"
                          className="w-40 rounded border border-sky-500 bg-slate-950 px-2 py-1 text-xs text-white outline-none"
                        />
                        <button
                          type="submit"
                          disabled={saving}
                          className="rounded bg-sky-600 p-1 text-white hover:bg-sky-500"
                        >
                          <Check className="h-3.5 w-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            setEditingId(null);
                          }}
                          className="rounded bg-slate-800 p-1 text-slate-300 hover:bg-slate-700"
                        >
                          <X className="h-3.5 w-3.5" />
                        </button>
                      </form>
                    ) : (
                      <div className="flex items-center gap-2.5">
                        <Laptop className="h-4 w-4 shrink-0 text-slate-400" />
                        <div>
                          <div className="flex flex-wrap items-center gap-1.5">
                            <span
                              className={`font-medium ${
                                dev.is_named ? 'text-white' : 'text-amber-300'
                              }`}
                            >
                              {dev.display_name}
                            </span>
                            {dev.is_named && dev.is_custom_name === 0 && (
                              <span
                                title="Nama merek terdeteksi otomatis; klik Rename untuk mengubah"
                                className="rounded bg-sky-500/20 px-1.5 py-0.5 text-[10px] font-medium text-sky-300"
                              >
                                Otomatis
                              </span>
                            )}
                            {dev.is_randomized_mac === 1 && (
                              <span
                                title="Perangkat menggunakan MAC acak"
                                className="inline-flex items-center gap-1 rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-medium text-amber-300"
                              >
                                <AlertTriangle className="h-2.5 w-2.5" />
                                MAC Acak
                              </span>
                            )}
                            {dev.alert_count_today > 0 && (
                              <span className="inline-flex items-center gap-1 rounded bg-red-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-red-300">
                                <ShieldAlert className="h-2.5 w-2.5" />
                                {dev.alert_count_today}
                              </span>
                            )}
                          </div>
                          {dev.vendor && (
                            <p className="text-xs text-slate-500">{dev.vendor}</p>
                          )}
                        </div>
                      </div>
                    )}
                  </td>
                  <td className="px-4 py-3 font-mono text-xs text-slate-300">
                    <div>{dev.last_ip}</div>
                    <div className="text-slate-500">{dev.mac || 'MAC belum terdeteksi'}</div>
                  </td>
                  <td className="px-4 py-3">
                    <span
                      className={`inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium ${
                        dev.is_online
                          ? 'bg-emerald-500/15 text-emerald-300'
                          : 'bg-slate-800 text-slate-400'
                      }`}
                    >
                      <span
                        className={`h-1.5 w-1.5 rounded-full ${
                          dev.is_online ? 'bg-emerald-400' : 'bg-slate-500'
                        }`}
                      />
                      {dev.is_online ? 'Online' : 'Offline'}
                    </span>
                  </td>
                  {onToggleMonitor && (
                    <td className="px-4 py-3" onClick={(e) => e.stopPropagation()}>
                      <button
                        type="button"
                        disabled={togglingId === dev.id || togglingId === -1}
                        onClick={() => onToggleMonitor(dev.id, dev.is_monitored === 0)}
                        title={
                          dev.is_monitored === 1
                            ? 'Klik untuk mematikan pantauan target ini'
                            : 'Klik untuk mengaktifkan pantauan target ini'
                        }
                        className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs font-semibold transition disabled:opacity-50 ${
                          dev.is_monitored === 1
                            ? 'border-emerald-500/40 bg-emerald-500/15 text-emerald-300 hover:bg-emerald-500/25'
                            : 'border-slate-700 bg-slate-950 text-slate-400 hover:border-slate-600 hover:text-slate-200'
                        }`}
                      >
                        <span
                          className={`h-2 w-2 rounded-full ${
                            dev.is_monitored === 1 ? 'bg-emerald-400' : 'bg-slate-600'
                          }`}
                        />
                        {dev.is_monitored === 1 ? 'ON' : 'OFF'}
                      </button>
                    </td>
                  )}
                  <td className="px-4 py-3 text-slate-200">
                    {dev.query_count_today.toLocaleString('id-ID')}
                  </td>
                  <td className="px-4 py-3">
                    {catMeta && dev.top_category ? (
                      <button
                        type="button"
                        title={`Lihat riwayat ${catMeta.label} perangkat ini`}
                        onClick={(e) => {
                          e.stopPropagation();
                          onOpenDevice(dev.id, dev.top_category!);
                        }}
                        className={`rounded border px-2 py-0.5 text-xs transition hover:brightness-125 ${catMeta.badgeClass}`}
                      >
                        {catMeta.label}
                      </button>
                    ) : (
                      <span className="text-xs text-slate-500">-</span>
                    )}
                  </td>
                  <td className="px-4 py-3 text-xs text-slate-400">
                    {formatDateTime(dev.last_seen)}
                  </td>
                  <td className="px-4 py-3 text-right">
                    <button
                      onClick={(e) => startEdit(e, dev)}
                      className="inline-flex items-center gap-1 rounded-lg border border-slate-700 bg-slate-800 px-2.5 py-1 text-xs text-slate-200 hover:bg-slate-700"
                    >
                      <Edit2 className="h-3 w-3" />
                      {dev.is_custom_name === 1 ? 'Rename' : 'Beri Nama'}
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};
