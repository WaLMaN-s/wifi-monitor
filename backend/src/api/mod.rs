pub mod alerts;
pub mod auth;
pub mod devices;
pub mod events;
pub mod network;
pub mod rules;
pub mod server;
pub mod stats;
pub mod ws;

use crate::state::AppState;
use axum::{
    http::StatusCode,
    middleware,
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

pub fn build_router(state: AppState) -> Router {
    let protected_api = Router::new()
        .route("/auth/me", get(auth::me))
        .route("/auth/change-password", post(auth::change_password))
        .route("/stats/overview", get(stats::overview))
        .route("/stats/report", get(stats::report))
        .route("/stats/export.csv", get(stats::export_csv))
        .route("/server/overview", get(server::overview))
        .route("/network/status", get(network::status))
        .route("/network/speedtest", post(network::run_speedtest))
        .route("/network/public-ip", get(network::public_ip))
        .route("/network/wifi-name", put(network::update_wifi_name))
        .route("/devices", get(devices::list))
        .route(
            "/devices/{id}",
            get(devices::get_one)
                .patch(devices::update)
                .delete(devices::delete_one),
        )
        .route("/devices/{id}/history", delete(devices::clear_history))
        .route("/events", get(events::list))
        .route("/events/history", delete(events::clear_history))
        .route("/alerts", get(alerts::list).delete(alerts::delete_many))
        .route("/alerts/read-all", post(alerts::mark_all_read))
        .route("/alerts/{id}", delete(alerts::delete_one))
        .route("/alerts/{id}/read", post(alerts::mark_read))
        .route("/rules", get(rules::get_overview))
        .route("/rules/categories/{id}", patch(rules::update_category))
        .route("/rules/domains", post(rules::add_domain_rule))
        .route("/rules/domains/{id}", delete(rules::delete_domain_rule))
        .route("/rules/blocklists", post(rules::add_blocklist))
        .route("/rules/blocklists/refresh", post(rules::refresh_blocklists))
        .route("/rules/blocklists/{id}", patch(rules::toggle_blocklist).delete(rules::delete_blocklist))
        .route("/rules/settings", put(rules::update_settings))
        .route("/rules/telegram/test", post(rules::test_telegram))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_auth,
        ));

    let api_router = Router::new()
        .route("/health", get(health_handler))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/ws", get(ws::ws_handler))
        .merge(protected_api)
        .fallback(api_not_found);

    let index_path = state.config.static_dir.join("index.html");
    let static_service = ServeDir::new(&state.config.static_dir)
        .not_found_service(ServeFile::new(index_path));

    Router::new()
        .nest("/api", api_router)
        .fallback_service(static_service)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health_handler() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn api_not_found() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({
            "error": "Endpoint API tidak ditemukan",
            "code": "not_found"
        })),
    )
}
