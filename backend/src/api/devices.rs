use crate::{
    db::{alerts, devices},
    error::{AppError, AppResult},
    state::{AppState, WsMessage},
    telegram::commands::today_start_utc_iso,
};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct UpdateDeviceRequest {
    pub name: Option<String>,
    pub is_monitored: Option<bool>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DeviceDetailQuery {
    pub days: Option<i64>,
    pub search: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ClearHistoryQuery {
    pub older_than_days: Option<i64>,
    pub include_alerts: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct DeviceDetailResponse {
    pub device: crate::db::models::Device,
    pub display_name: String,
    pub is_online: bool,
    pub days: i64,
    pub total_queries: i64,
    pub stored_rows: i64,
    pub db_size_bytes: u64,
    pub hourly: Vec<crate::db::models::HourlyStat>,
    pub categories: Vec<crate::db::models::CategoryStat>,
    pub top_domains: Vec<crate::db::models::TopDomainStat>,
    pub recent_alerts: Vec<crate::db::models::AlertWithDevice>,
}

#[derive(Debug, Serialize)]
pub struct ClearHistoryResponse {
    pub ok: bool,
    pub deleted_events: u64,
    pub deleted_alerts: u64,
    pub db_size_bytes: u64,
}

pub async fn list(
    State(state): State<AppState>,
) -> AppResult<Json<Vec<crate::db::models::DeviceSummary>>> {
    let today_iso = today_start_utc_iso();
    let list = devices::list_device_summaries(&state.db, &today_iso).await?;
    Ok(Json(list))
}

pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<DeviceDetailQuery>,
) -> AppResult<Json<DeviceDetailResponse>> {
    let device = devices::get_device_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Perangkat tidak ditemukan".to_string()))?;

    let days = q.days.unwrap_or(1).clamp(1, 90);
    let analytics = devices::get_device_analytics_range(
        &state.db,
        id,
        days,
        q.search.as_deref(),
        q.category.as_deref(),
    )
    .await?;

    let (recent_alerts, _) = alerts::list_alerts(
        &state.db,
        &alerts::AlertFilter {
            device_id: Some(id),
            category: None,
            unread_only: false,
            limit: 30,
            offset: 0,
        },
    )
    .await?;

    let online_mins = crate::db::rules::online_timeout_minutes(&state.db).await;
    let online_cutoff = Utc::now() - Duration::minutes(online_mins);
    let is_online = chrono::DateTime::parse_from_rfc3339(&device.last_seen)
        .map(|dt| dt.with_timezone(&Utc) >= online_cutoff)
        .unwrap_or(false);

    let display_name = devices::display_name(&device);
    let db_size_bytes = devices::db_size_bytes(&state.config.database_url);

    Ok(Json(DeviceDetailResponse {
        device,
        display_name,
        is_online,
        days,
        total_queries: analytics.total_queries,
        stored_rows: analytics.stored_rows,
        db_size_bytes,
        hourly: analytics.hourly,
        categories: analytics.categories,
        top_domains: analytics.top_domains,
        recent_alerts,
    }))
}

pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateDeviceRequest>,
) -> AppResult<Json<crate::db::models::Device>> {
    let updated = devices::update_device(
        &state.db,
        id,
        body.name.map(Some),
        body.is_monitored,
        body.notes.map(Some),
    )
    .await?
    .ok_or_else(|| AppError::NotFound("Perangkat tidak ditemukan".to_string()))?;

    Ok(Json(updated))
}

pub async fn clear_history(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<ClearHistoryQuery>,
) -> AppResult<Json<ClearHistoryResponse>> {
    let _device = devices::get_device_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Perangkat tidak ditemukan".to_string()))?;

    let include_alerts = q.include_alerts.unwrap_or(true);
    let (deleted_events, deleted_alerts) =
        devices::clear_device_history(&state.db, id, q.older_than_days, include_alerts).await?;

    if deleted_alerts > 0 {
        if let Ok(cnt) = alerts::unread_count(&state.db).await {
            state.broadcast(WsMessage::UnreadCount(cnt));
        }
    }

    let db_size_bytes = devices::db_size_bytes(&state.config.database_url);
    Ok(Json(ClearHistoryResponse {
        ok: true,
        deleted_events,
        deleted_alerts,
        db_size_bytes,
    }))
}

pub async fn delete_one(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> AppResult<Json<serde_json::Value>> {
    let deleted = devices::delete_device(&state.db, id).await?;
    if !deleted {
        return Err(AppError::NotFound("Perangkat tidak ditemukan".to_string()));
    }
    if let Ok(cnt) = alerts::unread_count(&state.db).await {
        state.broadcast(WsMessage::UnreadCount(cnt));
    }
    let db_size_bytes = devices::db_size_bytes(&state.config.database_url);
    Ok(Json(serde_json::json!({
        "ok": true,
        "db_size_bytes": db_size_bytes
    })))
}
