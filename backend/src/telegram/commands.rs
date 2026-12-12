use crate::{
    classifier,
    db::{
        alerts::{self, AlertFilter},
        devices, events,
        models::AlertWithDevice,
        rules,
    },
    state::{AppState, WsMessage},
    telegram::client::{
        BotCommand, InlineKeyboardButton, InlineKeyboardMarkup, ReplyMarkup, TelegramClient,
        TgUpdate,
    },
};
use chrono::{DateTime, Local, TimeZone, Utc};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration as StdDuration, Instant},
};

const BTN_STATUS: &str = "📊 Status";
const BTN_DEVICES: &str = "📱 Perangkat";
const BTN_TODAY: &str = "🚨 Hari Ini";
const BTN_ALERTS: &str = "🔔 Alert";
const BTN_SEARCH: &str = "🔎 Cari Domain";
const BTN_MENU: &str = "📋 Menu";

const SEARCH_PROMPT_TTL: StdDuration = StdDuration::from_secs(300);

#[derive(Default)]
pub struct BotSessionState {
    awaiting_search: HashMap<i64, Instant>,
}

impl BotSessionState {
    pub fn start_search(&mut self, chat_id: i64) {
        self.awaiting_search.insert(chat_id, Instant::now());
    }

    pub fn clear_search(&mut self, chat_id: i64) {
        self.awaiting_search.remove(&chat_id);
    }

    pub fn take_active_search(&mut self, chat_id: i64) -> bool {
        if let Some(started) = self.awaiting_search.remove(&chat_id) {
            return started.elapsed() <= SEARCH_PROMPT_TTL;
        }
        false
    }
}

pub fn default_bot_commands() -> Vec<BotCommand> {
    vec![
        BotCommand {
            command: "menu".to_string(),
            description: "Buka menu tombol utama".to_string(),
        },
        BotCommand {
            command: "status".to_string(),
            description: "Kondisi sistem & perangkat online".to_string(),
        },
        BotCommand {
            command: "perangkat".to_string(),
            description: "Daftar perangkat & tombol detail".to_string(),
        },
        BotCommand {
            command: "hariini".to_string(),
            description: "Ringkasan pelanggaran hari ini".to_string(),
        },
        BotCommand {
            command: "alert".to_string(),
            description: "Lihat alert belum dibaca".to_string(),
        },
        BotCommand {
            command: "cari".to_string(),
            description: "Cari domain di riwayat DNS".to_string(),
        },
    ]
}

fn inline_btn(text: impl Into<String>, callback_data: impl Into<String>) -> InlineKeyboardButton {
    InlineKeyboardButton {
        text: text.into(),
        callback_data: Some(callback_data.into()),
    }
}

pub fn build_menu_view() -> (String, InlineKeyboardMarkup) {
    let text = "📡 <b>Monitor WiFi</b>\n\n\
        Pilih menu di bawah untuk langsung melihat data:"
        .to_string();
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![
            vec![
                inline_btn("📊 Status", "cmd:status"),
                inline_btn("📱 Perangkat", "cmd:perangkat"),
            ],
            vec![
                inline_btn("🚨 Hari Ini", "cmd:hariini"),
                inline_btn("🔔 Alert", "cmd:alert"),
            ],
            vec![inline_btn("🔎 Cari Domain", "cmd:cari")],
        ],
    };
    (text, kb)
}

