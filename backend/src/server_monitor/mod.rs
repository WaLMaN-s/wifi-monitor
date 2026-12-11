use crate::{alerts, db::models::AlertWithDevice, state::AppState};
use chrono::Utc;
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    net::{Ipv4Addr, Ipv6Addr},
    path::Path,
    time::{Duration, Instant},
};
use tokio::{net::TcpStream, process::Command, sync::mpsc};

const MAX_HISTORY_POINTS: usize = 60; // 5 menit dengan interval 5 detik
const RAM_ALERT_THRESHOLD: f64 = 85.0;
const DISK_ALERT_THRESHOLD: f64 = 90.0;
const TEMP_ALERT_THRESHOLD: f64 = 80.0;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MetricPoint {
    pub timestamp: String,
    pub cpu_percent: f64,
    pub ram_percent: f64,
    pub ram_used_mb: f64,
    pub rx_kbps: f64,
    pub tx_kbps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BatteryInfo {
    pub present: bool,
    pub percent: Option<u8>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiskInfo {
    pub mount: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub avail_bytes: u64,
    pub used_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DockerContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: Vec<String>,
    pub cpu_percent: Option<f64>,
    pub mem_used_bytes: Option<u64>,
    pub mem_limit_bytes: Option<u64>,
    pub mem_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DockerOverview {
    pub available: bool,
    pub error: Option<String>,
    pub total: usize,
    pub running: usize,
    pub stopped: usize,
    pub containers: Vec<DockerContainerInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HostServiceInfo {
    pub id: String,
    pub name: String,
    pub category: String, // "database" | "web" | "network" | "runtime"
    pub running: bool,
    pub port: Option<u16>,
    pub latency_ms: Option<f64>,
    pub process_count: usize,
    pub mem_bytes: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub command: String,
    pub cpu_percent: f64,
    pub mem_bytes: u64,
    pub mem_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ListeningPortInfo {
    pub proto: String,     // "tcp" | "tcp6" | "udp" | "udp6"
    pub bind_addr: String, // "0.0.0.0" | "127.0.0.1" | "::" | etc.
    pub port: u16,
    pub scope: String, // "public" | "local" | "interface"
    pub pid: Option<u32>,
    pub process: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ServerMetricsSnapshot {
    pub updated_at: String,
    pub hostname: String,
    pub cpu_model: String,
    pub cpu_cores: usize,
    pub uptime_secs: u64,
    pub load_avg: [f64; 3],
    pub cpu_percent: f64,
    pub cpu_temp_c: Option<f64>,
    pub ram_total_bytes: u64,
    pub ram_used_bytes: u64,
    pub ram_avail_bytes: u64,
    pub ram_percent: f64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub disk: DiskInfo,
    pub battery: BatteryInfo,
    pub net_interface: String,
    pub net_rx_kbps: f64,
    pub net_tx_kbps: f64,
    pub net_rx_total_bytes: u64,
    pub net_tx_total_bytes: u64,
    pub history: Vec<MetricPoint>,
    pub services: Vec<HostServiceInfo>,
    pub top_processes: Vec<ProcessInfo>,
    pub listening_ports: Vec<ListeningPortInfo>,
    pub docker: DockerOverview,
}

#[derive(Debug, Clone, Copy, Default)]
struct CpuTimes {
    idle: u64,
    total: u64,
}

#[derive(Debug, Clone, Copy, Default)]
struct NetCounters {
    rx_bytes: u64,
    tx_bytes: u64,
}

#[derive(Debug, Clone)]
struct RawProcEntry {
    pid: u32,
    comm: String,
    cmdline: String,
    cpu_ticks: u64,
    rss_bytes: u64,
}

struct ServiceDef {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    proc_patterns: &'static [&'static str],
    ports: &'static [u16],
    critical: bool,
}

const MONITORED_SERVICES: &[ServiceDef] = &[
    ServiceDef {
        id: "mariadb",
        name: "MariaDB / MySQL",
        category: "database",
        proc_patterns: &["mariadbd", "mysqld"],
        ports: &[3306],
        critical: true,
    },
    ServiceDef {
        id: "postgresql",
        name: "PostgreSQL",
        category: "database",
        proc_patterns: &["postgres"],
        ports: &[5432],
        critical: true,
    },
    ServiceDef {
        id: "redis",
        name: "Redis",
        category: "database",
        proc_patterns: &["redis-server"],
        ports: &[6379, 6380],
        critical: false,
    },
    ServiceDef {
        id: "nginx",
        name: "Nginx",
        category: "web",
        proc_patterns: &["nginx"],
        ports: &[8081, 8084, 443, 80],
        critical: true,
    },
    ServiceDef {
        id: "apache2",
        name: "Apache2",
        category: "web",
        proc_patterns: &["apache2", "httpd"],
        ports: &[80],
        critical: true,
    },
    ServiceDef {
        id: "php-fpm",
        name: "PHP-FPM",
        category: "web",
        proc_patterns: &["php-fpm"],
        ports: &[],
        critical: false,
    },
    ServiceDef {
        id: "nextjs",
        name: "Next.js Server",
        category: "web",
        proc_patterns: &["next-server"],
        ports: &[3000],
        critical: false,
    },
    ServiceDef {
        id: "adguard",
        name: "AdGuard DNS",
        category: "network",
        proc_patterns: &["AdGuardHome"],
        ports: &[3053],
        critical: true,
    },
    ServiceDef {
        id: "cloudflared",
        name: "Cloudflare Tunnel",
        category: "network",
        proc_patterns: &["cloudflared"],
        ports: &[20241],
        critical: true,
    },
    ServiceDef {
        id: "tailscale",
        name: "Tailscale VPN",
        category: "network",
        proc_patterns: &["tailscaled"],
        ports: &[],
        critical: true,
    },
    ServiceDef {
        id: "ssh",
        name: "OpenSSH",
        category: "network",
        proc_patterns: &["sshd"],
        ports: &[22],
        critical: true,
    },
    ServiceDef {
        id: "ftp",
        name: "FTP (vsftpd)",
        category: "network",
        proc_patterns: &["vsftpd"],
        ports: &[21],
        critical: false,
    },
    ServiceDef {
        id: "docker",
        name: "Docker Engine",
        category: "runtime",
        proc_patterns: &["dockerd"],
        ports: &[],
        critical: true,
    },
];

pub fn spawn_server_monitor(state: AppState, tg_tx: mpsc::Sender<AlertWithDevice>) {
    tokio::spawn(async move {
        let hostname = read_hostname();
        let (cpu_model, cpu_cores) = read_cpu_info();
        let mut prev_cpu = read_cpu_times();
        let mut prev_proc_ticks: HashMap<u32, u64> = HashMap::new();
        let mut prev_net: Option<(String, NetCounters)> = read_primary_net_counters();
        let mut history: VecDeque<MetricPoint> = VecDeque::with_capacity(MAX_HISTORY_POINTS);
        let mut last_docker = DockerOverview::default();
        let mut last_ports: Vec<ListeningPortInfo> = Vec::new();
        let mut ever_seen_running: HashSet<String> = HashSet::new();
        let mut service_down_streak: HashMap<String, u8> = HashMap::new();
        let mut ram_high_streak: u8 = 0;
        let mut temp_high_streak: u8 = 0;
        let mut tick: u64 = 0;

        loop {
            let sleep_secs = if tick == 0 { 1 } else { 5 };
            tokio::time::sleep(Duration::from_secs(sleep_secs)).await;

            let cur_cpu = read_cpu_times();
            let total_cpu_delta = cur_cpu.total.saturating_sub(prev_cpu.total);
            let cpu_percent = compute_cpu_percent(prev_cpu, cur_cpu);
            prev_cpu = cur_cpu;

            let (ram_total, ram_avail, swap_total, swap_free) = read_meminfo();
            let ram_used = ram_total.saturating_sub(ram_avail);
            let ram_percent = if ram_total > 0 {
                (ram_used as f64 / ram_total as f64) * 100.0
            } else {
                0.0
            };
            let swap_used = swap_total.saturating_sub(swap_free);

            let uptime_secs = read_uptime_secs();
            let load_avg = read_load_avg();
            let cpu_temp_c = read_cpu_temp();
            let battery = read_battery_info();
            let disk = read_disk_info(&state.config.data_dir).await;

            let cur_net = read_primary_net_counters();
            let (net_iface, rx_kbps, tx_kbps, rx_total, tx_total) =
                match (&prev_net, &cur_net) {
                    (Some((p_if, p_cnt)), Some((c_if, c_cnt))) if p_if == c_if => {
                        let dt = sleep_secs as f64;
                        let drx = c_cnt.rx_bytes.saturating_sub(p_cnt.rx_bytes) as f64;
                        let dtx = c_cnt.tx_bytes.saturating_sub(p_cnt.tx_bytes) as f64;
                        (
                            c_if.clone(),
                            round1(drx / 1024.0 / dt),
                            round1(dtx / 1024.0 / dt),
                            c_cnt.rx_bytes,
                            c_cnt.tx_bytes,
                        )
                    }
                    (_, Some((c_if, c_cnt))) => {
                        (c_if.clone(), 0.0, 0.0, c_cnt.rx_bytes, c_cnt.tx_bytes)
                    }
                    _ => (String::new(), 0.0, 0.0, 0, 0),
                };
            prev_net = cur_net;

            // Scan semua proses host dari /proc (butuh pid: host di Docker Compose)
            let raw_procs = scan_proc_entries();
            let top_processes = compute_top_processes(
                &raw_procs,
                &mut prev_proc_ticks,
                total_cpu_delta,
                cpu_cores,
                ram_total,
            );

            // Deteksi status layanan penting + latensi TCP lokal
            let services = collect_host_services(&raw_procs).await;

            // Refresh Docker & daftar Listening Ports tiap 10 detik (tick genap)
            if tick % 2 == 0 {
                last_docker = collect_docker_overview().await;
                last_ports = collect_listening_ports(&raw_procs);
            }

            // Evaluasi alert kesehatan server (setelah tick pertama agar stabil)
            if tick >= 1 {
                if ram_percent >= RAM_ALERT_THRESHOLD {
                    ram_high_streak = ram_high_streak.saturating_add(1);
                    if ram_high_streak >= 2 {
                        alerts::emit_server_health_alert(
                            &state,
                            &tg_tx,
                            "server_ram_high",
                            &format!(
                                "Penggunaan RAM server {} tinggi: {:.1}% ({:.2} / {:.2} GB).",
                                hostname,
                                ram_percent,
                                ram_used as f64 / 1024.0_f64.powi(3),
                                ram_total as f64 / 1024.0_f64.powi(3),
                            ),
                        )
                        .await;
                    }
                } else {
                    ram_high_streak = 0;
                }

                if disk.used_percent >= DISK_ALERT_THRESHOLD {
                    alerts::emit_server_health_alert(
                        &state,
                        &tg_tx,
                        "server_disk_high",
                        &format!(
                            "Penyimpanan disk server {} hampir penuh: {:.1}% (sisa {:.1} GB).",
                            hostname,
                            disk.used_percent,
                            disk.avail_bytes as f64 / 1024.0_f64.powi(3),
                        ),
                    )
                    .await;
                }

                if let Some(temp) = cpu_temp_c {
                    if temp >= TEMP_ALERT_THRESHOLD {
                        temp_high_streak = temp_high_streak.saturating_add(1);
                        if temp_high_streak >= 2 {
                            alerts::emit_server_health_alert(
                                &state,
                                &tg_tx,
                                "server_temp_high",
                                &format!(
                                    "Suhu CPU server {} tinggi: {:.1}°C. Periksa ventilasi/kipas laptop.",
                                    hostname, temp
                                ),
                            )
                            .await;
                        }
                    } else {
                        temp_high_streak = 0;
                    }
                }

                for svc in &services {
                    let is_crit = MONITORED_SERVICES
                        .iter()
                        .find(|d| d.id == svc.id)
                        .map(|d| d.critical)
                        .unwrap_or(false);
                    if svc.running {
                        ever_seen_running.insert(svc.id.clone());
                        service_down_streak.insert(svc.id.clone(), 0);
                    } else if is_crit && ever_seen_running.contains(&svc.id) {
                        let streak = service_down_streak
                            .entry(svc.id.clone())
                            .and_modify(|c| *c = c.saturating_add(1))
                            .or_insert(1);
                        if *streak >= 2 {
                            alerts::emit_server_health_alert(
                                &state,
                                &tg_tx,
                                &format!("service_down_{}", svc.id),
                                &format!(
                                    "Layanan server {} ({}) terdeteksi berhenti di {}.",
                                    svc.name, svc.id, hostname
                                ),
                            )
                            .await;
                        }
                    }
                }
            }

            let now_iso = Utc::now().to_rfc3339();
            if history.len() >= MAX_HISTORY_POINTS {
                history.pop_front();
            }
            history.push_back(MetricPoint {
                timestamp: now_iso.clone(),
                cpu_percent: round1(cpu_percent),
                ram_percent: round1(ram_percent),
                ram_used_mb: round1(ram_used as f64 / (1024.0 * 1024.0)),
                rx_kbps,
                tx_kbps,
            });

            let snap = ServerMetricsSnapshot {
                updated_at: now_iso,
                hostname: hostname.clone(),
                cpu_model: cpu_model.clone(),
                cpu_cores,
                uptime_secs,
                load_avg,
                cpu_percent: round1(cpu_percent),
                cpu_temp_c: cpu_temp_c.map(round1),
                ram_total_bytes: ram_total,
                ram_used_bytes: ram_used,
                ram_avail_bytes: ram_avail,
                ram_percent: round1(ram_percent),
                swap_total_bytes: swap_total,
                swap_used_bytes: swap_used,
                disk,
                battery,
                net_interface: net_iface,
                net_rx_kbps: rx_kbps,
                net_tx_kbps: tx_kbps,
                net_rx_total_bytes: rx_total,
                net_tx_total_bytes: tx_total,
                history: history.iter().cloned().collect(),
                services,
                top_processes,
                listening_ports: last_ports.clone(),
                docker: last_docker.clone(),
            };

            {
                let mut guard = state.server_metrics.write().await;
                *guard = snap;
            }

            tick = tick.wrapping_add(1);
        }
    });
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn read_hostname() -> String {
    fs::read_to_string("/proc/sys/kernel/hostname")
        .or_else(|_| fs::read_to_string("/etc/hostname"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "linux-server".to_string())
}

fn read_cpu_info() -> (String, usize) {
    let raw = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let mut model = String::new();
    let mut cores = 0usize;
    for line in raw.lines() {
        if line.starts_with("processor") {
            cores += 1;
        } else if model.is_empty()
            && (line.starts_with("model name") || line.starts_with("Model"))
        {
            if let Some((_, val)) = line.split_once(':') {
                model = val.trim().to_string();
            }
        }
    }
    if model.is_empty() {
        model = std::env::consts::ARCH.to_string();
    }
    if cores == 0 {
        cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
    }
    (model, cores)
}

fn read_cpu_times() -> CpuTimes {
    let Ok(raw) = fs::read_to_string("/proc/stat") else {
        return CpuTimes::default();
    };
    let Some(first) = raw.lines().next() else {
        return CpuTimes::default();
    };
    parse_proc_stat_cpu(first)
}

fn parse_proc_stat_cpu(line: &str) -> CpuTimes {
    let vals: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if vals.len() < 4 {
        return CpuTimes::default();
    }
    let idle = vals[3].saturating_add(*vals.get(4).unwrap_or(&0));
    let total: u64 = vals.iter().copied().sum();
    CpuTimes { idle, total }
}

fn compute_cpu_percent(prev: CpuTimes, cur: CpuTimes) -> f64 {
    let total_delta = cur.total.saturating_sub(prev.total);
    if total_delta == 0 {
        return 0.0;
    }
    let idle_delta = cur.idle.saturating_sub(prev.idle);
    let busy = total_delta.saturating_sub(idle_delta);
    ((busy as f64 / total_delta as f64) * 100.0).clamp(0.0, 100.0)
}

fn read_meminfo() -> (u64, u64, u64, u64) {
    let raw = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    parse_meminfo(&raw)
}

fn parse_meminfo(raw: &str) -> (u64, u64, u64, u64) {
    let mut mem_total = 0u64;
    let mut mem_avail = 0u64;
    let mut mem_free = 0u64;
    let mut swap_total = 0u64;
    let mut swap_free = 0u64;

    for line in raw.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let Some(val_kb) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        let bytes = val_kb.saturating_mul(1024);
        match key {
            "MemTotal:" => mem_total = bytes,
            "MemAvailable:" => mem_avail = bytes,
            "MemFree:" => mem_free = bytes,
            "SwapTotal:" => swap_total = bytes,
            "SwapFree:" => swap_free = bytes,
            _ => {}
        }
    }
    if mem_avail == 0 {
        mem_avail = mem_free;
    }
    (mem_total, mem_avail, swap_total, swap_free)
}

fn read_uptime_secs() -> u64 {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().map(str::to_string))
        .and_then(|v| v.parse::<f64>().ok())
        .map(|f| f.max(0.0) as u64)
        .unwrap_or(0)
}

fn read_load_avg() -> [f64; 3] {
    let Ok(raw) = fs::read_to_string("/proc/loadavg") else {
        return [0.0, 0.0, 0.0];
    };
    let nums: Vec<f64> = raw
        .split_whitespace()
        .take(3)
        .filter_map(|v| v.parse::<f64>().ok())
        .collect();
    [
        nums.first().copied().unwrap_or(0.0),
        nums.get(1).copied().unwrap_or(0.0),
        nums.get(2).copied().unwrap_or(0.0),
    ]
}

fn read_cpu_temp() -> Option<f64> {
    let entries = fs::read_dir("/sys/class/thermal").ok()?;
    let mut fallback: Option<f64> = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        let path = entry.path();
        let ztype = fs::read_to_string(path.join("type"))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let temp_milli = fs::read_to_string(path.join("temp"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok());
        if let Some(m) = temp_milli {
            let c = if m > 1000.0 { m / 1000.0 } else { m };
            if c > 0.0 && c < 130.0 {
                if ztype.contains("cpu")
                    || ztype.contains("x86_pkg")
                    || ztype.contains("k10temp")
                    || ztype.contains("soc")
                {
                    return Some(c);
                }
                if fallback.is_none() {
                    fallback = Some(c);
                }
            }
        }
    }
    fallback
}

fn read_battery_info() -> BatteryInfo {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return BatteryInfo::default();
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let path = entry.path();
        let percent = fs::read_to_string(path.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<u8>().ok());
        let status = fs::read_to_string(path.join("status"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if percent.is_some() || status.is_some() {
            return BatteryInfo {
                present: true,
                percent,
                status,
            };
        }
    }
    BatteryInfo::default()
}

fn read_primary_net_counters() -> Option<(String, NetCounters)> {
    let raw = fs::read_to_string("/proc/net/dev").ok()?;
    let mut best: Option<(String, NetCounters, u64)> = None;
    for line in raw.lines().skip(2) {
        let Some((iface_raw, rest)) = line.split_once(':') else {
            continue;
        };
        let iface = iface_raw.trim();
        if iface == "lo"
            || iface.starts_with("docker")
            || iface.starts_with("br-")
            || iface.starts_with("veth")
            || iface.starts_with("tailscale")
        {
            continue;
        }
        let cols: Vec<u64> = rest
            .split_whitespace()
            .filter_map(|v| v.parse::<u64>().ok())
            .collect();
        if cols.len() < 9 {
            continue;
        }
        let rx = cols[0];
        let tx = cols[8];
        let score = rx.saturating_add(tx);
        if best.as_ref().map(|b| score > b.2).unwrap_or(true) {
            best = Some((
                iface.to_string(),
                NetCounters {
                    rx_bytes: rx,
                    tx_bytes: tx,
                },
                score,
            ));
        }
    }
    best.map(|(iface, cnt, _)| (iface, cnt))
}

async fn read_disk_info(data_dir: &Path) -> DiskInfo {
    let target = if data_dir.exists() {
        data_dir.to_string_lossy().to_string()
    } else {
        "/".to_string()
    };
    let output = Command::new("df")
        .args(["-B1", "-P", &target])
        .output()
        .await;
    let Ok(out) = output else {
        return DiskInfo::default();
    };
    if !out.status.success() {
        return DiskInfo::default();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(line) = text.lines().nth(1) else {
        return DiskInfo::default();
    };
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 6 {
        return DiskInfo::default();
    }
    let total = cols[1].parse::<u64>().unwrap_or(0);
    let used = cols[2].parse::<u64>().unwrap_or(0);
    let avail = cols[3].parse::<u64>().unwrap_or(0);
    let pct = if total > 0 {
        round1((used as f64 / total as f64) * 100.0)
    } else {
        0.0
    };
    DiskInfo {
        mount: cols[5].to_string(),
        total_bytes: total,
        used_bytes: used,
        avail_bytes: avail,
        used_percent: pct,
    }
}

fn scan_proc_entries() -> Vec<RawProcEntry> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(pid_str) = fname.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let pdir = entry.path();
        let Ok(stat_raw) = fs::read_to_string(pdir.join("stat")) else {
            continue;
        };
        let Some((comm, cpu_ticks)) = parse_proc_pid_stat(&stat_raw) else {
            continue;
        };
        let rss_bytes = fs::read_to_string(pdir.join("status"))
            .ok()
            .and_then(|s| parse_proc_status_rss(&s))
            .unwrap_or(0);
        let cmdline = fs::read(pdir.join("cmdline"))
            .ok()
            .map(|bytes| {
                let s: String = bytes
                    .split(|&b| b == 0)
                    .filter(|p| !p.is_empty())
                    .map(|p| String::from_utf8_lossy(p).into_owned())
                    .collect::<Vec<_>>()
                    .join(" ");
                if s.chars().count() > 90 {
                    let mut cut: String = s.chars().take(89).collect();
                    cut.push('…');
                    cut
                } else {
                    s
                }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| comm.clone());

        out.push(RawProcEntry {
            pid,
            comm,
            cmdline,
            cpu_ticks,
            rss_bytes,
        });
    }
    out
}

fn parse_proc_pid_stat(raw: &str) -> Option<(String, u64)> {
    let start = raw.find('(')?;
    let end = raw.rfind(')')?;
    if end <= start {
        return None;
    }
    let comm = raw[start + 1..end].to_string();
    let rest = raw.get(end + 2..)?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // fields[0] = state (field 3), utime = field 14 (idx 11), stime = field 15 (idx 12)
    let utime = fields.get(11)?.parse::<u64>().ok()?;
    let stime = fields.get(12)?.parse::<u64>().ok()?;
    Some((comm, utime.saturating_add(stime)))
}

fn parse_proc_status_rss(raw: &str) -> Option<u64> {
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb = rest.split_whitespace().next()?.parse::<u64>().ok()?;
            return Some(kb.saturating_mul(1024));
        }
    }
    None
}

fn compute_top_processes(
    procs: &[RawProcEntry],
    prev_ticks: &mut HashMap<u32, u64>,
    total_cpu_delta: u64,
    cpu_cores: usize,
    ram_total: u64,
) -> Vec<ProcessInfo> {
    let mut next_ticks = HashMap::with_capacity(procs.len());
    let mut items: Vec<ProcessInfo> = Vec::with_capacity(procs.len());

    for p in procs {
        next_ticks.insert(p.pid, p.cpu_ticks);
        let cpu_pct = if total_cpu_delta > 0 {
            if let Some(&prev) = prev_ticks.get(&p.pid) {
                let dp = p.cpu_ticks.saturating_sub(prev);
                round1(
                    ((dp as f64 / total_cpu_delta as f64) * (cpu_cores.max(1) as f64) * 100.0)
                        .clamp(0.0, (cpu_cores.max(1) as f64) * 100.0),
                )
            } else {
                0.0
            }
        } else {
            0.0
        };
        let mem_pct = if ram_total > 0 {
            round1((p.rss_bytes as f64 / ram_total as f64) * 100.0)
        } else {
            0.0
        };
        if p.rss_bytes > 0 || cpu_pct > 0.0 {
            items.push(ProcessInfo {
                pid: p.pid,
                name: p.comm.clone(),
                command: p.cmdline.clone(),
                cpu_percent: cpu_pct,
                mem_bytes: p.rss_bytes,
                mem_percent: mem_pct,
            });
        }
    }

    *prev_ticks = next_ticks;
    items.sort_by(|a, b| {
        b.mem_bytes
            .cmp(&a.mem_bytes)
            .then_with(|| b.cpu_percent.total_cmp(&a.cpu_percent))
    });
    items.truncate(15);
    items
}

async fn probe_local_tcp(port: u16) -> Option<f64> {
    let start = Instant::now();
    let addr = format!("127.0.0.1:{}", port);
    match tokio::time::timeout(Duration::from_millis(300), TcpStream::connect(&addr)).await {
        Ok(Ok(_)) => Some((start.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0),
        _ => None,
    }
}

async fn collect_host_services(procs: &[RawProcEntry]) -> Vec<HostServiceInfo> {
    let futures = MONITORED_SERVICES.iter().map(|def| async move {
        let mut proc_count = 0usize;
        let mut mem_bytes = 0u64;
        for p in procs {
            let comm_low = p.comm.to_ascii_lowercase();
            let cmd_low = p.cmdline.to_ascii_lowercase();
            let matched = def.proc_patterns.iter().any(|pat| {
                let pl = pat.to_ascii_lowercase();
                comm_low.contains(&pl) || cmd_low.starts_with(&pl)
            });
            if matched {
                proc_count += 1;
                mem_bytes = mem_bytes.saturating_add(p.rss_bytes);
            }
        }

        let mut active_port: Option<u16> = None;
        let mut latency_ms: Option<f64> = None;
        for &port in def.ports {
            if let Some(lat) = probe_local_tcp(port).await {
                active_port = Some(port);
                latency_ms = Some(lat);
                break;
            }
        }

        let running = proc_count > 0 || active_port.is_some();
        let port = active_port.or_else(|| def.ports.first().copied());
        let detail = if running {
            match (active_port, latency_ms, proc_count) {
                (Some(p), Some(ms), c) if c > 0 => format!("Port {} • {:.1} ms • {} proses", p, ms, c),
                (Some(p), Some(ms), _) => format!("Port {} • {:.1} ms", p, ms),
                (_, _, c) => format!("{} proses aktif", c),
            }
        } else {
            "Tidak berjalan".to_string()
        };

        HostServiceInfo {
            id: def.id.to_string(),
            name: def.name.to_string(),
            category: def.category.to_string(),
            running,
            port,
            latency_ms,
            process_count: proc_count,
            mem_bytes,
            detail,
        }
    });

    join_all(futures).await
}

fn build_inode_to_proc_map(procs: &[RawProcEntry]) -> HashMap<u64, (u32, String)> {
    let mut map = HashMap::new();
    for p in procs {
        let fd_dir = format!("/proc/{}/fd", p.pid);
        let Ok(entries) = fs::read_dir(&fd_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(target) = fs::read_link(entry.path()) else {
                continue;
            };
            let target_str = target.to_string_lossy();
            if let Some(inner) = target_str
                .strip_prefix("socket:[")
                .and_then(|s| s.strip_suffix(']'))
            {
                if let Ok(inode) = inner.parse::<u64>() {
                    map.entry(inode).or_insert_with(|| (p.pid, p.comm.clone()));
                }
            }
        }
    }
    map
}

fn collect_listening_ports(procs: &[RawProcEntry]) -> Vec<ListeningPortInfo> {
    let inode_map = build_inode_to_proc_map(procs);
    let mut seen: HashSet<(String, String, u16)> = HashSet::new();
    let mut results: Vec<ListeningPortInfo> = Vec::new();

    let sources: &[(&str, &str, &str, bool)] = &[
        ("/proc/net/tcp", "tcp", "0A", false),
        ("/proc/net/tcp6", "tcp6", "0A", true),
        ("/proc/net/udp", "udp", "07", false),
        ("/proc/net/udp6", "udp6", "07", true),
    ];

    for &(path, proto, expected_state, is_v6) in sources {
        let Ok(raw) = fs::read_to_string(path) else {
            continue;
        };
        for line in raw.lines().skip(1) {
            let Some((bind_addr, port, inode)) =
                parse_proc_net_line(line, expected_state, is_v6)
            else {
                continue;
            };
            if port == 0 {
                continue;
            }
            // Lewati port UDP ephemeral tinggi yang bukan layanan tetap (kecuali ada nama proses dikenal)
            let proc_info = inode_map.get(&inode);
            if proto.starts_with("udp") && port >= 32768 && proc_info.is_none() {
                continue;
            }
            if !seen.insert((proto.to_string(), bind_addr.clone(), port)) {
                continue;
            }
            let scope = classify_bind_scope(&bind_addr).to_string();
            let (pid, process) = proc_info
                .map(|(p, name)| (Some(*p), name.clone()))
                .unwrap_or((None, "-".to_string()));
            results.push(ListeningPortInfo {
                proto: proto.to_string(),
                bind_addr,
                port,
                scope,
                pid,
                process,
            });
        }
    }

    results.sort_by(|a, b| a.port.cmp(&b.port).then_with(|| a.proto.cmp(&b.proto)));
    results
}

fn parse_proc_net_line(line: &str, expected_state: &str, is_v6: bool) -> Option<(String, u16, u64)> {
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 10 {
        return None;
    }
    if cols[3] != expected_state {
        return None;
    }
    let (ip_hex, port_hex) = cols[1].split_once(':')?;
    let port = u16::from_str_radix(port_hex, 16).ok()?;
    let inode = cols[9].parse::<u64>().ok()?;
    let addr = if is_v6 {
        parse_proc_ipv6_hex(ip_hex)?
    } else {
        parse_proc_ipv4_hex(ip_hex)?
    };
    Some((addr, port, inode))
}

fn parse_proc_ipv4_hex(hex: &str) -> Option<String> {
    if hex.len() != 8 {
        return None;
    }
    let raw = u32::from_str_radix(hex, 16).ok()?;
    let ip = Ipv4Addr::from(raw.to_le_bytes());
    Some(ip.to_string())
}

fn parse_proc_ipv6_hex(hex: &str) -> Option<String> {
    if hex.len() != 32 {
        return None;
    }
    let mut octets = [0u8; 16];
    for word_idx in 0..4 {
        let slice = &hex[word_idx * 8..(word_idx + 1) * 8];
        let w = u32::from_str_radix(slice, 16).ok()?;
        let bytes = w.to_le_bytes();
        octets[word_idx * 4..word_idx * 4 + 4].copy_from_slice(&bytes);
    }
    let ip = Ipv6Addr::from(octets);
    if let Some(v4) = ip.to_ipv4_mapped() {
        return Some(v4.to_string());
    }
    Some(ip.to_string())
}

fn classify_bind_scope(addr: &str) -> &'static str {
    if addr == "0.0.0.0" || addr == "::" {
        "public"
    } else if addr == "127.0.0.1" || addr == "::1" || addr.starts_with("127.") {
        "local"
    } else {
        "interface"
    }
}

#[derive(Debug, Deserialize)]
struct RawDockerContainer {
    #[serde(rename = "Id", default)]
    id: String,
    #[serde(rename = "Names", default)]
    names: Vec<String>,
    #[serde(rename = "Image", default)]
    image: String,
    #[serde(rename = "State", default)]
    state: String,
    #[serde(rename = "Status", default)]
    status: String,
    #[serde(rename = "Ports", default)]
    ports: Vec<RawDockerPort>,
}

#[derive(Debug, Deserialize)]
struct RawDockerPort {
    #[serde(rename = "PrivatePort", default)]
    private_port: u16,
    #[serde(rename = "PublicPort")]
    public_port: Option<u16>,
    #[serde(rename = "Type", default)]
    port_type: String,
}

#[derive(Debug, Deserialize, Default)]
struct RawDockerStats {
    #[serde(default)]
    cpu_stats: RawCpuStats,
    #[serde(default)]
    precpu_stats: RawCpuStats,
    #[serde(default)]
    memory_stats: RawMemStats,
}

#[derive(Debug, Deserialize, Default)]
struct RawCpuStats {
    #[serde(default)]
    cpu_usage: RawCpuUsage,
    #[serde(default)]
    system_cpu_usage: u64,
    #[serde(default)]
    online_cpus: u64,
}

#[derive(Debug, Deserialize, Default)]
struct RawCpuUsage {
    #[serde(default)]
    total_usage: u64,
    #[serde(default)]
    percpu_usage: Vec<u64>,
}

#[derive(Debug, Deserialize, Default)]
struct RawMemStats {
    #[serde(default)]
    usage: u64,
    #[serde(default)]
    limit: u64,
    #[serde(default)]
    stats: HashMap<String, serde_json::Value>,
}

async fn docker_get_json(path: &str, timeout_secs: u64) -> anyhow::Result<String> {
    let url = format!("http://localhost{}", path);
    let out = Command::new("curl")
        .args([
            "--unix-socket",
            "/var/run/docker.sock",
            "--max-time",
            &timeout_secs.to_string(),
            "-fsS",
            &url,
        ])
        .output()
        .await?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("Docker API gagal: {}", stderr.trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

async fn fetch_container_stats(id: String) -> (String, Option<(f64, u64, u64, f64)>) {
    let path = format!("/containers/{}/stats?stream=false", id);
    let Ok(raw) = docker_get_json(&path, 4).await else {
        return (id, None);
    };
    let Ok(st) = serde_json::from_str::<RawDockerStats>(&raw) else {
        return (id, None);
    };

    let cpu_delta = st
        .cpu_stats
        .cpu_usage
        .total_usage
        .saturating_sub(st.precpu_stats.cpu_usage.total_usage);
    let sys_delta = st
        .cpu_stats
        .system_cpu_usage
        .saturating_sub(st.precpu_stats.system_cpu_usage);
    let cpus = if st.cpu_stats.online_cpus > 0 {
        st.cpu_stats.online_cpus as f64
    } else if !st.cpu_stats.cpu_usage.percpu_usage.is_empty() {
        st.cpu_stats.cpu_usage.percpu_usage.len() as f64
    } else {
        1.0
    };
    let cpu_pct = if sys_delta > 0 {
        round1(((cpu_delta as f64 / sys_delta as f64) * cpus * 100.0).clamp(0.0, cpus * 100.0))
    } else {
        0.0
    };

    let cache = st
        .memory_stats
        .stats
        .get("inactive_file")
        .or_else(|| st.memory_stats.stats.get("cache"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let mem_used = st.memory_stats.usage.saturating_sub(cache);
    let mem_limit = st.memory_stats.limit;
    let mem_pct = if mem_limit > 0 {
        round1((mem_used as f64 / mem_limit as f64) * 100.0)
    } else {
        0.0
    };

    (id, Some((cpu_pct, mem_used, mem_limit, mem_pct)))
}

async fn collect_docker_overview() -> DockerOverview {
    if !Path::new("/var/run/docker.sock").exists() {
        return DockerOverview {
            available: false,
            error: Some("Socket /var/run/docker.sock tidak terpasang pada container".to_string()),
            ..Default::default()
        };
    }

    let raw = match docker_get_json("/containers/json?all=1", 4).await {
        Ok(r) => r,
        Err(e) => {
            return DockerOverview {
                available: false,
                error: Some(e.to_string()),
                ..Default::default()
            };
        }
    };

    let parsed: Vec<RawDockerContainer> = match serde_json::from_str(&raw) {
        Ok(list) => list,
        Err(e) => {
            return DockerOverview {
                available: false,
                error: Some(format!("Gagal membaca respon Docker: {}", e)),
                ..Default::default()
            };
        }
    };

    let running_ids: Vec<String> = parsed
        .iter()
        .filter(|c| c.state == "running")
        .take(20)
        .map(|c| c.id.clone())
        .collect();

    let stats_list = join_all(running_ids.into_iter().map(fetch_container_stats)).await;
    let stats_map: HashMap<String, (f64, u64, u64, f64)> = stats_list
        .into_iter()
        .filter_map(|(id, st)| st.map(|v| (id, v)))
        .collect();

    let mut running = 0usize;
    let mut stopped = 0usize;
    let mut containers: Vec<DockerContainerInfo> = parsed
        .into_iter()
        .map(|c| {
            if c.state == "running" {
                running += 1;
            } else {
                stopped += 1;
            }
            let name = c
                .names
                .first()
                .map(|n| n.trim_start_matches('/').to_string())
                .unwrap_or_else(|| c.id.chars().take(12).collect());
            let mut ports: Vec<String> = Vec::new();
            for p in c.ports {
                let label = if let Some(pub_p) = p.public_port {
                    format!("{}:{}/{}", pub_p, p.private_port, p.port_type)
                } else {
                    format!("{}/{}", p.private_port, p.port_type)
                };
                if !ports.contains(&label) {
                    ports.push(label);
                }
            }
            let st = stats_map.get(&c.id).copied();
            DockerContainerInfo {
                id: c.id.chars().take(12).collect(),
                name,
                image: c.image,
                state: c.state,
                status: c.status,
                ports,
                cpu_percent: st.map(|v| v.0),
                mem_used_bytes: st.map(|v| v.1),
                mem_limit_bytes: st.map(|v| v.2),
                mem_percent: st.map(|v| v.3),
            }
        })
        .collect();

    containers.sort_by(|a, b| {
        let a_run = a.state == "running";
        let b_run = b.state == "running";
        b_run.cmp(&a_run).then_with(|| a.name.cmp(&b.name))
    });

    DockerOverview {
        available: true,
        error: None,
        total: containers.len(),
        running,
        stopped,
        containers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_proc_stat_and_cpu_percent() {
        let t1 = parse_proc_stat_cpu("cpu  100 0 100 800 0 0 0 0");
        let t2 = parse_proc_stat_cpu("cpu  150 0 150 900 0 0 0 0");
        let pct = compute_cpu_percent(t1, t2);
        assert!((pct - 50.0).abs() < 0.01);
    }

    #[test]
    fn test_parse_meminfo() {
        let sample = "MemTotal:       4000000 kB\nMemFree:         500000 kB\nMemAvailable:   1500000 kB\nSwapTotal:      2000000 kB\nSwapFree:       1800000 kB\n";
        let (mt, ma, st, sf) = parse_meminfo(sample);
        assert_eq!(mt, 4000000 * 1024);
        assert_eq!(ma, 1500000 * 1024);
        assert_eq!(st, 2000000 * 1024);
        assert_eq!(sf, 1800000 * 1024);
    }

    #[test]
    fn test_parse_proc_net_and_pid_stat() {
        // 0100007F:0CEA => 127.0.0.1:3306, state 0A (LISTEN), inode 12345
        let line = "   0: 0100007F:0CEA 00000000:0000 0A 00000000:00000000 00:00000000 00000000   100        0 12345 1 00000000 100 0 0 10 0";
        let parsed = parse_proc_net_line(line, "0A", false).unwrap();
        assert_eq!(parsed.0, "127.0.0.1");
        assert_eq!(parsed.1, 3306);
        assert_eq!(parsed.2, 12345);
        assert_eq!(classify_bind_scope(&parsed.0), "local");
        assert_eq!(classify_bind_scope("0.0.0.0"), "public");
        assert_eq!(classify_bind_scope("::"), "public");

        let pstat = "1234 (mariadbd) S 1 1234 1234 0 -1 4194560 100 0 0 0 42 58 0 0 20 0 1 0 100 0 0";
        let (comm, ticks) = parse_proc_pid_stat(pstat).unwrap();
        assert_eq!(comm, "mariadbd");
        assert_eq!(ticks, 100);
    }
}
