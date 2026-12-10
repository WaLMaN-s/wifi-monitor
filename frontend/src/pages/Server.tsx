import React, { useCallback, useEffect, useState } from 'react';
import {
  Activity,
  BatteryCharging,
  Box,
  Cpu,
  HardDrive,
  MemoryStick,
  RefreshCw,
  Search,
  Server as ServerIcon,
  Thermometer,
  Wifi,
} from 'lucide-react';
import {
  ServerMetricPoint,
  ServerMetricsSnapshot,
  api,
  formatTime,
} from '../lib/api';

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  const idx = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
  const val = bytes / Math.pow(1024, idx);
  return `${val >= 100 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}

function formatUptime(secs: number): string {
  if (!secs || secs <= 0) return '-';
  const days = Math.floor(secs / 86400);
  const hours = Math.floor((secs % 86400) / 3600);
  const mins = Math.floor((secs % 3600) / 60);
  const parts: string[] = [];
  if (days > 0) parts.push(`${days}h`);
  if (hours > 0) parts.push(`${hours}j`);
  parts.push(`${mins}m`);
  return parts.join(' ');
}

function formatRate(kbps: number): string {
  if (kbps >= 1024) {
    return `${(kbps / 1024).toFixed(2)} MB/s`;
  }
  return `${kbps.toFixed(1)} KB/s`;
}

function barColorClass(pct: number, normalClass: string): string {
  if (pct >= 85) return 'bg-[#cf222e]';
  if (pct >= 70) return 'bg-[#bf8700]';
  return normalClass;
}

interface LiveAreaChartProps {
  title: string;
  subtitle: string;
  data: ServerMetricPoint[];
  accessor: (p: ServerMetricPoint) => number;
  strokeColor: string;
  fillId: string;
  formatTooltip: (p: ServerMetricPoint) => string;
}

const LiveAreaChart: React.FC<LiveAreaChartProps> = ({
  title,
  subtitle,
  data,
  accessor,
  strokeColor,
  fillId,
  formatTooltip,
}) => {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);
  const width = 560;
  const height = 160;
  const padLeft = 34;
  const padRight = 10;
  const padTop = 12;
  const padBottom = 22;
  const innerW = width - padLeft - padRight;
  const innerH = height - padTop - padBottom;

  const points = data.map((p, idx) => {
    const val = Math.min(100, Math.max(0, accessor(p)));
    const x =
      data.length <= 1
        ? padLeft + innerW
        : padLeft + (idx / (data.length - 1)) * innerW;
    const y = padTop + innerH - (val / 100) * innerH;
    return { x, y, val, point: p };
  });

  const linePath = points
    .map((pt, i) => `${i === 0 ? 'M' : 'L'} ${pt.x.toFixed(1)} ${pt.y.toFixed(1)}`)
    .join(' ');

  const areaPath =
    points.length > 0
      ? `${linePath} L ${points[points.length - 1].x.toFixed(1)} ${(padTop + innerH).toFixed(1)} L ${points[0].x.toFixed(1)} ${(padTop + innerH).toFixed(1)} Z`
      : '';

  const activePoint =
    hoverIdx !== null && points[hoverIdx]
      ? points[hoverIdx]
      : points[points.length - 1] ?? null;

  return (
    <div className="rounded-lg border border-[#d0d7de] bg-white p-4">
      <div className="mb-3 flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <h3 className="text-sm font-semibold text-[#1f2328]">{title}</h3>
          <p className="text-[11px] text-[#59636e]">{subtitle}</p>
        </div>
        {activePoint && (
          <span className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2 py-0.5 font-mono text-xs text-[#1f2328]">
            {formatTooltip(activePoint.point)}
          </span>
        )}
      </div>

      {points.length === 0 ? (
        <div className="flex h-40 items-center justify-center text-xs text-[#59636e]">
          Mengumpulkan sampel metrik...
        </div>
      ) : (
        <svg
          viewBox={`0 0 ${width} ${height}`}
          className="h-40 w-full select-none overflow-visible"
          onMouseLeave={() => setHoverIdx(null)}
        >
          <defs>
            <linearGradient id={fillId} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={strokeColor} stopOpacity="0.30" />
              <stop offset="100%" stopColor={strokeColor} stopOpacity="0.02" />
            </linearGradient>
          </defs>

          {[0, 25, 50, 75, 100].map((tick) => {
            const y = padTop + innerH - (tick / 100) * innerH;
            return (
              <g key={tick}>
                <line
                  x1={padLeft}
                  y1={y}
                  x2={width - padRight}
                  y2={y}
                  stroke="currentColor"
                  className="text-[#d0d7de] dark:text-[#30363d]"
                  strokeWidth="1"
                  strokeDasharray={tick === 0 ? undefined : '3 3'}
                />
                <text
                  x={padLeft - 6}
                  y={y + 3}
                  textAnchor="end"
                  fontSize="9"
                  fill="currentColor"
                  className="text-[#59636e]"
                >
                  {tick}%
                </text>
              </g>
            );
          })}

          {areaPath && <path d={areaPath} fill={`url(#${fillId})`} />}
          {linePath && (
            <path
              d={linePath}
              fill="none"
              stroke={strokeColor}
              strokeWidth="2"
              strokeLinejoin="round"
              strokeLinecap="round"
            />
          )}

          {points.map((pt, idx) => (
            <rect
              key={idx}
              x={pt.x - innerW / Math.max(12, points.length * 2)}
              y={padTop}
              width={innerW / Math.max(6, points.length)}
              height={innerH}
              fill="transparent"
              onMouseEnter={() => setHoverIdx(idx)}
            />
          ))}

          {activePoint && (
            <>
              <line
                x1={activePoint.x}
                y1={padTop}
                x2={activePoint.x}
                y2={padTop + innerH}
                stroke={strokeColor}
                strokeOpacity="0.4"
                strokeDasharray="2 2"
              />
              <circle
                cx={activePoint.x}
                cy={activePoint.y}
                r="3.5"
                fill={strokeColor}
                stroke="#ffffff"
                strokeWidth="1.5"
              />
            </>
          )}

          <text
            x={padLeft}
            y={height - 4}
            fontSize="9"
            fill="currentColor"
            className="text-[#59636e]"
          >
            {formatTime(data[0]?.timestamp)}
          </text>
          <text
            x={width - padRight}
            y={height - 4}
            textAnchor="end"
            fontSize="9"
            fill="currentColor"
            className="text-[#59636e]"
          >
            {formatTime(data[data.length - 1]?.timestamp)}
          </text>
        </svg>
      )}
    </div>
  );
};

