use crate::{
    classifier::ClassificationResult,
    db::{
        alerts, devices,
        models::{AlertWithDevice, Device, DnsEvent},
        rules,
    },
    state::{AppState, WsMessage},
    telegram::commands::{category_label, format_local_time},
};
use chrono::{Duration, Utc};
use tokio::sync::mpsc;

async fn dedup_minutes(state: &AppState) -> i64 {
    if let Ok(Some(v)) = rules::get_setting(&state.db, "alert_dedup_minutes").await {
        if let Ok(n) = v.parse::<i64>() {
            return n.clamp(1, 120);
        }
    }
    state.config.alerts.dedup_window_minutes.max(1)
}

async fn setting_bool(state: &AppState, key: &str, default: bool) -> bool {
    match rules::get_setting(&state.db, key).await {
        Ok(Some(v)) => v == "true" || v == "1",
        _ => default,
    }
}

pub async fn evaluate_dns_event(
    state: &AppState,
    tg_tx: &mpsc::Sender<AlertWithDevice>,
    device: &Device,
    event: &DnsEvent,
    class_res: &ClassificationResult,
) {
    if device.is_monitored == 0 {
        return;
    }

    // Domain yang sudah ditandai aman (whitelist) tidak boleh memicu alert/notifikasi apa pun,
    // termasuk jika notifikasi kategori "lainnya" atau deteksi bypass DoH sedang aktif.
    if class_res.source == "whitelist" {
        return;
    }

    // Deteksi canary DoH / Private Relay (FR-27, FR-29)
    let dom_lower = event.domain.to_ascii_lowercase();
    if state
        .config
        .bypass_detection
        .canary_domains
        .iter()
        .any(|c| dom_lower == *c || dom_lower.ends_with(&format!(".{}", c)))
        && setting_bool(state, "alert_on_bypass", true).await
    {
        let dev_name = devices::display_name(device);
        let msg = format!(
            "{} ({}) mencoba mengakses domain DoH / Private Relay ({}), indikasi DNS terenkripsi/bypass.",
            dev_name, device.last_ip, event.domain
        );
        emit_misc_alert(
            state,
            tg_tx,
            Some(device.id),
            "bypass",
            "lainnya",
            &event.domain,
            &msg,
            30,
            false,
        )
        .await;
    }

    let Ok(Some(cat_rule)) = rules::get_category(&state.db, &class_res.category).await else {
        return;
    };
    if cat_rule.is_monitored == 0 || (cat_rule.notify_dashboard == 0 && cat_rule.notify_telegram == 0)
    {
        return;
    }

    let dev_name = devices::display_name(device);
    let label = category_label(&class_res.category);
    let dugaan = if class_res.source == "keyword" {
        " (dugaan)"
    } else {
        ""
    };
    let time_local = format_local_time(&event.last_seen);
    let msg = format!(
        "{} ({}) membuka situs kategori {}{}: {}, {}.",
        dev_name, device.last_ip, label, dugaan, event.domain, time_local
    );

    let dedup_mins = dedup_minutes(state).await;

    if cat_rule.notify_dashboard == 1 {
        match alerts::upsert_category_alert(
            &state.db,
            device.id,
            &class_res.category,
            &event.domain,
            &class_res.source,
            &msg,
            &event.last_seen,
            dedup_mins,
        )
        .await
        {
            Ok((alert, is_new)) => {
                if let Ok(Some(with_dev)) = alerts::get_alert_with_device(&state.db, alert.id).await
                {
                    if is_new {
                        state.broadcast(WsMessage::AlertCreated(with_dev.clone()));
                    } else {
                        state.broadcast(WsMessage::AlertUpdated(with_dev.clone()));
                    }
                    if let Ok(cnt) = alerts::unread_count(&state.db).await {
                        state.broadcast(WsMessage::UnreadCount(cnt));
                    }

                    // FR-18: pembatasan frekuensi Telegram 1 alert per perangkat per kategori setiap N menit
                    if cat_rule.notify_telegram == 1
                        && should_send_telegram(state, device.id, &class_res.category, dedup_mins)
                            .await
                    {
                        let _ = tg_tx.try_send(with_dev);
                    }
                }
            }
            Err(e) => tracing::error!(error = %e, "Gagal menyimpan alert kategori"),
        }
    } else if cat_rule.notify_telegram == 1
        && should_send_telegram(state, device.id, &class_res.category, dedup_mins).await
    {
        if let Ok((alert, _)) = alerts::upsert_category_alert(
            &state.db,
            device.id,
            &class_res.category,
            &event.domain,
            &class_res.source,
            &msg,
            &event.last_seen,
            dedup_mins,
        )
        .await
        {
            if let Ok(Some(with_dev)) = alerts::get_alert_with_device(&state.db, alert.id).await {
                let _ = tg_tx.try_send(with_dev);
            }
        }
    }
}

async fn should_send_telegram(
    state: &AppState,
    device_id: i64,
    category: &str,
    dedup_mins: i64,
) -> bool {
    let mut map = state.telegram_dedup.lock().await;
    let now = Utc::now();
    let key = (device_id, category.to_string());
    if let Some(last) = map.get(&key) {
        if now - *last < Duration::minutes(dedup_mins) {
            return false;
        }
    }
    map.insert(key, now);
    true
}

