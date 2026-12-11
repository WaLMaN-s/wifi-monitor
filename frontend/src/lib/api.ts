export interface Device {
  id: number;
  identifier: string;
  mac: string | null;
  name: string | null;
  last_ip: string;
  vendor: string | null;
  first_seen: string;
  last_seen: string;
  is_monitored: number;
  is_randomized_mac: number;
  is_custom_name: number;
  notes: string | null;
}

export interface DeviceSummary extends Device {
  display_name: string;
  is_named: boolean;
  is_online: boolean;
  query_count_today: number;
  alert_count_today: number;
  top_category: string | null;
}

export interface DnsEventWithDevice {
  id: number;
  timestamp: string;
  last_seen: string;
  device_id: number;
  device_name: string | null;
  device_mac: string | null;
  client_ip: string;
  domain: string;
  query_type: string;
  category: string;
  status: string;
  category_source: string;
  hit_count: number;
}

export interface AlertWithDevice {
  id: number;
  created_at: string;
  updated_at: string;
  device_id: number | null;
  device_name: string | null;
  device_ip: string | null;
  alert_type: string;
  category: string;
  domain: string;
  category_source: string;
  message: string;
  hit_count: number;
  telegram_sent: number;
  is_read: number;
}

export interface HourlyStat {
  hour: string;
  total: number;
  violations: number;
}

export interface CategoryStat {
  category: string;
  count: number;
}

export interface TopDomainStat {
  domain: string;
  category: string;
  category_source: string;
  hits: number;
  last_seen: string;
}

export interface SystemHealth {
  adguard_ok: boolean;
  adguard_running: boolean;
  adguard_version: string;
  collector_ok: boolean;
  last_poll_at: string | null;
  last_error: string | null;
  total_processed: number;
}

export interface WifiInfo {
  connected: boolean;
  is_wireless: boolean;
  interface: string;
  ssid: string;
  detected_ssid: string | null;
  custom_ssid: string | null;
  bssid: string | null;
  frequency_ghz: number | null;
  band: string | null;
  link_speed_mbps: number | null;
  signal_dbm: number | null;
  signal_percent: number | null;
  signal_label: string;
  signal_bars: number;
}

export interface TrafficStats {
  rx_bytes_per_sec: number;
  tx_bytes_per_sec: number;
  rx_total_bytes: number;
  tx_total_bytes: number;
}

export interface LatencyInfo {
  gateway_ip: string | null;
  gateway_ms: number | null;
  internet_target: string;
  internet_ms: number | null;
  internet_online: boolean;
}

export interface DnsPerfInfo {
  adguard_ok: boolean;
  avg_processing_ms: number | null;
  queries_24h: number;
  blocked_24h: number;
  blocked_percent: number;
}

export interface IpInfo {
  lan_ip: string | null;
  tailscale_ip: string | null;
}

export interface ServerHealthInfo {
  cpu_percent: number | null;
  load_1m: number | null;
  ram_used_mb: number;
  ram_total_mb: number;
  ram_percent: number;
  temp_celsius: number | null;
  uptime_seconds: number;
}

export interface SpeedtestResult {
  download_mbps: number;
  upload_mbps: number;
  ping_ms: number | null;
  provider: string;
  tested_at: string;
}

export interface PublicIpResponse {
  ip: string;
  org: string | null;
  city: string | null;
  region: string | null;
  country: string | null;
}

export interface NetworkStatusResponse {
  wifi: WifiInfo;
  traffic: TrafficStats;
  latency: LatencyInfo;
  dns_perf: DnsPerfInfo;
  ip_info: IpInfo;
  server: ServerHealthInfo;
  last_speedtest: SpeedtestResult | null;
  collected_at: string;
}

export interface OverviewResponse {
  active_devices: number;
  queries_today: number;
  violations_today: number;
  unread_alerts: number;
  hourly: HourlyStat[];
  categories: CategoryStat[];
  recent_violations: DnsEventWithDevice[];
  health: SystemHealth;
}

