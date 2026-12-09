use crate::{
    api::devices::{ClearHistoryQuery, ClearHistoryResponse},
    db::{
        alerts, devices,
        events::{self, EventFilter},
    },
    error::AppResult,
    state::{AppState, WsMessage},
};
use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct EventsQuery {
    pub device_id: Option<i64>,
    pub category: Option<String>,
    pub status: Option<String>,
    pub search: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub monitored_only: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct EventsPageResponse {
    pub items: Vec<crate::db::models::DnsEventWithDevice>,
    pub total: i64,
}

pub async fn list(
    State(state): State<AppState>,
    Query(q): Query<EventsQuery>,
) -> AppResult<Json<EventsPageResponse>> {
    let filter = EventFilter {
        device_id: q.device_id,
        category: q.category,
        status: q.status,
        search: q.search,
        from: q.from,
        to: q.to,
        monitored_only: q.monitored_only.unwrap_or(false),
        limit: q.limit.unwrap_or(100),
        offset: q.offset.unwrap_or(0),
    };

    let (items, total) = events::query_events(&state.db, &filter).await?;
    Ok(Json(EventsPageResponse { items, total }))
}

pub async fn clear_history(
    State(state): State<AppState>,
    Query(q): Query<ClearHistoryQuery>,
) -> AppResult<Json<ClearHistoryResponse>> {
    let include_alerts = q.include_alerts.unwrap_or(false);
    let (deleted_events, deleted_alerts) =
        devices::clear_all_history(&state.db, q.older_than_days, include_alerts).await?;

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
