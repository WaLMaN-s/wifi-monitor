use crate::{
    db::rules,
    error::{AppError, AppResult},
    state::AppState,
};
use axum::{extract::State, Json};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};
use tokio::{process::Command, time::timeout};

const SETTING_WIFI_CUSTOM_SSID: &str = "wifi_custom_ssid";
const SETTING_LAST_SPEEDTEST: &str = "last_speedtest_json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiInfo {
    pub connected: bool,
    pub is_wireless: bool,
    pub interface: String,
    pub ssid: String,
    pub detected_ssid: Option<String>,
    pub custom_ssid: Option<String>,
    pub bssid: Option<String>,
    pub frequency_ghz: Option<f64>,
    pub band: Option<String>,
    pub link_speed_mbps: Option<f64>,
    pub signal_dbm: Option<i32>,
    pub signal_percent: Option<u8>,
    pub signal_label: String,
    pub signal_bars: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrafficStats {
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub rx_total_bytes: u64,
    pub tx_total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyInfo {
    pub gateway_ip: Option<String>,
    pub gateway_ms: Option<f64>,
    pub internet_target: String,
    pub internet_ms: Option<f64>,
    pub internet_online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsPerfInfo {
    pub adguard_ok: bool,
    pub avg_processing_ms: Option<f64>,
    pub queries_24h: u64,
    pub blocked_24h: u64,
    pub blocked_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpInfo {
    pub lan_ip: Option<String>,
    pub tailscale_ip: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerHealthInfo {
    pub cpu_percent: Option<f64>,
    pub load_1m: Option<f64>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_percent: f64,
    pub temp_celsius: Option<f64>,
    pub uptime_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedtestResult {
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: Option<f64>,
    pub provider: String,
    pub tested_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicIpResponse {
    pub ip: String,
    pub org: Option<String>,
    pub city: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkStatusResponse {
    pub wifi: WifiInfo,
    pub traffic: TrafficStats,
    pub latency: LatencyInfo,
    pub dns_perf: DnsPerfInfo,
    pub ip_info: IpInfo,
    pub server: ServerHealthInfo,
    pub last_speedtest: Option<SpeedtestResult>,
    pub collected_at: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateWifiNameRequest {
    pub custom_ssid: String,
}

pub async fn status(State(state): State<AppState>) -> AppResult<Json<NetworkStatusResponse>> {
    let custom_ssid = rules::get_setting(&state.db, SETTING_WIFI_CUSTOM_SSID)
        .await?
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let last_speedtest = rules::get_setting(&state.db, SETTING_LAST_SPEEDTEST)
        .await?
        .and_then(|raw| serde_json::from_str::<SpeedtestResult>(&raw).ok());

    let (default_iface, gateway_ip) = read_default_route()
        .unwrap_or_else(|| (detect_primary_interface().unwrap_or_else(|| "eth0".to_string()), None));

    let wifi_fut = collect_wifi_info(&default_iface, custom_ssid);
    let gw_ping_fut = async {
        match gateway_ip.as_deref() {
            Some(gw) => ping_host(gw, 1, 1).await,
            None => None,
        }
    };
    let inet_ping_fut = ping_host("1.1.1.1", 1, 2);
    let adguard_stats_fut = state.adguard.get_stats();
    let lan_ip_fut = get_iface_ipv4(&default_iface);
    let tailscale_ip_fut = get_iface_ipv4("tailscale0");

    let (wifi, gateway_ms, internet_ms, adguard_stats_res, lan_ip, tailscale_ip) = tokio::join!(
        wifi_fut,
        gw_ping_fut,
        inet_ping_fut,
        adguard_stats_fut,
        lan_ip_fut,
        tailscale_ip_fut
    );

    let (rx_total, tx_total) = read_iface_counters(&default_iface).unwrap_or((0, 0));
    let (rx_rate, tx_rate, cpu_percent) = {
        let mut sampler = state.net_sampler.lock().await;
        let now = Instant::now();

        let (rx_bps, tx_bps) = match sampler.last_traffic.as_ref() {
            Some((prev_at, prev_iface, prev_rx, prev_tx))
                if prev_iface == &default_iface && now.duration_since(*prev_at).as_secs_f64() >= 0.2 =>
            {
                let dt = now.duration_since(*prev_at).as_secs_f64();
                let drx = rx_total.saturating_sub(*prev_rx) as f64;
                let dtx = tx_total.saturating_sub(*prev_tx) as f64;
                (round1(drx / dt), round1(dtx / dt))
            }
            _ => (0.0, 0.0),
        };
        sampler.last_traffic = Some((now, default_iface.clone(), rx_total, tx_total));

        let cpu_pct = read_cpu_jiffies().map(|(total, idle)| {
            let pct = match sampler.last_cpu {
                Some((prev_total, prev_idle)) if total > prev_total => {
                    let dt = (total - prev_total) as f64;
                    let di = idle.saturating_sub(prev_idle) as f64;
                    let used = ((dt - di).max(0.0) / dt) * 100.0;
                    round1(used.clamp(0.0, 100.0))
                }
                _ => {
                    let busy = total.saturating_sub(idle) as f64;
                    if total > 0 {
                        round1(((busy / total as f64) * 100.0).clamp(0.0, 100.0))
                    } else {
                        0.0
                    }
                }
            };
            sampler.last_cpu = Some((total, idle));
            pct
        });

        (rx_bps, tx_bps, cpu_pct)
    };

    let dns_perf = match adguard_stats_res {
        Ok(stats) => {
            let blocked_pct = if stats.num_dns_queries > 0 {
                round1((stats.num_blocked_filtering as f64 / stats.num_dns_queries as f64) * 100.0)
            } else {
                0.0
            };
            DnsPerfInfo {
                adguard_ok: true,
                avg_processing_ms: Some(round1(stats.avg_processing_time * 1000.0)),
                queries_24h: stats.num_dns_queries,
                blocked_24h: stats.num_blocked_filtering,
                blocked_percent: blocked_pct,
            }
        }
        Err(_) => DnsPerfInfo {
            adguard_ok: false,
            avg_processing_ms: None,
            queries_24h: 0,
            blocked_24h: 0,
            blocked_percent: 0.0,
        },
    };

    let (ram_used_mb, ram_total_mb, ram_percent) = read_memory_info().unwrap_or((0, 0, 0.0));
    let server = ServerHealthInfo {
        cpu_percent,
        load_1m: read_load_1m(),
        ram_used_mb,
        ram_total_mb,
        ram_percent,
        temp_celsius: read_temperature_celsius(),
        uptime_seconds: read_uptime_seconds().unwrap_or(0),
    };

    Ok(Json(NetworkStatusResponse {
        wifi,
        traffic: TrafficStats {
            rx_bytes_per_sec: rx_rate,
            tx_bytes_per_sec: tx_rate,
            rx_total_bytes: rx_total,
            tx_total_bytes: tx_total,
        },
        latency: LatencyInfo {
            gateway_ip,
            gateway_ms,
            internet_target: "1.1.1.1".to_string(),
            internet_ms,
            internet_online: internet_ms.is_some(),
        },
        dns_perf,
        ip_info: IpInfo {
            lan_ip,
            tailscale_ip,
        },
        server,
        last_speedtest,
        collected_at: Utc::now().to_rfc3339(),
    }))
}

pub async fn run_speedtest(State(state): State<AppState>) -> AppResult<Json<SpeedtestResult>> {
    let _guard = state.speedtest_lock.try_lock().map_err(|_| {
        AppError::BadRequest(
            "Tes kecepatan sedang berjalan, tunggu beberapa detik hingga selesai".to_string(),
        )
    })?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("wifi-monitor-speedtest/1.0")
        .build()
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Gagal membuat HTTP client: {}", e)))?;

    // 1. Ping test (ICMP 1.1.1.1, fallback HTTP RTT to Cloudflare)
    let ping_ms = match ping_host("1.1.1.1", 3, 2).await {
        Some(ms) => Some(ms),
        None => {
            let t0 = Instant::now();
            match client
                .get("https://speed.cloudflare.com/__down?bytes=0")
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    Some(round1(t0.elapsed().as_secs_f64() * 1000.0))
                }
                _ => None,
            }
        }
    };

    // 2. Download test (up to 10 MB or 8 seconds, whichever comes first)
    let dl_start = Instant::now();
    let mut dl_resp = client
        .get("https://speed.cloudflare.com/__down?bytes=10000000")
        .send()
        .await
        .map_err(|e| {
            AppError::BadRequest(format!("Gagal terhubung ke server speedtest download: {}", e))
        })?;

    if !dl_resp.status().is_success() {
        return Err(AppError::BadRequest(format!(
            "Server speedtest download mengembalikan HTTP {}",
            dl_resp.status()
        )));
    }

    let mut dl_bytes: usize = 0;
    let dl_deadline = Duration::from_secs(8);
    while dl_start.elapsed() < dl_deadline {
        let remaining = dl_deadline.saturating_sub(dl_start.elapsed());
        match timeout(remaining, dl_resp.chunk()).await {
            Ok(Ok(Some(chunk))) => {
                dl_bytes += chunk.len();
            }
            Ok(Ok(None)) => break,
            Ok(Err(e)) => {
                if dl_bytes == 0 {
                    return Err(AppError::BadRequest(format!(
                        "Gagal membaca data download speedtest: {}",
                        e
                    )));
                }
                break;
            }
            Err(_) => break,
        }
    }
    let dl_secs = dl_start.elapsed().as_secs_f64().max(0.05);
    let download_mbps = round2((dl_bytes as f64 * 8.0) / (dl_secs * 1_000_000.0));

    // 3. Upload test (2 MB payload to Cloudflare)
    let upload_size = 2 * 1024 * 1024;
    let payload = vec![0x55u8; upload_size];
    let ul_start = Instant::now();
    let ul_resp = client
        .post("https://speed.cloudflare.com/__up")
        .header("Content-Type", "application/octet-stream")
        .body(payload)
        .send()
        .await
        .map_err(|e| {
            AppError::BadRequest(format!("Gagal menjalankan speedtest upload: {}", e))
        })?;

    if !ul_resp.status().is_success() {
        return Err(AppError::BadRequest(format!(
            "Server speedtest upload mengembalikan HTTP {}",
            ul_resp.status()
        )));
    }
    let _ = ul_resp.bytes().await;
    let ul_secs = ul_start.elapsed().as_secs_f64().max(0.05);
    let upload_mbps = round2((upload_size as f64 * 8.0) / (ul_secs * 1_000_000.0));

    let result = SpeedtestResult {
        download_mbps,
        upload_mbps,
        ping_ms,
        provider: "Cloudflare".to_string(),
        tested_at: Utc::now().to_rfc3339(),
    };

    if let Ok(json_str) = serde_json::to_string(&result) {
        let _ = rules::set_setting(&state.db, SETTING_LAST_SPEEDTEST, &json_str).await;
    }

    Ok(Json(result))
}

pub async fn public_ip(State(_state): State<AppState>) -> AppResult<Json<PublicIpResponse>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .user_agent("wifi-monitor/1.0")
        .build()
        .map_err(|e| AppError::Internal(anyhow::anyhow!(e)))?;

    #[derive(Deserialize)]
    struct IpInfoRaw {
        ip: Option<String>,
        org: Option<String>,
        city: Option<String>,
        region: Option<String>,
        country: Option<String>,
    }

    if let Ok(resp) = client.get("https://ipinfo.io/json").send().await {
        if resp.status().is_success() {
            if let Ok(parsed) = resp.json::<IpInfoRaw>().await {
                if let Some(ip) = parsed.ip.filter(|s| !s.trim().is_empty()) {
                    return Ok(Json(PublicIpResponse {
                        ip,
                        org: parsed.org,
                        city: parsed.city,
                        region: parsed.region,
                        country: parsed.country,
                    }));
                }
            }
        }
    }

    #[derive(Deserialize)]
    struct IpifyRaw {
        ip: String,
    }
    let resp = client
        .get("https://api.ipify.org?format=json")
        .send()
        .await
        .map_err(|e| AppError::BadRequest(format!("Gagal mengambil IP publik: {}", e)))?;

    let parsed: IpifyRaw = resp
        .json()
        .await
        .map_err(|e| AppError::BadRequest(format!("Respon IP publik tidak valid: {}", e)))?;

    Ok(Json(PublicIpResponse {
        ip: parsed.ip,
        org: None,
        city: None,
        region: None,
        country: None,
    }))
}

pub async fn update_wifi_name(
    State(state): State<AppState>,
    Json(body): Json<UpdateWifiNameRequest>,
) -> AppResult<Json<serde_json::Value>> {
    let trimmed = body.custom_ssid.trim();
    if trimmed.len() > 64 {
        return Err(AppError::BadRequest(
            "Nama WiFi maksimal 64 karakter".to_string(),
        ));
    }
    rules::set_setting(&state.db, SETTING_WIFI_CUSTOM_SSID, trimmed).await?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "custom_ssid": if trimmed.is_empty() { None } else { Some(trimmed) }
    })))
}

#[derive(Debug, Default, PartialEq)]
struct ParsedIwconfig {
    ssid: Option<String>,
    bssid: Option<String>,
    frequency_ghz: Option<f64>,
    link_speed_mbps: Option<f64>,
    signal_dbm: Option<i32>,
    signal_percent: Option<u8>,
}

async fn collect_wifi_info(iface: &str, custom_ssid: Option<String>) -> WifiInfo {
    let wireless_sysfs = Path::new("/sys/class/net").join(iface).join("wireless").exists();
    let operstate = fs::read_to_string(Path::new("/sys/class/net").join(iface).join("operstate"))
        .unwrap_or_default()
        .trim()
        .to_string();

    let iw_out = run_cmd_capture("iwconfig", &[iface], 2).await;
    let mut parsed = iw_out
        .as_deref()
        .map(parse_iwconfig_output)
        .unwrap_or_default();

    let is_wireless = wireless_sysfs
        || parsed.ssid.is_some()
        || parsed.signal_dbm.is_some()
        || parsed.frequency_ghz.is_some();

    // Fallback signal stats from /proc/net/wireless if iwconfig wasn't installed or missed fields
    if is_wireless && (parsed.signal_percent.is_none() || parsed.signal_dbm.is_none()) {
        if let Some((pct, dbm)) = read_proc_wireless(iface) {
            if parsed.signal_percent.is_none() {
                parsed.signal_percent = Some(pct);
            }
            if parsed.signal_dbm.is_none() {
                parsed.signal_dbm = Some(dbm);
            }
        }
    }

    // Fallback link speed for wired Ethernet from /sys/class/net/<iface>/speed
    if !is_wireless && parsed.link_speed_mbps.is_none() {
        if let Ok(speed_str) =
            fs::read_to_string(Path::new("/sys/class/net").join(iface).join("speed"))
        {
            if let Ok(mbps) = speed_str.trim().parse::<f64>() {
                if mbps > 0.0 {
                    parsed.link_speed_mbps = Some(mbps);
                }
            }
        }
    }

    let connected = operstate == "up" || parsed.ssid.is_some();
    let detected_ssid = parsed.ssid.clone();

    let effective_ssid = custom_ssid
        .clone()
        .or_else(|| detected_ssid.clone())
        .unwrap_or_else(|| {
            if !connected {
                "WiFi Terputus".to_string()
            } else if is_wireless {
                format!("WiFi ({})", iface)
            } else {
                format!("Jaringan LAN ({})", iface)
            }
        });

    let band = parsed.frequency_ghz.map(freq_to_band);
    let (signal_bars, signal_label) =
        compute_signal_status(connected, is_wireless, parsed.signal_percent, parsed.signal_dbm);

    WifiInfo {
        connected,
        is_wireless,
        interface: iface.to_string(),
        ssid: effective_ssid,
        detected_ssid,
        custom_ssid,
        bssid: parsed.bssid,
        frequency_ghz: parsed.frequency_ghz,
        band,
        link_speed_mbps: parsed.link_speed_mbps,
        signal_dbm: parsed.signal_dbm,
        signal_percent: parsed.signal_percent,
        signal_label,
        signal_bars,
    }
}

fn parse_iwconfig_output(output: &str) -> ParsedIwconfig {
    let mut info = ParsedIwconfig::default();

    // ESSID:"OpungToba"
    if let Some(pos) = output.find("ESSID:\"") {
        let rest = &output[pos + 7..];
        if let Some(end) = rest.find('"') {
            let ssid = rest[..end].trim();
            if !ssid.is_empty() {
                info.ssid = Some(ssid.to_string());
            }
        }
    }

    // Access Point: 28:FF:3E:48:68:80
    if let Some(pos) = output.find("Access Point:") {
        let rest = output[pos + 13..].trim_start();
        if let Some(token) = rest.split_whitespace().next() {
            if token.contains(':') && token.len() == 17 {
                info.bssid = Some(token.to_uppercase());
            }
        }
    }

    // Frequency:2.437 GHz
    if let Some(pos) = output.find("Frequency:") {
        let rest = output[pos + 10..].trim_start();
        if let Some(num_str) = rest.split_whitespace().next() {
            if let Ok(val) = num_str.parse::<f64>() {
                info.frequency_ghz = Some(val);
            }
        }
    }

    // Bit Rate=135 Mb/s or Bit Rate:866.7 Mb/s
    if let Some(pos) = output.find("Bit Rate") {
        let rest = &output[pos + 8..];
        let rest = rest.trim_start_matches(['=', ':', ' ']);
        let mut parts = rest.split_whitespace();
        if let Some(num_str) = parts.next() {
            if let Ok(val) = num_str.parse::<f64>() {
                let unit = parts.next().unwrap_or("Mb/s").to_lowercase();
                let mbps = if unit.starts_with("gb") {
                    val * 1000.0
                } else if unit.starts_with("kb") {
                    val / 1000.0
                } else {
                    val
                };
                info.link_speed_mbps = Some(round1(mbps));
            }
        }
    }

    // Link Quality=52/70
    if let Some(pos) = output.find("Link Quality") {
        let rest = output[pos + 12..].trim_start_matches(['=', ':', ' ']);
        if let Some(frac) = rest.split_whitespace().next() {
            if let Some((num_s, den_s)) = frac.split_once('/') {
                if let (Ok(num), Ok(den)) = (num_s.parse::<f64>(), den_s.parse::<f64>()) {
                    if den > 0.0 {
                        let pct = ((num / den) * 100.0).round().clamp(0.0, 100.0) as u8;
                        info.signal_percent = Some(pct);
                    }
                }
            }
        }
    }

    // Signal level=-58 dBm
    if let Some(pos) = output.find("Signal level") {
        let rest = output[pos + 12..].trim_start_matches(['=', ':', ' ']);
        if let Some(num_s) = rest.split_whitespace().next() {
            if let Ok(dbm) = num_s.parse::<i32>() {
                info.signal_dbm = Some(dbm);
                if info.signal_percent.is_none() {
                    info.signal_percent = Some(dbm_to_percent(dbm));
                }
            }
        }
    }

    info
}

fn dbm_to_percent(dbm: i32) -> u8 {
    // Standard linear mapping: -90 dBm = 0%, -30 dBm = 100%
    let clamped = dbm.clamp(-90, -30);
    (((clamped + 90) as f64 / 60.0) * 100.0).round() as u8
}

fn freq_to_band(ghz: f64) -> String {
    if ghz >= 5.9 {
        "6 GHz".to_string()
    } else if ghz >= 4.5 {
        "5 GHz".to_string()
    } else {
        "2.4 GHz".to_string()
    }
}

fn compute_signal_status(
    connected: bool,
    is_wireless: bool,
    percent: Option<u8>,
    dbm: Option<i32>,
) -> (u8, String) {
    if !connected {
        return (0, "Terputus".to_string());
    }
    if !is_wireless {
        return (4, "Kabel LAN".to_string());
    }
    let pct = percent.or_else(|| dbm.map(dbm_to_percent)).unwrap_or(0);
    match pct {
        75..=100 => (4, "Sangat Kuat".to_string()),
        50..=74 => (3, "Baik".to_string()),
        25..=49 => (2, "Cukup".to_string()),
        1..=24 => (1, "Lemah".to_string()),
        _ => (0, "Terputus".to_string()),
    }
}

fn read_proc_wireless(iface: &str) -> Option<(u8, i32)> {
    let raw = fs::read_to_string("/proc/net/wireless").ok()?;
    parse_proc_wireless(&raw, iface)
}

fn parse_proc_wireless(raw: &str, iface: &str) -> Option<(u8, i32)> {
    for line in raw.lines().skip(2) {
        let (name_part, stats_part) = line.split_once(':')?;
        if name_part.trim() != iface {
            continue;
        }
        let cols: Vec<&str> = stats_part.split_whitespace().collect();
        if cols.len() >= 3 {
            let link_q = cols[1].trim_end_matches('.').parse::<f64>().ok()?;
            let level = cols[2].trim_end_matches('.').parse::<f64>().ok()? as i32;
            let pct = ((link_q / 70.0) * 100.0).round().clamp(0.0, 100.0) as u8;
            return Some((pct, level));
        }
    }
    None
}

fn read_default_route() -> Option<(String, Option<String>)> {
    let raw = fs::read_to_string("/proc/net/route").ok()?;
    parse_default_route(&raw)
}

fn parse_default_route(raw: &str) -> Option<(String, Option<String>)> {
    for line in raw.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 3 && cols[1] == "00000000" {
            let iface = cols[0].to_string();
            let gw = parse_hex_ipv4(cols[2]);
            return Some((iface, gw));
        }
    }
    None
}

