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
    hint_name: Option<&str>,
    now_iso: &str,
) -> Result<(Device, bool), sqlx::Error> {
    let norm_mac = mac_opt.and_then(normalize_mac);
    let hint_clean = hint_name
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
            let vendor = existing
                .vendor
                .clone()
                .or_else(|| hint_clean.map(|h| format!("Hint: {}", h)));
            sqlx::query(
                "UPDATE devices SET last_ip = ?, last_seen = ?, vendor = COALESCE(?, vendor) WHERE id = ?",
            )
            .bind(ip)
            .bind(now_iso)
            .bind(&vendor)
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
            let vendor = ip_only
                .vendor
                .clone()
                .or_else(|| hint_clean.map(|h| format!("Hint: {}", h)));
            sqlx::query(
                "UPDATE devices SET identifier = ?, mac = ?, last_ip = ?, last_seen = ?, is_randomized_mac = ?, vendor = COALESCE(?, vendor) WHERE id = ?",
            )
            .bind(format!("mac:{}", mac))
            .bind(mac)
            .bind(ip)
            .bind(now_iso)
            .bind(rand_mac)
            .bind(&vendor)
            .bind(ip_only.id)
            .execute(pool)
            .await?;

            let updated = get_device_by_id(pool, ip_only.id).await?.unwrap_or(ip_only);
            return Ok((updated, false));
        }

        let rand_mac = if is_randomized_mac(mac) { 1 } else { 0 };
        let vendor = hint_clean.map(|h| format!("Hint: {}", h));
        let res = sqlx::query(
            "INSERT INTO devices (identifier, mac, name, last_ip, vendor, first_seen, last_seen, is_monitored, is_randomized_mac)
             VALUES (?, ?, NULL, ?, ?, ?, ?, 1, ?)",
        )
        .bind(format!("mac:{}", mac))
        .bind(mac)
        .bind(ip)
        .bind(vendor)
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
        let vendor = existing
            .vendor
            .clone()
            .or_else(|| hint_clean.map(|h| format!("Hint: {}", h)));
        sqlx::query(
            "UPDATE devices SET last_seen = ?, vendor = COALESCE(?, vendor) WHERE id = ?",
        )
        .bind(now_iso)
        .bind(&vendor)
        .bind(existing.id)
        .execute(pool)
        .await?;
        let updated = get_device_by_id(pool, existing.id).await?.unwrap_or(existing);
        return Ok((updated, false));
    }

    let vendor = hint_clean.map(|h| format!("Hint: {}", h));
    let res = sqlx::query(
        "INSERT INTO devices (identifier, mac, name, last_ip, vendor, first_seen, last_seen, is_monitored, is_randomized_mac)
         VALUES (?, NULL, NULL, ?, ?, ?, ?, 1, 0)",
    )
    .bind(format!("ip:{}", ip))
    .bind(ip)
    .bind(vendor)
    .bind(now_iso)
    .bind(now_iso)
    .execute(pool)
    .await?;

    let created = get_device_by_id(pool, res.last_insert_rowid())
        .await?
        .expect("inserted device should exist");
    Ok((created, true))
}

pub async fn get_device_by_id(pool: &SqlitePool, id: i64) -> Result<Option<Device>, sqlx::Error> {
    sqlx::query_as::<_, Device>("SELECT * FROM devices WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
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

    let next_name = match name {
        Some(Some(s)) => {
            let trimmed = s.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        Some(None) => None,
        None => existing.name,
    };

    let next_monitored = is_monitored
        .map(|b| if b { 1 } else { 0 })
        .unwrap_or(existing.is_monitored);

    let next_notes = match notes {
        Some(n) => n.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        None => existing.notes,
    };

    sqlx::query("UPDATE devices SET name = ?, is_monitored = ?, notes = ? WHERE id = ?")
        .bind(next_name)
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

    let online_cutoff = Utc::now() - Duration::minutes(15);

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

pub async fn get_device_analytics(
    pool: &SqlitePool,
    device_id: i64,
    since_24h_iso: &str,
) -> Result<(Vec<HourlyStat>, Vec<CategoryStat>, Vec<TopDomainStat>), sqlx::Error> {
    let events_24h = sqlx::query_as::<_, DnsEvent>(
        "SELECT * FROM dns_events WHERE device_id = ? AND timestamp >= ? ORDER BY timestamp DESC",
    )
    .bind(device_id)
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
         WHERE device_id = ? AND timestamp >= ?
         GROUP BY category
         ORDER BY count DESC",
    )
    .bind(device_id)
    .bind(since_24h_iso)
    .fetch_all(pool)
    .await?;

    let top_domains = sqlx::query_as::<_, TopDomainStat>(
        "SELECT domain, category, category_source, COALESCE(SUM(hit_count), 0) as hits, MAX(last_seen) as last_seen
         FROM dns_events
         WHERE device_id = ?
         GROUP BY domain, category, category_source
         ORDER BY last_seen DESC
         LIMIT 100",
    )
    .bind(device_id)
    .fetch_all(pool)
    .await?;

    Ok((hourly, categories, top_domains))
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
