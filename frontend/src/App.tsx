import React, { useCallback, useEffect, useState } from 'react';
import { BrowserRouter, Navigate, Route, Routes, useNavigate } from 'react-router-dom';
import { Layout } from './components/Layout';
import { ToastContainer, playAlertSound } from './components/Toast';
import {
  AlertWithDevice,
  NetworkStatusResponse,
  SystemHealth,
  api,
  getToken,
  registerUnauthorizedHandler,
  setToken,
} from './lib/api';
import { wsClient } from './lib/ws';
import { AlertPage } from './pages/Alert';
import { Aturan } from './pages/Aturan';
import { Beranda } from './pages/Beranda';
import { FeedLive } from './pages/FeedLive';
import { Login } from './pages/Login';
import { Perangkat } from './pages/Perangkat';
import { ServerPage } from './pages/Server';

const BASE_TITLE = 'Monitor WiFi';

const AuthenticatedShell: React.FC<{ username: string; onLogout: () => void }> = ({
  username,
  onLogout,
}) => {
  const navigate = useNavigate();
  const [unreadCount, setUnreadCount] = useState(0);
  const [recentAlerts, setRecentAlerts] = useState<AlertWithDevice[]>([]);
  const [toasts, setToasts] = useState<AlertWithDevice[]>([]);
  const [health, setHealth] = useState<SystemHealth | null>(null);
  const [networkStatus, setNetworkStatus] = useState<NetworkStatusResponse | null>(null);
  const [wsConnected, setWsConnected] = useState(false);
  const [soundEnabled, setSoundEnabled] = useState(true);
  const [flashEnabled, setFlashEnabled] = useState(true);

  const refreshNetworkStatus = useCallback(async () => {
    try {
      const res = await api.networkStatus();
      setNetworkStatus(res);
    } catch {
      // abaikan
    }
  }, []);

  const loadPreferences = useCallback(async () => {
    try {
      const rules = await api.rules();
      setSoundEnabled(rules.settings.sound_enabled !== 'false');
      setFlashEnabled(rules.settings.tab_flash_enabled !== 'false');
    } catch {
      // abaikan
    }
  }, []);

  const refreshAlerts = useCallback(async () => {
    try {
      const res = await api.alerts({ limit: 20 });
      setRecentAlerts(res.items);
      setUnreadCount(res.unread_count);
    } catch {
      // abaikan
    }
  }, []);

  useEffect(() => {
    loadPreferences();
    refreshAlerts();
    refreshNetworkStatus();
    const netTimer = window.setInterval(refreshNetworkStatus, 10000);
    wsClient.start();

    const unsubStatus = wsClient.subscribeStatus(setWsConnected);
    const unsubMsg = wsClient.subscribe((msg) => {
      if (msg.type === 'health') {
        setHealth(msg.payload);
      } else if (msg.type === 'unread_count') {
        setUnreadCount(msg.payload);
      } else if (msg.type === 'alert_created' || msg.type === 'alert_updated') {
        const alert = msg.payload;
        setRecentAlerts((prev) => {
          const rest = prev.filter((x) => x.id !== alert.id);
          return [alert, ...rest].slice(0, 20);
        });
        setToasts((prev) => {
          const rest = prev.filter((x) => x.id !== alert.id);
          return [alert, ...rest].slice(0, 4);
        });
        if (msg.type === 'alert_created' && soundEnabled) {
          playAlertSound();
        }
      }
    });

    return () => {
      window.clearInterval(netTimer);
      unsubStatus();
      unsubMsg();
      wsClient.stop();
    };
  }, [loadPreferences, refreshAlerts, refreshNetworkStatus, soundEnabled]);

  // Kedipkan judul tab browser ketika ada notifikasi belum dibaca (FR-38)
  useEffect(() => {
    if (!flashEnabled || unreadCount <= 0) {
      document.title = BASE_TITLE;
      return;
    }
    let toggle = false;
    const id = window.setInterval(() => {
      toggle = !toggle;
      document.title = toggle ? `(${unreadCount}) Alert Baru! - ${BASE_TITLE}` : BASE_TITLE;
    }, 1000);
    return () => {
      window.clearInterval(id);
      document.title = BASE_TITLE;
    };
  }, [unreadCount, flashEnabled]);

  const handleDismissToast = (id: number) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  };

  const handleOpenDeviceFromAlert = async (deviceId: number, alertId: number) => {
    handleDismissToast(alertId);
    await api.markAlertRead(alertId).catch(() => {});
    refreshAlerts();
    navigate(`/perangkat/${deviceId}`);
  };

  const handleWhitelistFromToast = async (domain: string, alertId: number) => {
    await api
      .addDomainRule({
        pattern: domain,
        rule_type: 'whitelist',
        note: 'Ditandai aman dari pop-up notifikasi',
      })
      .catch(() => {});
    await api.markAlertRead(alertId).catch(() => {});
    handleDismissToast(alertId);
    refreshAlerts();
  };

  const handleMarkAllRead = async () => {
    await api.markAllAlertsRead().catch(() => {});
    setUnreadCount(0);
    setRecentAlerts((prev) => prev.map((a) => ({ ...a, is_read: 1 })));
  };

  return (
    <>
      <Layout
        username={username}
        health={health}
        networkStatus={networkStatus}
        wsConnected={wsConnected}
        unreadCount={unreadCount}
        recentAlerts={recentAlerts}
        onRefreshAlerts={refreshAlerts}
        onSelectAlert={(a) => {
          refreshAlerts();
          if (a.device_id) {
            navigate(`/perangkat/${a.device_id}`);
          } else {
            navigate('/alert');
          }
        }}
        onMarkAllRead={handleMarkAllRead}
        onViewAllAlerts={() => navigate('/alert')}
        onLogout={onLogout}
      >
        <Routes>
          <Route
            path="/"
            element={
              <Beranda
                networkStatus={networkStatus}
                onNetworkStatusUpdated={setNetworkStatus}
              />
            }
          />
          <Route path="/feed" element={<FeedLive />} />
          <Route path="/perangkat" element={<Perangkat />} />
          <Route path="/perangkat/:id" element={<Perangkat />} />
          <Route path="/alert" element={<AlertPage onUnreadChange={setUnreadCount} />} />
          <Route path="/server" element={<ServerPage section="overview" />} />
          <Route path="/server/layanan" element={<ServerPage section="services" />} />
          <Route path="/server/docker" element={<ServerPage section="docker" />} />
          <Route path="/server/proses" element={<ServerPage section="processes" />} />
          <Route path="/server/port" element={<ServerPage section="ports" />} />
          <Route path="/aturan" element={<Aturan onSettingsUpdated={loadPreferences} />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
      </Layout>

      <ToastContainer
        toasts={toasts}
        onDismiss={handleDismissToast}
        onOpenDevice={handleOpenDeviceFromAlert}
        onWhitelist={handleWhitelistFromToast}
      />
    </>
  );
};

export function App() {
  const [username, setUsername] = useState<string | null>(null);
  const [checking, setChecking] = useState(true);

  useEffect(() => {
    registerUnauthorizedHandler(() => {
      setUsername(null);
      setToken(null);
    });

    if (!getToken()) {
      setChecking(false);
      return;
    }

    api
      .me()
      .then((res) => setUsername(res.username))
      .catch(() => setToken(null))
      .finally(() => setChecking(false));
  }, []);

  const handleLogout = async () => {
    await api.logout().catch(() => {});
    setToken(null);
    setUsername(null);
  };

  if (checking) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-[#f6f8fa] text-sm text-[#59636e]">
        Memeriksa sesi...
      </div>
    );
  }

  if (!username) {
    return <Login onSuccess={(u) => setUsername(u)} />;
  }

  return (
    <BrowserRouter>
      <AuthenticatedShell username={username} onLogout={handleLogout} />
    </BrowserRouter>
  );
}

export default App;
