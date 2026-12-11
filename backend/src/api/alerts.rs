use crate::{
    db::alerts::{self, AlertFilter},
    error::{AppError, AppResult},
    state::{AppState, WsMessage},
};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct AlertsQuery {
    pub device_id: Option<i64>,
    pub category: Option<String>,
    pub unread_only: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct AlertsResponse {
    pub items: Vec<crate::db::models::AlertWithDevice>,
    pub total: i64,
    pub unread_count: i64,
}

pub async fn list(
    State(state): State<AppState>,
    Query(q): Query<AlertsQuery>,
) -> AppResult<Json<AlertsResponse>> {
    let filter = AlertFilter {
        device_id: q.device_id,
        category: q.category,
        unread_only: q.unread_only.unwrap_or(false),
        limit: q.limit.unwrap_or(100),
        offset: q.offset.unwrap_or(0),
    };

    let (items, total) = alerts::list_alerts(&state.db, &filter).await?;
    let unread_count = alerts::unread_count(&state.db).await?;
    Ok(Json(AlertsResponse {
        items,
        total,
        unread_count,
    }))
}

pub async fn mark_read(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> AppResult<Json<serde_json::Value>> {
    let ok = alerts::mark_read(&state.db, id).await?;
    if !ok {
        return Err(AppError::NotFound("Alert tidak ditemukan".to_string()));
    }
    let unread = alerts::unread_count(&state.db).await?;
    state.broadcast(WsMessage::UnreadCount(unread));
    Ok(Json(serde_json::json!({ "ok": true, "unread_count": unread })))
}

#[derive(Debug, Deserialize)]
pub struct DeleteAlertsQuery {
    pub device_id: Option<i64>,
    pub category: Option<String>,
    pub read_only: Option<bool>,
}

pub async fn mark_all_read(
    State(state): State<AppState>,
) -> AppResult<Json<serde_json::Value>> {
    let updated = alerts::mark_all_read(&state.db).await?;
    state.broadcast(WsMessage::UnreadCount(0));
    Ok(Json(serde_json::json!({ "ok": true, "updated": updated, "unread_count": 0 })))
}

pub async fn delete_one(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> AppResult<Json<serde_json::Value>> {
    let ok = alerts::delete_alert(&state.db, id).await?;
    if !ok {
        return Err(AppError::NotFound("Alert tidak ditemukan".to_string()));
    }
    let unread = alerts::unread_count(&state.db).await?;
    state.broadcast(WsMessage::UnreadCount(unread));
    Ok(Json(serde_json::json!({ "ok": true, "unread_count": unread })))
}

pub async fn delete_many(
    State(state): State<AppState>,
    Query(q): Query<DeleteAlertsQuery>,
) -> AppResult<Json<serde_json::Value>> {
    let deleted = alerts::delete_alerts(
        &state.db,
        q.device_id,
        q.category.as_deref(),
        q.read_only.unwrap_or(false),
    )
    .await?;
    let unread = alerts::unread_count(&state.db).await?;
    state.broadcast(WsMessage::UnreadCount(unread));
    Ok(Json(serde_json::json!({
        "ok": true,
        "deleted": deleted,
        "unread_count": unread
    })))
}
