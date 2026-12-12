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
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, Mutex};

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

        // Seed status online/offline awal dari DB agar restart tidak menimbulkan spam notifikasi
        let offline_mins = rules::online_timeout_minutes(&state.db).await;
        let cutoff = Utc::now() - ChronoDuration::minutes(offline_mins);
        if let Ok(all_devs) = devices::list_all_devices(&state.db).await {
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
        let cutoff = Utc::now() - ChronoDuration::minutes(offline_mins);

        let Ok(all_devs) = devices::list_all_devices(&state.db).await else {
            continue;
        };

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