fn parse_hex_ipv4(hex: &str) -> Option<String> {
    if hex.len() != 8 {
        return None;
    }
    let val = u32::from_str_radix(hex, 16).ok()?;
    if val == 0 {
        return None;
    }
    let bytes = val.to_le_bytes();
    Some(format!(
        "{}.{}.{}.{}",
        bytes[0], bytes[1], bytes[2], bytes[3]
    ))
}

fn detect_primary_interface() -> Option<String> {
    let entries = fs::read_dir("/sys/class/net").ok()?;
    let mut fallback = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "lo"
            || name.starts_with("docker")
            || name.starts_with("br-")
            || name.starts_with("veth")
            || name.starts_with("tailscale")
        {
            continue;
        }
        if entry.path().join("wireless").exists() {
            return Some(name);
        }
        if fallback.is_none() {
            fallback = Some(name);
        }
    }
    fallback
}

fn read_iface_counters(iface: &str) -> Option<(u64, u64)> {
    let raw = fs::read_to_string("/proc/net/dev").ok()?;
    parse_proc_net_dev(&raw, iface)
}

fn parse_proc_net_dev(raw: &str, iface: &str) -> Option<(u64, u64)> {
    for line in raw.lines().skip(2) {
        if let Some((name, rest)) = line.split_once(':') {
            if name.trim() == iface {
                let cols: Vec<&str> = rest.split_whitespace().collect();
                if cols.len() >= 9 {
                    let rx = cols[0].parse::<u64>().ok()?;
                    let tx = cols[8].parse::<u64>().ok()?;
                    return Some((rx, tx));
                }
            }
        }
    }
    None
}

