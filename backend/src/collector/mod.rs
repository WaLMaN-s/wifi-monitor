pub mod oui;

use crate::{
    adguard::QueryLogItem,
    alerts,
    classifier::normalize_domain,
    db::{devices, events, models::{AlertWithDevice, DnsEventWithDevice}, rules},
    state::{AppState, RawDnsQuery, WsMessage},
};
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    net::IpAddr,
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    process::Command,
    sync::{mpsc, Mutex},
    task::JoinSet,
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct NeighEntry {
    ip: String,
    mac: Option<String>,
    state: String,
}

fn parse_ip_neigh(output: &str) -> (HashMap<String, NeighEntry>, HashMap<String, NeighEntry>) {
    let mut by_ip: HashMap<String, NeighEntry> = HashMap::new();
    let mut by_mac: HashMap<String, NeighEntry> = HashMap::new();

    for line in output.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        let ip = tokens[0].trim();
        if ip.parse::<IpAddr>().is_err() {
            continue;
        }
        let state = tokens.last().copied().unwrap_or("").to_ascii_uppercase();
        let mut mac: Option<String> = None;
        for w in tokens.windows(2) {
            if w[0] == "lladdr" {
                mac = devices::normalize_mac(w[1]);
                break;
            }
        }
        let entry = NeighEntry {
            ip: ip.to_string(),
            mac: mac.clone(),
            state,
        };
        if let Some(ref m) = mac {
            // Utamakan entri REACHABLE jika MAC muncul lebih dari sekali
            let replace = match by_mac.get(m) {
                None => true,
                Some(prev) => prev.state != "REACHABLE" && entry.state == "REACHABLE",
            };
            if replace {
                by_mac.insert(m.clone(), entry.clone());
            }
        }
        by_ip.insert(ip.to_string(), entry);
    }

    (by_ip, by_mac)
}

/// Evaluasi apakah perangkat benar-benar terhubung di WiFi/LAN berdasarkan hasil ping + tabel ARP (`ip neigh`).
/// Mengembalikan `Some(optional_updated_ip)` jika terhubung, atau `None` jika tidak merespons.
fn evaluate_wifi_reachability(
    device_ip: &str,
    device_mac: Option<&str>,
    ping_ok: bool,
    neigh_by_ip: &HashMap<String, NeighEntry>,
    neigh_by_mac: &HashMap<String, NeighEntry>,
) -> Option<Option<String>> {
    let norm_dev_mac = device_mac.and_then(devices::normalize_mac);

    // 1. Jika MAC perangkat tercatat di tabel ARP dalam status REACHABLE (meski IP DHCP berubah / firewall blokir ping)
    if let Some(ref mac) = norm_dev_mac {
        if let Some(ne) = neigh_by_mac.get(mac) {
            if ne.state == "REACHABLE" {
                let updated_ip = if ne.ip != device_ip {
                    Some(ne.ip.clone())
                } else {
                    None
                };
                return Some(updated_ip);
            }
        }
    }

    // 2. Jika ping ICMP ke IP perangkat sukses: pastikan IP belum dipakai MAC lain
    if ping_ok {
        if let Some(ref mac) = norm_dev_mac {
            if let Some(ne) = neigh_by_ip.get(device_ip) {
                if let Some(ref arp_mac) = ne.mac {
                    if arp_mac != mac {
                        return None;
                    }
                }
            }
        }
        return Some(None);
    }

    // 3. Fallback: IP tercatat REACHABLE di ARP (mis. perangkat tanpa MAC tersimpan yang memblokir ICMP)
    if let Some(ne) = neigh_by_ip.get(device_ip) {
        if ne.state == "REACHABLE" {
            let mac_ok = match (&norm_dev_mac, &ne.mac) {
                (Some(expected), Some(actual)) => expected == actual,
                _ => true,
            };
            if mac_ok {
                return Some(None);
            }
        }
    }

    None
}

