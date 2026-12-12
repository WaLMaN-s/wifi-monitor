use crate::db::models::{CategoryStat, Device, DeviceSummary, DnsEvent, HourlyStat, TopDomainStat};
use chrono::{DateTime, Duration, Local, Timelike, Utc};
use sqlx::SqlitePool;
use std::collections::HashMap;

pub fn normalize_mac(raw: &str) -> Option<String> {
    let hex: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect::<String>()
        .to_ascii_lowercase();
    if hex.len() != 12 {
        return None;
    }
    let formatted = format!(
        "{}:{}:{}:{}:{}:{}",
        &hex[0..2],
        &hex[2..4],
        &hex[4..6],
        &hex[6..8],
        &hex[8..10],
        &hex[10..12]
    );
    Some(formatted)
}

/// Deteksi MAC acak (locally administered bit = bit 1 of first octet, unicast = bit 0 == 0)
pub fn is_randomized_mac(mac: &str) -> bool {
    let Some(first_hex) = mac.split(':').next() else {
        return false;
    };
    let Ok(first_byte) = u8::from_str_radix(first_hex, 16) else {
        return false;
    };
    (first_byte & 0x02) != 0 && (first_byte & 0x01) == 0
}

pub fn display_name(device: &Device) -> String {
    match device.name.as_deref().map(str::trim) {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => "Belum diberi nama".to_string(),
    }
}

pub async fn upsert_device_from_query(
    pool: &SqlitePool,
    ip: &str,
    mac_opt: Option<&str>,
    auto_name_opt: Option<&str>,
    vendor_opt: Option<&str>,
    now_iso: &str,
) -> Result<(Device, bool), sqlx::Error> {
    let norm_mac = mac_opt.and_then(normalize_mac);
    let auto_name_clean = auto_name_opt
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != ip);
    let vendor_clean = vendor_opt
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != ip);

    if let Some(ref mac) = norm_mac {
        if let Some(existing) = sqlx::query_as::<_, Device>(
            "SELECT * FROM devices WHERE mac = ? OR identifier = ? LIMIT 1",
        )
        .bind(mac)
        .bind(format!("mac:{}", mac))
        .fetch_optional(pool)
        .await?
        {
            let next_name = if existing.is_custom_name == 1 {
                existing.name.clone()
            } else {
                existing
                    .name
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| auto_name_clean.map(ToString::to_string))
            };
            sqlx::query(
                "UPDATE devices SET last_ip = ?, last_seen = ?, name = ?, vendor = COALESCE(vendor, ?) WHERE id = ?",
            )
            .bind(ip)
            .bind(now_iso)
            .bind(&next_name)
            .bind(vendor_clean)
            .bind(existing.id)
            .execute(pool)
            .await?;

            let updated = get_device_by_id(pool, existing.id).await?.unwrap_or(existing);
            return Ok((updated, false));
        }

        // Upgrade placeholder ip-only row if no MAC was attached yet
        if let Some(ip_only) = sqlx::query_as::<_, Device>(
            "SELECT * FROM devices WHERE identifier = ? AND mac IS NULL LIMIT 1",
        )
        .bind(format!("ip:{}", ip))
        .fetch_optional(pool)
        .await?
        {
            let rand_mac = if is_randomized_mac(mac) { 1 } else { 0 };
            let next_name = if ip_only.is_custom_name == 1 {
                ip_only.name.clone()
            } else {
                auto_name_clean
                    .map(ToString::to_string)
                    .or_else(|| ip_only.name.clone())
            };
            sqlx::query(
                "UPDATE devices SET identifier = ?, mac = ?, last_ip = ?, last_seen = ?, is_randomized_mac = ?, name = ?, vendor = COALESCE(?, vendor) WHERE id = ?",
            )
            .bind(format!("mac:{}", mac))
            .bind(mac)
            .bind(ip)
            .bind(now_iso)
            .bind(rand_mac)
            .bind(&next_name)
            .bind(vendor_clean)
            .bind(ip_only.id)
            .execute(pool)
            .await?;

            let updated = get_device_by_id(pool, ip_only.id).await?.unwrap_or(ip_only);
            return Ok((updated, false));
        }

        let rand_mac = if is_randomized_mac(mac) { 1 } else { 0 };
        let res = sqlx::query(
            "INSERT INTO devices (identifier, mac, name, last_ip, vendor, first_seen, last_seen, is_monitored, is_randomized_mac, is_custom_name)
             VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?, 0)",
        )
        .bind(format!("mac:{}", mac))
        .bind(mac)
        .bind(auto_name_clean)
        .bind(ip)
        .bind(vendor_clean)
        .bind(now_iso)
        .bind(now_iso)
        .bind(rand_mac)
        .execute(pool)
        .await?;

        let created = get_device_by_id(pool, res.last_insert_rowid())
            .await?
            .expect("inserted device should exist");
        return Ok((created, true));
    }

    // No MAC available yet: match by identifier ip:<ip> or most recent device using this IP
    if let Some(existing) = sqlx::query_as::<_, Device>(
        "SELECT * FROM devices WHERE identifier = ? OR last_ip = ? ORDER BY last_seen DESC LIMIT 1",
    )
    .bind(format!("ip:{}", ip))
    .bind(ip)
    .fetch_optional(pool)
    .await?
    {
        let next_name = if existing.is_custom_name == 1 {
            existing.name.clone()
        } else {
            existing
                .name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| auto_name_clean.map(ToString::to_string))
        };
        sqlx::query(
            "UPDATE devices SET last_seen = ?, name = ?, vendor = COALESCE(vendor, ?) WHERE id = ?",
        )
        .bind(now_iso)
        .bind(&next_name)
        .bind(vendor_clean)
        .bind(existing.id)
        .execute(pool)
        .await?;
        let updated = get_device_by_id(pool, existing.id).await?.unwrap_or(existing);
        return Ok((updated, false));
    }

    let res = sqlx::query(
        "INSERT INTO devices (identifier, mac, name, last_ip, vendor, first_seen, last_seen, is_monitored, is_randomized_mac, is_custom_name)
         VALUES (?, NULL, ?, ?, ?, ?, ?, 1, 0, 0)",
    )
    .bind(format!("ip:{}", ip))
    .bind(auto_name_clean)
    .bind(ip)
    .bind(vendor_clean)
    .bind(now_iso)
    .bind(now_iso)
    .execute(pool)
    .await?;

    let created = get_device_by_id(pool, res.last_insert_rowid())
        .await?
        .expect("inserted device should exist");
    Ok((created, true))
}

