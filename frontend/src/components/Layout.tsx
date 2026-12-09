import React, { useState } from 'react';
import { NavLink } from 'react-router-dom';
import {
  Activity,
  BellRing,
  Home,
  Laptop,
  LogOut,
  Menu,
  Shield,
  Sliders,
  Store,
  Wifi,
  X,
} from 'lucide-react';
import { AlertWithDevice, SystemHealth } from '../lib/api';
import { NotifBell } from './NotifBell';

interface LayoutProps {
  username: string;
  health: SystemHealth | null;
  wsConnected: boolean;
  unreadCount: number;
  recentAlerts: AlertWithDevice[];
  onRefreshAlerts: () => void;
  onSelectAlert: (a: AlertWithDevice) => void;
  onMarkAllRead: () => void;
  onViewAllAlerts: () => void;
  onLogout: () => void;
  children: React.ReactNode;
}

const NAV_ITEMS = [
  { to: '/', label: 'Beranda', icon: Home },
  { to: '/feed', label: 'Feed Live', icon: Activity },
  { to: '/perangkat', label: 'Perangkat', icon: Laptop },
  { to: '/alert', label: 'Alert', icon: BellRing },
  { to: '/marketplace', label: 'Marketplace', icon: Store },
  { to: '/aturan', label: 'Aturan & Laporan', icon: Sliders },
];

export const Layout: React.FC<LayoutProps> = ({
  username,
  health,
  wsConnected,
  unreadCount,
  recentAlerts,
  onRefreshAlerts,
  onSelectAlert,
  onMarkAllRead,
  onViewAllAlerts,
  onLogout,
  children,
}) => {
  const [mobileOpen, setMobileOpen] = useState(false);

  const dnsHealthy = health ? health.adguard_ok && health.adguard_running : false;

  return (
    <div className="flex min-h-screen bg-slate-950 text-slate-100">
      {/* Sidebar Desktop */}
      <aside className="sticky top-0 hidden h-screen w-64 shrink-0 flex-col border-r border-slate-800/90 bg-slate-900/60 md:flex">
        <div className="flex items-center gap-2.5 border-b border-slate-800 px-5 py-4">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-sky-500/20 text-sky-400">
            <Shield className="h-5 w-5" />
          </div>
          <div>
            <h1 className="text-sm font-bold text-white">Monitor WiFi</h1>
            <p className="text-[11px] text-slate-400">Dashboard DNS Lokal</p>
          </div>
        </div>

        <nav className="flex-1 space-y-1 overflow-y-auto p-3">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            return (
              <NavLink
                key={item.to}
                to={item.to}
                end={item.to === '/'}
                className={({ isActive }) =>
                  `flex items-center justify-between rounded-lg px-3 py-2.5 text-sm font-medium transition ${
                    isActive
                      ? 'bg-sky-500/15 text-sky-300'
                      : 'text-slate-400 hover:bg-slate-800/70 hover:text-slate-200'
                  }`
                }
              >
                <span className="flex items-center gap-3">
                  <Icon className="h-4 w-4" />
                  {item.label}
                </span>
                {item.to === '/alert' && unreadCount > 0 && (
                  <span className="rounded-full bg-red-600 px-1.5 py-0.5 text-[10px] font-bold text-white">
                    {unreadCount}
                  </span>
                )}
              </NavLink>
            );
          })}
        </nav>

        <div className="border-t border-slate-800 p-4 text-xs text-slate-400">
          <div className="flex items-center justify-between">
            <span>AdGuard DNS</span>
            <span className={dnsHealthy ? 'text-emerald-400' : 'text-amber-400'}>
              {dnsHealthy ? 'Aktif' : 'Perlu Cek'}
            </span>
          </div>
          <div className="mt-1.5 flex items-center justify-between">
            <span>Live Stream</span>
            <span className={wsConnected ? 'text-emerald-400' : 'text-slate-500'}>
              {wsConnected ? 'Tersambung' : 'Menghubungkan...'}
            </span>
          </div>
        </div>
      </aside>

      {/* Mobile Drawer */}
      {mobileOpen && (
        <div className="fixed inset-0 z-50 flex md:hidden">
          <div
            className="fixed inset-0 bg-black/60"
            onClick={() => setMobileOpen(false)}
          />
          <aside className="relative z-10 flex w-64 flex-col bg-slate-900 p-4">
            <div className="mb-4 flex items-center justify-between">
              <div className="flex items-center gap-2 font-bold text-white">
                <Wifi className="h-5 w-5 text-sky-400" />
                Monitor WiFi
              </div>
              <button
                onClick={() => setMobileOpen(false)}
                className="rounded p-1 text-slate-400 hover:bg-slate-800"
              >
                <X className="h-5 w-5" />
              </button>
            </div>
            <nav className="space-y-1">
              {NAV_ITEMS.map((item) => {
                const Icon = item.icon;
                return (
                  <NavLink
                    key={item.to}
                    to={item.to}
                    end={item.to === '/'}
                    onClick={() => setMobileOpen(false)}
                    className={({ isActive }) =>
                      `flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm font-medium ${
                        isActive
                          ? 'bg-sky-500/15 text-sky-300'
                          : 'text-slate-300 hover:bg-slate-800'
                      }`
                    }
                  >
                    <Icon className="h-4 w-4" />
                    {item.label}
                  </NavLink>
                );
              })}
            </nav>
          </aside>
        </div>
      )}

      {/* Main Content */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="sticky top-0 z-30 flex h-14 items-center justify-between border-b border-slate-800/90 bg-slate-950/90 px-4 backdrop-blur-md sm:px-6">
          <div className="flex items-center gap-3">
            <button
              onClick={() => setMobileOpen(true)}
              className="rounded-lg border border-slate-800 p-1.5 text-slate-300 md:hidden"
              aria-label="Menu"
            >
              <Menu className="h-5 w-5" />
            </button>
            <div className="flex items-center gap-2 text-xs">
              <span
                className={`h-2 w-2 rounded-full ${
                  dnsHealthy ? 'bg-emerald-400' : 'bg-amber-400 animate-pulse'
                }`}
              />
              <span className="hidden text-slate-300 sm:inline">
                {dnsHealthy
                  ? `DNS Aktif ${health?.adguard_version || ''}`
                  : 'Menunggu koneksi AdGuard Home'}
              </span>
            </div>
          </div>

          <div className="flex items-center gap-3">
            <NotifBell
              unreadCount={unreadCount}
              alerts={recentAlerts}
              onRefresh={onRefreshAlerts}
              onSelectAlert={onSelectAlert}
              onMarkAllRead={onMarkAllRead}
              onViewAll={onViewAllAlerts}
            />
            <span className="hidden text-xs text-slate-400 sm:inline">
              Admin: <strong className="text-slate-200">{username}</strong>
            </span>
            <button
              onClick={onLogout}
              title="Keluar"
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-800 bg-slate-900 px-2.5 py-1.5 text-xs text-slate-300 transition hover:bg-slate-800"
            >
              <LogOut className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Keluar</span>
            </button>
          </div>
        </header>

        <main className="mx-auto w-full max-w-7xl flex-1 p-4 sm:p-6">
          {children}
        </main>
      </div>
    </div>
  );
};