fn truncate_label(input: &str, max_chars: usize) -> String {
    let count = input.chars().count();
    if count <= max_chars {
        input.to_string()
    } else if max_chars > 1 {
        let mut s: String = input.chars().take(max_chars - 1).collect();
        s.push('…');
        s
    } else {
        input.chars().take(max_chars).collect()
    }
}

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
    if matches!(alert.alert_type.as_str(), "category" | "bypass") {
        let is_wl = {
            let clf = state.classifier.read().await;
            clf.is_whitelisted(&alert.domain)
        };
        if is_wl {
            tracing::debug!(
                domain = %alert.domain,
                "Melewati notifikasi Telegram karena domain sudah masuk whitelist"
            );
            return;
        }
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

    let (text, markup) = if alert.alert_type == "category" {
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

        let mut row1 = Vec::new();
        if let Some(dev_id) = alert.device_id {
            row1.push(inline_btn("🔍 Lihat detail", format!("detail:{}", dev_id)));
        }
        row1.push(inline_btn("✅ Tandai aman", format!("wl_id:{}", alert.id)));
        let row2 = vec![inline_btn("🏠 Menu", "cmd:menu_new")];

        (
            msg,
            Some(ReplyMarkup::Inline(InlineKeyboardMarkup {
                inline_keyboard: vec![row1, row2],
            })),
        )
    } else if alert.alert_type == "device_online" || alert.alert_type == "device_offline" {
        let is_online = alert.alert_type == "device_online";
        let header = if is_online {
            "🟢 <b>Perangkat Terhubung WiFi</b>"
        } else {
            "⚪ <b>Perangkat Terputus dari WiFi</b>"
        };
        let mut msg = format!(
            "{}\n\n\
             📱 Perangkat: <b>{}</b> ({})\n\
             ℹ️ {}\n\
             🕒 Waktu: {}",
            header,
            html_escape(dev_name),
            html_escape(dev_ip),
            html_escape(&alert.message),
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
            row.push(inline_btn("🔍 Lihat detail", format!("detail:{}", dev_id)));
        }
        row.push(inline_btn("🏠 Menu", "cmd:menu_new"));
        (
            msg,
            Some(ReplyMarkup::Inline(InlineKeyboardMarkup {
                inline_keyboard: vec![row],
            })),
        )
    } else {
        let msg = format!(
            "🔔 <b>Notifikasi Monitor WiFi</b>\n\n{}\n🕒 Waktu: {}",
            html_escape(&alert.message),
            html_escape(&time_str),
        );
        let mut row = Vec::new();
        if let Some(dev_id) = alert.device_id {
            row.push(inline_btn("🔍 Lihat detail", format!("detail:{}", dev_id)));
        }
        row.push(inline_btn("🏠 Menu", "cmd:menu_new"));
        let kb = InlineKeyboardMarkup {
            inline_keyboard: vec![row],
        };
        (msg, Some(ReplyMarkup::Inline(kb)))
    };

    let mut sent_any = false;
    for chat_id in chat_ids {
        if let Err(e) = client.send_message(chat_id, &text, markup.clone()).await {
            tracing::warn!(chat_id = chat_id, error = %e, "Gagal mengirim notifikasi Telegram");
        } else {
            sent_any = true;
        }
    }

    if sent_any {
        let _ = crate::db::alerts::mark_telegram_sent(&state.db, alert.id).await;
    }
}

