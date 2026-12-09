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
        BotCommand, InlineKeyboardButton, InlineKeyboardMarkup, KeyboardButton,
        ReplyKeyboardMarkup, ReplyMarkup, TelegramClient, TgUpdate,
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
            description: "Tampilkan tombol menu utama".to_string(),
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
        BotCommand {
            command: "help".to_string(),
            description: "Panduan perintah bot".to_string(),
        },
    ]
}

pub fn main_reply_keyboard() -> ReplyMarkup {
    ReplyMarkup::Reply(ReplyKeyboardMarkup {
        keyboard: vec![
            vec![
                KeyboardButton {
                    text: BTN_STATUS.to_string(),
                },
                KeyboardButton {
                    text: BTN_DEVICES.to_string(),
                },
            ],
            vec![
                KeyboardButton {
                    text: BTN_TODAY.to_string(),
                },
                KeyboardButton {
                    text: BTN_ALERTS.to_string(),
                },
            ],
            vec![
                KeyboardButton {
                    text: BTN_SEARCH.to_string(),
                },
                KeyboardButton {
                    text: BTN_MENU.to_string(),
                },
            ],
        ],
        resize_keyboard: true,
        is_persistent: true,
    })
}

fn inline_btn(text: impl Into<String>, callback_data: impl Into<String>) -> InlineKeyboardButton {
    InlineKeyboardButton {
        text: text.into(),
        callback_data: Some(callback_data.into()),
    }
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

        let mut row = Vec::new();
        if let Some(dev_id) = alert.device_id {
            row.push(inline_btn("🔍 Lihat detail", format!("detail:{}", dev_id)));
        }
        row.push(inline_btn("✅ Tandai aman", format!("wl_id:{}", alert.id)));

        (
            msg,
            Some(ReplyMarkup::Inline(InlineKeyboardMarkup {
                inline_keyboard: vec![row],
            })),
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
                if let Ok(unread) = alerts::unread_count(&state.db).await {
                    state.broadcast(WsMessage::UnreadCount(unread));
                }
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
        session.clear_search(chat_id);
        let _ = client
            .answer_callback(callback_id, "Memuat detail perangkat...")
            .await;
        let (reply, kb) = build_device_detail_view(state, dev_id).await;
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
        let _ = client.answer_callback(callback_id, "Diperbarui").await;
        let (reply, kb) = build_device_detail_view(state, dev_id).await;
        send_or_edit_inline(client, chat_id, message_id, &reply, kb).await;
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
        let _ = client.answer_callback(callback_id, "Pencarian dibatalkan").await;
        let kb = InlineKeyboardMarkup {
            inline_keyboard: vec![vec![
                inline_btn("📊 Status", "cmd:status"),
                inline_btn("📱 Perangkat", "cmd:perangkat"),
            ]],
        };
        send_or_edit_inline(
            client,
            chat_id,
            message_id,
            "Pencarian dibatalkan. Silakan pilih menu di bawah.",
            kb,
        )
        .await;
    } else if let Some(action) = data.strip_prefix("cmd:") {
        match action {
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
                let _ = client
                    .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
                    .await;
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
    // 1. Cek tombol menu persistent keyboard terlebih dahulu
    match text {
        BTN_MENU => {
            session.clear_search(chat_id);
            let _ = client
                .send_message(chat_id, &build_menu_text(), Some(main_reply_keyboard()))
                .await;
            return;
        }
        BTN_STATUS => {
            session.clear_search(chat_id);
            let (reply, kb) = build_status_view(state).await;
            let _ = client
                .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
                .await;
            return;
        }
        BTN_DEVICES => {
            session.clear_search(chat_id);
            let (reply, kb) = build_devices_view(state).await;
            let _ = client
                .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
                .await;
            return;
        }
        BTN_TODAY => {
            session.clear_search(chat_id);
            let (reply, kb) = build_today_view(state).await;
            let _ = client
                .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
                .await;
            return;
        }
        BTN_ALERTS => {
            session.clear_search(chat_id);
            let (reply, kb) = build_unread_alerts_view(state).await;
            let _ = client
                .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
                .await;
            return;
        }
        BTN_SEARCH => {
            session.start_search(chat_id);
            let (reply, kb) = build_search_prompt_view();
            let _ = client
                .send_message(chat_id, &reply, Some(ReplyMarkup::Inline(kb)))
                .await;
            return;
        }
        _ => {}
    }

    // 2. Cek apakah sedang dalam mode input pencarian domain (tanpa harus ketik /cari)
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

    let (reply, markup) = match cmd.as_str() {
        "/start" | "/menu" | "/help" => {
            session.clear_search(chat_id);
            (build_menu_text(), Some(main_reply_keyboard()))
        }
        "/batal" => {
            session.clear_search(chat_id);
            (
                "Aksi dibatalkan. Silakan pilih tombol menu di bawah.".to_string(),
                Some(main_reply_keyboard()),
            )
        }
        "/status" => {
            session.clear_search(chat_id);
            let (r, kb) = build_status_view(state).await;
            (r, Some(ReplyMarkup::Inline(kb)))
        }
        "/perangkat" => {
            session.clear_search(chat_id);
            let (r, kb) = build_devices_view(state).await;
            (r, Some(ReplyMarkup::Inline(kb)))
        }
        "/hariini" => {
            session.clear_search(chat_id);
            let (r, kb) = build_today_view(state).await;
            (r, Some(ReplyMarkup::Inline(kb)))
        }
        "/alert" => {
            session.clear_search(chat_id);
            let (r, kb) = build_unread_alerts_view(state).await;
            (r, Some(ReplyMarkup::Inline(kb)))
        }
        "/cari" => {
            if arg.is_empty() {
                session.start_search(chat_id);
                let (r, kb) = build_search_prompt_view();
                (r, Some(ReplyMarkup::Inline(kb)))
            } else {
                session.clear_search(chat_id);
                let (r, kb) = build_search_view(state, arg).await;
                (r, Some(ReplyMarkup::Inline(kb)))
            }
        }
        _ => (
            "Perintah tidak dikenali. Gunakan tombol menu di bawah atau ketik /menu.".to_string(),
            Some(main_reply_keyboard()),
        ),
    };

    if let Err(e) = client.send_message(chat_id, &reply, markup).await {
        tracing::warn!(chat_id = chat_id, error = %e, "Gagal membalas perintah Telegram");
    }
}

fn build_menu_text() -> String {
    "📡 <b>Menu WiFi Monitor Rumah</b>\n\n\
     Silakan tekan tombol menu di bawah (tidak perlu mengetik manual):\n\
     • <b>📊 Status</b> — kondisi sistem & perangkat online\n\
     • <b>📱 Perangkat</b> — daftar perangkat & tombol detail\n\
     • <b>🚨 Hari Ini</b> — ringkasan pelanggaran hari ini\n\
     • <b>🔔 Alert</b> — notifikasi belum dibaca & tandai dibaca\n\
     • <b>🔎 Cari Domain</b> — cek siapa yang membuka domain tertentu"
        .to_string()
}

fn build_search_prompt_view() -> (String, InlineKeyboardMarkup) {
    let text = "🔎 <b>Cari Domain</b>\n\n\
        Silakan kirim nama domain atau kata kunci yang ingin dicari \
        (contoh: <code>youtube.com</code> atau <code>slot</code>).\n\n\
        <i>Tekan tombol menu lain atau Batal untuk keluar dari mode cari.</i>"
        .to_string();
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![inline_btn("❌ Batal", "cancel_search")]],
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
            vec![
                inline_btn("🚨 Hari Ini", "cmd:hariini"),
                inline_btn("🔔 Alert", "cmd:alert"),
            ],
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
                        inline_btn("📊 Status", "cmd:status"),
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
                inline_btn("📊 Status", "cmd:status"),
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
                inline_keyboard: vec![vec![inline_btn("🔄 Coba Lagi", "cmd:perangkat")]],
            },
        ),
    }
}