async fn get_iface_ipv4(iface: &str) -> Option<String> {
    let out = run_cmd_capture("ip", &["-4", "-o", "addr", "show", "dev", iface], 2).await?;
    parse_ip_addr_ipv4(&out)
}

fn parse_ip_addr_ipv4(output: &str) -> Option<String> {
    for line in output.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        for (i, col) in cols.iter().enumerate() {
            if *col == "inet" {
                if let Some(cidr) = cols.get(i + 1) {
                    return Some(cidr.split('/').next().unwrap_or(cidr).to_string());
                }
            }
        }
    }
    None
}

async fn ping_host(host: &str, count: u8, wait_secs: u8) -> Option<f64> {
    let count_s = count.to_string();
    let wait_s = wait_secs.to_string();
    let out = run_cmd_capture(
        "ping",
        &["-c", &count_s, "-W", &wait_s, "-n", host],
        u64::from(wait_secs) + u64::from(count) + 2,
    )
    .await?;
    parse_ping_ms(&out)
}

fn parse_ping_ms(output: &str) -> Option<f64> {
    // Prefer summary avg: rtt min/avg/max/mdev = 10.1/12.4/15.0/1.2 ms
    for line in output.lines() {
        if let Some(pos) = line.find("= ") {
            if line.contains("min/avg/max") {
                let parts: Vec<&str> = line[pos + 2..].split('/').collect();
                if parts.len() >= 2 {
                    if let Ok(avg) = parts[1].trim().parse::<f64>() {
                        return Some(round1(avg));
                    }
                }
            }
        }
    }
    // Single reply fallback: time=14.2 ms
    for line in output.lines() {
        if let Some(pos) = line.find("time=") {
            let rest = &line[pos + 5..];
            if let Some(val_s) = rest.split_whitespace().next() {
                if let Ok(val) = val_s.parse::<f64>() {
                    return Some(round1(val));
                }
            }
        }
    }
    None
}