pub async fn handle_update(
    client: &TelegramClient,
    state: &AppState,
    session: &mut BotSessionState,
    upd: TgUpdate,
) {
    let allowed = resolve_allowed_chat_ids(state).await;

    if let Some(cb) = upd.callback_query {
        let chat_id = cb.message.as_ref().map(|m| m.chat.id).unwrap_or(0);
        let message_id = cb.message.as_ref().and_then(|m| m.message_id);
        if !allowed.contains(&chat_id) {
            tracing::debug!(chat_id = chat_id, "Mengabaikan callback dari akun non-admin");
            return;
        }
        handle_callback(
            client,
            state,
            session,
            chat_id,
            message_id,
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
        handle_command(client, state, session, chat_id, text.trim()).await;
    }
}

async fn send_or_edit_inline(
    client: &TelegramClient,
    chat_id: i64,
    message_id: Option<i64>,
    text: &str,
    keyboard: InlineKeyboardMarkup,
) {
    if let Some(mid) = message_id {
        if client
            .edit_message_text(chat_id, mid, text, Some(keyboard.clone()))
            .await
            .is_ok()
        {
            return;
        }
    }
    if let Err(e) = client
        .send_message(chat_id, text, Some(ReplyMarkup::Inline(keyboard)))
        .await
    {
        tracing::warn!(chat_id = chat_id, error = %e, "Gagal mengirim pesan inline Telegram");
    }
}

#[allow(clippy::too_many_arguments)]
async fn handle_callback(
    client: &TelegramClient,
    state: &AppState,
    session: &mut BotSessionState,
    chat_id: i64,
    message_id: Option<i64>,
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
                let _ = alerts::mark_domain_alerts_read(&state.db, &alert.domain).await;
                if let Ok(unread) = alerts::unread_count(&state.db).await {
                    state.broadcast(WsMessage::UnreadCount(unread));
                }
                let _ = client
                    .answer_callback(callback_id, "Domain ditambahkan ke daftar aman")
                    .await;
                let kb = InlineKeyboardMarkup {
                    inline_keyboard: vec![vec![inline_btn("🏠 Menu", "cmd:menu")]],
                };
                let _ = client
                    .send_message(
                        chat_id,
                        &format!(
                            "✅ Domain <code>{}</code> ditandai aman (masuk whitelist). Notifikasi untuk domain ini tidak akan muncul lagi.",
                            html_escape(&alert.domain)
                        ),
                        Some(ReplyMarkup::Inline(kb)),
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
        session.clear_search(chat_id);
        let _ = client
            .answer_callback(callback_id, "Memuat detail perangkat...")
            .await;
        let (reply, kb) = build_device_detail_view(state, dev_id, "all").await;
        let _ = client
            .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
            .await;
    } else if let Some(dev_str) = data.strip_prefix("detail_edit:") {
        let Ok(dev_id) = dev_str.parse::<i64>() else {
            let _ = client
                .answer_callback(callback_id, "ID perangkat tidak valid")
                .await;
            return;
        };
        session.clear_search(chat_id);
        let _ = client.answer_callback(callback_id, "Memuat perangkat...").await;
        let (reply, kb) = build_device_detail_view(state, dev_id, "all").await;
        send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
    } else if let Some(rest) = data.strip_prefix("dv:") {
        // Format: dv:<device_id>:<category> (kompatibel juga dengan format lama dv:<device_id>:<days>:<category>)
        let parts: Vec<&str> = rest.split(':').collect();
        let (dev_str, cat) = match parts.as_slice() {
            [d, c] => (*d, *c),
            [d, _days, c] => (*d, *c),
            _ => {
                let _ = client
                    .answer_callback(callback_id, "Format filter tidak valid")
                    .await;
                return;
            }
        };
        let Ok(dev_id) = dev_str.parse::<i64>() else {
            let _ = client.answer_callback(callback_id, "ID perangkat tidak valid").await;
            return;
        };
        session.clear_search(chat_id);
        let toast = if cat == "all" {
            "Memuat riwayat terbaru...".to_string()
        } else {
            format!("Filter: {}", category_label(cat))
        };
        let _ = client.answer_callback(callback_id, &toast).await;
        let (reply, kb) = build_device_detail_view(state, dev_id, cat).await;
        send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
    } else if let Some(rest) = data.strip_prefix("dh_ask:") {
        // Format: dh_ask:<device_id> (kompatibel juga dengan dh_ask:<device_id>:<days>)
        let dev_str = rest.split(':').next().unwrap_or("");
        let Ok(dev_id) = dev_str.parse::<i64>() else {
            let _ = client.answer_callback(callback_id, "ID perangkat tidak valid").await;
            return;
        };
        let _ = client.answer_callback(callback_id, "Pilih jenis hapus history").await;
        let (reply, kb) = build_clear_history_confirm_view(state, dev_id).await;
        send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
    } else if let Some(rest) = data.strip_prefix("dh_do:") {
        // Format: dh_do:<device_id>:<older_than_days_or_0> (kompatibel juga dengan 3 segmen lama)
        let parts: Vec<&str> = rest.split(':').collect();
        let Ok(dev_id) = parts.first().copied().unwrap_or("").parse::<i64>() else {
            let _ = client.answer_callback(callback_id, "ID perangkat tidak valid").await;
            return;
        };
        let older = parts
            .get(1)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        let older_opt = if older > 0 { Some(older) } else { None };
        match devices::clear_device_history(&state.db, dev_id, older_opt, true).await {
            Ok((del_ev, del_al)) => {
                if del_al > 0 {
                    if let Ok(unread) = alerts::unread_count(&state.db).await {
                        state.broadcast(WsMessage::UnreadCount(unread));
                    }
                }
                let _ = client
                    .answer_callback(
                        callback_id,
                        &format!("Terhapus {} log & {} alert", del_ev, del_al),
                    )
                    .await;
                let (mut reply, kb) = build_device_detail_view(state, dev_id, "all").await;
                reply.push_str(&format!(
                    "\n\n🧹 <i>Berhasil menghapus {} log DNS & {} alert.</i>",
                    del_ev, del_al
                ));
                send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
            }
            Err(e) => {
                tracing::warn!(error = %e, "Gagal hapus history perangkat dari Telegram");
                let _ = client.answer_callback(callback_id, "Gagal menghapus history").await;
            }
        }
    } else if data == "read_all" {
        session.clear_search(chat_id);
        match alerts::mark_all_read(&state.db).await {
            Ok(updated) => {
                state.broadcast(WsMessage::UnreadCount(0));
                let _ = client
                    .answer_callback(
                        callback_id,
                        &format!("{} alert ditandai dibaca", updated),
                    )
                    .await;
                let (reply, kb) = build_unread_alerts_view(state).await;
                send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
            }
            Err(e) => {
                tracing::warn!(error = %e, "Gagal menandai semua alert dibaca");
                let _ = client.answer_callback(callback_id, "Gagal memperbarui").await;
            }
        }
    } else if data == "cancel_search" {
        session.clear_search(chat_id);
        let _ = client.answer_callback(callback_id, "Kembali ke menu").await;
        let (reply, kb) = build_menu_view();
        send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
    } else if let Some(action) = data.strip_prefix("cmd:") {
        match action {
            "menu" => {
                session.clear_search(chat_id);
                let _ = client.answer_callback(callback_id, "Menu utama").await;
                let (reply, kb) = build_menu_view();
                send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
            }
            "menu_new" => {
                session.clear_search(chat_id);
                let _ = client.answer_callback(callback_id, "Membuka menu...").await;
                let (reply, kb) = build_menu_view();
                let _ = client
                    .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
                    .await;
            }
            "status" => {
                session.clear_search(chat_id);
                let _ = client.answer_callback(callback_id, "Memuat status...").await;
                let (reply, kb) = build_status_view(state).await;
                send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
            }
            "perangkat" => {
                session.clear_search(chat_id);
                let _ = client
                    .answer_callback(callback_id, "Memuat daftar perangkat...")
                    .await;
                let (reply, kb) = build_devices_view(state).await;
                send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
            }
            "hariini" => {
                session.clear_search(chat_id);
                let _ = client
                    .answer_callback(callback_id, "Memuat ringkasan hari ini...")
                    .await;
                let (reply, kb) = build_today_view(state).await;
                send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
            }
            "alert" => {
                session.clear_search(chat_id);
                let _ = client.answer_callback(callback_id, "Memuat alert...").await;
                let (reply, kb) = build_unread_alerts_view(state).await;
                send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
            }
            "cari" => {
                session.start_search(chat_id);
                let _ = client
                    .answer_callback(callback_id, "Ketik domain yang ingin dicari")
                    .await;
                let (reply, kb) = build_search_prompt_view();
                send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
            }
            _ => {
                let _ = client.answer_callback(callback_id, "Aksi tidak dikenal").await;
            }
        }
    }
}

async fn handle_command(
    client: &TelegramClient,
    state: &AppState,
    session: &mut BotSessionState,
    chat_id: i64,
    text: &str,
) {
    // 1. Kompatibilitas tombol keyboard lama (jika masih tampil di client user)
    let matched_btn = match text {
        BTN_MENU => {
            session.clear_search(chat_id);
            Some(build_menu_view())
        }
        BTN_STATUS => {
            session.clear_search(chat_id);
            Some(build_status_view(state).await)
        }
        BTN_DEVICES => {
            session.clear_search(chat_id);
            Some(build_devices_view(state).await)
        }
        BTN_TODAY => {
            session.clear_search(chat_id);
            Some(build_today_view(state).await)
        }
        BTN_ALERTS => {
            session.clear_search(chat_id);
            Some(build_unread_alerts_view(state).await)
        }
        BTN_SEARCH => {
            session.start_search(chat_id);
            Some(build_search_prompt_view())
        }
        _ => None,
    };

    if let Some((reply, kb)) = matched_btn {
        let _ = client
            .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
            .await;
        return;
    }

    // 2. Jika sedang dalam mode input pencarian domain (tanpa perlu ketik /cari)
    if !text.starts_with('/') && !text.is_empty() && session.take_active_search(chat_id) {
        let (reply, kb) = build_search_view(state, text).await;
        if let Err(e) = client
            .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
            .await
        {
            tracing::warn!(chat_id = chat_id, error = %e, "Gagal mengirim hasil pencarian Telegram");
        }
        return;
    }

    // 3. Parsing slash commands
    let mut parts = text.splitn(2, char::is_whitespace);
    let raw_cmd = parts.next().unwrap_or("");
    let cmd = raw_cmd
        .split('@')
        .next()
        .unwrap_or(raw_cmd)
        .to_ascii_lowercase();
    let arg = parts.next().unwrap_or("").trim();

    let (reply, kb) = match cmd.as_str() {
        "/start" | "/menu" | "/help" | "/batal" => {
            session.clear_search(chat_id);
            build_menu_view()
        }
        "/status" => {
            session.clear_search(chat_id);
            build_status_view(state).await
        }
        "/perangkat" => {
            session.clear_search(chat_id);
            build_devices_view(state).await
        }
        "/hariini" => {
            session.clear_search(chat_id);
            build_today_view(state).await
        }
        "/alert" => {
            session.clear_search(chat_id);
            build_unread_alerts_view(state).await
        }
        "/cari" => {
            if arg.is_empty() {
                session.start_search(chat_id);
                build_search_prompt_view()
            } else {
                session.clear_search(chat_id);
                build_search_view(state, arg).await
            }
        }
        _ => {
            session.clear_search(chat_id);
            build_menu_view()
        }
    };

    if let Err(e) = client
        .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
        .await
    {
        tracing::warn!(chat_id = chat_id, error = %e, "Gagal membalas perintah Telegram");
    }
}

fn build_search_prompt_view() -> (String, InlineKeyboardMarkup) {
    let text = "🔎 <b>Cari Domain</b>\n\n\
        Ketik dan kirim nama domain atau kata kunci yang ingin dicari \
        (contoh: <code>youtube.com</code> atau <code>slot</code>)."
        .to_string();
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![inline_btn("🏠 Kembali ke Menu", "cancel_search")]],
    };
    (text, kb)
}

