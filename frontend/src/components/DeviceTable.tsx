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
      <div className="rounded-md border border-[#d0d7de] bg-white p-8 text-center text-sm text-[#59636e]">
        Belum ada perangkat yang terdeteksi. Pastikan perangkat di rumah mengarahkan DNS ke server ini.
      </div>
    );
  }

  return (
    <div className="overflow-hidden rounded-md border border-[#d0d7de] bg-white">
      <div className="overflow-x-auto">
        <table className="w-full text-left text-sm">
          <thead className="border-b border-[#d0d7de] bg-[#f6f8fa] text-xs font-semibold text-[#59636e]">
            <tr>
              <th className="px-4 py-2.5">Perangkat</th>
              <th className="px-4 py-2.5">IP &amp; MAC</th>
              <th className="px-4 py-2.5">Status</th>
              {onToggleMonitor && <th className="px-4 py-2.5">Pantau</th>}
              <th className="px-4 py-2.5">Query Hari Ini</th>
              <th className="px-4 py-2.5">Kategori Teratas</th>
              <th className="px-4 py-2.5">Terakhir Aktif</th>
              <th className="px-4 py-2.5 text-right">Aksi</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-[#d0d7de]">
            {devices.map((dev) => {
              const catMeta = dev.top_category ? getCategoryMeta(dev.top_category) : null;
              return (
                <tr
                  key={dev.id}
                  onClick={() => onOpenDevice(dev.id)}
                  className="cursor-pointer transition hover:bg-[#f6f8fa]"
                >
                  <td className="px-4 py-2.5">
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
                          className="w-40 rounded-md border border-[#0969da] bg-white px-2 py-1 text-xs text-[#1f2328] outline-none"
                        />
                        <button
                          type="submit"
                          disabled={saving}
                          className="rounded-md bg-[#1f883d] p-1 text-white hover:bg-[#1a7f37]"
                        >
                          <Check className="h-3.5 w-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            setEditingId(null);
                          }}
                          className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] p-1 text-[#59636e] hover:bg-[#eff1f3]"
                        >
                          <X className="h-3.5 w-3.5" />
                        </button>
                      </form>
                    ) : (
                      <div className="flex items-center gap-2.5">
                        <Laptop className="h-4 w-4 shrink-0 text-[#59636e]" />
                        <div>
                          <div className="flex flex-wrap items-center gap-1.5">
                            <span
                              className={`font-medium ${
                                dev.is_named ? 'text-[#1f2328]' : 'text-[#9a6700]'
                              }`}
                            >
                              {dev.display_name}
                            </span>
                            {dev.is_named && dev.is_custom_name === 0 && (
                              <span
                                title="Nama merek terdeteksi otomatis; klik Rename untuk mengubah"
                                className="rounded-full border border-[#54aeff66] bg-[#ddf4ff] px-1.5 py-0.5 text-[10px] font-medium text-[#0969da]"
                              >
                                Otomatis
                              </span>
                            )}
                            {dev.is_randomized_mac === 1 && (
                              <span
                                title="Perangkat menggunakan MAC acak"
                                className="inline-flex items-center gap-1 rounded-full border border-[#d4a72c66] bg-[#fff8c5] px-1.5 py-0.5 text-[10px] font-medium text-[#9a6700]"
                              >
                                <AlertTriangle className="h-2.5 w-2.5" />
                                MAC Acak
                              </span>
                            )}
                            {dev.alert_count_today > 0 && (
                              <span className="inline-flex items-center gap-1 rounded-full border border-[#ff818266] bg-[#ffebe9] px-1.5 py-0.5 text-[10px] font-semibold text-[#cf222e]">
                                <ShieldAlert className="h-2.5 w-2.5" />
                                {dev.alert_count_today}
                              </span>
                            )}
                          </div>
                          {dev.vendor && (
                            <p className="text-xs text-[#59636e]">{dev.vendor}</p>
                          )}
                        </div>
                      </div>
                    )}
                  </td>
                  <td className="px-4 py-2.5 font-mono text-xs text-[#1f2328]">
                    <div>{dev.last_ip}</div>
                    <div className="text-[#59636e]">{dev.mac || 'MAC belum terdeteksi'}</div>
                  </td>
                  <td className="px-4 py-2.5">
                    <span
                      className={`inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-medium ${
                        dev.is_online
                          ? 'border-[#4ac26b66] bg-[#dafbe1] text-[#116329]'
                          : 'border-[#d0d7de] bg-[#eff1f3] text-[#59636e]'
                      }`}
                    >
                      <span
                        className={`h-1.5 w-1.5 rounded-full ${
                          dev.is_online ? 'bg-[#1a7f37]' : 'bg-[#6e7781]'
                        }`}
                      />
                      {dev.is_online ? 'Online' : 'Offline'}
                    </span>
                  </td>
                  {onToggleMonitor && (
                    <td className="px-4 py-2.5" onClick={(e) => e.stopPropagation()}>
                      <button
                        type="button"
                        disabled={togglingId === dev.id || togglingId === -1}
                        onClick={() => onToggleMonitor(dev.id, dev.is_monitored === 0)}
                        title={
                          dev.is_monitored === 1
                            ? 'Klik untuk mematikan pantauan target ini'
                            : 'Klik untuk mengaktifkan pantauan target ini'
                        }
                        className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-semibold transition disabled:opacity-50 ${
                          dev.is_monitored === 1
                            ? 'border-[#4ac26b66] bg-[#dafbe1] text-[#116329] hover:bg-[#aceebb]'
                            : 'border-[#d0d7de] bg-[#f6f8fa] text-[#59636e] hover:bg-[#eff1f3]'
                        }`}
                      >
                        <span
                          className={`h-2 w-2 rounded-full ${
                            dev.is_monitored === 1 ? 'bg-[#1a7f37]' : 'bg-[#8c959f]'
                          }`}
                        />
                        {dev.is_monitored === 1 ? 'ON' : 'OFF'}
                      </button>
                    </td>
                  )}
                  <td className="px-4 py-2.5 font-mono text-xs text-[#1f2328]">
                    {dev.query_count_today.toLocaleString('id-ID')}
                  </td>
                  <td className="px-4 py-2.5">
                    {catMeta && dev.top_category ? (
                      <button
                        type="button"
                        title={`Lihat riwayat ${catMeta.label} perangkat ini`}
                        onClick={(e) => {
                          e.stopPropagation();
                          onOpenDevice(dev.id, dev.top_category!);
                        }}
                        className={`rounded-full border px-2 py-0.5 text-xs font-medium transition hover:opacity-80 ${catMeta.badgeClass}`}
                      >
                        {catMeta.label}
                      </button>
                    ) : (
                      <span className="text-xs text-[#59636e]">-</span>
                    )}
                  </td>
                  <td className="px-4 py-2.5 font-mono text-xs text-[#59636e]">
                    {formatDateTime(dev.last_seen)}
                  </td>
                  <td className="px-4 py-2.5 text-right">
                    <button
                      onClick={(e) => startEdit(e, dev)}
                      className="inline-flex items-center gap-1 rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1 text-xs font-medium text-[#1f2328] hover:bg-[#eff1f3]"
                    >
                      <Edit2 className="h-3 w-3 text-[#59636e]" />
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
