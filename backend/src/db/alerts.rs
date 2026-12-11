use crate::db::models::{Alert, AlertWithDevice};
use chrono::{DateTime, Duration, Utc};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

#[derive(Debug, Default)]
pub struct AlertFilter {
    pub device_id: Option<i64>,
    pub category: Option<String>,
    pub unread_only: bool,
    pub limit: i64,
    pub offset: i64,
}

/// Upsert alert kategori: menggabungkan akses berulang domain yang sama dari perangkat sama
/// dalam `dedup_minutes` (default 10 menit) menjadi 1 notifikasi dengan jumlah akses (FR-36).
pub async fn upsert_category_alert(
    pool: &SqlitePool,
    device_id: i64,
    category: &str,
    domain: &str,
    category_source: &str,
    message: &str,
    now_iso: &str,
    dedup_minutes: i64,
) -> Result<(Alert, bool), sqlx::Error> {
    let cutoff = if let Ok(ts) = DateTime::parse_from_rfc3339(now_iso) {
        (ts.with_timezone(&Utc) - Duration::minutes(dedup_minutes.max(1))).to_rfc3339()
    } else {
        (Utc::now() - Duration::minutes(dedup_minutes.max(1))).to_rfc3339()
    };

    if let Some(existing) = sqlx::query_as::<_, Alert>(
        "SELECT * FROM alerts
         WHERE device_id = ? AND alert_type = 'category' AND category = ? AND domain = ? AND updated_at >= ?
         ORDER BY id DESC LIMIT 1",
    )
    .bind(device_id)
    .bind(category)
    .bind(domain)
    .bind(&cutoff)
    .fetch_optional(pool)
    .await?
    {
        sqlx::query(
            "UPDATE alerts SET hit_count = hit_count + 1, updated_at = ?, message = ?, is_read = 0 WHERE id = ?",
        )
        .bind(now_iso)
        .bind(message)
        .bind(existing.id)
        .execute(pool)
        .await?;

        let updated = sqlx::query_as::<_, Alert>("SELECT * FROM alerts WHERE id = ?")
            .bind(existing.id)
            .fetch_one(pool)
            .await?;
        return Ok((updated, false));
    }

    let res = sqlx::query(
        "INSERT INTO alerts (created_at, updated_at, device_id, alert_type, category, domain, category_source, message, hit_count, telegram_sent, is_read)
         VALUES (?, ?, ?, 'category', ?, ?, ?, ?, 1, 0, 0)",
    )
    .bind(now_iso)
    .bind(now_iso)
    .bind(device_id)
    .bind(category)
    .bind(domain)
    .bind(category_source)
    .bind(message)
    .execute(pool)
    .await?;

    let created = sqlx::query_as::<_, Alert>("SELECT * FROM alerts WHERE id = ?")
        .bind(res.last_insert_rowid())
        .fetch_one(pool)
        .await?;
    Ok((created, true))
}

pub async fn create_misc_alert(
    pool: &SqlitePool,
    device_id: Option<i64>,
    alert_type: &str,
    category: &str,
    domain: &str,
    message: &str,
    now_iso: &str,
    dedup_minutes: i64,
) -> Result<(Alert, bool), sqlx::Error> {
    let cutoff = (Utc::now() - Duration::minutes(dedup_minutes.max(1))).to_rfc3339();
    if let Some(existing) = sqlx::query_as::<_, Alert>(
        "SELECT * FROM alerts
         WHERE alert_type = ? AND COALESCE(device_id, -1) = COALESCE(?, -1) AND domain = ? AND updated_at >= ?
         ORDER BY id DESC LIMIT 1",
    )
    .bind(alert_type)
    .bind(device_id)
    .bind(domain)
    .bind(cutoff)
    .fetch_optional(pool)
    .await?
    {
        sqlx::query("UPDATE alerts SET hit_count = hit_count + 1, updated_at = ?, message = ? WHERE id = ?")
            .bind(now_iso)
            .bind(message)
            .bind(existing.id)
            .execute(pool)
            .await?;
        let updated = sqlx::query_as::<_, Alert>("SELECT * FROM alerts WHERE id = ?")
            .bind(existing.id)
            .fetch_one(pool)
            .await?;
        return Ok((updated, false));
    }

    let res = sqlx::query(
        "INSERT INTO alerts (created_at, updated_at, device_id, alert_type, category, domain, category_source, message, hit_count, telegram_sent, is_read)
         VALUES (?, ?, ?, ?, ?, ?, 'system', ?, 1, 0, 0)",
    )
    .bind(now_iso)
    .bind(now_iso)
    .bind(device_id)
    .bind(alert_type)
    .bind(category)
    .bind(domain)
    .bind(message)
    .execute(pool)
    .await?;

    let created = sqlx::query_as::<_, Alert>("SELECT * FROM alerts WHERE id = ?")
        .bind(res.last_insert_rowid())
        .fetch_one(pool)
        .await?;
    Ok((created, true))
}