pub async fn emit_new_device_alert(
    state: &AppState,
    tg_tx: &mpsc::Sender<AlertWithDevice>,
    device: &Device,
) {
    if !setting_bool(state, "alert_on_new_device", true).await {
        return;
    }
    let mac_str = device.mac.as_deref().unwrap_or("-");
    let dev_label = devices::display_name(device);
    let msg = format!(
        "Perangkat baru terhubung: {} — IP {} (MAC {}). Anda bisa mengganti namanya di halaman Perangkat.",
        dev_label, device.last_ip, mac_str
    );
    emit_misc_alert(
        state,
        tg_tx,
        Some(device.id),
        "new_device",
        "lainnya",
        &device.last_ip,
        &msg,
        60,
        true,
    )
    .await;
}

pub async fn emit_device_online_alert(
    state: &AppState,
    tg_tx: &mpsc::Sender<AlertWithDevice>,
    device: &Device,
) {
    if device.is_monitored == 0 || !setting_bool(state, "alert_on_device_online", true).await {
        return;
    }
    let dev_label = devices::display_name(device);
    let msg = format!(
        "Perangkat terhubung ke WiFi: {} ({}).",
        dev_label, device.last_ip
    );
    emit_misc_alert(
        state,
        tg_tx,
        Some(device.id),
        "device_online",
        "lainnya",
        &device.last_ip,
        &msg,
        1,
        true,
    )
    .await;
}

pub async fn emit_device_offline_alert(
    state: &AppState,
    tg_tx: &mpsc::Sender<AlertWithDevice>,
    device: &Device,
    offline_minutes: i64,
) {
    if device.is_monitored == 0 || !setting_bool(state, "alert_on_device_offline", true).await {
        return;
    }
    let dev_label = devices::display_name(device);
    let last_active = format_local_time(&device.last_seen);
    let msg = format!(
        "Perangkat terputus dari WiFi: {} ({}) — tidak merespons di jaringan selama {} menit (terakhir terhubung {}).",
        dev_label, device.last_ip, offline_minutes, last_active
    );
    emit_misc_alert(
        state,
        tg_tx,
        Some(device.id),
        "device_offline",
        "lainnya",
        &device.last_ip,
        &msg,
        1,
        true,
    )
    .await;
}

pub async fn maybe_emit_randomized_mac_alert(
    state: &AppState,
    tg_tx: &mpsc::Sender<AlertWithDevice>,
    device: &Device,
) {
    if device.is_randomized_mac == 0 || !setting_bool(state, "alert_on_randomized_mac", true).await {
        return;
    }
    {
        let mut warned = state.rand_mac_warned.lock().await;
        let now = Utc::now();
        if let Some(last) = warned.get(&device.id) {
            if now - *last < Duration::hours(24) {
                return;
            }
        }
        warned.insert(device.id, now);
    }

    let dev_name = devices::display_name(device);
    let mac_str = device.mac.as_deref().unwrap_or("-");
    let msg = format!(
        "Perangkat {} ({}) memakai MAC acak ({}). Matikan fitur Private/Randomized MAC untuk WiFi rumah agar identifikasi akurat.",
        dev_name, device.last_ip, mac_str
    );
    emit_misc_alert(
        state,
        tg_tx,
        Some(device.id),
        "randomized_mac",
        "lainnya",
        mac_str,
        &msg,
        1440,
        false,
    )
    .await;
}

pub async fn emit_system_alert(
    state: &AppState,
    tg_tx: &mpsc::Sender<AlertWithDevice>,
    key: &str,
    message: &str,
) {
    if !setting_bool(state, "alert_on_collector_error", true).await {
        return;
    }
    emit_misc_alert(
        state,
        tg_tx,
        None,
        "system",
        "lainnya",
        key,
        message,
        15,
        true,
    )
    .await;
}

pub async fn emit_server_health_alert(
    state: &AppState,
    tg_tx: &mpsc::Sender<AlertWithDevice>,
    key: &str,
    message: &str,
) {
    if !setting_bool(state, "alert_on_server_health", true).await {
        return;
    }
    emit_misc_alert(
        state,
        tg_tx,
        None,
        "server_health",
        "lainnya",
        key,
        message,
        30,
        true,
    )
    .await;
}

#[allow(clippy::too_many_arguments)]
async fn emit_misc_alert(
    state: &AppState,
    tg_tx: &mpsc::Sender<AlertWithDevice>,
    device_id: Option<i64>,
    alert_type: &str,
    category: &str,
    domain_or_key: &str,
    message: &str,
    dedup_minutes: i64,
    send_telegram: bool,
) {
    let now = Utc::now().to_rfc3339();
    if let Ok((alert, is_new)) = alerts::create_misc_alert(
        &state.db,
        device_id,
        alert_type,
        category,
        domain_or_key,
        message,
        &now,
        dedup_minutes,
    )
    .await
    {
        if is_new {
            if let Ok(Some(with_dev)) = alerts::get_alert_with_device(&state.db, alert.id).await {
                state.broadcast(WsMessage::AlertCreated(with_dev.clone()));
                if let Ok(cnt) = alerts::unread_count(&state.db).await {
                    state.broadcast(WsMessage::UnreadCount(cnt));
                }
                if send_telegram {
                    let _ = tg_tx.try_send(with_dev);
                }
            }
        }
    }
}