export interface DeviceDetailResponse {
  device: Device;
  display_name: string;
  is_online: boolean;
  days: number;
  total_queries: number;
  stored_rows: number;
  db_size_bytes: number;
  hourly: HourlyStat[];
  categories: CategoryStat[];
  top_domains: TopDomainStat[];
  recent_alerts: AlertWithDevice[];
}

export interface ClearHistoryResponse {
  ok: boolean;
  deleted_events: number;
  deleted_alerts: number;
  db_size_bytes: number;
}

export interface CategoryRule {
  id: string;
  display_name: string;
  is_monitored: number;
  notify_dashboard: number;
  notify_telegram: number;
  is_blocked: number;
  color: string;
}

export interface DomainRule {
  id: number;
  pattern: string;
  category: string;
  rule_type: string;
  note: string | null;
  created_at: string;
}

export interface BlocklistSource {
  id: number;
  name: string;
  url: string;
  category: string;
  enabled: number;
  last_updated: string | null;
  domain_count: number;
  last_error: string | null;
}

export interface RulesOverviewResponse {
  categories: CategoryRule[];
  domain_rules: DomainRule[];
  blocklist_sources: BlocklistSource[];
  settings: Record<string, string>;
  telegram_configured: boolean;
  classifier_stats: {
    whitelist_count: number;
    manual_rules_count: number;
    blocklist_domains_count: number;
    keywords_count: number;
  };
}

export interface DeviceReportRow {
  device_id: number;
  device_name: string | null;
  last_ip: string;
  total_queries: number;
  pornografi_hits: number;
  judol_hits: number;
  malware_hits: number;
  sosmed_hits: number;
  game_hits: number;
  streaming_hits: number;
}

export interface ServerMetricPoint {
  timestamp: string;
  cpu_percent: number;
  ram_percent: number;
  ram_used_mb: number;
  rx_kbps: number;
  tx_kbps: number;
}

export interface ServerBatteryInfo {
  present: boolean;
  percent: number | null;
  status: string | null;
}

export interface ServerDiskInfo {
  mount: string;
  total_bytes: number;
  used_bytes: number;
  avail_bytes: number;
  used_percent: number;
}

export interface DockerContainerInfo {
  id: string;
  name: string;
  image: string;
  state: string;
  status: string;
  ports: string[];
  cpu_percent: number | null;
  mem_used_bytes: number | null;
  mem_limit_bytes: number | null;
  mem_percent: number | null;
}

export interface DockerOverview {
  available: boolean;
  error: string | null;
  total: number;
  running: number;
  stopped: number;
  containers: DockerContainerInfo[];
}

export interface HostServiceInfo {
  id: string;
  name: string;
  category: 'database' | 'web' | 'network' | 'runtime' | string;
  running: boolean;
  port: number | null;
  latency_ms: number | null;
  process_count: number;
  mem_bytes: number;
  detail: string;
}

export interface ProcessInfo {
  pid: number;
  name: string;
  command: string;
  cpu_percent: number;
  mem_bytes: number;
  mem_percent: number;
}

export interface ListeningPortInfo {
  proto: string;
  bind_addr: string;
  port: number;
  scope: 'public' | 'local' | 'interface' | string;
  pid: number | null;
  process: string;
}

export interface ServerMetricsSnapshot {
  updated_at: string;
  hostname: string;
  cpu_model: string;
  cpu_cores: number;
  uptime_secs: number;
  load_avg: [number, number, number];
  cpu_percent: number;
  cpu_temp_c: number | null;
  ram_total_bytes: number;
  ram_used_bytes: number;
  ram_avail_bytes: number;
  ram_percent: number;
  swap_total_bytes: number;
  swap_used_bytes: number;
  disk: ServerDiskInfo;
  battery: ServerBatteryInfo;
  net_interface: string;
  net_rx_kbps: number;
  net_tx_kbps: number;
  net_rx_total_bytes: number;
  net_tx_total_bytes: number;
  history: ServerMetricPoint[];
  services: HostServiceInfo[];
  top_processes: ProcessInfo[];
  listening_ports: ListeningPortInfo[];
  docker: DockerOverview;
}