async fn build_status_view(state: &AppState) -> (String, InlineKeyboardMarkup) {
    let text = build_status_text(state).await;
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![
            vec![
                inline_btn("🔄 Refresh", "cmd:status"),
                inline_btn("📱 Perangkat", "cmd:perangkat"),
            ],
            vec![inline_btn("🏠 Menu", "cmd:menu")],
        ],
    };
    (text, kb)
}

async fn build_devices_view(state: &AppState) -> (String, InlineKeyboardMarkup) {
    let today_iso = today_start_utc_iso();
    match devices::list_device_summaries(&state.db, &today_iso).await {
        Ok(list) => {
            if list.is_empty() {
                let kb = InlineKeyboardMarkup {
                    inline_keyboard: vec![vec![
                        inline_btn("🔄 Refresh", "cmd:perangkat"),
                        inline_btn("🏠 Menu", "cmd:menu"),
                    ]],
                };
                return ("Belum ada perangkat yang tercatat.".to_string(), kb);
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
            lines.push("\n<i>Tap tombol perangkat di bawah untuk melihat detail:</i>".to_string());

            // Tombol detail cepat untuk hingga 8 perangkat teratas (2 kolom per baris)
            let mut rows: Vec<Vec<InlineKeyboardButton>> = Vec::new();
            let mut current_row: Vec<InlineKeyboardButton> = Vec::new();
            for item in list.iter().take(8) {
                let dot = if item.is_online { "🟢" } else { "⚪" };
                let raw_name = if item.is_named {
                    item.display_name.as_str()
                } else {
                    item.device.last_ip.as_str()
                };
                let label = format!("{} {}", dot, truncate_label(raw_name, 16));
                current_row.push(inline_btn(label, format!("detail_edit:{}", item.device.id)));
                if current_row.len() == 2 {
                    rows.push(std::mem::take(&mut current_row));
                }
            }
            if !current_row.is_empty() {
                rows.push(current_row);
            }
            rows.push(vec![
                inline_btn("🔄 Refresh", "cmd:perangkat"),
                inline_btn("🏠 Menu", "cmd:menu"),
            ]);

            (
                lines.join("\n"),
                InlineKeyboardMarkup {
                    inline_keyboard: rows,
                },
            )
        }
        Err(e) => (
            format!("Gagal memuat perangkat: {}", html_escape(&e.to_string())),
            InlineKeyboardMarkup {
                inline_keyboard: vec![vec![
                    inline_btn("🔄 Coba Lagi", "cmd:perangkat"),
                    inline_btn("🏠 Menu", "cmd:menu"),
                ]],
            },
        ),
    }
}

async fn build_today_view(state: &AppState) -> (String, InlineKeyboardMarkup) {
    let text = build_today_text(state).await;
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![
            vec![
                inline_btn("🔄 Refresh", "cmd:hariini"),
                inline_btn("🔔 Alert", "cmd:alert"),
            ],
            vec![inline_btn("🏠 Menu", "cmd:menu")],
        ],
    };
    (text, kb)
}

