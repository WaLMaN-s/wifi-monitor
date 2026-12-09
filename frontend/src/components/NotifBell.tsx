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
        className="relative flex h-8 w-8 items-center justify-center rounded-md border border-[#d0d7de] bg-[#f6f8fa] text-[#1f2328] transition hover:bg-[#eff1f3]"
      >
        <Bell className="h-4 w-4 text-[#59636e]" />
        {unreadCount > 0 && (
          <span className="absolute -right-1.5 -top-1.5 flex min-w-4 items-center justify-center rounded-full bg-[#cf222e] px-1 text-[10px] font-bold text-white">
            {unreadCount > 99 ? '99+' : unreadCount}
          </span>
        )}
      </button>

      {open && (
        <div className="absolute right-0 z-50 mt-2 w-80 overflow-hidden rounded-md border border-[#d0d7de] bg-white shadow-lg sm:w-96">
          <div className="flex items-center justify-between border-b border-[#d0d7de] bg-[#f6f8fa] px-3.5 py-2.5">
            <div>
              <h3 className="text-xs font-semibold text-[#1f2328]">Notifikasi</h3>
              <p className="text-[11px] text-[#59636e]">{unreadCount} belum dibaca</p>
            </div>
            {unreadCount > 0 && (
              <button
                onClick={onMarkAllRead}
                className="inline-flex items-center gap-1 rounded-md border border-[#d0d7de] bg-white px-2 py-1 text-xs text-[#1f2328] hover:bg-[#f6f8fa]"
              >
                <CheckCheck className="h-3.5 w-3.5 text-[#59636e]" />
                Tandai dibaca
              </button>
            )}
          </div>

          <div className="flex gap-1 border-b border-[#d0d7de] px-3 py-1.5 text-xs">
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
                    ? 'bg-[#eff1f3] font-semibold text-[#1f2328]'
                    : 'text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]'
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>

          <div className="max-h-80 divide-y divide-[#d0d7de] overflow-y-auto">
            {filtered.length === 0 ? (
              <div className="px-4 py-8 text-center text-xs text-[#59636e]">
                Belum ada notifikasi pada filter ini.
              </div>
            ) : (
              filtered.slice(0, 15).map((a) => {
                const meta = getCategoryMeta(a.category);
                return (
                  <button
                    key={a.id}
                    onClick={() => handleItemClick(a)}
                    className={`flex w-full flex-col gap-1 px-3.5 py-2.5 text-left transition hover:bg-[#f6f8fa] ${
                      a.is_read === 0 ? 'bg-[#ffebe9]/40' : 'bg-white'
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5">
                        {a.is_read === 0 && (
                          <span className="h-2 w-2 rounded-full bg-[#cf222e]" />
                        )}
                        <span
                          className={`rounded-full border px-1.5 py-0.5 text-[10px] font-semibold ${meta.badgeClass}`}
                        >
                          {a.alert_type === 'category' ? meta.label : a.alert_type}
                        </span>
                        {a.category_source === 'keyword' && (
                          <span className="rounded-full border border-[#d4a72c66] bg-[#fff8c5] px-1.5 py-0.5 text-[10px] text-[#9a6700]">
                            Dugaan
                          </span>
                        )}
                        {a.hit_count > 1 && (
                          <span className="font-mono text-[10px] font-semibold text-[#59636e]">
                            {a.hit_count}x
                          </span>
                        )}
                      </div>
                      <span className="font-mono text-[11px] text-[#59636e]">
                        {formatDateTime(a.updated_at)}
                      </span>
                    </div>
                    <p className="line-clamp-2 text-xs text-[#1f2328]">{a.message}</p>
                  </button>
                );
              })
            )}
          </div>

          <div className="border-t border-[#d0d7de] bg-[#f6f8fa] px-4 py-2 text-center">
            <button
              onClick={() => {
                setOpen(false);
                onViewAll();
              }}
              className="text-xs font-medium text-[#0969da] hover:underline"
            >
              Lihat semua riwayat alert →
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
