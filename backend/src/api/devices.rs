use crate::{
    db::{alerts, devices},
    error::{AppError, AppResult},
    state::AppState,
    telegram::commands::today_start_utc_iso,
};
use axum::{
    extract::{Path, State},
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

#[derive(Debug, Serialize)]
pub struct DeviceDetailResponse {
    pub device: crate::db::models::Device,
    pub display_name: String,
    pub is_online: bool,
    pub hourly: Vec<crate::db::models::HourlyStat>,
    pub categories: Vec<crate::db::models::CategoryStat>,
    pub top_domains: Vec<crate::db::models::TopDomainStat>,
    pub recent_alerts: Vec<crate::db::models::AlertWithDevice>,
}

pub async fn list(State(state): State<AppState>) -> AppResult<Json<Vec<crate::db::models::DeviceSummary>>> {
    let today_iso = today_start_utc_iso();
    let list = devices::list_device_summaries(&state.db, &today_iso).await?;
    Ok(Json(list))
}

pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> AppResult<Json<DeviceDetailResponse>> {
    let device = devices::get_device_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Perangkat tidak ditemukan".to_string()))?;

    let since_24h = (Utc::now() - Duration::hours(24)).to_rfc3339();
    let (hourly, categories, top_domains) =
        devices::get_device_analytics(&state.db, id, &since_24h).await?;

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

    let online_cutoff = Utc::now() - Duration::minutes(15);
    let is_online = chrono::DateTime::parse_from_rfc3339(&device.last_seen)
        .map(|dt| dt.with_timezone(&Utc) >= online_cutoff)
        .unwrap_or(false);

    let display_name = devices::display_name(&device);

    Ok(Json(DeviceDetailResponse {
        device,
        display_name,
        is_online,
        hourly,
        categories,
        top_domains,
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