async fn build_unread_alerts_view(state: &AppState) -> (String, InlineKeyboardMarkup) {
    let filter = AlertFilter {
        device_id: None,
        category: None,
        unread_only: true,
        limit: 10,
        offset: 0,
    };
    match alerts::list_alerts(&state.db, &filter).await {
        Ok((items, total)) => {
            if items.is_empty() {
                let kb = InlineKeyboardMarkup {
                    inline_keyboard: vec![vec![
                        inline_btn("🔄 Refresh", "cmd:alert"),
                        inline_btn("🏠 Menu", "cmd:menu"),
                    ]],
                };
                return (
                    "✅ <b>Tidak ada alert yang belum dibaca.</b>".to_string(),
                    kb,
                );
            }

            let mut lines = vec![format!("🔔 <b>Alert Belum Dibaca ({})</b>\n", total)];
            for a in &items {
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
                if a.alert_type == "category" {
                    lines.push(format!(
                        "• <b>{}</b> — {}{}: <code>{}</code> ({}x, {})",
                        html_escape(dev),
                        html_escape(category_label(&a.category)),
                        dugaan,
                        html_escape(&a.domain),
                        a.hit_count,
                        html_escape(&format_local_time(&a.updated_at))
                    ));
                } else {
                    lines.push(format!(
                        "• [{}] {} ({})",
                        html_escape(&a.alert_type),
                        html_escape(&a.message),
                        html_escape(&format_local_time(&a.updated_at))
                    ));
                }
            }
            if total > items.len() as i64 {
                lines.push(format!(
                    "\n<i>Menampilkan {} dari {} alert belum dibaca.</i>",
                    items.len(),
                    total
                ));
            }

            let kb = InlineKeyboardMarkup {
                inline_keyboard: vec![
                    vec![inline_btn("✅ Tandai Semua Dibaca", "read_all")],
                    vec![
                        inline_btn("🔄 Refresh", "cmd:alert"),
                        inline_btn("🏠 Menu", "cmd:menu"),
                    ],
                ],
            };
            (lines.join("\n"), kb)
        }
        Err(e) => (
            format!("Gagal memuat alert: {}", html_escape(&e.to_string())),
            InlineKeyboardMarkup {
                inline_keyboard: vec![vec![
                    inline_btn("🔄 Coba Lagi", "cmd:alert"),
                    inline_btn("🏠 Menu", "cmd:menu"),
                ]],
            },
        ),
    }
}

