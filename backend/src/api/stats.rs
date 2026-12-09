use crate::{
    db::{alerts, events},
    error::AppResult,
    state::{AppState, SystemHealth},
    telegram::commands::today_start_utc_iso,
};
use axum::{
    extract::{Query, State},
    http::{
        header::{CONTENT_DISPOSITION, CONTENT_TYPE},
        HeaderMap, HeaderValue, StatusCode,
    },
    response::IntoResponse,
    Json,
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct OverviewResponse {
    pub active_devices: i64,
    pub queries_today: i64,
    pub violations_today: i64,
    pub unread_alerts: i64,
    pub hourly: Vec<crate::db::models::HourlyStat>,
    pub categories: Vec<crate::db::models::CategoryStat>,
    pub recent_violations: Vec<crate::db::models::DnsEventWithDevice>,
    pub health: SystemHealth,
}

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    pub days: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub device_id: Option<i64>,
    pub category: Option<String>,
    pub search: Option<String>,
    pub days: Option<i64>,
}

pub async fn overview(State(state): State<AppState>) -> AppResult<Json<OverviewResponse>> {
    let today_iso = today_start_utc_iso();
    let since_24h = (Utc::now() - Duration::hours(24)).to_rfc3339();
    let (active_devices, queries_today, violations_today, hourly, categories) =
        events::get_overview_stats(&state.db, &today_iso, &since_24h).await?;

    let unread_alerts = alerts::unread_count(&state.db).await?;

    // Pelanggaran terbaru (pornografi, judi_online, malware_phishing)
    let recent_violations = sqlx::query_as::<_, crate::db::models::DnsEventWithDevice>(
        "SELECT e.id, e.timestamp, e.last_seen, e.device_id, d.name as device_name, d.mac as device_mac,
                e.client_ip, e.domain, e.query_type, e.category, e.status, e.category_source, e.hit_count
         FROM dns_events e
         LEFT JOIN devices d ON d.id = e.device_id
         WHERE e.category IN ('pornografi', 'judi_online', 'malware_phishing')
         ORDER BY e.last_seen DESC
         LIMIT 20",
    )
    .fetch_all(&state.db)
    .await?;

    let health = state.health.read().await.clone();

    Ok(Json(OverviewResponse {
        active_devices,
        queries_today,
        violations_today,
        unread_alerts,
        hourly,
        categories,
        recent_violations,
        health,
    }))
}

pub async fn report(
    State(state): State<AppState>,
    Query(q): Query<ReportQuery>,
) -> AppResult<Json<serde_json::Value>> {
    let days = q.days.unwrap_or(7).clamp(1, 90);
    let since = (Utc::now() - Duration::days(days)).to_rfc3339();
    let rows = events::get_device_report(&state.db, &since).await?;
    Ok(Json(serde_json::json!({
        "days": days,
        "since": since,
        "devices": rows
    })))
}

pub async fn export_csv(
    State(state): State<AppState>,
    Query(q): Query<ExportQuery>,
) -> AppResult<impl IntoResponse> {
    let days = q.days.unwrap_or(7).clamp(1, 90);
    let from_iso = (Utc::now() - Duration::days(days)).to_rfc3339();

    let (items, _) = events::query_events(
        &state.db,
        &events::EventFilter {
            device_id: q.device_id,
            category: q.category,
            status: None,
            search: q.search,
            from: Some(from_iso),
            to: None,
            monitored_only: false,
            limit: 500,
            offset: 0,
        },
    )
    .await?;

    let mut csv = String::from("Waktu,Perangkat,IP,MAC,Domain,Tipe,Kategori,Sumber,Status,Jumlah\n");
    for ev in items {
        let dev = ev
            .device_name
            .unwrap_or_else(|| "Belum diberi nama".to_string());
        let mac = ev.device_mac.unwrap_or_default();
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{}\n",
            csv_cell(&ev.last_seen),
            csv_cell(&dev),
            csv_cell(&ev.client_ip),
            csv_cell(&mac),
            csv_cell(&ev.domain),
            csv_cell(&ev.query_type),
            csv_cell(&ev.category),
            csv_cell(&ev.category_source),
            csv_cell(&ev.status),
            ev.hit_count
        ));
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    headers.insert(
        CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"wifi-monitor-events.csv\""),
    );

    Ok((StatusCode::OK, headers, csv))
}

fn csv_cell(val: &str) -> String {
    let safe = if val.starts_with('=') || val.starts_with('+') || val.starts_with('-') || val.starts_with('@') {
        format!("'{}", val)
    } else {
        val.to_string()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}