pub async fn backfill_vendors_from_oui(
    pool: &SqlitePool,
    oui: &crate::collector::oui::OuiDatabase,
) -> Result<usize, sqlx::Error> {
    let all = sqlx::query_as::<_, Device>("SELECT * FROM devices WHERE mac IS NOT NULL")
        .fetch_all(pool)
        .await?;
    let mut updated = 0usize;
    for dev in all {
        let Some(ref mac) = dev.mac else {
            continue;
        };
        let Some((friendly, org)) = oui.lookup(mac) else {
            continue;
        };
        let needs_vendor = dev
            .vendor
            .as_deref()
            .map(|v| v.trim().is_empty())
            .unwrap_or(true);
        let needs_name = dev.is_custom_name == 0
            && dev
                .name
                .as_deref()
                .map(|n| n.trim().is_empty())
                .unwrap_or(true);
        if needs_vendor || needs_name {
            let next_name = if needs_name {
                Some(friendly)
            } else {
                dev.name.clone()
            };
            let next_vendor = if needs_vendor {
                Some(org)
            } else {
                dev.vendor.clone()
            };
            sqlx::query("UPDATE devices SET name = ?, vendor = ? WHERE id = ?")
                .bind(next_name)
                .bind(next_vendor)
                .bind(dev.id)
                .execute(pool)
                .await?;
            updated += 1;
        }
    }
    Ok(updated)
}