async fn ping_host_once(ip: &str) -> bool {
    let Ok(parsed) = ip.trim().parse::<IpAddr>() else {
        return false;
    };
    if parsed.is_loopback() {
        return true;
    }

    let mut cmd = Command::new("ping");
    if parsed.is_ipv6() {
        cmd.arg("-6");
    }
    cmd.args(["-c", "1", "-W", "1", ip.trim()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    match tokio::time::timeout(Duration::from_secs(2), cmd.status()).await {
        Ok(Ok(status)) => status.success(),
        _ => false,
    }
}

async fn read_ip_neigh_table() -> (HashMap<String, NeighEntry>, HashMap<String, NeighEntry>) {
    let mut cmd = Command::new("ip");
    cmd.args(["neigh", "show"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    match tokio::time::timeout(Duration::from_secs(2), cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            parse_ip_neigh(&text)
        }
        _ => (HashMap::new(), HashMap::new()),
    }
}

/// Cek koneksi WiFi/LAN aktual untuk semua perangkat terdaftar secara paralel (ping + ARP).
/// Perangkat yang masih merespons akan diperbarui `last_seen`-nya agar tidak dianggap offline saat idle.
async fn probe_wifi_devices(state: &AppState, devices_list: &mut [crate::db::models::Device]) {
    if devices_list.is_empty() {
        return;
    }

    // Ping setiap IP unik secara paralel (dibatasi agar ringan)
    let mut unique_ips: Vec<String> = Vec::new();
    let mut seen_ips: HashSet<String> = HashSet::new();
    for d in devices_list.iter() {
        let ip = d.last_ip.trim();
        if !ip.is_empty() && seen_ips.insert(ip.to_string()) {
            unique_ips.push(ip.to_string());
        }
    }

    let mut ping_results: HashMap<String, bool> = HashMap::with_capacity(unique_ips.len());
    let mut join_set = JoinSet::new();
    for ip in unique_ips {
        join_set.spawn(async move {
            let ok = ping_host_once(&ip).await;
            (ip, ok)
        });
    }
    while let Some(res) = join_set.join_next().await {
        if let Ok((ip, ok)) = res {
            ping_results.insert(ip, ok);
        }
    }

    // Baca tabel ARP/neighbor setelah ping agar status REACHABLE terbaru ikut tertangkap
    let (neigh_by_ip, neigh_by_mac) = read_ip_neigh_table().await;
    let now_iso = Utc::now().to_rfc3339();

    for dev in devices_list.iter_mut() {
        let ping_ok = ping_results.get(dev.last_ip.trim()).copied().unwrap_or(false);
        if let Some(updated_ip) = evaluate_wifi_reachability(
            dev.last_ip.trim(),
            dev.mac.as_deref(),
            ping_ok,
            &neigh_by_ip,
            &neigh_by_mac,
        ) {
            if devices::touch_device_presence(
                &state.db,
                dev.id,
                &now_iso,
                updated_ip.as_deref(),
            )
            .await
            .is_ok()
            {
                dev.last_seen = now_iso.clone();
                if let Some(ip) = updated_ip {
                    dev.last_ip = ip;
                }
            }
        }
    }
}

#[derive(Default)]
struct PresenceTracker {
    states: HashMap<i64, bool>,
}

impl PresenceTracker {
    fn seed(&mut self, items: &[(i64, bool)]) {
        self.states.clear();
        for &(id, online) in items {
            self.states.insert(id, online);
        }
    }

    /// Kembalikan `true` jika perangkat lama baru saja beralih dari Offline -> Online.
    fn on_query(&mut self, device_id: i64, is_new: bool, is_currently_online: bool) -> bool {
        if is_new {
            self.states.insert(device_id, is_currently_online);
            return false;
        }
        if is_currently_online {
            let prev = self.states.insert(device_id, true);
            return prev == Some(false);
        }
        self.states.entry(device_id).or_insert(false);
        false
    }

    /// Bandingkan snapshot DB terbaru dengan status sebelumnya.
    /// Mengembalikan `(became_online_ids, became_offline_ids)`.
    fn reconcile(&mut self, current: &[(i64, bool)]) -> (Vec<i64>, Vec<i64>) {
        let mut became_online = Vec::new();
        let mut became_offline = Vec::new();
        let mut seen = HashSet::with_capacity(current.len());

        for &(id, now_online) in current {
            seen.insert(id);
            match self.states.get(&id).copied() {
                Some(true) if !now_online => {
                    self.states.insert(id, false);
                    became_offline.push(id);
                }
                Some(false) if now_online => {
                    self.states.insert(id, true);
                    became_online.push(id);
                }
                None => {
                    self.states.insert(id, now_online);
                }
                _ => {}
            }
        }

        self.states.retain(|id, _| seen.contains(id));
        (became_online, became_offline)
    }
}

fn is_device_last_seen_online(last_seen: &str, cutoff: DateTime<Utc>) -> bool {
    DateTime::parse_from_rfc3339(last_seen)
        .map(|dt| dt.with_timezone(&Utc) >= cutoff)
        .unwrap_or(false)
}

#[derive(Clone, Default)]
struct IpClientInfo {
    mac: Option<String>,
    hint_name: Option<String>,
}

pub fn spawn_collector_and_processor(
    state: AppState,
    tg_tx: mpsc::Sender<AlertWithDevice>,
) {
    let oui_db = Arc::new(oui::OuiDatabase::load_default());
    let (raw_tx, raw_rx) = mpsc::channel::<RawDnsQuery>(1024);

    let collector_state = state.clone();
    let collector_tg = tg_tx.clone();
    tokio::spawn(async move {
        run_collector_loop(collector_state, raw_tx, collector_tg).await;
    });

    let presence = Arc::new(Mutex::new(PresenceTracker::default()));

    tokio::spawn(async move {
        if let Ok(cnt) = devices::backfill_vendors_from_oui(&state.db, &oui_db).await {
            if cnt > 0 {
                tracing::info!(updated = cnt, "Backfill merek/vendor perangkat dari OUI selesai");
            }
        }

        // Probe koneksi WiFi aktual dulu lalu seed status awal agar restart tidak menimbulkan spam notifikasi
        let offline_mins = rules::online_timeout_minutes(&state.db).await;
        if let Ok(mut all_devs) = devices::list_all_devices(&state.db).await {
            probe_wifi_devices(&state, &mut all_devs).await;
            let cutoff = Utc::now() - ChronoDuration::minutes(offline_mins);
            let initial: Vec<(i64, bool)> = all_devs
                .iter()
                .map(|d| (d.id, is_device_last_seen_online(&d.last_seen, cutoff)))
                .collect();
            let mut guard = presence.lock().await;
            guard.seed(&initial);
        }

        let monitor_state = state.clone();
        let monitor_tg = tg_tx.clone();
        let monitor_presence = presence.clone();
        tokio::spawn(async move {
            run_presence_monitor_loop(monitor_state, monitor_tg, monitor_presence).await;
        });

        run_processor_loop(state, raw_rx, tg_tx, oui_db, presence).await;
    });
}

async fn run_collector_loop(
    state: AppState,
    raw_tx: mpsc::Sender<RawDnsQuery>,
    tg_tx: mpsc::Sender<AlertWithDevice>,
) {
    let mut ip_map: HashMap<String, IpClientInfo> = HashMap::new();
    let mut last_device_sync = Instant::now() - Duration::from_secs(600);
    let mut first_failure_at: Option<Instant> = None;

    // Seed watermark dari database supaya restart tidak memproses ulang log lama
    let mut watermark_ts: Option<DateTime<Utc>> = load_initial_watermark(&state).await;
    let mut seen_ring: VecDeque<String> = VecDeque::with_capacity(512);
    let mut seen_set: HashSet<String> = HashSet::with_capacity(512);

    loop {
        let poll_secs = get_poll_interval(&state).await;

        if last_device_sync.elapsed()
            >= Duration::from_secs(state.config.collector.device_sync_interval_secs.max(10))
        {
            refresh_ip_mac_map(&state, &mut ip_map).await;
            last_device_sync = Instant::now();
        }

        let status_res = state.adguard.get_status().await;
        let log_res = state
            .adguard
            .get_querylog(state.config.collector.batch_limit)
            .await;

        match (status_res, log_res) {
            (Ok(status), Ok(items)) => {
                first_failure_at = None;
                let now_iso = Utc::now().to_rfc3339();

                {
                    let mut h = state.health.write().await;
                    h.adguard_ok = true;
                    h.adguard_running = status.running;
                    h.adguard_version = status.version.clone();
                    h.collector_ok = true;
                    h.last_poll_at = Some(now_iso);
                    h.last_error = None;
                }

                if !status.running {
                    alerts::emit_system_alert(
                        &state,
                        &tg_tx,
                        "adguard_dns_stopped",
                        "Server DNS AdGuard Home berjalan tetapi layanan DNS sedang berhenti!",
                    )
                    .await;
                }

                // AdGuard mengembalikan terbaru di awal; proses dari yang paling lama ke terbaru
                let mut newest_seen_ts = watermark_ts;
                for item in items.into_iter().rev() {
                    let Some((parsed_ts, normalized)) = normalize_query(&item, &ip_map) else {
                        continue;
                    };

                    if let Some(wm) = watermark_ts {
                        if parsed_ts < wm {
                            continue;
                        }
                    }

                    let fp = format!(
                        "{}|{}|{}|{}",
                        normalized.timestamp,
                        normalized.client_ip,
                        normalized.domain,
                        normalized.query_type
                    );
                    if seen_set.contains(&fp) {
                        continue;
                    }

                    if seen_ring.len() >= 500 {
                        if let Some(old) = seen_ring.pop_front() {
                            seen_set.remove(&old);
                        }
                    }
                    seen_ring.push_back(fp.clone());
                    seen_set.insert(fp);

                    if newest_seen_ts.map(|w| parsed_ts > w).unwrap_or(true) {
                        newest_seen_ts = Some(parsed_ts);
                    }

                    if raw_tx.send(normalized).await.is_err() {
                        tracing::error!("Channel collector tertutup, menghentikan loop");
                        return;
                    }
                }
                watermark_ts = newest_seen_ts;

                let snapshot = state.health.read().await.clone();
                state.broadcast(WsMessage::Health(snapshot));
            }
            (Err(e), _) | (_, Err(e)) => {
                let err_msg = e.to_string();
                if first_failure_at.is_none() {
                    first_failure_at = Some(Instant::now());
                }

                {
                    let mut h = state.health.write().await;
                    h.adguard_ok = false;
                    h.collector_ok = false;
                    h.last_error = Some(err_msg.clone());
                }
                let snapshot = state.health.read().await.clone();
                state.broadcast(WsMessage::Health(snapshot));

                if let Some(started) = first_failure_at {
                    if started.elapsed()
                        >= Duration::from_secs(state.config.collector.outage_alert_after_secs)
                    {
                        alerts::emit_system_alert(
                            &state,
                            &tg_tx,
                            "adguard_unreachable",
                            &format!(
                                "Collector tidak dapat menghubungi AdGuard Home ({}): {}",
                                state.config.adguard_url, err_msg
                            ),
                        )
                        .await;
                    }
                }
            }
        }

        tokio::time::sleep(Duration::from_secs(poll_secs)).await;
    }
}

async fn run_processor_loop(
    state: AppState,
    mut raw_rx: mpsc::Receiver<RawDnsQuery>,
    tg_tx: mpsc::Sender<AlertWithDevice>,
    oui_db: Arc<oui::OuiDatabase>,
    presence: Arc<Mutex<PresenceTracker>>,
) {
    while let Some(q) = raw_rx.recv().await {
        let oui_match = q.mac.as_deref().and_then(|m| oui_db.lookup(m));
        let dns_brand = oui::detect_brand_from_domain(&q.domain);
        let best_brand = oui_match
            .as_ref()
            .map(|(friendly, _)| friendly.as_str())
            .or(dns_brand);
        let auto_name = oui::compose_auto_name(q.hint_name.as_deref(), best_brand);
        let vendor_str = oui_match
            .map(|(_, org)| org)
            .or_else(|| dns_brand.map(|b| format!("Deteksi DNS: {}", b)))
            .or_else(|| {
                q.hint_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && *s != q.client_ip)
                    .map(|h| format!("Hostname: {}", h))
            });

        let Ok((device, is_new)) = devices::upsert_device_from_query(
            &state.db,
            &q.client_ip,
            q.mac.as_deref(),
            auto_name.as_deref(),
            vendor_str.as_deref(),
            &q.timestamp,
        )
        .await
        else {
            tracing::warn!(ip = %q.client_ip, "Gagal menyimpan data perangkat");
            continue;
        };

        let offline_mins = rules::online_timeout_minutes(&state.db).await;
        let cutoff = Utc::now() - ChronoDuration::minutes(offline_mins);
        let now_online = is_device_last_seen_online(&device.last_seen, cutoff);
        let became_online = {
            let mut guard = presence.lock().await;
            guard.on_query(device.id, is_new, now_online)
        };

        if is_new {
            alerts::emit_new_device_alert(&state, &tg_tx, &device).await;
        } else if became_online {
            alerts::emit_device_online_alert(&state, &tg_tx, &device).await;
        }
        alerts::maybe_emit_randomized_mac_alert(&state, &tg_tx, &device).await;

        // Jika target dimatikan (OFF / is_monitored == 0), jangan simpan log DNS atau tampilkan di Feed Live
        if device.is_monitored == 0 {
            continue;
        }

        let class_res = {
            let clf = state.classifier.read().await;
            clf.classify(&q.domain)
        };

        match events::record_dns_event(
            &state.db,
            device.id,
            &q.client_ip,
            &q.domain,
            &q.query_type,
            &class_res.category,
            &q.status,
            &class_res.source,
            &q.timestamp,
            state.config.collector.event_collapse_secs,
        )
        .await
        {
            Ok((ev, inserted)) => {
                {
                    let mut h = state.health.write().await;
                    h.total_processed += 1;
                }

                let ws_ev = DnsEventWithDevice {
                    id: ev.id,
                    timestamp: ev.timestamp.clone(),
                    last_seen: ev.last_seen.clone(),
                    device_id: device.id,
                    device_name: device.name.clone(),
                    device_mac: device.mac.clone(),
                    client_ip: ev.client_ip.clone(),
                    domain: ev.domain.clone(),
                    query_type: ev.query_type.clone(),
                    category: ev.category.clone(),
                    status: ev.status.clone(),
                    category_source: ev.category_source.clone(),
                    hit_count: ev.hit_count,
                };
                state.broadcast(WsMessage::DnsEvent(ws_ev));

                alerts::evaluate_dns_event(&state, &tg_tx, &device, &ev, &class_res).await;

                if inserted {
                    let max_logs = state.config.retention.max_logs_per_device;
                    match events::clear_device_events_if_limit_reached(
                        &state.db,
                        device.id,
                        max_logs,
                    )
                    .await
                    {
                        Ok(deleted) if deleted > 0 => {
                            tracing::info!(
                                device_id = device.id,
                                deleted = deleted,
                                limit = max_logs,
                                "Log perangkat mencapai batas maksimum, otomatis dihapus"
                            );
                        }
                        Err(e) => {
                            tracing::warn!(
                                device_id = device.id,
                                error = %e,
                                "Gagal menjalankan auto-hapus log perangkat"
                            );
                        }
                        _ => {}
                    }
                }
            }
            Err(e) => {
                tracing::warn!(domain = %q.domain, error = %e, "Gagal mencatat dns_event");
            }
        }
    }
}

async fn load_initial_watermark(state: &AppState) -> Option<DateTime<Utc>> {
    let row: Result<Option<(Option<String>,)>, _> =
        sqlx::query_as("SELECT MAX(last_seen) FROM dns_events")
            .fetch_optional(&state.db)
            .await;
    if let Ok(Some((Some(ts_str),))) = row {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&ts_str) {
            return Some(dt.with_timezone(&Utc));
        }
    }
    None
}

async fn get_poll_interval(state: &AppState) -> u64 {
    if let Ok(Some(v)) = rules::get_setting(&state.db, "collector_interval_secs").await {
        if let Ok(n) = v.parse::<u64>() {
            return n.clamp(1, 30);
        }
    }
    state.config.collector.poll_interval_secs.clamp(1, 30)
}

fn normalize_query(
    item: &QueryLogItem,
    ip_map: &HashMap<String, IpClientInfo>,
) -> Option<(DateTime<Utc>, RawDnsQuery)> {
    let domain = normalize_domain(&item.question.name);
    let client_ip = item.client.trim().to_string();
    if domain.is_empty() || client_ip.is_empty() {
        return None;
    }

    let parsed_ts = DateTime::parse_from_rfc3339(&item.time)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    let status = if item.reason.starts_with("Filtered") {
        "blocked".to_string()
    } else {
        "allowed".to_string()
    };

    let qtype = if item.question.qtype.trim().is_empty() {
        "A".to_string()
    } else {
        item.question.qtype.trim().to_ascii_uppercase()
    };

    let mapped = ip_map.get(&client_ip);
    let hint_name = item
        .client_info
        .as_ref()
        .map(|ci| ci.name.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| mapped.and_then(|m| m.hint_name.clone()));

    Some((
        parsed_ts,
        RawDnsQuery {
            timestamp: parsed_ts.to_rfc3339(),
            client_ip,
            mac: mapped.and_then(|m| m.mac.clone()),
            hint_name,
            domain,
            query_type: qtype,
            status,
        },
    ))
}

async fn refresh_ip_mac_map(state: &AppState, map: &mut HashMap<String, IpClientInfo>) {
    // 1. Baca /proc/net/arp (sangat akurat saat host network)
    if let Ok(arp) = fs::read_to_string("/proc/net/arp") {
        for line in arp.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 4 {
                let ip = cols[0].trim();
                let mac = cols[3].trim();
                if mac != "00:00:00:00:00:00" {
                    if let Some(norm) = devices::normalize_mac(mac) {
                        let entry = map.entry(ip.to_string()).or_default();
                        entry.mac = Some(norm);
                    }
                }
            }
        }
    }

    // 2. AdGuard DHCP leases (jika DHCP di AdGuard aktif)
    if let Ok(dhcp) = state.adguard.get_dhcp_status().await {
        for lease in dhcp.leases {
            let entry = map.entry(lease.ip.clone()).or_default();
            if let Some(norm) = devices::normalize_mac(&lease.mac) {
                entry.mac = Some(norm);
            }
            if !lease.hostname.trim().is_empty() && entry.hint_name.is_none() {
                entry.hint_name = Some(lease.hostname.trim().to_string());
            }
        }
    }

    // 3. AdGuard clients & auto_clients
    if let Ok(clients) = state.adguard.get_clients().await {
        for ac in clients.auto_clients {
            if !ac.ip.trim().is_empty() && !ac.name.trim().is_empty() {
                let entry = map.entry(ac.ip.trim().to_string()).or_default();
                if entry.hint_name.is_none() {
                    entry.hint_name = Some(ac.name.trim().to_string());
                }
            }
        }
        for cc in clients.clients {
            let mut found_mac = None;
            let mut found_ips = Vec::new();
            for id in &cc.ids {
                if let Some(m) = devices::normalize_mac(id) {
                    found_mac = Some(m);
                } else {
                    found_ips.push(id.trim().to_string());
                }
            }
            for ip in found_ips {
                let entry = map.entry(ip).or_default();
                if let Some(ref m) = found_mac {
                    entry.mac = Some(m.clone());
                }
                if !cc.name.trim().is_empty() {
                    entry.hint_name = Some(cc.name.trim().to_string());
                }
            }
        }
    }
}