export const CATEGORY_META: Record<
  string,
  { label: string; badgeClass: string; barColor: string }
> = {
  pornografi: {
    label: 'Pornografi',
    badgeClass:
      'bg-[#ffebe9] text-[#cf222e] border-[#ff818266] dark:bg-[#f85149]/15 dark:text-[#ff7b72] dark:border-[#f85149]/40',
    barColor: '#cf222e',
  },
  judi_online: {
    label: 'Judi Online',
    badgeClass:
      'bg-[#fff1e5] text-[#bc4c00] border-[#fb8f4466] dark:bg-[#db6d28]/15 dark:text-[#ffa657] dark:border-[#db6d28]/40',
    barColor: '#d97706',
  },
  malware_phishing: {
    label: 'Malware & Phishing',
    badgeClass:
      'bg-[#ffebe9] text-[#a40e26] border-[#ff818280] dark:bg-[#f85149]/20 dark:text-[#ff7b72] dark:border-[#f85149]/50',
    barColor: '#da3633',
  },
  sosmed: {
    label: 'Media Sosial',
    badgeClass:
      'bg-[#ddf4ff] text-[#0969da] border-[#54aeff66] dark:bg-[#388bfd]/15 dark:text-[#58a6ff] dark:border-[#388bfd]/40',
    barColor: '#0969da',
  },
  game: {
    label: 'Game',
    badgeClass:
      'bg-[#fbefff] text-[#8250df] border-[#c297ff66] dark:bg-[#a371f7]/15 dark:text-[#d2a8ff] dark:border-[#a371f7]/40',
    barColor: '#8250df',
  },
  streaming: {
    label: 'Streaming',
    badgeClass:
      'bg-[#dafbe1] text-[#116329] border-[#4ac26b66] dark:bg-[#2ea043]/15 dark:text-[#3fb950] dark:border-[#2ea043]/40',
    barColor: '#1a7f37',
  },
  lainnya: {
    label: 'Lainnya',
    badgeClass:
      'bg-[#eff1f3] text-[#59636e] border-[#d0d7de] dark:bg-[#21262d] dark:text-[#8b949e] dark:border-[#30363d]',
    barColor: '#6e7781',
  },
};

export function getCategoryMeta(cat: string) {
  return CATEGORY_META[cat] ?? CATEGORY_META.lainnya;
}

export async function copyToClipboard(text: string): Promise<boolean> {
  if (navigator.clipboard && window.isSecureContext) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // fallback below
    }
  }
  const textarea = document.createElement('textarea');
  textarea.value = text;
  textarea.setAttribute('readonly', '');
  textarea.style.position = 'fixed';
  textarea.style.opacity = '0';
  document.body.appendChild(textarea);
  textarea.select();
  try {
    return document.execCommand('copy');
  } finally {
    textarea.remove();
  }
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function formatTime(iso: string | null | undefined): string {
  if (!iso) return '-';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return '-';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString('id-ID', {
    day: '2-digit',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  });
}

const TOKEN_KEY = 'wm_auth_token';

export function getToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

export function setToken(token: string | null) {
  if (token) {
    localStorage.setItem(TOKEN_KEY, token);
  } else {
    localStorage.removeItem(TOKEN_KEY);
  }
}

let onUnauthorized: (() => void) | null = null;
export function registerUnauthorizedHandler(cb: () => void) {
  onUnauthorized = cb;
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = getToken();
  const headers = new Headers(init.headers);
  if (token) {
    headers.set('Authorization', `Bearer ${token}`);
  }
  if (init.body && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }

  const res = await fetch(path, { ...init, headers, credentials: 'include' });
  if (res.status === 401) {
    setToken(null);
    onUnauthorized?.();
    throw new Error('Sesi berakhir, silakan login ulang');
  }
  if (!res.ok) {
    const errBody = await res.json().catch(() => ({}));
    throw new Error(errBody.error || `HTTP ${res.status}`);
  }
  return res.json() as Promise<T>;
}

