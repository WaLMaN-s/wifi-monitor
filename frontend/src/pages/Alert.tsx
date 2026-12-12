import React, { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { CheckCheck, CheckCircle2, Filter, Trash2 } from 'lucide-react';
import {
  AlertWithDevice,
  CATEGORY_META,
  DeviceSummary,
  api,
  formatDateTime,
  getCategoryMeta,
} from '../lib/api';
import { wsClient } from '../lib/ws';

function getAlertTypeBadge(alertType: string, categoryMeta: { label: string; badgeClass: string }) {
  switch (alertType) {
    case 'category':
      return categoryMeta;
    case 'device_online':
      return {
        label: 'Perangkat Online',
        badgeClass: 'border-[#4ac26b66] bg-[#dafbe1] text-[#116329]',
      };
    case 'device_offline':
      return {
        label: 'Perangkat Offline',
        badgeClass: 'border-[#d0d7de] bg-[#eff1f3] text-[#59636e]',
      };
    case 'new_device':
      return {
        label: 'Perangkat Baru',
        badgeClass: 'border-[#54aeff66] bg-[#ddf4ff] text-[#0969da]',
      };
    case 'server_health':
      return {
        label: 'Kesehatan Server',
        badgeClass: 'border-[#ff818266] bg-[#ffebe9] text-[#cf222e]',
      };
    case 'bypass':
      return {
        label: 'Bypass DNS',
        badgeClass: 'border-[#d4a72c66] bg-[#fff8c5] text-[#9a6700]',
      };
    case 'randomized_mac':
      return {
        label: 'MAC Acak',
        badgeClass: 'border-[#d4a72c66] bg-[#fff8c5] text-[#9a6700]',
      };
    case 'system':
      return {
        label: 'Sistem',
        badgeClass: 'border-[#ff818266] bg-[#ffebe9] text-[#cf222e]',
      };
    default:
      return { label: alertType, badgeClass: categoryMeta.badgeClass };
  }
}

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
  const [deleting, setDeleting] = useState(false);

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

  const handleDeleteOne = async (id: number) => {
    const res = await api.deleteAlert(id);
    onUnreadChange(res.unread_count);
    setAlerts((prev) => prev.filter((a) => a.id !== id));
  };

  const handleClearAlerts = async () => {
    const hasFilter = deviceId !== 'all' || category !== 'all';
    const msg = hasFilter
      ? 'Hapus semua riwayat alert yang cocok dengan filter perangkat/kategori ini?'
      : 'Hapus seluruh riwayat alert? Tindakan ini tidak dapat dibatalkan.';
    if (!window.confirm(msg)) return;
    setDeleting(true);
    try {
      const res = await api.clearAlerts({
        device_id: deviceId === 'all' ? undefined : Number(deviceId),
        category,
      });
      onUnreadChange(res.unread_count);
      await load();
    } finally {
      setDeleting(false);
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#d0d7de] pb-3.5">
        <div>
          <h2 className="text-lg font-semibold text-[#1f2328]">Riwayat Alert &amp; Notifikasi</h2>
          <p className="text-xs text-[#59636e]">
            Akses berulang ke domain yang sama dalam 10 menit digabung menjadi satu notifikasi
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={handleMarkAllRead}
            className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-white px-3 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#f6f8fa]"
          >
            <CheckCheck className="h-3.5 w-3.5 text-[#59636e]" />
            Tandai Semua Dibaca
          </button>
          <button
            onClick={handleClearAlerts}
            disabled={deleting || alerts.length === 0}
            className="inline-flex items-center gap-1.5 rounded-md border border-[#ff818266] bg-[#ffebe9] px-3 py-1.5 text-xs font-medium text-[#cf222e] hover:bg-[#ffd8d3] disabled:cursor-not-allowed disabled:opacity-50"
          >
            <Trash2 className="h-3.5 w-3.5" />
            {deleting ? 'Menghapus...' : 'Hapus History'}
          </button>
        </div>
      </div>

      {/* Filters */}
      <div className="flex flex-wrap items-center gap-2.5 rounded-md border border-[#d0d7de] bg-white p-3 text-sm">
        <Filter className="h-4 w-4 text-[#59636e]" />
        <select
          value={deviceId}
          onChange={(e) => setDeviceId(e.target.value)}
          className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-xs text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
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
          className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-xs text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
        >
          <option value="all">Semua Kategori</option>
          {Object.entries(CATEGORY_META).map(([key, meta]) => (
            <option key={key} value={key}>
              {meta.label}
            </option>
          ))}
        </select>

        <label className="flex cursor-pointer items-center gap-2 text-xs text-[#1f2328]">
          <input
            type="checkbox"
            checked={unreadOnly}
            onChange={(e) => setUnreadOnly(e.target.checked)}
            className="rounded border-[#d0d7de]"
          />
          Hanya belum dibaca
        </label>
      </div>

      {/* List */}
      <div className="overflow-hidden rounded-md border border-[#d0d7de] bg-white">
        {loading && alerts.length === 0 ? (
          <div className="py-12 text-center text-sm text-[#59636e]">Memuat alert...</div>
        ) : alerts.length === 0 ? (
          <div className="p-10 text-center text-sm text-[#59636e]">
            Tidak ada alert yang cocok dengan filter.
          </div>
        ) : (
          <div className="divide-y divide-[#d0d7de]">
            {alerts.map((a) => {
              const meta = getCategoryMeta(a.category);
              const badge = getAlertTypeBadge(a.alert_type, meta);
              return (
                <div
                  key={a.id}
                  className={`flex flex-col justify-between gap-3 px-4 py-3.5 transition sm:flex-row sm:items-center ${
                    a.is_read === 0 ? 'bg-[#ffebe9]/40' : 'bg-white hover:bg-[#f6f8fa]'
                  }`}
                >
                  <div className="space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      {a.is_read === 0 && (
                        <span className="h-2 w-2 rounded-full bg-[#cf222e]" />
                      )}
                      <span
                        className={`rounded-full border px-2 py-0.5 text-[11px] font-semibold ${badge.badgeClass}`}
                      >
                        {badge.label}
                      </span>
                      {a.category_source === 'keyword' && (
                        <span className="rounded-full border border-[#d4a72c66] bg-[#fff8c5] px-1.5 py-0.5 text-[10px] font-semibold text-[#9a6700]">
                          Dugaan
                        </span>
                      )}
                      {a.hit_count > 1 && (
                        <span className="rounded-full bg-[#eff1f3] px-1.5 py-0.5 font-mono text-[11px] text-[#59636e]">
                          {a.hit_count}x akses
                        </span>
                      )}
                      <span className="font-mono text-xs text-[#59636e]">
                        {formatDateTime(a.updated_at)}
                      </span>
                    </div>
                    <p className="text-sm text-[#1f2328]">{a.message}</p>
                  </div>

                  <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                    {a.device_id && (
                      <button
                        onClick={() => {
                          if (a.is_read === 0) handleMarkRead(a.id);
                          navigate(`/perangkat/${a.device_id}`);
                        }}
                        className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#eff1f3]"
                      >
                        Lihat Perangkat
                      </button>
                    )}
                    {a.alert_type === 'category' && a.domain && (
                      <button
                        onClick={() => handleWhitelist(a.domain, a.id)}
                        className="inline-flex items-center gap-1 rounded-md border border-[#4ac26b66] bg-[#dafbe1] px-2.5 py-1.5 text-xs font-medium text-[#116329] hover:bg-[#aceebb]"
                      >
                        <CheckCircle2 className="h-3.5 w-3.5" />
                        Tandai Aman
                      </button>
                    )}
                    {a.is_read === 0 && (
                      <button
                        onClick={() => handleMarkRead(a.id)}
                        className="rounded-md border border-[#d0d7de] bg-white px-2.5 py-1.5 text-xs font-medium text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]"
                      >
                        Tandai Dibaca
                      </button>
                    )}
                    <button
                      onClick={() => handleDeleteOne(a.id)}
                      title="Hapus alert ini"
                      aria-label="Hapus alert ini"
                      className="inline-flex items-center rounded-md border border-[#d0d7de] bg-white p-1.5 text-[#59636e] hover:border-[#ff818266] hover:bg-[#ffebe9] hover:text-[#cf222e]"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};