async fn build_today_view(state: &AppState) -> (String, InlineKeyboardMarkup) {
    let text = build_today_text(state).await;
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![
            inline_btn("🔄 Refresh", "cmd:hariini"),
            inline_btn("🔔 Alert", "cmd:alert"),
        ]],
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
                        inline_btn("📊 Status", "cmd:status"),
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
                        inline_btn("📊 Status", "cmd:status"),
                    ],
                ],
            };
            (lines.join("\n"), kb)
        }
        Err(e) => (
            format!("Gagal memuat alert: {}", html_escape(&e.to_string())),
            InlineKeyboardMarkup {
                inline_keyboard: vec![vec![inline_btn("🔄 Coba Lagi", "cmd:alert")]],
            },
        ),
    }
}

async fn build_search_view(state: &AppState, query: &str) -> (String, InlineKeyboardMarkup) {
    let text = build_search_text(state, query).await;
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![
            inline_btn("🔎 Cari Lagi", "cmd:cari"),
            inline_btn("📊 Status", "cmd:status"),
        ]],
    };
    (text, kb)
}

async fn build_device_detail_view(
    state: &AppState,
    device_id: i64,
) -> (String, InlineKeyboardMarkup) {
    let text = build_device_detail_text(state, device_id).await;
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![
            inline_btn("🔄 Refresh", format!("detail_edit:{}", device_id)),
            inline_btn("⬅️ Perangkat", "cmd:perangkat"),
        ]],
    };
    (text, kb)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reply_keyboard_serialization_and_commands() {
        let val = serde_json::to_value(main_reply_keyboard()).expect("serialize reply keyboard");
        assert_eq!(val["resize_keyboard"], true);
        assert_eq!(val["is_persistent"], true);
        assert_eq!(val["keyboard"].as_array().unwrap().len(), 3);

        let cmds = default_bot_commands();
        assert!(cmds.iter().any(|c| c.command == "menu"));
        assert!(cmds.iter().any(|c| c.command == "alert"));
    }

    #[test]
    fn test_search_session_and_truncate() {
        let mut session = BotSessionState::default();
        assert!(!session.take_active_search(100));

        session.start_search(100);
        assert!(session.take_active_search(100));
        // Second call should be false because it was consumed
        assert!(!session.take_active_search(100));

        session.start_search(200);
        session.clear_search(200);
        assert!(!session.take_active_search(200));

        assert_eq!(truncate_label("HP Ayah", 16), "HP Ayah");
        assert_eq!(truncate_label("Perangkat Sangat Panjang Sekali", 10), "Perangkat…");
    }
}