async fn build_search_view(state: &AppState, query: &str) -> (String, InlineKeyboardMarkup) {
    let text = build_search_text(state, query).await;
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![
            inline_btn("🔎 Cari Lagi", "cmd:cari"),
            inline_btn("🏠 Menu", "cmd:menu"),
        ]],
    };
    (text, kb)
}

fn short_cat_btn_label(cat: &str, count: i64, active: bool) -> String {
    let base = match cat {
        "pornografi" => "🔞 Porn",
        "judi_online" => "🎰 Judol",
        "malware_phishing" => "☠️ Malware",
        "sosmed" => "💬 Sosmed",
        "game" => "🎮 Game",
        "streaming" => "📺 Stream",
        _ => "🌐 Lainnya",
    };
    let prefix = if active { "• " } else { "" };
    if count > 0 {
        format!("{}{} ({})", prefix, base, count)
    } else {
        format!("{}{}", prefix, base)
    }
}

async fn build_clear_history_confirm_view(
    state: &AppState,
    device_id: i64,
) -> (String, InlineKeyboardMarkup) {
    let name = match devices::get_device_by_id(&state.db, device_id).await {
        Ok(Some(dev)) => devices::display_name(&dev),
        _ => format!("ID {}", device_id),
    };
    let text = format!(
        "🗑 <b>Hapus History Perangkat: {}</b>\n\n\
         Pilih rentang log yang ingin dihapus untuk meringankan database server:",
        html_escape(&name)
    );
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![
            vec![inline_btn(
                "⚠️ Hapus Log > 7 Hari",
                format!("dh_do:{}:7", device_id),
            )],
            vec![inline_btn(
                "🔥 Hapus SEMUA History Perangkat Ini",
                format!("dh_do:{}:0", device_id),
            )],
            vec![inline_btn("⬅️ Batal", format!("dv:{}:all", device_id))],
        ],
    };
    (text, kb)
}

