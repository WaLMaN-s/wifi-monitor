use crate::{
    classifier,
    db::{alerts, devices, events, models::AlertWithDevice, rules},
    state::AppState,
    telegram::client::{InlineKeyboardButton, InlineKeyboardMarkup, TelegramClient, TgUpdate},
};
use chrono::{DateTime, Local, TimeZone, Utc};
use std::collections::HashSet;

pub fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn category_label(cat: &str) -> &'static str {
    match cat {
        "pornografi" => "Pornografi",
        "judi_online" => "Judi Online",
        "malware_phishing" => "Malware & Phishing",
        "sosmed" => "Media Sosial",
        "game" => "Game",
        "streaming" => "Streaming",
        _ => "Lainnya",
    }
}

pub fn format_local_time(iso: &str) -> String {
    DateTime::parse_from_rfc3339(iso)
        .map(|dt| dt.with_timezone(&Local).format("%H.%M (%d/%m)").to_string())
        .unwrap_or_else(|_| iso.to_string())
}

pub fn today_start_utc_iso() -> String {
    let today = Local::now().date_naive();
    let naive_midnight = today.and_hms_opt(0, 0, 0).expect("valid midnight");
    Local
        .from_local_datetime(&naive_midnight)
        .earliest()
        .map(|dt| dt.with_timezone(&Utc).to_rfc3339())
        .unwrap_or_else(|| Utc::now().to_rfc3339())
}

pub async fn resolve_allowed_chat_ids(state: &AppState) -> HashSet<i64> {
    let mut set: HashSet<i64> = state.config.telegram_admin_chat_ids.iter().copied().collect();
    if let Ok(Some(db_val)) = rules::get_setting(&state.db, "telegram_admin_chat_ids").await {
        for id in crate::config::parse_chat_ids(&db_val) {
            set.insert(id);
        }
    }
    set
}

pub async fn is_telegram_enabled(state: &AppState) -> bool {
    if state.config.telegram_bot_token.trim().is_empty() {
        return false;
    }
    match rules::get_setting(&state.db, "telegram_enabled").await {
        Ok(Some(v)) => v != "false" && v != "0",
        _ => true,
    }
}

pub async fn send_alert_notification(
    client: &TelegramClient,
    state: &AppState,
    alert: &AlertWithDevice,
) {
    if !is_telegram_enabled(state).await {
        return;
    }
    let chat_ids = resolve_allowed_chat_ids(state).await;
    if chat_ids.is_empty() {
        return;
    }

    let dev_name = alert
        .device_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Belum diberi nama");
    let dev_ip = alert.device_ip.as_deref().unwrap_or("-");
    let time_str = format_local_time(&alert.updated_at);

    let (text, keyboard) = if alert.alert_type == "category" {
        let dugaan = if alert.category_source == "keyword" {
            " (Dugaan - Kata Kunci)"
        } else {
            ""
        };
        let mut msg = format!(
            "🚨 <b>Peringatan Akses {}</b>\n\n\
             📱 Perangkat: <b>{}</b> ({})\n\
             🏷️ Kategori: <b>{}{}</b>\n\
             🌐 Domain: <code>{}</code>\n\
             🕒 Waktu: {}",
            html_escape(category_label(&alert.category)),
            html_escape(dev_name),
            html_escape(dev_ip),
            html_escape(category_label(&alert.category)),
            dugaan,
            html_escape(&alert.domain),
            html_escape(&time_str),
        );
        if !state.config.dashboard_public_url.trim().is_empty() {
            if let Some(dev_id) = alert.device_id {
                msg.push_str(&format!(
                    "\n🔗 Dashboard: {}/perangkat/{}",
                    html_escape(state.config.dashboard_public_url.trim_end_matches('/')),
                    dev_id
                ));
            }
        }

        let mut row = Vec::new();
        if let Some(dev_id) = alert.device_id {
            row.push(InlineKeyboardButton {
                text: "🔍 Lihat detail".to_string(),
                callback_data: Some(format!("detail:{}", dev_id)),
            });
        }
        row.push(InlineKeyboardButton {
            text: "✅ Tandai aman".to_string(),
            callback_data: Some(format!("wl_id:{}", alert.id)),
        });

        (
            msg,
            Some(InlineKeyboardMarkup {
                inline_keyboard: vec![row],
            }),
        )
    } else {
        let msg = format!(
            "🔔 <b>Notifikasi WiFi Monitor</b>\n\n{}\n🕒 Waktu: {}",
            html_escape(&alert.message),
            html_escape(&time_str),
        );
        (msg, None)
    };

    let mut sent_any = false;
    for chat_id in chat_ids {
        if let Err(e) = client.send_message(chat_id, &text, keyboard.clone()).await {
            tracing::warn!(chat_id = chat_id, error = %e, "Gagal mengirim notifikasi Telegram");
        } else {
            sent_any = true;
        }
    }

    if sent_any {
        let _ = crate::db::alerts::mark_telegram_sent(&state.db, alert.id).await;
    }
}