pub async fn get_device_by_id(pool: &SqlitePool, id: i64) -> Result<Option<Device>, sqlx::Error> {
    sqlx::query_as::<_, Device>("SELECT * FROM devices WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn list_all_devices(pool: &SqlitePool) -> Result<Vec<Device>, sqlx::Error> {
    sqlx::query_as::<_, Device>("SELECT * FROM devices ORDER BY id ASC")
        .fetch_all(pool)
        .await
}

pub async fn touch_device_presence(
    pool: &SqlitePool,
    id: i64,
    now_iso: &str,
    new_ip: Option<&str>,
) -> Result<(), sqlx::Error> {
    if let Some(ip) = new_ip.map(str::trim).filter(|s| !s.is_empty()) {
        sqlx::query("UPDATE devices SET last_seen = ?, last_ip = ? WHERE id = ?")
            .bind(now_iso)
            .bind(ip)
            .bind(id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query("UPDATE devices SET last_seen = ? WHERE id = ?")
            .bind(now_iso)
            .bind(id)
            .execute(pool)
            .await?;
    }
    Ok(())
}

pub async fn update_device(
    pool: &SqlitePool,
    id: i64,
    name: Option<Option<String>>,
    is_monitored: Option<bool>,
    notes: Option<Option<String>>,
) -> Result<Option<Device>, sqlx::Error> {
    let Some(existing) = get_device_by_id(pool, id).await? else {
        return Ok(None);
    };

    let (next_name, next_custom) = match name {
        Some(Some(s)) => {
            let trimmed = s.trim().to_string();
            if trimmed.is_empty() {
                (None, 0)
            } else {
                (Some(trimmed), 1)
            }
        }
        Some(None) => (None, 0),
        None => (existing.name, existing.is_custom_name),
    };

    let next_monitored = is_monitored
        .map(|b| if b { 1 } else { 0 })
        .unwrap_or(existing.is_monitored);

    let next_notes = match notes {
        Some(n) => n.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        None => existing.notes,
    };

    sqlx::query(
        "UPDATE devices SET name = ?, is_custom_name = ?, is_monitored = ?, notes = ? WHERE id = ?",
    )
    .bind(next_name)
    .bind(next_custom)
    .bind(next_monitored)
    .bind(next_notes)
    .bind(id)
    .execute(pool)
    .await?;

    get_device_by_id(pool, id).await
}

pub async fn list_device_summaries(
    pool: &SqlitePool,
    today_start_iso: &str,
) -> Result<Vec<DeviceSummary>, sqlx::Error> {
    let devices = sqlx::query_as::<_, Device>(
        "SELECT * FROM devices ORDER BY last_seen DESC, id DESC",
    )
    .fetch_all(pool)
    .await?;

    let counts: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT device_id, COALESCE(SUM(hit_count), 0) as cnt FROM dns_events WHERE timestamp >= ? GROUP BY device_id",
    )
    .bind(today_start_iso)
    .fetch_all(pool)
    .await?;
    let count_map: HashMap<i64, i64> = counts.into_iter().collect();

    let alert_counts: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT device_id, COALESCE(SUM(hit_count), 0) as cnt FROM alerts WHERE device_id IS NOT NULL AND alert_type = 'category' AND updated_at >= ? GROUP BY device_id",
    )
    .bind(today_start_iso)
    .fetch_all(pool)
    .await?;
    let alert_map: HashMap<i64, i64> = alert_counts.into_iter().collect();

    let top_cats: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT device_id, category, COALESCE(SUM(hit_count), 0) as cnt
         FROM dns_events
         WHERE timestamp >= ? AND category != 'lainnya'
         GROUP BY device_id, category
         ORDER BY device_id, cnt DESC",
    )
    .bind(today_start_iso)
    .fetch_all(pool)
    .await?;

    let mut top_cat_map: HashMap<i64, String> = HashMap::new();
    for (dev_id, cat, _) in top_cats {
        top_cat_map.entry(dev_id).or_insert(cat);
    }

    let online_mins = crate::db::rules::online_timeout_minutes(pool).await;
    let online_cutoff = Utc::now() - Duration::minutes(online_mins);

    Ok(devices
        .into_iter()
        .map(|d| {
            let is_online = DateTime::parse_from_rfc3339(&d.last_seen)
                .map(|dt| dt.with_timezone(&Utc) >= online_cutoff)
                .unwrap_or(false);
            let is_named = d.name.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
            let disp = display_name(&d);
            let q_cnt = count_map.get(&d.id).copied().unwrap_or(0);
            let a_cnt = alert_map.get(&d.id).copied().unwrap_or(0);
            let top_cat = top_cat_map.get(&d.id).cloned();
            DeviceSummary {
                device: d,
                display_name: disp,
                is_named,
                is_online,
                query_count_today: q_cnt,
                alert_count_today: a_cnt,
                top_category: top_cat,
            }
        })
        .collect())
}

pub struct DeviceRangeAnalytics {
    pub hourly: Vec<HourlyStat>,
    pub categories: Vec<CategoryStat>,
    pub top_domains: Vec<TopDomainStat>,
    pub total_queries: i64,
    pub stored_rows: i64,
}