async fn build_device_detail_view(
    state: &AppState,
    device_id: i64,
    category: &str,
) -> (String, InlineKeyboardMarkup) {
    let Ok(Some(dev)) = devices::get_device_by_id(&state.db, device_id).await else {
        return (
            "Perangkat tidak ditemukan.".to_string(),
            InlineKeyboardMarkup {
                inline_keyboard: vec![vec![
                    inline_btn("⬅️ Perangkat", "cmd:perangkat"),
                    inline_btn("🏠 Menu", "cmd:menu"),
                ]],
            },
        );
    };

    let cat_opt = if category == "all" || category.is_empty() {
        None
    } else {
        Some(category)
    };
    let retention_days = state.config.retention.default_days.clamp(1, 365);
    let analytics =
        devices::get_device_analytics_range(&state.db, device_id, retention_days, None, cat_opt)
            .await
            .ok();

    let name = devices::display_name(&dev);
    let mac = dev.mac.as_deref().unwrap_or("-");
    let max_logs = state.config.retention.max_logs_per_device;

    let mut lines = vec![
        format!("📱 <b>Detail Perangkat: {}</b>", html_escape(&name)),
        format!(
            "IP: <code>{}</code> | MAC: <code>{}</code>",
            html_escape(&dev.last_ip),
            html_escape(mac)
        ),
    ];

    let mut cat_counts: HashMap<String, i64> = HashMap::new();
    if let Some(ref an) = analytics {
        for c in &an.categories {
            cat_counts.insert(c.category.clone(), c.count);
        }
        if max_logs > 0 {
            lines.push(format!(
                "📊 Total query: <b>{}</b> ({}/{} baris log)",
                an.total_queries, an.stored_rows, max_logs
            ));
        } else {
            lines.push(format!(
                "📊 Total query: <b>{}</b> ({} baris log)",
                an.total_queries, an.stored_rows
            ));
        }

        if let Some(active_cat) = cat_opt {
            lines.push(format!(
                "🏷️ Filter kategori: <b>{}</b>",
                html_escape(category_label(active_cat))
            ));
        } else if !an.categories.is_empty() {
            let cat_str: Vec<String> = an
                .categories
                .iter()
                .take(6)
                .map(|c| format!("{}: {}", category_label(&c.category), c.count))
                .collect();
            lines.push(format!("🏷️ Kategori: {}", html_escape(&cat_str.join(", "))));
        }

        if an.top_domains.is_empty() {
            if let Some(active_cat) = cat_opt {
                lines.push(format!(
                    "\n<i>Tidak ada riwayat kategori {} yang tersimpan.</i>",
                    html_escape(category_label(active_cat)),
                ));
            } else {
                lines.push("\n<i>Belum ada riwayat domain yang tersimpan.</i>".to_string());
            }
        } else {
            let heading = match cat_opt {
                Some(c) => format!(
                    "\n<b>Riwayat terbaru [{}]:</b>",
                    html_escape(category_label(c))
                ),
                None => "\n<b>Domain terbaru:</b>".to_string(),
            };
            lines.push(heading);
            for d in an.top_domains.iter().take(12) {
                let dugaan = if d.category_source == "keyword" {
                    " [dugaan]"
                } else {
                    ""
                };
                if cat_opt.is_some() {
                    lines.push(format!(
                        "• <code>{}</code>{} ({}x, {})",
                        html_escape(&d.domain),
                        dugaan,
                        d.hits,
                        html_escape(&format_local_time(&d.last_seen))
                    ));
                } else {
                    lines.push(format!(
                        "• <code>{}</code> [{}]{} ({}x, {})",
                        html_escape(&d.domain),
                        html_escape(category_label(&d.category)),
                        dugaan,
                        d.hits,
                        html_escape(&format_local_time(&d.last_seen))
                    ));
                }
            }
        }
    }

    lines.push("\n<i>Tap kategori di bawah untuk melihat history terbarunya:</i>".to_string());

    let active_cat_key = cat_opt.unwrap_or("all");
    let mut rows: Vec<Vec<InlineKeyboardButton>> = vec![
        // Row 1: Kategori berbahaya (Porn, Judol, Malware)
        vec![
            inline_btn(
                short_cat_btn_label(
                    "pornografi",
                    cat_counts.get("pornografi").copied().unwrap_or(0),
                    active_cat_key == "pornografi",
                ),
                format!("dv:{}:pornografi", device_id),
            ),
            inline_btn(
                short_cat_btn_label(
                    "judi_online",
                    cat_counts.get("judi_online").copied().unwrap_or(0),
                    active_cat_key == "judi_online",
                ),
                format!("dv:{}:judi_online", device_id),
            ),
            inline_btn(
                short_cat_btn_label(
                    "malware_phishing",
                    cat_counts.get("malware_phishing").copied().unwrap_or(0),
                    active_cat_key == "malware_phishing",
                ),
                format!("dv:{}:malware_phishing", device_id),
            ),
        ],
        // Row 2: Kategori umum (Sosmed, Game, Streaming)
        vec![
            inline_btn(
                short_cat_btn_label(
                    "sosmed",
                    cat_counts.get("sosmed").copied().unwrap_or(0),
                    active_cat_key == "sosmed",
                ),
                format!("dv:{}:sosmed", device_id),
            ),
            inline_btn(
                short_cat_btn_label(
                    "game",
                    cat_counts.get("game").copied().unwrap_or(0),
                    active_cat_key == "game",
                ),
                format!("dv:{}:game", device_id),
            ),
            inline_btn(
                short_cat_btn_label(
                    "streaming",
                    cat_counts.get("streaming").copied().unwrap_or(0),
                    active_cat_key == "streaming",
                ),
                format!("dv:{}:streaming", device_id),
            ),
        ],
    ];

    if active_cat_key != "all" {
        rows.push(vec![
            inline_btn("📋 Semua Kategori", format!("dv:{}:all", device_id)),
            inline_btn("🗑 Hapus History", format!("dh_ask:{}", device_id)),
        ]);
    } else {
        rows.push(vec![
            inline_btn("🔄 Refresh", format!("dv:{}:all", device_id)),
            inline_btn("🗑 Hapus History", format!("dh_ask:{}", device_id)),
        ]);
    }

    rows.push(vec![
        inline_btn("⬅️ Perangkat", "cmd:perangkat"),
        inline_btn("🏠 Menu", "cmd:menu"),
    ]);

    (
        lines.join("\n"),
        InlineKeyboardMarkup {
            inline_keyboard: rows,
        },
    )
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
            "📊 <b>Status Sistem Monitor WiFi</b>\n\n\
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inline_menu_and_commands() {
        let (_text, kb) = build_menu_view();
        assert_eq!(kb.inline_keyboard.len(), 3);
        let callbacks: Vec<_> = kb
            .inline_keyboard
            .iter()
            .flatten()
            .filter_map(|b| b.callback_data.as_deref())
            .collect();
        assert_eq!(
            callbacks,
            vec!["cmd:status", "cmd:perangkat", "cmd:hariini", "cmd:alert", "cmd:cari"]
        );

        let cmds = default_bot_commands();
        assert_eq!(cmds[0].command, "menu");
        assert!(cmds.iter().any(|c| c.command == "alert"));
    }

    #[test]
    fn test_search_session_and_truncate() {
        let mut session = BotSessionState::default();
        assert!(!session.take_active_search(100));

        session.start_search(100);
        assert!(session.take_active_search(100));
        assert!(!session.take_active_search(100));

        session.start_search(200);
        session.clear_search(200);
        assert!(!session.take_active_search(200));

        assert_eq!(truncate_label("HP Ayah", 16), "HP Ayah");
        assert_eq!(truncate_label("Perangkat Sangat Panjang Sekali", 10), "Perangkat…");
    }
}