pub async fn handle_update(client: &TelegramClient, state: &AppState, upd: TgUpdate) {
    let allowed = resolve_allowed_chat_ids(state).await;

    if let Some(cb) = upd.callback_query {
        let chat_id = cb.message.as_ref().map(|m| m.chat.id).unwrap_or(0);
        if !allowed.contains(&chat_id) {
            tracing::debug!(chat_id = chat_id, "Mengabaikan callback dari akun non-admin");
            return;
        }
        handle_callback(
            client,
            state,
            chat_id,
            &cb.id,
            cb.data.as_deref().unwrap_or(""),
        )
        .await;
        return;
    }

    if let Some(msg) = upd.message {
        let chat_id = msg.chat.id;
        // FR-41: hanya membalas chat ID admin yang terdaftar
        if !allowed.contains(&chat_id) {
            tracing::debug!(chat_id = chat_id, "Mengabaikan pesan dari chat ID non-admin");
            return;
        }
        let text = msg.text.unwrap_or_default();
        handle_command(client, state, chat_id, text.trim()).await;
    }
}

async fn handle_callback(
    client: &TelegramClient,
    state: &AppState,
    chat_id: i64,
    callback_id: &str,
    data: &str,
) {
    if let Some(id_str) = data.strip_prefix("wl_id:") {
        let Ok(alert_id) = id_str.parse::<i64>() else {
            let _ = client.answer_callback(callback_id, "ID alert tidak valid").await;
            return;
        };
        match alerts::get_alert_with_device(&state.db, alert_id).await {
            Ok(Some(alert)) => {
                if let Err(e) = rules::upsert_domain_rule(
                    &state.db,
                    &alert.domain,
                    "lainnya",
                    "whitelist",
                    Some("Ditandai aman melalui tombol Telegram"),
                )
                .await
                {
                    tracing::error!(error = %e, "Gagal menyimpan whitelist dari Telegram");
                    let _ = client.answer_callback(callback_id, "Gagal menyimpan").await;
                    return;
                }
                let _ = classifier::reload_classifier(&state.db, &state.config, &state.classifier)
                    .await;
                let _ = alerts::mark_read(&state.db, alert_id).await;
                let _ = client
                    .answer_callback(callback_id, "Domain ditambahkan ke daftar aman")
                    .await;
                let _ = client
                    .send_message(
                        chat_id,
                        &format!(
                            "✅ Domain <code>{}</code> ditandai aman (masuk whitelist).",
                            html_escape(&alert.domain)
                        ),
                        None,
                    )
                    .await;
            }
            _ => {
                let _ = client
                    .answer_callback(callback_id, "Alert tidak ditemukan")
                    .await;
            }
        }
    } else if let Some(dev_str) = data.strip_prefix("detail:") {
        let Ok(dev_id) = dev_str.parse::<i64>() else {
            let _ = client
                .answer_callback(callback_id, "ID perangkat tidak valid")
                .await;
            return;
        };
        let _ = client
            .answer_callback(callback_id, "Memuat detail perangkat...")
            .await;
        let reply = build_device_detail_text(state, dev_id).await;
        let _ = client.send_message(chat_id, &reply, None).await;
    }
}