export const ServerPage: React.FC = () => {
  const [data, setData] = useState<ServerMetricsSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [dockerTab, setDockerTab] = useState<'running' | 'all' | 'stopped'>('running');
  const [search, setSearch] = useState('');

  const load = useCallback(async () => {
    try {
      const res = await api.serverOverview();
      setData(res);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Gagal memuat informasi server');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    load();
    const timer = window.setInterval(load, 5000);
    return () => window.clearInterval(timer);
  }, [load]);

  if (loading && !data) {
    return (
      <div className="py-16 text-center text-sm text-[#59636e]">
        Memuat metrik server &amp; container Docker...
      </div>
    );
  }

  const containers = (data?.docker.containers ?? []).filter((c) => {
    if (dockerTab === 'running' && c.state !== 'running') return false;
    if (dockerTab === 'stopped' && c.state === 'running') return false;
    const q = search.trim().toLowerCase();
    if (q && !c.name.toLowerCase().includes(q) && !c.image.toLowerCase().includes(q)) {
      return false;
    }
    return true;
  });

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-xl font-semibold text-[#1f2328]">Monitor Server</h2>
            {data?.hostname && (
              <span className="inline-flex items-center gap-1 rounded-md border border-[#d0d7de] bg-[#eff1f3] px-2 py-0.5 font-mono text-xs text-[#0969da]">
                <ServerIcon className="h-3 w-3" />
                {data.hostname}
              </span>
            )}
            {data && (
              <span className="rounded-md border border-[#4ac26b66] bg-[#dafbe1] px-2 py-0.5 text-xs font-medium text-[#1a7f37]">
                Uptime {formatUptime(data.uptime_secs)}
              </span>
            )}
          </div>
          <p className="mt-0.5 text-xs text-[#59636e]">
            {data?.cpu_model
              ? `${data.cpu_model} (${data.cpu_cores} core) • Diperbarui tiap 5 detik`
              : 'Status resource server, grafik RAM/CPU, dan container Docker'}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {data?.cpu_temp_c !== null && data?.cpu_temp_c !== undefined && (
            <span className="inline-flex items-center gap-1 rounded-md border border-[#d4a72c66] bg-[#fff8c5] px-2.5 py-1.5 text-xs font-medium text-[#9a6700]">
              <Thermometer className="h-3.5 w-3.5" />
              {data.cpu_temp_c.toFixed(1)}°C
            </span>
          )}
          {data?.battery.present && (
            <span className="inline-flex items-center gap-1 rounded-md border border-[#4ac26b66] bg-[#dafbe1] px-2.5 py-1.5 text-xs font-medium text-[#1a7f37]">
              <BatteryCharging className="h-3.5 w-3.5" />
              {data.battery.percent ?? '-'}% {data.battery.status || ''}
            </span>
          )}
          <button
            onClick={load}
            className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-white px-3 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#f6f8fa]"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Muat Ulang
          </button>
        </div>
      </div>

      {error && (
        <div className="rounded-lg border border-[#ff818266] bg-[#ffebe9] p-4 text-sm text-[#cf222e]">
          {error}
        </div>
      )}

      {data && (
        <>
          {/* Summary Resource Cards */}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
            {/* CPU */}
            <div className="rounded-lg border border-[#d0d7de] bg-white p-4">
              <div className="flex items-center justify-between text-xs text-[#59636e]">
                <span>Penggunaan CPU</span>
                <Cpu className="h-4 w-4 text-[#1a7f37]" />
              </div>
              <p className="mt-2 text-2xl font-bold text-[#1f2328]">
                {data.cpu_percent.toFixed(1)}%
              </p>
              <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[#eff1f3]">
                <div
                  className={`h-full rounded-full transition-all ${barColorClass(data.cpu_percent, 'bg-[#1a7f37]')}`}
                  style={{ width: `${Math.min(100, Math.max(2, data.cpu_percent))}%` }}
                />
              </div>
              <p className="mt-2 text-[11px] text-[#59636e]">
                Load: {data.load_avg.map((v) => v.toFixed(2)).join(' / ')}
              </p>
            </div>

            {/* RAM */}
            <div className="rounded-lg border border-[#d0d7de] bg-white p-4">
              <div className="flex items-center justify-between text-xs text-[#59636e]">
                <span>Penggunaan RAM</span>
                <MemoryStick className="h-4 w-4 text-[#8250df]" />
              </div>
              <p className="mt-2 text-2xl font-bold text-[#1f2328]">
                {data.ram_percent.toFixed(1)}%
              </p>
              <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[#eff1f3]">
                <div
                  className={`h-full rounded-full transition-all ${barColorClass(data.ram_percent, 'bg-[#8250df]')}`}
                  style={{ width: `${Math.min(100, Math.max(2, data.ram_percent))}%` }}
                />
              </div>
              <p className="mt-2 text-[11px] text-[#59636e]">
                {formatBytes(data.ram_used_bytes)} / {formatBytes(data.ram_total_bytes)}
                {data.swap_total_bytes > 0 &&
                  ` • Swap ${formatBytes(data.swap_used_bytes)}`}
              </p>
            </div>

            {/* Disk */}
            <div className="rounded-lg border border-[#d0d7de] bg-white p-4">
              <div className="flex items-center justify-between text-xs text-[#59636e]">
                <span>Penyimpanan Disk</span>
                <HardDrive className="h-4 w-4 text-[#0969da]" />
              </div>
              <p className="mt-2 text-2xl font-bold text-[#1f2328]">
                {data.disk.used_percent.toFixed(1)}%
              </p>
              <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[#eff1f3]">
                <div
                  className={`h-full rounded-full transition-all ${barColorClass(data.disk.used_percent, 'bg-[#0969da]')}`}
                  style={{ width: `${Math.min(100, Math.max(2, data.disk.used_percent))}%` }}
                />
              </div>
              <p className="mt-2 text-[11px] text-[#59636e]">
                {formatBytes(data.disk.used_bytes)} / {formatBytes(data.disk.total_bytes)} • Sisa{' '}
                {formatBytes(data.disk.avail_bytes)}
              </p>
            </div>

            {/* Network */}
            <div className="rounded-lg border border-[#d0d7de] bg-white p-4">
              <div className="flex items-center justify-between text-xs text-[#59636e]">
                <span>Jaringan ({data.net_interface || 'NIC'})</span>
                <Wifi className="h-4 w-4 text-[#0969da]" />
              </div>
              <div className="mt-2 flex flex-wrap items-baseline gap-3">
                <span className="text-base font-bold text-[#1a7f37]">
                  ↓ {formatRate(data.net_rx_kbps)}
                </span>
                <span className="text-base font-bold text-[#0969da]">
                  ↑ {formatRate(data.net_tx_kbps)}
                </span>
              </div>
              <p className="mt-3 text-[11px] text-[#59636e]">
                Total: ↓ {formatBytes(data.net_rx_total_bytes)} • ↑{' '}
                {formatBytes(data.net_tx_total_bytes)}
              </p>
            </div>
          </div>

          {/* Live Charts: RAM & CPU */}
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <LiveAreaChart
              title="Grafik Penggunaan RAM"
              subtitle="Riwayat 5 menit terakhir (interval 5 detik)"
              data={data.history}
              accessor={(p) => p.ram_percent}
              strokeColor="#8250df"
              fillId="ramAreaGrad"
              formatTooltip={(p) =>
                `${p.ram_percent.toFixed(1)}% (${(p.ram_used_mb / 1024).toFixed(2)} GB) • ${formatTime(p.timestamp)}`
              }
            />

            <LiveAreaChart
              title="Grafik Penggunaan CPU"
              subtitle="Riwayat 5 menit terakhir (interval 5 detik)"
              data={data.history}
              accessor={(p) => p.cpu_percent}
              strokeColor="#1a7f37"
              fillId="cpuAreaGrad"
              formatTooltip={(p) =>
                `${p.cpu_percent.toFixed(1)}% • ${formatTime(p.timestamp)}`
              }
            />
          </div>

          {/* Docker Containers */}
          <div className="overflow-hidden rounded-lg border border-[#d0d7de] bg-white">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#d0d7de] px-4 py-3">
              <div className="flex flex-wrap items-center gap-2">
                <Box className="h-4 w-4 text-[#0969da]" />
                <h3 className="text-sm font-semibold text-[#1f2328]">Container Docker</h3>
                {data.docker.available && (
                  <div className="flex items-center gap-1.5 text-[11px]">
                    <span className="rounded-full border border-[#4ac26b66] bg-[#dafbe1] px-2 py-0.5 font-semibold text-[#1a7f37]">
                      {data.docker.running} Aktif
                    </span>
                    <span className="rounded-full border border-[#d0d7de] bg-[#eff1f3] px-2 py-0.5 text-[#59636e]">
                      {data.docker.stopped} Berhenti
                    </span>
                  </div>
                )}
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <div className="relative">
                  <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-[#59636e]" />
                  <input
                    type="text"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Cari container..."
                    className="w-44 rounded-md border border-[#d0d7de] bg-[#f6f8fa] py-1 pl-8 pr-2.5 text-xs text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                  />
                </div>

                <div className="flex gap-1 rounded-md border border-[#d0d7de] bg-[#f6f8fa] p-0.5 text-xs">
                  {(
                    [
                      { id: 'running', label: `Aktif (${data.docker.running})` },
                      { id: 'all', label: `Semua (${data.docker.total})` },
                      { id: 'stopped', label: `Berhenti (${data.docker.stopped})` },
                    ] as const
                  ).map((tab) => (
                    <button
                      key={tab.id}
                      onClick={() => setDockerTab(tab.id)}
                      className={`rounded px-2.5 py-1 transition ${
                        dockerTab === tab.id
                          ? 'bg-white font-semibold text-[#0969da] shadow-xs'
                          : 'text-[#59636e] hover:text-[#1f2328]'
                      }`}
                    >
                      {tab.label}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            {!data.docker.available ? (
              <div className="p-6 text-center text-xs text-[#9a6700]">
                <Activity className="mx-auto mb-2 h-5 w-5 opacity-75" />
                Docker tidak dapat dibaca: {data.docker.error || 'Socket Docker belum terpasang'}
              </div>
            ) : containers.length === 0 ? (
              <div className="p-8 text-center text-sm text-[#59636e]">
                Tidak ada container yang cocok dengan filter ini.
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-left text-sm">
                  <thead className="border-b border-[#d0d7de] bg-[#f6f8fa] text-xs uppercase text-[#59636e]">
                    <tr>
                      <th className="px-4 py-2.5">Container</th>
                      <th className="px-4 py-2.5">Status</th>
                      <th className="px-4 py-2.5">CPU</th>
                      <th className="px-4 py-2.5">RAM</th>
                      <th className="px-4 py-2.5">Port</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[#d0d7de]">
                    {containers.map((c) => {
                      const isRunning = c.state === 'running';
                      return (
                        <tr key={c.id} className="hover:bg-[#f6f8fa]">
                          <td className="px-4 py-2.5">
                            <div className="font-medium text-[#1f2328]">{c.name}</div>
                            <div className="max-w-xs truncate font-mono text-[11px] text-[#59636e]">
                              {c.image} • {c.id}
                            </div>
                          </td>
                          <td className="px-4 py-2.5">
                            <span
                              className={`inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-medium ${
                                isRunning
                                  ? 'border-[#4ac26b66] bg-[#dafbe1] text-[#1a7f37]'
                                  : 'border-[#d0d7de] bg-[#eff1f3] text-[#59636e]'
                              }`}
                            >
                              <span
                                className={`h-1.5 w-1.5 rounded-full ${
                                  isRunning ? 'bg-[#1a7f37]' : 'bg-[#59636e]'
                                }`}
                              />
                              {c.state}
                            </span>
                            <div className="mt-0.5 text-[11px] text-[#59636e]">
                              {c.status}
                            </div>
                          </td>
                          <td className="whitespace-nowrap px-4 py-2.5 font-mono text-xs text-[#1f2328]">
                            {c.cpu_percent !== null ? `${c.cpu_percent.toFixed(1)}%` : '-'}
                          </td>
                          <td className="whitespace-nowrap px-4 py-2.5 font-mono text-xs text-[#1f2328]">
                            {c.mem_used_bytes !== null ? (
                              <div>
                                <span>{formatBytes(c.mem_used_bytes)}</span>
                                {c.mem_percent !== null && (
                                  <span className="ml-1.5 text-[11px] text-[#59636e]">
                                    ({c.mem_percent.toFixed(1)}%)
                                  </span>
                                )}
                              </div>
                            ) : (
                              '-'
                            )}
                          </td>
                          <td className="px-4 py-2.5">
                            {c.ports.length > 0 ? (
                              <div className="flex flex-wrap gap-1">
                                {c.ports.slice(0, 4).map((p) => (
                                  <span
                                    key={p}
                                    className="rounded border border-[#d0d7de] bg-[#eff1f3] px-1.5 py-0.5 font-mono text-[10px] text-[#1f2328]"
                                  >
                                    {p}
                                  </span>
                                ))}
                                {c.ports.length > 4 && (
                                  <span className="text-[10px] text-[#59636e]">
                                    +{c.ports.length - 4}
                                  </span>
                                )}
                              </div>
                            ) : (
                              <span className="text-xs text-[#59636e]">-</span>
                            )}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </>
      )}
    </div>
  );
};