pub async fn mark_telegram_sent(pool: &SqlitePool, alert_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE alerts SET telegram_sent = 1 WHERE id = ?")
        .bind(alert_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn get_alert_with_device(
    pool: &SqlitePool,
    alert_id: i64,
) -> Result<Option<AlertWithDevice>, sqlx::Error> {
    sqlx::query_as::<_, AlertWithDevice>(
        "SELECT a.id, a.created_at, a.updated_at, a.device_id, d.name as device_name, d.last_ip as device_ip,
                a.alert_type, a.category, a.domain, a.category_source, a.message, a.hit_count, a.telegram_sent, a.is_read
         FROM alerts a
         LEFT JOIN devices d ON d.id = a.device_id
         WHERE a.id = ?",
    )
    .bind(alert_id)
    .fetch_optional(pool)
    .await
}

pub async fn list_alerts(
    pool: &SqlitePool,
    filter: &AlertFilter,
) -> Result<(Vec<AlertWithDevice>, i64), sqlx::Error> {
    let mut count_qb: QueryBuilder<Sqlite> =
        QueryBuilder::new("SELECT COUNT(*) FROM alerts a WHERE 1=1");
    apply_alert_filter(&mut count_qb, filter);
    let total: (i64,) = count_qb.build_query_as().fetch_one(pool).await?;

    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT a.id, a.created_at, a.updated_at, a.device_id, d.name as device_name, d.last_ip as device_ip,
                a.alert_type, a.category, a.domain, a.category_source, a.message, a.hit_count, a.telegram_sent, a.is_read
         FROM alerts a
         LEFT JOIN devices d ON d.id = a.device_id
         WHERE 1=1",
    );
    apply_alert_filter(&mut qb, filter);
    qb.push(" ORDER BY a.updated_at DESC, a.id DESC LIMIT ");
    qb.push_bind(filter.limit.clamp(1, 200));
    qb.push(" OFFSET ");
    qb.push_bind(filter.offset.max(0));

    let items = qb
        .build_query_as::<AlertWithDevice>()
        .fetch_all(pool)
        .await?;
    Ok((items, total.0))
}

fn apply_alert_filter<'a>(qb: &mut QueryBuilder<'a, Sqlite>, filter: &'a AlertFilter) {
    if let Some(dev_id) = filter.device_id {
        qb.push(" AND a.device_id = ");
        qb.push_bind(dev_id);
    }
    if let Some(ref cat) = filter.category {
        if !cat.trim().is_empty() && cat != "all" {
            qb.push(" AND a.category = ");
            qb.push_bind(cat.clone());
        }
    }
    if filter.unread_only {
        qb.push(" AND a.is_read = 0");
    }
}

pub async fn unread_count(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    let (cnt,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM alerts WHERE is_read = 0")
        .fetch_one(pool)
        .await?;
    Ok(cnt)
}

pub async fn mark_read(pool: &SqlitePool, alert_id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("UPDATE alerts SET is_read = 1 WHERE id = ?")
        .bind(alert_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn mark_domain_alerts_read(pool: &SqlitePool, domain: &str) -> Result<u64, sqlx::Error> {
    let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let suffix_pattern = format!("%.{}", clean);
    let res = sqlx::query(
        "UPDATE alerts SET is_read = 1
         WHERE is_read = 0 AND (LOWER(domain) = ? OR LOWER(domain) LIKE ?)",
    )
    .bind(&clean)
    .bind(&suffix_pattern)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

pub async fn mark_all_read(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("UPDATE alerts SET is_read = 1 WHERE is_read = 0")
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

pub async fn today_alert_summary(
    pool: &SqlitePool,
    today_start_iso: &str,
) -> Result<Vec<AlertWithDevice>, sqlx::Error> {
    sqlx::query_as::<_, AlertWithDevice>(
        "SELECT a.id, a.created_at, a.updated_at, a.device_id, d.name as device_name, d.last_ip as device_ip,
                a.alert_type, a.category, a.domain, a.category_source, a.message, a.hit_count, a.telegram_sent, a.is_read
         FROM alerts a
         LEFT JOIN devices d ON d.id = a.device_id
         WHERE a.updated_at >= ?
         ORDER BY a.updated_at DESC
         LIMIT 50",
    )
    .bind(today_start_iso)
    .fetch_all(pool)
    .await
}

pub async fn delete_alert(pool: &SqlitePool, alert_id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM alerts WHERE id = ?")
        .bind(alert_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_alerts(
    pool: &SqlitePool,
    device_id: Option<i64>,
    category: Option<&str>,
    read_only: bool,
) -> Result<u64, sqlx::Error> {
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("DELETE FROM alerts WHERE 1=1");
    if let Some(dev_id) = device_id {
        qb.push(" AND device_id = ");
        qb.push_bind(dev_id);
    }
    if let Some(cat) = category {
        if !cat.trim().is_empty() && cat != "all" {
            qb.push(" AND category = ");
            qb.push_bind(cat.to_string());
        }
    }
    if read_only {
        qb.push(" AND is_read = 1");
    }
    let res = qb.build().execute(pool).await?;
    Ok(res.rows_affected())
}

pub async fn delete_old_read_alerts(
    pool: &SqlitePool,
    cutoff_iso: &str,
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM alerts WHERE is_read = 1 AND updated_at < ?")
        .bind(cutoff_iso)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}
