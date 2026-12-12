use crate::db::models::{
    CategoryStat, DeviceReportRow, DnsEvent, DnsEventWithDevice, HourlyStat,
};
use chrono::{DateTime, Duration, Local, Timelike, Utc};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

#[derive(Debug, Default)]
pub struct EventFilter {
    pub device_id: Option<i64>,
    pub category: Option<String>,
    pub status: Option<String>,
    pub search: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub monitored_only: bool,
    pub limit: i64,
    pub offset: i64,
}

/// Catat query DNS dengan penggabungan domain identik dalam interval singkat (FR-03)
pub async fn record_dns_event(
    pool: &SqlitePool,
    device_id: i64,
    client_ip: &str,
    domain: &str,
    query_type: &str,
    category: &str,
    status: &str,
    category_source: &str,
    timestamp_iso: &str,
    collapse_secs: i64,
) -> Result<(DnsEvent, bool), sqlx::Error> {
    if collapse_secs > 0 {
        if let Ok(ts) = DateTime::parse_from_rfc3339(timestamp_iso) {
            let cutoff = (ts.with_timezone(&Utc) - Duration::seconds(collapse_secs)).to_rfc3339();
            if let Some(existing) = sqlx::query_as::<_, DnsEvent>(
                "SELECT * FROM dns_events
                 WHERE device_id = ? AND domain = ? AND category = ? AND status = ? AND last_seen >= ?
                 ORDER BY id DESC LIMIT 1",
            )
            .bind(device_id)
            .bind(domain)
            .bind(category)
            .bind(status)
            .bind(cutoff)
            .fetch_optional(pool)
            .await?
            {
                sqlx::query(
                    "UPDATE dns_events SET hit_count = hit_count + 1, last_seen = ?, client_ip = ? WHERE id = ?",
                )
                .bind(timestamp_iso)
                .bind(client_ip)
                .bind(existing.id)
                .execute(pool)
                .await?;

                let mut updated = existing;
                updated.hit_count += 1;
                updated.last_seen = timestamp_iso.to_string();
                updated.client_ip = client_ip.to_string();
                return Ok((updated, false));
            }
        }
    }

    let res = sqlx::query(
        "INSERT INTO dns_events (timestamp, last_seen, device_id, client_ip, domain, query_type, category, status, category_source, hit_count)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 1)",
    )
    .bind(timestamp_iso)
    .bind(timestamp_iso)
    .bind(device_id)
    .bind(client_ip)
    .bind(domain)
    .bind(query_type)
    .bind(category)
    .bind(status)
    .bind(category_source)
    .execute(pool)
    .await?;

    let created = sqlx::query_as::<_, DnsEvent>("SELECT * FROM dns_events WHERE id = ?")
        .bind(res.last_insert_rowid())
        .fetch_one(pool)
        .await?;

    Ok((created, true))
}

pub async fn query_events(
    pool: &SqlitePool,
    filter: &EventFilter,
) -> Result<(Vec<DnsEventWithDevice>, i64), sqlx::Error> {
    let mut count_qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT COUNT(*) FROM dns_events e LEFT JOIN devices d ON d.id = e.device_id WHERE 1=1",
    );
    apply_event_filters(&mut count_qb, filter);
    let total: (i64,) = count_qb.build_query_as().fetch_one(pool).await?;

    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT e.id, e.timestamp, e.last_seen, e.device_id, d.name as device_name, d.mac as device_mac,
                e.client_ip, e.domain, e.query_type, e.category, e.status, e.category_source, e.hit_count
         FROM dns_events e
         LEFT JOIN devices d ON d.id = e.device_id
         WHERE 1=1",
    );
    apply_event_filters(&mut qb, filter);
    qb.push(" ORDER BY e.last_seen DESC, e.id DESC LIMIT ");
    qb.push_bind(filter.limit.clamp(1, 500));
    qb.push(" OFFSET ");
    qb.push_bind(filter.offset.max(0));

    let rows = qb
        .build_query_as::<DnsEventWithDevice>()
        .fetch_all(pool)
        .await?;

    Ok((rows, total.0))
}

