use crate::config::BlocklistFileEntry;
use crate::db::models::{AdminUser, BlocklistSource, CategoryRule, DomainRule, Schedule};
use chrono::Utc;
use sqlx::SqlitePool;
use std::collections::HashMap;

pub async fn list_categories(pool: &SqlitePool) -> Result<Vec<CategoryRule>, sqlx::Error> {
    sqlx::query_as::<_, CategoryRule>(
        "SELECT * FROM categories ORDER BY CASE id
            WHEN 'pornografi' THEN 1
            WHEN 'judi_online' THEN 2
            WHEN 'malware_phishing' THEN 3
            WHEN 'sosmed' THEN 4
            WHEN 'game' THEN 5
            WHEN 'streaming' THEN 6
            ELSE 7 END",
    )
    .fetch_all(pool)
    .await
}

pub async fn get_category(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<CategoryRule>, sqlx::Error> {
    sqlx::query_as::<_, CategoryRule>("SELECT * FROM categories WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn update_category(
    pool: &SqlitePool,
    id: &str,
    is_monitored: Option<bool>,
    notify_dashboard: Option<bool>,
    notify_telegram: Option<bool>,
    is_blocked: Option<bool>,
) -> Result<Option<CategoryRule>, sqlx::Error> {
    let Some(existing) = get_category(pool, id).await? else {
        return Ok(None);
    };

    let m = is_monitored.map(|b| i64::from(b)).unwrap_or(existing.is_monitored);
    let nd = notify_dashboard
        .map(|b| i64::from(b))
        .unwrap_or(existing.notify_dashboard);
    let nt = notify_telegram
        .map(|b| i64::from(b))
        .unwrap_or(existing.notify_telegram);
    let blk = is_blocked.map(|b| i64::from(b)).unwrap_or(existing.is_blocked);

    sqlx::query(
        "UPDATE categories SET is_monitored = ?, notify_dashboard = ?, notify_telegram = ?, is_blocked = ? WHERE id = ?",
    )
    .bind(m)
    .bind(nd)
    .bind(nt)
    .bind(blk)
    .bind(id)
    .execute(pool)
    .await?;

    get_category(pool, id).await
}

pub async fn list_domain_rules(pool: &SqlitePool) -> Result<Vec<DomainRule>, sqlx::Error> {
    sqlx::query_as::<_, DomainRule>("SELECT * FROM domain_rules ORDER BY created_at DESC, id DESC")
        .fetch_all(pool)
        .await
}

pub async fn upsert_domain_rule(
    pool: &SqlitePool,
    pattern: &str,
    category: &str,
    rule_type: &str,
    note: Option<&str>,
) -> Result<DomainRule, sqlx::Error> {
    let clean = pattern.trim().trim_end_matches('.').to_ascii_lowercase();
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO domain_rules (pattern, category, rule_type, note, created_at)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT(pattern) DO UPDATE SET
            category = excluded.category,
            rule_type = excluded.rule_type,
            note = COALESCE(excluded.note, domain_rules.note)",
    )
    .bind(&clean)
    .bind(category)
    .bind(rule_type)
    .bind(note)
    .bind(&now)
    .execute(pool)
    .await?;

    sqlx::query_as::<_, DomainRule>("SELECT * FROM domain_rules WHERE pattern = ?")
        .bind(&clean)
        .fetch_one(pool)
        .await
}

pub async fn delete_domain_rule(pool: &SqlitePool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM domain_rules WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn sync_blocklist_sources_from_config(
    pool: &SqlitePool,
    sources: &[BlocklistFileEntry],
) -> Result<(), sqlx::Error> {
    for src in sources {
        sqlx::query(
            "INSERT OR IGNORE INTO blocklist_sources (name, url, category, enabled, domain_count)
             VALUES (?, ?, ?, ?, 0)",
        )
        .bind(&src.name)
        .bind(&src.url)
        .bind(&src.category)
        .bind(i64::from(src.enabled))
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn list_blocklist_sources(
    pool: &SqlitePool,
) -> Result<Vec<BlocklistSource>, sqlx::Error> {
    sqlx::query_as::<_, BlocklistSource>(
        "SELECT * FROM blocklist_sources ORDER BY category ASC, name ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn add_blocklist_source(
    pool: &SqlitePool,
    name: &str,
    url: &str,
    category: &str,
    enabled: bool,
) -> Result<BlocklistSource, sqlx::Error> {
    sqlx::query(
        "INSERT INTO blocklist_sources (name, url, category, enabled) VALUES (?, ?, ?, ?)
         ON CONFLICT(name) DO UPDATE SET url = excluded.url, category = excluded.category, enabled = excluded.enabled",
    )
    .bind(name.trim())
    .bind(url.trim())
    .bind(category.trim())
    .bind(i64::from(enabled))
    .execute(pool)
    .await?;

    sqlx::query_as::<_, BlocklistSource>("SELECT * FROM blocklist_sources WHERE name = ?")
        .bind(name.trim())
        .fetch_one(pool)
        .await
}

pub async fn toggle_blocklist_source(
    pool: &SqlitePool,
    id: i64,
    enabled: bool,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("UPDATE blocklist_sources SET enabled = ? WHERE id = ?")
        .bind(i64::from(enabled))
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_blocklist_source(pool: &SqlitePool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM blocklist_sources WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn update_blocklist_result(
    pool: &SqlitePool,
    id: i64,
    domain_count: Option<i64>,
    last_error: Option<&str>,
) -> Result<(), sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    if let Some(cnt) = domain_count {
        sqlx::query(
            "UPDATE blocklist_sources SET last_updated = ?, domain_count = ?, last_error = NULL WHERE id = ?",
        )
        .bind(now)
        .bind(cnt)
        .bind(id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query("UPDATE blocklist_sources SET last_error = ? WHERE id = ?")
            .bind(last_error)
            .bind(id)
            .execute(pool)
            .await?;
    }
    Ok(())
}

pub async fn list_schedules(pool: &SqlitePool) -> Result<Vec<Schedule>, sqlx::Error> {
    sqlx::query_as::<_, Schedule>("SELECT * FROM schedules ORDER BY id DESC")
        .fetch_all(pool)
        .await
}

pub async fn get_all_settings(pool: &SqlitePool) -> Result<HashMap<String, String>, sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings")
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().collect())
}

pub async fn get_setting(pool: &SqlitePool, key: &str) -> Result<Option<String>, sqlx::Error> {
    let row: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| r.0))
}

pub async fn online_timeout_minutes(pool: &SqlitePool) -> i64 {
    match get_setting(pool, "device_offline_minutes").await {
        Ok(Some(v)) => v.trim().parse::<i64>().unwrap_or(2).clamp(1, 120),
        _ => 2,
    }
}

pub async fn set_setting(pool: &SqlitePool, key: &str, value: &str) -> Result<(), sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO settings (key, value, updated_at) VALUES (?, ?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(key)
    .bind(value)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn ensure_default_admin(
    pool: &SqlitePool,
    username: &str,
    password_hash: &str,
) -> Result<(), sqlx::Error> {
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM admin_users")
        .fetch_one(pool)
        .await?;
    if count == 0 {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO admin_users (username, password_hash, created_at, updated_at) VALUES (?, ?, ?, ?)",
        )
        .bind(username)
        .bind(password_hash)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn get_admin_by_username(
    pool: &SqlitePool,
    username: &str,
) -> Result<Option<AdminUser>, sqlx::Error> {
    sqlx::query_as::<_, AdminUser>("SELECT * FROM admin_users WHERE username = ?")
        .bind(username)
        .fetch_optional(pool)
        .await
}

pub async fn update_admin_password(
    pool: &SqlitePool,
    username: &str,
    new_hash: &str,
) -> Result<(), sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    sqlx::query("UPDATE admin_users SET password_hash = ?, updated_at = ? WHERE username = ?")
        .bind(new_hash)
        .bind(now)
        .bind(username)
        .execute(pool)
        .await?;
    Ok(())
}