async fn run_cmd_capture(program: &str, args: &[&str], timeout_secs: u64) -> Option<String> {
    let fut = Command::new(program).args(args).output();
    let out = timeout(Duration::from_secs(timeout_secs), fut).await.ok()?.ok()?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if !stdout.trim().is_empty() {
        Some(stdout)
    } else {
        None
    }
}

fn read_cpu_jiffies() -> Option<(u64, u64)> {
    let raw = fs::read_to_string("/proc/stat").ok()?;
    let first = raw.lines().next()?;
    let mut parts = first.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let nums: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
    if nums.len() < 4 {
        return None;
    }
    let total: u64 = nums.iter().sum();
    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    Some((total, idle))
}

fn read_load_1m() -> Option<f64> {
    let raw = fs::read_to_string("/proc/loadavg").ok()?;
    raw.split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .map(round2)
}

fn read_memory_info() -> Option<(u64, u64, f64)> {
    let raw = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kb: Option<u64> = None;
    let mut avail_kb: Option<u64> = None;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok());
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok());
        }
    }
    let total = total_kb?;
    let avail = avail_kb.unwrap_or(0).min(total);
    let used = total.saturating_sub(avail);
    let total_mb = total / 1024;
    let used_mb = used / 1024;
    let pct = if total > 0 {
        round1((used as f64 / total as f64) * 100.0)
    } else {
        0.0
    };
    Some((used_mb, total_mb, pct))
}