async fn handle_command(client: &TelegramClient, state: &AppState, chat_id: i64, text: &str) {
    let mut parts = text.splitn(2, char::is_whitespace);
    let raw_cmd = parts.next().unwrap_or("");
    let cmd = raw_cmd
        .split('@')
        .next()
        .unwrap_or(raw_cmd)
        .to_ascii_lowercase();
    let arg = parts.next().unwrap_or("").trim();

    let reply = match cmd.as_str() {
        "/start" | "/help" => {
            "📡 <b>WiFi Monitor Rumah</b>\n\n\
             Perintah yang tersedia:\n\
             • /status — kondisi sistem & perangkat online\n\
             • /perangkat — daftar perangkat terdeteksi\n\
             • /hariini — ringkasan pelanggaran hari ini\n\
             • /cari &lt;domain&gt; — cek perangkat yang pernah membuka domain"
                .to_string()
        }
        "/status" => build_status_text(state).await,
        "/perangkat" => build_devices_text(state).await,
        "/hariini" => build_today_text(state).await,
        "/cari" => {
            if arg.is_empty() {
                "Gunakan format: <code>/cari namadomain.com</code>".to_string()
            } else {
                build_search_text(state, arg).await
            }
        }
        _ => "Perintah tidak dikenali. Ketik /help untuk melihat daftar perintah.".to_string(),
    };

    if let Err(e) = client.send_message(chat_id, &reply, None).await {
        tracing::warn!(chat_id = chat_id, error = %e, "Gagal membalas perintah Telegram");
    }
}

async fn build_status_text(state: &AppState) -> String {
    let health = state.health.read().await.clone();
    let today_iso = today_start_utc_iso();
    let since_24h = (Utc::now() - chrono::Duration::hours(24)).to_rfc3339();
    let stats = events::get_overview_stats(&state.db, &today_iso, &since_24h).await;
    let unread = alerts::unread_count(&state.db).await.unwrap_or(0);

    let adg_status = if health.adguard_ok && health.adguard_running {
        "🟢 Normal"
    } else if health.adguard_ok {
        "🟡 DNS Berhenti"
    } else {
        "🔴 Tidak Terjangkau"
    };
    let col_status = if health.collector_ok {
        "🟢 Aktif"
    } else {
        "🔴 Gangguan"
    };

    match stats {
        Ok((online, queries, violations, _, _)) => format!(
            "📊 <b>Status Sistem WiFi Monitor</b>\n\n\
             • AdGuard Home: {} {}\n\
             • Collector: {}\n\
             • Perangkat Online: <b>{}</b>\n\
             • Query Hari Ini: <b>{}</b>\n\
             • Pelanggaran Hari Ini: <b>{}</b>\n\
             • Alert Belum Dibaca: <b>{}</b>",
            adg_status,
            html_escape(&health.adguard_version),
            col_status,
            online,
            queries,
            violations,
            unread
        ),
        Err(e) => format!(
            "Gagal membaca statistik sistem: {}",
            html_escape(&e.to_string())
        ),
    }
}

async fn build_devices_text(state: &AppState) -> String {
    let today_iso = today_start_utc_iso();
    match devices::list_device_summaries(&state.db, &today_iso).await {
        Ok(list) => {
            if list.is_empty() {
                return "Belum ada perangkat yang tercatat.".to_string();
            }
            let mut lines = vec![format!("📱 <b>Daftar Perangkat ({})</b>\n", list.len())];
            for item in list.iter().take(25) {
                let status_dot = if item.is_online { "🟢" } else { "⚪" };
                let rand_tag = if item.device.is_randomized_mac == 1 {
                    " ⚠️MAC Acak"
                } else {
                    ""
                };
                lines.push(format!(
                    "{} <b>{}</b>{} — {} | {} query",
                    status_dot,
                    html_escape(&item.display_name),
                    rand_tag,
                    html_escape(&item.device.last_ip),
                    item.query_count_today
                ));
            }
            lines.join("\n")
        }
        Err(e) => format!("Gagal memuat perangkat: {}", html_escape(&e.to_string())),
    }
}