export const api = {
  login: (username: string, password: string) =>
    request<{ token: string; username: string }>('/api/auth/login', {
      method: 'POST',
      body: JSON.stringify({ username, password }),
    }),
  logout: () => request('/api/auth/logout', { method: 'POST' }),
  me: () => request<{ username: string }>('/api/auth/me'),
  changePassword: (current_password: string, new_password: string) =>
    request('/api/auth/change-password', {
      method: 'POST',
      body: JSON.stringify({ current_password, new_password }),
    }),

  overview: () => request<OverviewResponse>('/api/stats/overview'),
  serverOverview: () => request<ServerMetricsSnapshot>('/api/server/overview'),
  report: (days: number) =>
    request<{ days: number; since: string; devices: DeviceReportRow[] }>(
      `/api/stats/report?days=${days}`,
    ),

  devices: () => request<DeviceSummary[]>('/api/devices'),
  deviceDetail: (
    id: number,
    params?: { days?: number; search?: string; category?: string },
  ) => {
    const qs = new URLSearchParams();
    if (params?.days) qs.set('days', String(params.days));
    if (params?.search?.trim()) qs.set('search', params.search.trim());
    if (params?.category && params.category !== 'all') qs.set('category', params.category);
    const query = qs.toString();
    return request<DeviceDetailResponse>(`/api/devices/${id}${query ? `?${query}` : ''}`);
  },
  updateDevice: (
    id: number,
    data: { name?: string; is_monitored?: boolean; notes?: string },
  ) =>
    request<Device>(`/api/devices/${id}`, {
      method: 'PATCH',
      body: JSON.stringify(data),
    }),
  clearDeviceHistory: (
    id: number,
    params?: { older_than_days?: number; include_alerts?: boolean },
  ) => {
    const qs = new URLSearchParams();
    if (params?.older_than_days !== undefined && params.older_than_days > 0) {
      qs.set('older_than_days', String(params.older_than_days));
    }
    if (params?.include_alerts !== undefined) {
      qs.set('include_alerts', String(params.include_alerts));
    }
    const query = qs.toString();
    return request<ClearHistoryResponse>(
      `/api/devices/${id}/history${query ? `?${query}` : ''}`,
      { method: 'DELETE' },
    );
  },
  deleteDevice: (id: number) =>
    request<{ ok: boolean; db_size_bytes: number }>(`/api/devices/${id}`, {
      method: 'DELETE',
    }),
  clearAllHistory: (params?: { older_than_days?: number; include_alerts?: boolean }) => {
    const qs = new URLSearchParams();
    if (params?.older_than_days !== undefined && params.older_than_days > 0) {
      qs.set('older_than_days', String(params.older_than_days));
    }
    if (params?.include_alerts !== undefined) {
      qs.set('include_alerts', String(params.include_alerts));
    }
    const query = qs.toString();
    return request<ClearHistoryResponse>(
      `/api/events/history${query ? `?${query}` : ''}`,
      { method: 'DELETE' },
    );
  },

  events: (params: {
    device_id?: number;
    category?: string;
    status?: string;
    search?: string;
    from?: string;
    to?: string;
    monitored_only?: boolean;
    limit?: number;
    offset?: number;
  }) => {
    const qs = new URLSearchParams();
    Object.entries(params).forEach(([k, v]) => {
      if (v !== undefined && v !== '' && v !== 'all' && v !== false) {
        qs.set(k, String(v));
      }
    });
    return request<{ items: DnsEventWithDevice[]; total: number }>(`/api/events?${qs.toString()}`);
  },

  alerts: (params: {
    device_id?: number;
    category?: string;
    unread_only?: boolean;
    limit?: number;
    offset?: number;
  }) => {
    const qs = new URLSearchParams();
    Object.entries(params).forEach(([k, v]) => {
      if (v !== undefined && v !== '' && v !== 'all' && v !== false) {
        qs.set(k, String(v));
      }
    });
    return request<{ items: AlertWithDevice[]; total: number; unread_count: number }>(
      `/api/alerts?${qs.toString()}`,
    );
  },
  markAlertRead: (id: number) =>
    request<{ ok: boolean; unread_count: number }>(`/api/alerts/${id}/read`, {
      method: 'POST',
    }),
  markAllAlertsRead: () =>
    request<{ ok: boolean; unread_count: number }>('/api/alerts/read-all', {
      method: 'POST',
    }),
  deleteAlert: (id: number) =>
    request<{ ok: boolean; unread_count: number }>(`/api/alerts/${id}`, {
      method: 'DELETE',
    }),
  clearAlerts: (params: {
    device_id?: number;
    category?: string;
    read_only?: boolean;
  } = {}) => {
    const qs = new URLSearchParams();
    Object.entries(params).forEach(([k, v]) => {
      if (v !== undefined && v !== '' && v !== 'all' && v !== false) {
        qs.set(k, String(v));
      }
    });
    const suffix = qs.toString() ? `?${qs.toString()}` : '';
    return request<{ ok: boolean; deleted: number; unread_count: number }>(
      `/api/alerts${suffix}`,
      { method: 'DELETE' },
    );
  },

  rules: () => request<RulesOverviewResponse>('/api/rules'),
  updateCategory: (
    id: string,
    data: {
      is_monitored?: boolean;
      notify_dashboard?: boolean;
      notify_telegram?: boolean;
      is_blocked?: boolean;
    },
  ) =>
    request<CategoryRule>(`/api/rules/categories/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      body: JSON.stringify(data),
    }),
  addDomainRule: (data: {
    pattern: string;
    category?: string;
    rule_type: 'whitelist' | 'blacklist' | 'custom';
    note?: string;
  }) =>
    request<DomainRule>('/api/rules/domains', {
      method: 'POST',
      body: JSON.stringify(data),
    }),
  deleteDomainRule: (id: number) =>
    request(`/api/rules/domains/${id}`, { method: 'DELETE' }),
  addBlocklist: (data: { name: string; url: string; category: string }) =>
    request<BlocklistSource>('/api/rules/blocklists', {
      method: 'POST',
      body: JSON.stringify(data),
    }),
  toggleBlocklist: (id: number, enabled: boolean) =>
    request(`/api/rules/blocklists/${id}`, {
      method: 'PATCH',
      body: JSON.stringify({ enabled }),
    }),
  deleteBlocklist: (id: number) =>
    request(`/api/rules/blocklists/${id}`, { method: 'DELETE' }),
  refreshBlocklists: () =>
    request<{ ok: boolean; sources: BlocklistSource[] }>('/api/rules/blocklists/refresh', {
      method: 'POST',
    }),
  updateSettings: (settings: Record<string, string>) =>
    request<Record<string, string>>('/api/rules/settings', {
      method: 'PUT',
      body: JSON.stringify({ settings }),
    }),
  testTelegram: () => request<{ ok: boolean; sent_to: number }>('/api/rules/telegram/test', { method: 'POST' }),

  networkStatus: () => request<NetworkStatusResponse>('/api/network/status'),
  runSpeedtest: () =>
    request<SpeedtestResult>('/api/network/speedtest', {
      method: 'POST',
    }),
  publicIp: () => request<PublicIpResponse>('/api/network/public-ip'),
  updateWifiName: (custom_ssid: string) =>
    request<{ ok: boolean; custom_ssid: string | null }>('/api/network/wifi-name', {
      method: 'PUT',
      body: JSON.stringify({ custom_ssid }),
    }),

  async downloadCsv(params: { device_id?: number; category?: string; search?: string; days?: number }) {
    const qs = new URLSearchParams();
    Object.entries(params).forEach(([k, v]) => {
      if (v !== undefined && v !== '' && v !== 'all') {
        qs.set(k, String(v));
      }
    });
    const token = getToken();
    const res = await fetch(`/api/stats/export.csv?${qs.toString()}`, {
      headers: token ? { Authorization: `Bearer ${token}` } : {},
      credentials: 'include',
    });
    if (!res.ok) throw new Error('Gagal mengunduh CSV');
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `wifi-monitor-${new Date().toISOString().slice(0, 10)}.csv`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  },
};
