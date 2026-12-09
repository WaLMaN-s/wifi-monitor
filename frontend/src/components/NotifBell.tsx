import React, { useEffect, useRef, useState } from 'react';
import { Bell, CheckCheck } from 'lucide-react';
import { AlertWithDevice, api, formatDateTime, getCategoryMeta } from '../lib/api';

interface NotifBellProps {
  unreadCount: number;
  alerts: AlertWithDevice[];
  onRefresh: () => void;
  onSelectAlert: (alert: AlertWithDevice) => void;
  onMarkAllRead: () => void;
  onViewAll: () => void;
}

export const NotifBell: React.FC<NotifBellProps> = ({
  unreadCount,
  alerts,
  onRefresh,
  onSelectAlert,
  onMarkAllRead,
  onViewAll,
}) => {
  const [open, setOpen] = useState(false);
  const [filterCat, setFilterCat] = useState<string>('all');
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleOutside = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener('mousedown', handleOutside);
    return () => document.removeEventListener('mousedown', handleOutside);
  }, []);

  const toggleOpen = () => {
    const next = !open;
    setOpen(next);
    if (next) {
      onRefresh();
    }
  };

  const filtered = alerts.filter((a) =>
    filterCat === 'all' ? true : a.category === filterCat,
  );

  const handleItemClick = async (a: AlertWithDevice) => {
    if (a.is_read === 0) {
      await api.markAlertRead(a.id).catch(() => {});
    }
    setOpen(false);
    onSelectAlert(a);
  };

  return (
    <div ref={containerRef} className="relative">
      <button
        onClick={toggleOpen}
        aria-label="Notifikasi"
        className="relative flex h-9 w-9 items-center justify-center rounded-lg border border-slate-700/80 bg-slate-900 text-slate-200 transition hover:border-slate-600 hover:bg-slate-800"
      >
        <Bell className="h-4 w-4" />
        {unreadCount > 0 && (
          <span className="absolute -right-1.5 -top-1.5 flex min-w-5 items-center justify-center rounded-full bg-red-600 px-1 text-[10px] font-bold text-white shadow">
            {unreadCount > 99 ? '99+' : unreadCount}
          </span>
        )}
      </button>

      {open && (
        <div className="absolute right-0 z-50 mt-2 w-80 overflow-hidden rounded-xl border border-slate-700 bg-slate-900 shadow-2xl sm:w-96">
          <div className="flex items-center justify-between border-b border-slate-800 px-4 py-3">
            <div>
              <h3 className="text-sm font-semibold text-white">Notifikasi</h3>
              <p className="text-xs text-slate-400">{unreadCount} belum dibaca</p>
            </div>
            <div className="flex items-center gap-2">
              {unreadCount > 0 && (
                <button
                  onClick={onMarkAllRead}
                  className="inline-flex items-center gap-1 rounded-md bg-slate-800 px-2 py-1 text-xs text-slate-300 hover:bg-slate-700"
                >
                  <CheckCheck className="h-3.5 w-3.5" />
                  Tandai dibaca
                </button>
              )}
            </div>
          </div>

          <div className="flex gap-1.5 border-b border-slate-800 px-3 py-2 text-xs">
            {[
              { id: 'all', label: 'Semua' },
              { id: 'pornografi', label: 'Pornografi' },
              { id: 'judi_online', label: 'Judol' },
              { id: 'malware_phishing', label: 'Malware' },
            ].map((tab) => (
              <button
                key={tab.id}
                onClick={() => setFilterCat(tab.id)}
                className={`rounded-md px-2 py-1 transition ${
                  filterCat === tab.id
                    ? 'bg-sky-500/20 font-semibold text-sky-300'
                    : 'text-slate-400 hover:bg-slate-800 hover:text-slate-200'
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>

          <div className="max-h-80 divide-y divide-slate-800/80 overflow-y-auto">
            {filtered.length === 0 ? (
              <div className="px-4 py-8 text-center text-xs text-slate-500">
                Belum ada notifikasi pada filter ini.
              </div>
            ) : (
              filtered.slice(0, 15).map((a) => {
                const meta = getCategoryMeta(a.category);
                return (
                  <button
                    key={a.id}
                    onClick={() => handleItemClick(a)}
                    className={`flex w-full flex-col gap-1 px-4 py-3 text-left transition hover:bg-slate-800/70 ${
                      a.is_read === 0 ? 'bg-red-950/20' : ''
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5">
                        {a.is_read === 0 && (
                          <span className="h-2 w-2 rounded-full bg-red-500" />
                        )}
                        <span
                          className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold ${meta.badgeClass}`}
                        >
                          {a.alert_type === 'category' ? meta.label : a.alert_type}
                        </span>
                        {a.category_source === 'keyword' && (
                          <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] text-amber-300">
                            Dugaan
                          </span>
                        )}
                        {a.hit_count > 1 && (
                          <span className="text-[10px] font-semibold text-slate-400">
                            {a.hit_count}x
                          </span>
                        )}
                      </div>
                      <span className="text-[11px] text-slate-500">
                        {formatDateTime(a.updated_at)}
                      </span>
                    </div>
                    <p className="line-clamp-2 text-xs text-slate-200">{a.message}</p>
                  </button>
                );
              })
            )}
          </div>

          <div className="border-t border-slate-800 px-4 py-2 text-center">
            <button
              onClick={() => {
                setOpen(false);
                onViewAll();
              }}
              className="text-xs font-medium text-sky-400 hover:text-sky-300"
            >
              Lihat semua riwayat alert →
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