async fn build_today_text(state: &AppState) -> String {
    let today_iso = today_start_utc_iso();
    match alerts::today_alert_summary(&state.db, &today_iso).await {
        Ok(list) => {
            let cat_alerts: Vec<_> = list
                .into_iter()
                .filter(|a| a.alert_type == "category")
                .collect();
            if cat_alerts.is_empty() {
                return "✅ Tidak ada pelanggaran kategori terpantau hari ini.".to_string();
            }
            let mut lines = vec![format!(
                "🚨 <b>Ringkasan Pelanggaran Hari Ini ({})</b>\n",
                cat_alerts.len()
            )];
            for a in cat_alerts.iter().take(15) {
                let dev = a
                    .device_name
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Belum diberi nama");
                let dugaan = if a.category_source == "keyword" {
                    " [dugaan]"
                } else {
                    ""
                };
                lines.push(format!(
                    "• <b>{}</b> — {}{}: <code>{}</code> ({}x, {})",
                    html_escape(dev),
                    html_escape(category_label(&a.category)),
                    dugaan,
                    html_escape(&a.domain),
                    a.hit_count,
                    html_escape(&format_local_time(&a.updated_at))
                ));
            }
            lines.join("\n")
        }
        Err(e) => format!("Gagal memuat ringkasan: {}", html_escape(&e.to_string())),
    }
}

async fn build_search_text(state: &AppState, query: &str) -> String {
    match events::search_domain_devices(&state.db, query, 15).await {
        Ok(rows) => {
            if rows.is_empty() {
                return format!(
                    "Tidak ditemukan akses untuk domain yang cocok dengan <code>{}</code>.",
                    html_escape(query)
                );
            }
            let mut lines = vec![format!(
                "🔎 <b>Hasil Pencarian:</b> <code>{}</code>\n",
                html_escape(query)
            )];
            for r in rows {
                let dev = r
                    .device_name
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Belum diberi nama");
                lines.push(format!(
                    "• <b>{}</b> ({}) → <code>{}</code> [{}] ({}x, {})",
                    html_escape(dev),
                    html_escape(&r.client_ip),
                    html_escape(&r.domain),
                    html_escape(category_label(&r.category)),
                    r.hit_count,
                    html_escape(&format_local_time(&r.last_seen))
                ));
            }
            lines.join("\n")
        }
        Err(e) => format!("Gagal mencari domain: {}", html_escape(&e.to_string())),
    }
}

async fn build_device_detail_text(state: &AppState, device_id: i64) -> String {
    let Ok(Some(dev)) = devices::get_device_by_id(&state.db, device_id).await else {
        return "Perangkat tidak ditemukan.".to_string();
    };
    let since = (Utc::now() - chrono::Duration::hours(24)).to_rfc3339();
    let (_, cats, domains) = devices::get_device_analytics(&state.db, device_id, &since)
        .await
        .unwrap_or_default();

    let name = devices::display_name(&dev);
    let mac = dev.mac.as_deref().unwrap_or("-");
    let mut lines = vec![
        format!("📱 <b>Detail Perangkat: {}</b>", html_escape(&name)),
        format!(
            "IP: <code>{}</code> | MAC: <code>{}</code>",
            html_escape(&dev.last_ip),
            html_escape(mac)
        ),
    ];
    if !cats.is_empty() {
        let cat_str: Vec<String> = cats
            .iter()
            .take(5)
            .map(|c| format!("{}: {}", category_label(&c.category), c.count))
            .collect();
        lines.push(format!("Kategori 24j: {}", html_escape(&cat_str.join(", "))));
    }
    if !domains.is_empty() {
        lines.push("\n<b>Domain terbaru:</b>".to_string());
        for d in domains.iter().take(8) {
            lines.push(format!(
                "• <code>{}</code> [{}] ({}x)",
                html_escape(&d.domain),
                html_escape(category_label(&d.category)),
                d.hits
            ));
        }
    }
    lines.join("\n")
}
