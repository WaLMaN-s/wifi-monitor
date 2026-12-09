import React, { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { CheckCheck, CheckCircle2, Filter } from 'lucide-react';
import {
  AlertWithDevice,
  CATEGORY_META,
  DeviceSummary,
  api,
  formatDateTime,
  getCategoryMeta,
} from '../lib/api';
import { wsClient } from '../lib/ws';

export const AlertPage: React.FC<{ onUnreadChange: (cnt: number) => void }> = ({
  onUnreadChange,
}) => {
  const navigate = useNavigate();
  const [alerts, setAlerts] = useState<AlertWithDevice[]>([]);
  const [devices, setDevices] = useState<DeviceSummary[]>([]);
  const [deviceId, setDeviceId] = useState('all');
  const [category, setCategory] = useState('all');
  const [unreadOnly, setUnreadOnly] = useState(false);
  const [loading, setLoading] = useState(true);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await api.alerts({
        device_id: deviceId === 'all' ? undefined : Number(deviceId),
        category,
        unread_only: unreadOnly,
        limit: 100,
      });
      setAlerts(res.items);
      onUnreadChange(res.unread_count);
    } finally {
      setLoading(false);
    }
  }, [deviceId, category, unreadOnly, onUnreadChange]);

  useEffect(() => {
    api.devices().then(setDevices).catch(() => {});
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  useEffect(() => {
    const unsub = wsClient.subscribe((msg) => {
      if (msg.type === 'alert_created' || msg.type === 'alert_updated') {
        load();
      }
    });
    return unsub;
  }, [load]);

  const handleMarkRead = async (id: number) => {
    const res = await api.markAlertRead(id);
    onUnreadChange(res.unread_count);
    setAlerts((prev) => prev.map((a) => (a.id === id ? { ...a, is_read: 1 } : a)));
  };

  const handleMarkAllRead = async () => {
    await api.markAllAlertsRead();
    onUnreadChange(0);
    setAlerts((prev) => prev.map((a) => ({ ...a, is_read: 1 })));
  };

  const handleWhitelist = async (domain: string, alertId: number) => {
    await api.addDomainRule({
      pattern: domain,
      rule_type: 'whitelist',
      note: 'Ditandai aman dari halaman Alert',
    });
    await handleMarkRead(alertId);
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-white">Riwayat Alert & Notifikasi</h2>
          <p className="text-xs text-slate-400">
            Akses berulang ke domain yang sama dalam 10 menit digabung menjadi satu notifikasi
          </p>
        </div>

        <button
          onClick={handleMarkAllRead}
          className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800"
        >
          <CheckCheck className="h-3.5 w-3.5" />
          Tandai Semua Dibaca
        </button>
      </div>

      {/* Filters */}
      <div className="flex flex-wrap items-center gap-3 rounded-xl border border-slate-800 bg-slate-900/70 p-3 text-sm">
        <Filter className="h-4 w-4 text-slate-400" />
        <select
          value={deviceId}
          onChange={(e) => setDeviceId(e.target.value)}
          className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-white"
        >
          <option value="all">Semua Perangkat</option>
          {devices.map((d) => (
            <option key={d.id} value={d.id}>
              {d.display_name} ({d.last_ip})
            </option>
          ))}
        </select>

        <select
          value={category}
          onChange={(e) => setCategory(e.target.value)}
          className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-white"
        >
          <option value="all">Semua Kategori</option>
          {Object.entries(CATEGORY_META).map(([key, meta]) => (
            <option key={key} value={key}>
              {meta.label}
            </option>
          ))}
        </select>

        <label className="flex cursor-pointer items-center gap-2 text-xs text-slate-300">
          <input
            type="checkbox"
            checked={unreadOnly}
            onChange={(e) => setUnreadOnly(e.target.checked)}
            className="rounded border-slate-700 bg-slate-950"
          />
          Hanya belum dibaca
        </label>
      </div>

      {/* List */}
      <div className="space-y-2.5">
        {loading && alerts.length === 0 ? (
          <div className="py-12 text-center text-sm text-slate-400">Memuat alert...</div>
        ) : alerts.length === 0 ? (
          <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-10 text-center text-sm text-slate-500">
            Tidak ada alert yang cocok dengan filter.
          </div>
        ) : (
          alerts.map((a) => {
            const meta = getCategoryMeta(a.category);
            return (
              <div
                key={a.id}
                className={`flex flex-col justify-between gap-3 rounded-xl border p-4 transition sm:flex-row sm:items-center ${
                  a.is_read === 0
                    ? 'border-red-500/45 bg-red-950/20'
                    : 'border-slate-800 bg-slate-900/60'
                }`}
              >
                <div className="space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    {a.is_read === 0 && (
                      <span className="h-2 w-2 rounded-full bg-red-500" />
                    )}
                    <span
                      className={`rounded border px-2 py-0.5 text-[11px] font-semibold ${meta.badgeClass}`}
                    >
                      {a.alert_type === 'category' ? meta.label : a.alert_type}
                    </span>
                    {a.category_source === 'keyword' && (
                      <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300">
                        Dugaan
                      </span>
                    )}
                    {a.hit_count > 1 && (
                      <span className="rounded bg-slate-800 px-1.5 py-0.5 text-[11px] text-slate-300">
                        {a.hit_count}x akses
                      </span>
                    )}
                    <span className="text-xs text-slate-400">
                      {formatDateTime(a.updated_at)}
                    </span>
                  </div>
                  <p className="text-sm text-slate-100">{a.message}</p>
                </div>

                <div className="flex shrink-0 flex-wrap items-center gap-2">
                  {a.device_id && (
                    <button
                      onClick={() => {
                        if (a.is_read === 0) handleMarkRead(a.id);
                        navigate(`/perangkat/${a.device_id}`);
                      }}
                      className="rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs text-slate-200 hover:bg-slate-700"
                    >
                      Lihat Perangkat
                    </button>
                  )}
                  {a.alert_type === 'category' && a.domain && (
                    <button
                      onClick={() => handleWhitelist(a.domain, a.id)}
                      className="inline-flex items-center gap-1 rounded-lg bg-emerald-500/15 px-3 py-1.5 text-xs text-emerald-300 hover:bg-emerald-500/30"
                    >
                      <CheckCircle2 className="h-3.5 w-3.5" />
                      Tandai Aman
                    </button>
                  )}
                  {a.is_read === 0 && (
                    <button
                      onClick={() => handleMarkRead(a.id)}
                      className="rounded-lg bg-slate-800 px-3 py-1.5 text-xs text-slate-300 hover:bg-slate-700"
                    >
                      Tandai Dibaca
                    </button>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};