fn apply_event_filters<'a>(qb: &mut QueryBuilder<'a, Sqlite>, filter: &'a EventFilter) {
    if let Some(dev_id) = filter.device_id {
        qb.push(" AND e.device_id = ");
        qb.push_bind(dev_id);
    } else if filter.monitored_only {
        qb.push(" AND COALESCE(d.is_monitored, 1) = 1");
    }
    if let Some(ref cat) = filter.category {
        if !cat.trim().is_empty() && cat != "all" {
            qb.push(" AND e.category = ");
            qb.push_bind(cat.clone());
        }
    }
    if let Some(ref st) = filter.status {
        if !st.trim().is_empty() && st != "all" {
            qb.push(" AND e.status = ");
            qb.push_bind(st.clone());
        }
    }
    if let Some(ref search) = filter.search {
        let s = search.trim();
        if !s.is_empty() {
            let pattern = format!("%{}%", s.to_ascii_lowercase());
            qb.push(" AND (LOWER(e.domain) LIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" OR LOWER(COALESCE(d.name, '')) LIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" OR e.client_ip LIKE ");
            qb.push_bind(pattern);
            qb.push(")");
        }
    }
    if let Some(ref from) = filter.from {
        if !from.trim().is_empty() {
            qb.push(" AND e.last_seen >= ");
            qb.push_bind(from.clone());
        }
    }
    if let Some(ref to) = filter.to {
        if !to.trim().is_empty() {
            qb.push(" AND e.last_seen <= ");
            qb.push_bind(to.clone());
        }
    }
}

pub async fn search_domain_devices(
    pool: &SqlitePool,
    domain_query: &str,
    limit: i64,
) -> Result<Vec<DnsEventWithDevice>, sqlx::Error> {
    let pattern = format!("%{}%", domain_query.trim().to_ascii_lowercase());
    sqlx::query_as::<_, DnsEventWithDevice>(
        "SELECT e.id, e.timestamp, e.last_seen, e.device_id, d.name as device_name, d.mac as device_mac,
                e.client_ip, e.domain, e.query_type, e.category, e.status, e.category_source, e.hit_count
         FROM dns_events e
         LEFT JOIN devices d ON d.id = e.device_id
         WHERE LOWER(e.domain) LIKE ?
         ORDER BY e.last_seen DESC
         LIMIT ?",
    )
    .bind(pattern)
    .bind(limit.clamp(1, 50))
    .fetch_all(pool)
    .await
}

pub async fn get_overview_stats(
    pool: &SqlitePool,
    today_start_iso: &str,
    since_24h_iso: &str,
) -> Result<(i64, i64, i64, Vec<HourlyStat>, Vec<CategoryStat>), sqlx::Error> {
    let online_mins = crate::db::rules::online_timeout_minutes(pool).await;
    let active_cutoff = (Utc::now() - Duration::minutes(online_mins)).to_rfc3339();
    let (active_devices,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM devices WHERE last_seen >= ?")
            .bind(active_cutoff)
            .fetch_one(pool)
            .await?;

    let (queries_today,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(hit_count), 0) FROM dns_events WHERE timestamp >= ?")
            .bind(today_start_iso)
            .fetch_one(pool)
            .await?;

    let (violations_today,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(SUM(hit_count), 0) FROM dns_events
         WHERE timestamp >= ? AND category IN ('pornografi', 'judi_online', 'malware_phishing')",
    )
    .bind(today_start_iso)
    .fetch_one(pool)
    .await?;

    let events_24h = sqlx::query_as::<_, DnsEvent>(
        "SELECT * FROM dns_events WHERE timestamp >= ? ORDER BY timestamp ASC",
    )
    .bind(since_24h_iso)
    .fetch_all(pool)
    .await?;

    let now_local = Local::now();
    let mut hour_buckets: Vec<(String, i64, i64)> = (0..24)
        .rev()
        .map(|offset| {
            let dt = now_local - Duration::hours(offset);
            (format!("{:02}:00", dt.hour()), 0, 0)
        })
        .collect();

    for ev in &events_24h {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&ev.timestamp) {
            let local_dt = dt.with_timezone(&Local);
            let label = format!("{:02}:00", local_dt.hour());
            if let Some(bucket) = hour_buckets.iter_mut().rev().find(|b| b.0 == label) {
                bucket.1 += ev.hit_count;
                if matches!(
                    ev.category.as_str(),
                    "pornografi" | "judi_online" | "malware_phishing"
                ) {
                    bucket.2 += ev.hit_count;
                }
            }
        }
    }

    let hourly = hour_buckets
        .into_iter()
        .map(|(hour, total, violations)| HourlyStat {
            hour,
            total,
            violations,
        })
        .collect();

    let categories = sqlx::query_as::<_, CategoryStat>(
        "SELECT category, COALESCE(SUM(hit_count), 0) as count
         FROM dns_events
         WHERE timestamp >= ?
         GROUP BY category
         ORDER BY count DESC",
    )
    .bind(today_start_iso)
    .fetch_all(pool)
    .await?;

    Ok((
        active_devices,
        queries_today,
        violations_today,
        hourly,
        categories,
    ))
}