async fn run_presence_monitor_loop(
    state: AppState,
    tg_tx: mpsc::Sender<AlertWithDevice>,
    presence: Arc<Mutex<PresenceTracker>>,
) {
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;

        let offline_mins = rules::online_timeout_minutes(&state.db).await;

        let Ok(mut all_devs) = devices::list_all_devices(&state.db).await else {
            continue;
        };

        // Aktif cek perangkat yang masih terhubung di WiFi/LAN (ping + ARP)
        probe_wifi_devices(&state, &mut all_devs).await;

        let cutoff = Utc::now() - ChronoDuration::minutes(offline_mins);
        let snapshot: Vec<(i64, bool)> = all_devs
            .iter()
            .map(|d| (d.id, is_device_last_seen_online(&d.last_seen, cutoff)))
            .collect();

        let (online_ids, offline_ids) = {
            let mut guard = presence.lock().await;
            guard.reconcile(&snapshot)
        };

        if online_ids.is_empty() && offline_ids.is_empty() {
            continue;
        }

        let dev_map: HashMap<i64, _> = all_devs.into_iter().map(|d| (d.id, d)).collect();

        for id in online_ids {
            if let Some(dev) = dev_map.get(&id) {
                alerts::emit_device_online_alert(&state, &tg_tx, dev).await;
            }
        }

        for id in offline_ids {
            if let Some(dev) = dev_map.get(&id) {
                alerts::emit_device_offline_alert(&state, &tg_tx, dev, offline_mins).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ip_neigh_and_wifi_reachability() {
        let sample = "\
192.168.1.2 dev wlp2s0 lladdr 3c:13:5a:44:7f:91 REACHABLE
192.168.1.5 dev wlp2s0 lladdr b2:4b:62:ee:1f:b9 DELAY
192.168.1.3 dev wlp2s0 INCOMPLETE
192.168.1.9 dev wlp2s0 lladdr aa:bb:cc:dd:ee:ff REACHABLE
";
        let (by_ip, by_mac) = parse_ip_neigh(sample);
        assert_eq!(by_ip.get("192.168.1.2").unwrap().state, "REACHABLE");
        assert_eq!(by_mac.get("b2:4b:62:ee:1f:b9").unwrap().ip, "192.168.1.5");

        // 1. Perangkat merespons ping & MAC cocok -> online
        assert_eq!(
            evaluate_wifi_reachability("192.168.1.5", Some("b2:4b:62:ee:1f:b9"), true, &by_ip, &by_mac),
            Some(None)
        );

        // 2. Perangkat tidak merespons ping tapi ARP REACHABLE (mis. Windows firewall) -> online
        assert_eq!(
            evaluate_wifi_reachability("192.168.1.2", Some("3c:13:5a:44:7f:91"), false, &by_ip, &by_mac),
            Some(None)
        );

        // 3. Perangkat pindah IP DHCP tapi MAC masih REACHABLE di IP baru -> online + update IP
        assert_eq!(
            evaluate_wifi_reachability("192.168.1.50", Some("aa:bb:cc:dd:ee:ff"), false, &by_ip, &by_mac),
            Some(Some("192.168.1.9".to_string()))
        );

        // 4. IP lama sekarang dipakai perangkat dengan MAC berbeda -> BUKAN perangkat ini
        assert_eq!(
            evaluate_wifi_reachability("192.168.1.5", Some("11:22:33:44:55:66"), true, &by_ip, &by_mac),
            None
        );

        // 5. Tidak merespons ping dan ARP INCOMPLETE -> offline
        assert_eq!(
            evaluate_wifi_reachability("192.168.1.3", Some("86:1b:70:5d:be:2b"), false, &by_ip, &by_mac),
            None
        );
    }

    #[test]
    fn test_presence_tracker_transitions() {
        let mut tracker = PresenceTracker::default();
        tracker.seed(&[(1, true), (2, false)]);

        // Perangkat 1 sudah online, query baru tidak boleh trigger ulang
        assert!(!tracker.on_query(1, false, true));

        // Perangkat 2 sebelumnya offline, query baru harus trigger online sekali
        assert!(tracker.on_query(2, false, true));
        assert!(!tracker.on_query(2, false, true));

        // Perangkat 3 benar-benar baru: jangan trigger online ganda (sudah ada new_device)
        assert!(!tracker.on_query(3, true, true));

        // Reconcile: perangkat 1 jadi offline, perangkat 2 & 3 tetap online
        let (on, off) = tracker.reconcile(&[(1, false), (2, true), (3, true)]);
        assert!(on.is_empty());
        assert_eq!(off, vec![1]);

        // Reconcile lagi tanpa perubahan: tidak boleh trigger ulang
        let (on2, off2) = tracker.reconcile(&[(1, false), (2, true), (3, true)]);
        assert!(on2.is_empty());
        assert!(off2.is_empty());

        // Perangkat 1 kembali online via query
        assert!(tracker.on_query(1, false, true));

        // Perangkat 3 dihapus dari DB -> hilang dari tracker
        let (on3, off3) = tracker.reconcile(&[(1, true), (2, true)]);
        assert!(on3.is_empty());
        assert!(off3.is_empty());
        assert!(!tracker.states.contains_key(&3));
    }
}
