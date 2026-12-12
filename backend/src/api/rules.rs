use crate::{
    classifier,
    db::{alerts, rules},
    error::{AppError, AppResult},
    jobs,
    state::{AppState, WsMessage},
    telegram::commands::resolve_allowed_chat_ids,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct RulesOverviewResponse {
    pub categories: Vec<crate::db::models::CategoryRule>,
    pub domain_rules: Vec<crate::db::models::DomainRule>,
    pub blocklist_sources: Vec<crate::db::models::BlocklistSource>,
    pub schedules: Vec<crate::db::models::Schedule>,
    pub settings: HashMap<String, String>,
    pub telegram_configured: bool,
    pub classifier_stats: ClassifierStatsDto,
}

#[derive(Debug, Serialize)]
pub struct ClassifierStatsDto {
    pub whitelist_count: usize,
    pub manual_rules_count: usize,
    pub blocklist_domains_count: usize,
    pub keywords_count: usize,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCategoryRequest {
    pub is_monitored: Option<bool>,
    pub notify_dashboard: Option<bool>,
    pub notify_telegram: Option<bool>,
    pub is_blocked: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDomainRuleRequest {
    pub pattern: String,
    pub category: Option<String>,
    pub rule_type: String, // "whitelist" | "blacklist" | "custom"
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBlocklistRequest {
    pub name: String,
    pub url: String,
    pub category: String,
    pub enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ToggleBlocklistRequest {
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSettingsRequest {
    pub settings: HashMap<String, String>,
}

pub async fn get_overview(State(state): State<AppState>) -> AppResult<Json<RulesOverviewResponse>> {
    let categories = rules::list_categories(&state.db).await?;
    let domain_rules = rules::list_domain_rules(&state.db).await?;
    let blocklist_sources = rules::list_blocklist_sources(&state.db).await?;
    let schedules = rules::list_schedules(&state.db).await?;
    let settings = rules::get_all_settings(&state.db).await?;
    let (wl, mr, bl, kw) = {
        let clf = state.classifier.read().await;
        clf.stats()
    };

    Ok(Json(RulesOverviewResponse {
        categories,
        domain_rules,
        blocklist_sources,
        schedules,
        settings,
        telegram_configured: !state.config.telegram_bot_token.trim().is_empty(),
        classifier_stats: ClassifierStatsDto {
            whitelist_count: wl,
            manual_rules_count: mr,
            blocklist_domains_count: bl,
            keywords_count: kw,
        },
    }))
}

pub async fn update_category(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateCategoryRequest>,
) -> AppResult<Json<crate::db::models::CategoryRule>> {
    let updated = rules::update_category(
        &state.db,
        &id,
        body.is_monitored,
        body.notify_dashboard,
        body.notify_telegram,
        body.is_blocked,
    )
    .await?
    .ok_or_else(|| AppError::NotFound("Kategori tidak ditemukan".to_string()))?;

    Ok(Json(updated))
}

pub async fn add_domain_rule(
    State(state): State<AppState>,
    Json(body): Json<CreateDomainRuleRequest>,
) -> AppResult<Json<crate::db::models::DomainRule>> {
    let pattern = classifier::normalize_domain(&body.pattern);
    if pattern.is_empty() || !pattern.contains('.') {
        return Err(AppError::BadRequest(
            "Masukkan nama domain yang valid (contoh: example.com)".to_string(),
        ));
    }
    if !matches!(body.rule_type.as_str(), "whitelist" | "blacklist" | "custom") {
        return Err(AppError::BadRequest(
            "rule_type harus whitelist, blacklist, atau custom".to_string(),
        ));
    }

    let category = if body.rule_type == "whitelist" {
        "lainnya".to_string()
    } else {
        body.category.unwrap_or_else(|| "pornografi".to_string())
    };

    let created = rules::upsert_domain_rule(
        &state.db,
        &pattern,
        &category,
        &body.rule_type,
        body.note.as_deref(),
    )
    .await?;

    classifier::reload_classifier(&state.db, &state.config, &state.classifier)
        .await
        .map_err(AppError::Internal)?;

    if body.rule_type == "whitelist" {
        let _ = alerts::mark_domain_alerts_read(&state.db, &pattern).await;
        if let Ok(unread) = alerts::unread_count(&state.db).await {
            state.broadcast(WsMessage::UnreadCount(unread));
        }
    }

    Ok(Json(created))
}

pub async fn delete_domain_rule(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> AppResult<Json<serde_json::Value>> {
    let ok = rules::delete_domain_rule(&state.db, id).await?;
    if !ok {
        return Err(AppError::NotFound("Aturan domain tidak ditemukan".to_string()));
    }
    classifier::reload_classifier(&state.db, &state.config, &state.classifier)
        .await
        .map_err(AppError::Internal)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn add_blocklist(
    State(state): State<AppState>,
    Json(body): Json<CreateBlocklistRequest>,
) -> AppResult<Json<crate::db::models::BlocklistSource>> {
    if body.name.trim().is_empty() || !body.url.trim().starts_with("http") {
        return Err(AppError::BadRequest(
            "Nama dan URL http(s) sumber blocklist wajib diisi".to_string(),
        ));
    }
    let created = rules::add_blocklist_source(
        &state.db,
        &body.name,
        &body.url,
        &body.category,
        body.enabled.unwrap_or(true),
    )
    .await?;
    Ok(Json(created))
}

pub async fn toggle_blocklist(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<ToggleBlocklistRequest>,
) -> AppResult<Json<serde_json::Value>> {
    let ok = rules::toggle_blocklist_source(&state.db, id, body.enabled).await?;
    if !ok {
        return Err(AppError::NotFound("Sumber blocklist tidak ditemukan".to_string()));
    }
    classifier::reload_classifier(&state.db, &state.config, &state.classifier)
        .await
        .map_err(AppError::Internal)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn delete_blocklist(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> AppResult<Json<serde_json::Value>> {
    let ok = rules::delete_blocklist_source(&state.db, id).await?;
    if !ok {
        return Err(AppError::NotFound("Sumber blocklist tidak ditemukan".to_string()));
    }
    let _ = std::fs::remove_file(classifier::updater::cache_file_for_source(
        &state.config.blocklist_cache_dir,
        id,
    ));
    classifier::reload_classifier(&state.db, &state.config, &state.classifier)
        .await
        .map_err(AppError::Internal)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn refresh_blocklists(
    State(state): State<AppState>,
) -> AppResult<Json<serde_json::Value>> {
    jobs::run_blocklist_refresh_once(&state).await;
    let sources = rules::list_blocklist_sources(&state.db).await?;
    Ok(Json(serde_json::json!({ "ok": true, "sources": sources })))
}

pub async fn update_settings(
    State(state): State<AppState>,
    Json(body): Json<UpdateSettingsRequest>,
) -> AppResult<Json<HashMap<String, String>>> {
    for (k, v) in body.settings {
        let allowed = matches!(
            k.as_str(),
            "retention_days"
                | "collector_interval_secs"
                | "alert_dedup_minutes"
                | "telegram_enabled"
                | "telegram_admin_chat_ids"
                | "sound_enabled"
                | "tab_flash_enabled"
                | "alert_on_new_device"
                | "alert_on_device_online"
                | "alert_on_device_offline"
                | "device_offline_minutes"
                | "alert_on_randomized_mac"
                | "alert_on_collector_error"
                | "alert_on_bypass"
                | "alert_on_server_health"
        );
        if allowed {
            rules::set_setting(&state.db, &k, v.trim()).await?;
        }
    }
    let all = rules::get_all_settings(&state.db).await?;
    Ok(Json(all))
}

pub async fn test_telegram(
    State(state): State<AppState>,
) -> AppResult<Json<serde_json::Value>> {
    if state.config.telegram_bot_token.trim().is_empty() {
        return Err(AppError::BadRequest(
            "TELEGRAM_BOT_TOKEN belum dikonfigurasi di file .env".to_string(),
        ));
    }
    let chat_ids = resolve_allowed_chat_ids(&state).await;
    if chat_ids.is_empty() {
        return Err(AppError::BadRequest(
            "Belum ada Chat ID admin Telegram. Isi di Pengaturan atau .env".to_string(),
        ));
    }

    let client = crate::telegram::client::TelegramClient::new(&state.config.telegram_bot_token)
        .map_err(AppError::Internal)?;

    let mut sent = 0usize;
    for chat_id in chat_ids {
        client
            .send_message(
                chat_id,
                "✅ <b>Tes Notifikasi Monitor WiFi Berhasil</b>\nBot Telegram terhubung dengan dashboard.",
                None,
            )
            .await
            .map_err(|e| AppError::External(e.to_string()))?;
        sent += 1;
    }

    Ok(Json(serde_json::json!({ "ok": true, "sent_to": sent })))
}
