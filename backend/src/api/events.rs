use crate::{
    db::events::{self, EventFilter},
    error::AppResult,
    state::AppState,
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
        limit: q.limit.unwrap_or(100),
        offset: q.offset.unwrap_or(0),
    };

    let (items, total) = events::query_events(&state.db, &filter).await?;
    Ok(Json(EventsPageResponse { items, total }))
}