pub async fn get_device_analytics_range(
    pool: &SqlitePool,
    device_id: i64,
    days: i64,
    search: Option<&str>,
    category: Option<&str>,
) -> Result<DeviceRangeAnalytics, sqlx::Error> {
    let clamped_days = days.clamp(1, 90);
    let since_iso = if clamped_days <= 1 {
        (Utc::now() - Duration::hours(24)).to_rfc3339()
    } else {
        (Utc::now() - Duration::days(clamped_days)).to_rfc3339()
    };

    let events_in_range = sqlx::query_as::<_, DnsEvent>(
        "SELECT * FROM dns_events WHERE device_id = ? AND last_seen >= ? ORDER BY last_seen DESC",
    )
    .bind(device_id)
    .bind(&since_iso)
    .fetch_all(pool)
    .await?;

    let now_local = Local::now();
    let hourly = if clamped_days <= 1 {
        let mut hour_buckets: Vec<(String, i64, i64)> = (0..24)
            .rev()
            .map(|offset| {
                let dt = now_local - Duration::hours(offset);
                (format!("{:02}:00", dt.hour()), 0, 0)
            })
            .collect();

        for ev in &events_in_range {
            if let Ok(dt) = DateTime::parse_from_rfc3339(&ev.last_seen) {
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

        hour_buckets
            .into_iter()
            .map(|(hour, total, violations)| HourlyStat {
                hour,
                total,
                violations,
            })
            .collect()
    } else {
        let mut day_buckets: Vec<(String, i64, i64)> = (0..clamped_days)
            .rev()
            .map(|offset| {
                let dt = now_local - Duration::days(offset);
                (dt.format("%d/%m").to_string(), 0, 0)
            })
            .collect();

        for ev in &events_in_range {
            if let Ok(dt) = DateTime::parse_from_rfc3339(&ev.last_seen) {
                let local_dt = dt.with_timezone(&Local);
                let label = local_dt.format("%d/%m").to_string();
                if let Some(bucket) = day_buckets.iter_mut().rev().find(|b| b.0 == label) {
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

        day_buckets
            .into_iter()
            .map(|(hour, total, violations)| HourlyStat {
                hour,
                total,
                violations,
            })
            .collect()
    };

    let total_queries: i64 = events_in_range.iter().map(|e| e.hit_count).sum();

    let (stored_rows,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM dns_events WHERE device_id = ?")
            .bind(device_id)
            .fetch_one(pool)
            .await?;

    let categories = sqlx::query_as::<_, CategoryStat>(
        "SELECT category, COALESCE(SUM(hit_count), 0) as count
         FROM dns_events
         WHERE device_id = ? AND last_seen >= ?
         GROUP BY category
         ORDER BY count DESC",
    )
    .bind(device_id)
    .bind(&since_iso)
    .fetch_all(pool)
    .await?;

    let search_pattern = search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_ascii_lowercase()));
    let cat_filter = category
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");

    let mut qb: sqlx::QueryBuilder<sqlx::Sqlite> = sqlx::QueryBuilder::new(
        "SELECT domain, category, category_source, COALESCE(SUM(hit_count), 0) as hits, MAX(last_seen) as last_seen
         FROM dns_events
         WHERE device_id = ",
    );
    qb.push_bind(device_id);
    qb.push(" AND last_seen >= ");
    qb.push_bind(since_iso);
    if let Some(pat) = search_pattern {
        qb.push(" AND LOWER(domain) LIKE ");
        qb.push_bind(pat);
    }
    if let Some(cat) = cat_filter {
        qb.push(" AND category = ");
        qb.push_bind(cat.to_string());
    }
    qb.push(" GROUP BY domain, category, category_source ORDER BY last_seen DESC LIMIT 300");

    let top_domains = qb
        .build_query_as::<TopDomainStat>()
        .fetch_all(pool)
        .await?;

    Ok(DeviceRangeAnalytics {
        hourly,
        categories,
        top_domains,
        total_queries,
        stored_rows,
    })
}

pub async fn clear_device_history(
    pool: &SqlitePool,
    device_id: i64,
    older_than_days: Option<i64>,
    include_alerts: bool,
) -> Result<(u64, u64), sqlx::Error> {
    let (deleted_events, deleted_alerts) = match older_than_days.filter(|d| *d > 0) {
        Some(days) => {
            let cutoff = (Utc::now() - Duration::days(days)).to_rfc3339();
            let ev_res =
                sqlx::query("DELETE FROM dns_events WHERE device_id = ? AND last_seen < ?")
                    .bind(device_id)
                    .bind(&cutoff)
                    .execute(pool)
                    .await?;
            let al_cnt = if include_alerts {
                sqlx::query("DELETE FROM alerts WHERE device_id = ? AND updated_at < ?")
                    .bind(device_id)
                    .bind(&cutoff)
                    .execute(pool)
                    .await?
                    .rows_affected()
            } else {
                0
            };
            (ev_res.rows_affected(), al_cnt)
        }
        None => {
            let ev_res = sqlx::query("DELETE FROM dns_events WHERE device_id = ?")
                .bind(device_id)
                .execute(pool)
                .await?;
            let al_cnt = if include_alerts {
                sqlx::query("DELETE FROM alerts WHERE device_id = ?")
                    .bind(device_id)
                    .execute(pool)
                    .await?
                    .rows_affected()
            } else {
                0
            };
            (ev_res.rows_affected(), al_cnt)
        }
    };

    if deleted_events > 0 || deleted_alerts > 0 {
        compact_db(pool).await;
    }

    Ok((deleted_events, deleted_alerts))
}

pub async fn clear_all_history(
    pool: &SqlitePool,
    older_than_days: Option<i64>,
    include_alerts: bool,
) -> Result<(u64, u64), sqlx::Error> {
    let (deleted_events, deleted_alerts) = match older_than_days.filter(|d| *d > 0) {
        Some(days) => {
            let cutoff = (Utc::now() - Duration::days(days)).to_rfc3339();
            let ev_res = sqlx::query("DELETE FROM dns_events WHERE last_seen < ?")
                .bind(&cutoff)
                .execute(pool)
                .await?;
            let al_cnt = if include_alerts {
                sqlx::query("DELETE FROM alerts WHERE updated_at < ?")
                    .bind(&cutoff)
                    .execute(pool)
                    .await?
                    .rows_affected()
            } else {
                0
            };
            (ev_res.rows_affected(), al_cnt)
        }
        None => {
            let ev_res = sqlx::query("DELETE FROM dns_events").execute(pool).await?;
            let al_cnt = if include_alerts {
                sqlx::query("DELETE FROM alerts")
                    .execute(pool)
                    .await?
                    .rows_affected()
            } else {
                0
            };
            (ev_res.rows_affected(), al_cnt)
        }
    };

    if deleted_events > 0 || deleted_alerts > 0 {
        compact_db(pool).await;
    }

    Ok((deleted_events, deleted_alerts))
}

pub async fn delete_device(pool: &SqlitePool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM devices WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    let deleted = res.rows_affected() > 0;
    if deleted {
        compact_db(pool).await;
    }
    Ok(deleted)
}

pub async fn compact_db(pool: &SqlitePool) {
    let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").execute(pool).await;
    let _ = sqlx::query("VACUUM").execute(pool).await;
}

pub fn db_size_bytes(database_url: &str) -> u64 {
    let Some(raw) = database_url.strip_prefix("sqlite:") else {
        return 0;
    };
    let path = raw.split('?').next().unwrap_or(raw);
    if path == ":memory:" {
        return 0;
    }
    let main_sz = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let wal_sz = std::fs::metadata(format!("{}-wal", path))
        .map(|m| m.len())
        .unwrap_or(0);
    main_sz + wal_sz
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_and_randomized_mac() {
        assert_eq!(
            normalize_mac("AA-BB-CC-DD-EE-FF").as_deref(),
            Some("aa:bb:cc:dd:ee:ff")
        );
        assert_eq!(normalize_mac("invalid"), None);

        // Bit 1 of first octet set (0x02, 0x06, 0x0a, 0x0e, etc.) => locally administered / randomized
        assert!(is_randomized_mac("da:a1:19:00:11:22"));
        assert!(is_randomized_mac("02:11:22:33:44:55"));
        // Universal IEEE OUI MAC (bit 1 == 0)
        assert!(!is_randomized_mac("00:1a:2b:3c:4d:5e"));
        assert!(!is_randomized_mac("b8:27:eb:12:34:56"));
    }
}