fn read_temperature_celsius() -> Option<f64> {
    let thermal_dir = Path::new("/sys/class/thermal");
    let entries = fs::read_dir(thermal_dir).ok()?;
    let mut fallback: Option<f64> = None;

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        let temp_raw = fs::read_to_string(path.join("temp")).ok();
        let temp_c = temp_raw
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map(|milli| if milli > 1000.0 { milli / 1000.0 } else { milli })
            .filter(|t| *t > 5.0 && *t < 130.0);

        if let Some(c) = temp_c {
            let zone_type = fs::read_to_string(path.join("type"))
                .unwrap_or_default()
                .to_lowercase();
            if zone_type.contains("pkg") || zone_type.contains("cpu") || zone_type.contains("soc") {
                return Some(round1(c));
            }
            if fallback.is_none() {
                fallback = Some(round1(c));
            }
        }
    }
    fallback
}

fn read_uptime_seconds() -> Option<u64> {
    let raw = fs::read_to_string("/proc/uptime").ok()?;
    raw.split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .map(|s| s.max(0.0) as u64)
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_iwconfig_and_signal() {
        let sample = r#"wlp2s0    IEEE 802.11  ESSID:"OpungToba"
          Mode:Managed  Frequency:2.437 GHz  Access Point: 28:FF:3E:48:68:80
          Bit Rate=135 Mb/s   Tx-Power=20 dBm
          Link Quality=52/70  Signal level=-58 dBm"#;

        let parsed = parse_iwconfig_output(sample);
        assert_eq!(parsed.ssid.as_deref(), Some("OpungToba"));
        assert_eq!(parsed.bssid.as_deref(), Some("28:FF:3E:48:68:80"));
        assert_eq!(parsed.frequency_ghz, Some(2.437));
        assert_eq!(parsed.link_speed_mbps, Some(135.0));
        assert_eq!(parsed.signal_percent, Some(74));
        assert_eq!(parsed.signal_dbm, Some(-58));
        assert_eq!(freq_to_band(2.437), "2.4 GHz");
        assert_eq!(freq_to_band(5.18), "5 GHz");

        let (bars, label) = compute_signal_status(true, true, parsed.signal_percent, parsed.signal_dbm);
        assert_eq!(bars, 3);
        assert_eq!(label, "Baik");
    }

    #[test]
    fn test_parse_proc_route_dev_and_ping() {
        let route = "Iface\tDestination\tGateway\tFlags\nwlp2s0\t00000000\t0101A8C0\t0003\n";
        let (iface, gw) = parse_default_route(route).expect("default route");
        assert_eq!(iface, "wlp2s0");
        assert_eq!(gw.as_deref(), Some("192.168.1.1"));

        let dev = "Inter-| Receive | Transmit\n face |bytes\nwlp2s0: 5220924505 8622197 0 0 0 0 0 0 1735047375 6583004 0 0 0 0 0 0\n";
        let (rx, tx) = parse_proc_net_dev(dev, "wlp2s0").expect("net dev");
        assert_eq!(rx, 5220924505);
        assert_eq!(tx, 1735047375);

        let ip_out = "3: wlp2s0    inet 192.168.1.15/24 brd 192.168.1.255 scope global wlp2s0\n";
        assert_eq!(parse_ip_addr_ipv4(ip_out).as_deref(), Some("192.168.1.15"));

        let ping_summary = "rtt min/avg/max/mdev = 10.123/12.456/15.000/1.200 ms\n";
        assert_eq!(parse_ping_ms(ping_summary), Some(12.5));

        let ping_single = "64 bytes from 192.168.1.1: icmp_seq=1 ttl=64 time=2.34 ms\n";
        assert_eq!(parse_ping_ms(ping_single), Some(2.3));
    }
}
