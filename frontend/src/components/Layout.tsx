import React, { useEffect, useState } from 'react';
import { NavLink, useLocation } from 'react-router-dom';
import {
  Activity,
  BellRing,
  Box,
  ChevronDown,
  ChevronRight,
  Database,
  Gauge,
  Home,
  Laptop,
  LogOut,
  Menu,
  Moon,
  Network,
  Server,
  Sliders,
  Sun,
  Terminal,
  X,
} from 'lucide-react';
import { AlertWithDevice, NetworkStatusResponse, SystemHealth } from '../lib/api';
import { useTheme } from '../lib/theme';
import { NotifBell } from './NotifBell';
import { WifiLogo } from './WifiLogo';

interface LayoutProps {
  username: string;
  health: SystemHealth | null;
  networkStatus: NetworkStatusResponse | null;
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

const PRIMARY_NAV = [
  { to: '/', label: 'Beranda', icon: Home },
  { to: '/feed', label: 'Feed Live', icon: Activity },
  { to: '/perangkat', label: 'Perangkat', icon: Laptop },
  { to: '/alert', label: 'Alert', icon: BellRing },
];

const SERVER_SUB_NAV = [
  { to: '/server', label: 'Ringkasan', icon: Gauge, end: true },
  { to: '/server/layanan', label: 'Layanan', icon: Database, end: false },
  { to: '/server/docker', label: 'Docker', icon: Box, end: false },
  { to: '/server/proses', label: 'Proses', icon: Terminal, end: false },
  { to: '/server/port', label: 'Port Terbuka', icon: Network, end: false },
];

export const Layout: React.FC<LayoutProps> = ({
  username,
  health,
  networkStatus,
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
  const location = useLocation();
  const isServerRoute = location.pathname.startsWith('/server');
  const [mobileOpen, setMobileOpen] = useState(false);
  const [serverMenuOpen, setServerMenuOpen] = useState(true);
  const { theme, toggleTheme } = useTheme();

  useEffect(() => {
    if (isServerRoute) {
      setServerMenuOpen(true);
    }
  }, [isServerRoute]);

  const dnsHealthy = health ? health.adguard_ok && health.adguard_running : false;
  const wifi = networkStatus?.wifi ?? null;
  const inetMs = networkStatus?.latency.internet_ms ?? null;

  return (
    <div className="flex min-h-screen bg-[#f6f8fa] text-[#1f2328]">
      {/* Sidebar Desktop */}
      <aside className="sticky top-0 hidden h-screen w-60 shrink-0 flex-col border-r border-[#d0d7de] bg-white md:flex">
        <div className="flex h-14 items-center gap-2.5 border-b border-[#d0d7de] px-4">
          <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-[#d0d7de] bg-[#f6f8fa]">
            <WifiLogo
              bars={wifi ? wifi.signal_bars : 4}
              connected={wifi ? wifi.connected : true}
              className="h-4 w-4"
            />
          </div>
          <div className="min-w-0">
            <h1 className="truncate text-sm font-semibold text-[#1f2328]">Monitor WiFi</h1>
            <p className="truncate font-mono text-[11px] text-[#59636e]">
              {wifi
                ? `${wifi.ssid}${wifi.link_speed_mbps ? ` • ${wifi.link_speed_mbps} Mb/s` : ''}`
                : 'DNS Lokal'}
            </p>
          </div>
        </div>

        <nav className="flex-1 space-y-4 overflow-y-auto p-2.5">
          {/* Pemantauan WiFi */}
          <div className="space-y-0.5">
            <div className="px-3 pb-1 text-[10px] font-semibold uppercase tracking-wider text-[#59636e]">
              Pemantauan
            </div>
            {PRIMARY_NAV.map((item) => {
              const Icon = item.icon;
              return (
                <NavLink
                  key={item.to}
                  to={item.to}
                  end={item.to === '/'}
                  className={({ isActive }) =>
                    `relative flex items-center justify-between rounded-md px-3 py-2 text-sm transition ${
                      isActive
                        ? 'bg-[#eff1f3] font-semibold text-[#1f2328] before:absolute before:bottom-1.5 before:left-0 before:top-1.5 before:w-[3px] before:rounded-r before:bg-[#0969da]'
                        : 'font-normal text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]'
                    }`
                  }
                >
                  <span className="flex items-center gap-2.5">
                    <Icon className="h-4 w-4 shrink-0" />
                    {item.label}
                  </span>
                  {item.to === '/alert' && unreadCount > 0 && (
                    <span className="rounded-full bg-[#cf222e] px-1.5 py-0.5 text-[10px] font-semibold text-white">
                      {unreadCount}
                    </span>
                  )}
                </NavLink>
              );
            })}
          </div>

          {/* Infrastruktur & Sistem */}
          <div className="space-y-0.5">
            <div className="px-3 pb-1 text-[10px] font-semibold uppercase tracking-wider text-[#59636e]">
              Infrastruktur &amp; Sistem
            </div>

            <button
              type="button"
              onClick={() => setServerMenuOpen((o) => !o)}
              className={`flex w-full items-center justify-between rounded-md px-3 py-2 text-sm transition ${
                isServerRoute
                  ? 'font-semibold text-[#1f2328] hover:bg-[#f6f8fa]'
                  : 'font-normal text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]'
              }`}
            >
              <span className="flex items-center gap-2.5">
                <Server className="h-4 w-4 shrink-0" />
                Server
              </span>
              {serverMenuOpen ? (
                <ChevronDown className="h-3.5 w-3.5 text-[#59636e]" />
              ) : (
                <ChevronRight className="h-3.5 w-3.5 text-[#59636e]" />
              )}
            </button>

            {serverMenuOpen && (
              <div className="ml-4 space-y-0.5 border-l border-[#d0d7de] pl-2.5">
                {SERVER_SUB_NAV.map((sub) => {
                  const Icon = sub.icon;
                  return (
                    <NavLink
                      key={sub.to}
                      to={sub.to}
                      end={sub.end}
                      className={({ isActive }) =>
                        `relative flex items-center gap-2 rounded-md px-2.5 py-1.5 text-xs transition ${
                          isActive
                            ? 'bg-[#eff1f3] font-semibold text-[#0969da]'
                            : 'font-normal text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]'
                        }`
                      }
                    >
                      <Icon className="h-3.5 w-3.5 shrink-0" />
                      {sub.label}
                    </NavLink>
                  );
                })}
              </div>
            )}

            <NavLink
              to="/aturan"
              className={({ isActive }) =>
                `relative flex items-center gap-2.5 rounded-md px-3 py-2 text-sm transition ${
                  isActive
                    ? 'bg-[#eff1f3] font-semibold text-[#1f2328] before:absolute before:bottom-1.5 before:left-0 before:top-1.5 before:w-[3px] before:rounded-r before:bg-[#0969da]'
                    : 'font-normal text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]'
                }`
              }
            >
              <Sliders className="h-4 w-4 shrink-0" />
              Aturan &amp; Laporan
            </NavLink>
          </div>
        </nav>

        <div className="border-t border-[#d0d7de] bg-[#f6f8fa] px-4 py-3 text-xs text-[#59636e]">
          <div className="flex items-center justify-between">
            <span>AdGuard DNS</span>
            <span
              className={`font-medium ${dnsHealthy ? 'text-[#1a7f37]' : 'text-[#9a6700]'}`}
            >
              {dnsHealthy ? 'Aktif' : 'Perlu Cek'}
            </span>
          </div>
          <div className="mt-1.5 flex items-center justify-between">
            <span>Live Stream</span>
            <span
              className={`font-medium ${wsConnected ? 'text-[#1a7f37]' : 'text-[#59636e]'}`}
            >
              {wsConnected ? 'Tersambung' : 'Menghubungkan...'}
            </span>
          </div>
        </div>
      </aside>

      {/* Mobile Drawer */}
      {mobileOpen && (
        <div className="fixed inset-0 z-50 flex md:hidden">
          <div
            className="fixed inset-0 bg-[#1f2328]/40"
            onClick={() => setMobileOpen(false)}
          />
          <aside className="relative z-10 flex w-64 flex-col border-r border-[#d0d7de] bg-white p-3">
            <div className="mb-3 flex items-center justify-between border-b border-[#d0d7de] pb-3">
              <div className="flex items-center gap-2 text-sm font-semibold text-[#1f2328]">
                <WifiLogo
                  bars={wifi ? wifi.signal_bars : 4}
                  connected={wifi ? wifi.connected : true}
                  className="h-4 w-4"
                />
                <span className="truncate">{wifi ? wifi.ssid : 'Monitor WiFi'}</span>
              </div>
              <button
                onClick={() => setMobileOpen(false)}
                className="rounded-md p-1 text-[#59636e] hover:bg-[#f6f8fa]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <nav className="space-y-4 overflow-y-auto">
              <div className="space-y-0.5">
                <div className="px-3 pb-1 text-[10px] font-semibold uppercase tracking-wider text-[#59636e]">
                  Pemantauan
                </div>
                {PRIMARY_NAV.map((item) => {
                  const Icon = item.icon;
                  return (
                    <NavLink
                      key={item.to}
                      to={item.to}
                      end={item.to === '/'}
                      onClick={() => setMobileOpen(false)}
                      className={({ isActive }) =>
                        `flex items-center justify-between rounded-md px-3 py-2 text-sm ${
                          isActive
                            ? 'bg-[#eff1f3] font-semibold text-[#1f2328]'
                            : 'text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]'
                        }`
                      }
                    >
                      <span className="flex items-center gap-2.5">
                        <Icon className="h-4 w-4" />
                        {item.label}
                      </span>
                      {item.to === '/alert' && unreadCount > 0 && (
                        <span className="rounded-full bg-[#cf222e] px-1.5 py-0.5 text-[10px] font-semibold text-white">
                          {unreadCount}
                        </span>
                      )}
                    </NavLink>
                  );
                })}
              </div>

              <div className="space-y-0.5">
                <div className="px-3 pb-1 text-[10px] font-semibold uppercase tracking-wider text-[#59636e]">
                  Infrastruktur &amp; Sistem
                </div>
                <button
                  type="button"
                  onClick={() => setServerMenuOpen((o) => !o)}
                  className="flex w-full items-center justify-between rounded-md px-3 py-2 text-sm text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]"
                >
                  <span className="flex items-center gap-2.5 font-medium text-[#1f2328]">
                    <Server className="h-4 w-4" />
                    Server
                  </span>
                  {serverMenuOpen ? (
                    <ChevronDown className="h-3.5 w-3.5" />
                  ) : (
                    <ChevronRight className="h-3.5 w-3.5" />
                  )}
                </button>
                {serverMenuOpen && (
                  <div className="ml-4 space-y-0.5 border-l border-[#d0d7de] pl-2.5">
                    {SERVER_SUB_NAV.map((sub) => {
                      const Icon = sub.icon;
                      return (
                        <NavLink
                          key={sub.to}
                          to={sub.to}
                          end={sub.end}
                          onClick={() => setMobileOpen(false)}
                          className={({ isActive }) =>
                            `flex items-center gap-2 rounded-md px-2.5 py-1.5 text-xs ${
                              isActive
                                ? 'bg-[#eff1f3] font-semibold text-[#0969da]'
                                : 'text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]'
                            }`
                          }
                        >
                          <Icon className="h-3.5 w-3.5" />
                          {sub.label}
                        </NavLink>
                      );
                    })}
                  </div>
                )}
                <NavLink
                  to="/aturan"
                  onClick={() => setMobileOpen(false)}
                  className={({ isActive }) =>
                    `flex items-center gap-2.5 rounded-md px-3 py-2 text-sm ${
                      isActive
                        ? 'bg-[#eff1f3] font-semibold text-[#1f2328]'
                        : 'text-[#59636e] hover:bg-[#f6f8fa] hover:text-[#1f2328]'
                    }`
                  }
                >
                  <Sliders className="h-4 w-4" />
                  Aturan &amp; Laporan
                </NavLink>
              </div>
            </nav>
          </aside>
        </div>
      )}

      {/* Main Content */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="sticky top-0 z-30 flex h-14 items-center justify-between border-b border-[#d0d7de] bg-white px-4 sm:px-6">
          <div className="flex items-center gap-3">
            <button
              onClick={() => setMobileOpen(true)}
              className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] p-1.5 text-[#1f2328] md:hidden"
              aria-label="Menu"
            >
              <Menu className="h-4 w-4" />
            </button>
            <div className="flex items-center gap-2 text-xs">
              <span
                className={`h-2 w-2 rounded-full ${
                  dnsHealthy ? 'bg-[#1a7f37]' : 'bg-[#bf8700]'
                }`}
              />
              <span className="hidden text-[#59636e] sm:inline">
                {dnsHealthy
                  ? `DNS Aktif ${health?.adguard_version || ''}`
                  : 'Menunggu koneksi AdGuard Home'}
              </span>
              {wifi && (
                <span className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2 py-0.5 font-mono text-[11px] text-[#1f2328]">
                  <WifiLogo bars={wifi.signal_bars} connected={wifi.connected} className="h-3.5 w-3.5" />
                  <span className="max-w-[120px] truncate font-medium">{wifi.ssid}</span>
                  {wifi.link_speed_mbps !== null && (
                    <span className="hidden text-[#59636e] md:inline">
                      • {wifi.link_speed_mbps} Mb/s
                    </span>
                  )}
                  {inetMs !== null && (
                    <span className="hidden text-[#1a7f37] lg:inline">• {inetMs} ms</span>
                  )}
                </span>
              )}
            </div>
          </div>

          <div className="flex items-center gap-2.5">
            <button
              type="button"
              onClick={toggleTheme}
              title={theme === 'dark' ? 'Ganti ke tema terang' : 'Ganti ke tema gelap'}
              aria-label={theme === 'dark' ? 'Ganti ke tema terang' : 'Ganti ke tema gelap'}
              className="inline-flex h-8 items-center gap-1.5 rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 text-xs font-medium text-[#1f2328] transition hover:bg-[#eff1f3]"
            >
              {theme === 'dark' ? (
                <Sun className="h-3.5 w-3.5 text-[#d29922]" />
              ) : (
                <Moon className="h-3.5 w-3.5 text-[#59636e]" />
              )}
              <span className="hidden sm:inline">
                {theme === 'dark' ? 'Terang' : 'Gelap'}
              </span>
            </button>
            <NotifBell
              unreadCount={unreadCount}
              alerts={recentAlerts}
              onRefresh={onRefreshAlerts}
              onSelectAlert={onSelectAlert}
              onMarkAllRead={onMarkAllRead}
              onViewAll={onViewAllAlerts}
            />
            <span className="hidden text-xs text-[#59636e] sm:inline">
              <strong className="font-semibold text-[#1f2328]">{username}</strong>
            </span>
            <button
              onClick={onLogout}
              title="Keluar"
              className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-xs font-medium text-[#1f2328] transition hover:bg-[#eff1f3]"
            >
              <LogOut className="h-3.5 w-3.5 text-[#59636e]" />
              <span className="hidden sm:inline">Keluar</span>
            </button>
          </div>
        </header>

        <main className="mx-auto w-full max-w-6xl flex-1 p-4 sm:p-6">
          {children}
        </main>
      </div>
    </div>
  );
};
