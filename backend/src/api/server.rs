use crate::{server_monitor::ServerMetricsSnapshot, state::AppState};
use axum::{extract::State, Json};

pub async fn overview(State(state): State<AppState>) -> Json<ServerMetricsSnapshot> {
    let snap = state.server_metrics.read().await.clone();
    Json(snap)
}