pub async fn get_device_report(
    pool: &SqlitePool,
    since_iso: &str,
) -> Result<Vec<DeviceReportRow>, sqlx::Error> {
    sqlx::query_as::<_, DeviceReportRow>(
        "SELECT d.id as device_id, d.name as device_name, d.last_ip,
                COALESCE(SUM(e.hit_count), 0) as total_queries,
                COALESCE(SUM(CASE WHEN e.category = 'pornografi' THEN e.hit_count ELSE 0 END), 0) as pornografi_hits,
                COALESCE(SUM(CASE WHEN e.category = 'judi_online' THEN e.hit_count ELSE 0 END), 0) as judol_hits,
                COALESCE(SUM(CASE WHEN e.category = 'malware_phishing' THEN e.hit_count ELSE 0 END), 0) as malware_hits,
                COALESCE(SUM(CASE WHEN e.category = 'sosmed' THEN e.hit_count ELSE 0 END), 0) as sosmed_hits,
                COALESCE(SUM(CASE WHEN e.category = 'game' THEN e.hit_count ELSE 0 END), 0) as game_hits,
                COALESCE(SUM(CASE WHEN e.category = 'streaming' THEN e.hit_count ELSE 0 END), 0) as streaming_hits
         FROM devices d
         LEFT JOIN dns_events e ON e.device_id = d.id AND e.timestamp >= ?
         GROUP BY d.id
         ORDER BY total_queries DESC, d.last_seen DESC",
    )
    .bind(since_iso)
    .fetch_all(pool)
    .await
}

pub async fn delete_events_older_than(
    pool: &SqlitePool,
    cutoff_iso: &str,
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM dns_events WHERE last_seen < ?")
        .bind(cutoff_iso)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

/// Jika jumlah baris log DNS untuk satu perangkat mencapai `limit` (default 500),
/// hapus seluruh log perangkat tersebut secara otomatis agar database tetap ringan.
pub async fn clear_device_events_if_limit_reached(
    pool: &SqlitePool,
    device_id: i64,
    limit: i64,
) -> Result<u64, sqlx::Error> {
    if limit <= 0 {
        return Ok(0);
    }
    let (count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM dns_events WHERE device_id = ?")
            .bind(device_id)
            .fetch_one(pool)
            .await?;

    if count >= limit {
        let res = sqlx::query("DELETE FROM dns_events WHERE device_id = ?")
            .bind(device_id)
            .execute(pool)
            .await?;
        return Ok(res.rows_affected());
    }
    Ok(0)
}

/// Bersihkan log perangkat mana pun yang sudah mencapai/melebihi `limit` baris (dipakai saat startup & job retensi).
pub async fn clear_all_devices_over_limit(
    pool: &SqlitePool,
    limit: i64,
) -> Result<u64, sqlx::Error> {
    if limit <= 0 {
        return Ok(0);
    }
    let device_ids: Vec<(i64,)> = sqlx::query_as(
        "SELECT device_id FROM dns_events GROUP BY device_id HAVING COUNT(*) >= ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let mut total_deleted = 0u64;
    for (dev_id,) in device_ids {
        let res = sqlx::query("DELETE FROM dns_events WHERE device_id = ?")
            .bind(dev_id)
            .execute(pool)
            .await?;
        total_deleted += res.rows_affected();
    }
    Ok(total_deleted)
}
