pub mod alerts;
pub mod devices;
pub mod events;
pub mod models;
pub mod rules;

use anyhow::{Context, Result};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    SqlitePool,
};
use std::{fs, path::Path, str::FromStr, time::Duration};

pub async fn init_db(database_url: &str, data_dir: &Path) -> Result<SqlitePool> {
    if !data_dir.exists() {
        fs::create_dir_all(data_dir)
            .with_context(|| format!("Gagal membuat direktori data {}", data_dir.display()))?;
    }

    // Ensure SQLite file directory exists when path is file-based
    if let Some(raw_path) = database_url.strip_prefix("sqlite:") {
        let file_part = raw_path.split('?').next().unwrap_or(raw_path);
        if file_part != ":memory:" {
            if let Some(parent) = Path::new(file_part).parent() {
                if !parent.as_os_str().is_empty() && !parent.exists() {
                    fs::create_dir_all(parent)?;
                }
            }
        }
    }

    let opts = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(opts)
        .await
        .context("Gagal membuka koneksi database SQLite")?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("Gagal menjalankan migrasi SQLite")?;

    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[tokio::test]
    async fn test_migrations_and_core_workflows() {
        let pool = init_db("sqlite::memory:", Path::new("/tmp/wifi_monitor_test_dir"))
            .await
            .expect("init memory sqlite");

        let t1 = Utc::now().to_rfc3339();
        // 1. Device starts as IP-only, then upgrades cleanly when MAC + brand arrives
        let (dev1, is_new1) =
            devices::upsert_device_from_query(&pool, "192.168.2.50", None, None, None, &t1)
                .await
                .unwrap();
        assert!(is_new1);
        assert_eq!(dev1.identifier, "ip:192.168.2.50");
        assert_eq!(dev1.is_custom_name, 0);

        let (dev2, is_new2) = devices::upsert_device_from_query(
            &pool,
            "192.168.2.50",
            Some("da:a1:19:12:34:56"),
            Some("Galaxy-A54 (HP Samsung)"),
            Some("Samsung Electronics"),
            &t1,
        )
        .await
        .unwrap();
        assert!(!is_new2);
        assert_eq!(dev1.id, dev2.id);
        assert_eq!(dev2.is_randomized_mac, 1);
        assert_eq!(dev2.name.as_deref(), Some("Galaxy-A54 (HP Samsung)"));
        assert_eq!(dev2.is_custom_name, 0);

        // Manual rename locks is_custom_name = 1 so auto-detection won't overwrite it
        let renamed = devices::update_device(
            &pool,
            dev2.id,
            Some(Some("HP Adik".to_string())),
            None,
            None,
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(renamed.name.as_deref(), Some("HP Adik"));
        assert_eq!(renamed.is_custom_name, 1);

        let (dev_after, _) = devices::upsert_device_from_query(
            &pool,
            "192.168.2.50",
            Some("da:a1:19:12:34:56"),
            Some("HP Lain"),
            Some("Other"),
            &t1,
        )
        .await
        .unwrap();
        assert_eq!(dev_after.name.as_deref(), Some("HP Adik"));

        // 2. Rapid repeated DNS queries collapse into one row (FR-03)
        let (ev1, ins1) = events::record_dns_event(
            &pool,
            dev2.id,
            "192.168.2.50",
            "bad.example.com",
            "A",
            "pornografi",
            "allowed",
            "blocklist",
            &t1,
            30,
        )
        .await
        .unwrap();
        assert!(ins1);
        assert_eq!(ev1.hit_count, 1);

        let (ev2, ins2) = events::record_dns_event(
            &pool,
            dev2.id,
            "192.168.2.50",
            "bad.example.com",
            "A",
            "pornografi",
            "allowed",
            "blocklist",
            &t1,
            30,
        )
        .await
        .unwrap();
        assert!(!ins2);
        assert_eq!(ev2.id, ev1.id);
        assert_eq!(ev2.hit_count, 2);

        // 3. Repeated alerts within 10 minutes merge and increment hit_count (FR-36)
        let (al1, a_new1) = alerts::upsert_category_alert(
            &pool,
            dev2.id,
            "pornografi",
            "bad.example.com",
            "blocklist",
            "msg1",
            &t1,
            10,
        )
        .await
        .unwrap();
        assert!(a_new1);
        assert_eq!(al1.hit_count, 1);

        let (al2, a_new2) = alerts::upsert_category_alert(
            &pool,
            dev2.id,
            "pornografi",
            "bad.example.com",
            "blocklist",
            "msg2",
            &t1,
            10,
        )
        .await
        .unwrap();
        assert!(!a_new2);
        assert_eq!(al2.id, al1.id);
        assert_eq!(al2.hit_count, 2);

        // 4. Range analytics (1d, 7d, 30d) + clear device history + delete device
        let r7 = devices::get_device_analytics_range(&pool, dev2.id, 7, Some("bad"), None)
            .await
            .unwrap();
        assert_eq!(r7.hourly.len(), 7);
        assert_eq!(r7.total_queries, 2);
        assert_eq!(r7.top_domains.len(), 1);

        let r30 = devices::get_device_analytics_range(&pool, dev2.id, 30, None, None)
            .await
            .unwrap();
        assert_eq!(r30.hourly.len(), 30);

        let (del_ev, del_al) = devices::clear_device_history(&pool, dev2.id, None, true)
            .await
            .unwrap();
        assert_eq!(del_ev, 1);
        assert_eq!(del_al, 1);

        let after = devices::get_device_analytics_range(&pool, dev2.id, 30, None, None)
            .await
            .unwrap();
        assert_eq!(after.total_queries, 0);
        assert_eq!(after.stored_rows, 0);

        assert!(devices::delete_device(&pool, dev2.id).await.unwrap());
        assert!(devices::get_device_by_id(&pool, dev2.id).await.unwrap().is_none());

        // 5. mark_domain_alerts_read marks exact + subdomain alerts read without touching other domains
        let (dev_a, _) =
            devices::upsert_device_from_query(&pool, "192.168.2.60", None, None, None, &t1)
                .await
                .unwrap();
        let (dev_b, _) =
            devices::upsert_device_from_query(&pool, "192.168.2.61", None, None, None, &t1)
                .await
                .unwrap();

        alerts::upsert_category_alert(&pool, dev_a.id, "lainnya", "safe.example.com", "none", "m1", &t1, 10)
            .await
            .unwrap();
        alerts::upsert_category_alert(&pool, dev_a.id, "lainnya", "cdn.safe.example.com", "none", "m2", &t1, 10)
            .await
            .unwrap();
        alerts::upsert_category_alert(&pool, dev_a.id, "lainnya", "other.example.net", "none", "m3", &t1, 10)
            .await
            .unwrap();
        assert_eq!(alerts::unread_count(&pool).await.unwrap(), 3);
        let cleared_alerts = alerts::mark_domain_alerts_read(&pool, "safe.example.com")
            .await
            .unwrap();
        assert_eq!(cleared_alerts, 2);
        assert_eq!(alerts::unread_count(&pool).await.unwrap(), 1);

        // 6. Auto-clear per device when log rows reach limit (500) without affecting other devices
        events::record_dns_event(&pool, dev_b.id, "192.168.2.61", "keep.example.com", "A", "lainnya", "allowed", "none", &t1, 0)
            .await
            .unwrap();
        for i in 0..499 {
            let dom = format!("d{}.example.com", i);
            events::record_dns_event(&pool, dev_a.id, "192.168.2.60", &dom, "A", "lainnya", "allowed", "none", &t1, 0)
                .await
                .unwrap();
        }
        assert_eq!(
            events::clear_device_events_if_limit_reached(&pool, dev_a.id, 500)
                .await
                .unwrap(),
            0
        );
        // 500th log triggers auto-clear for dev_a only
        events::record_dns_event(&pool, dev_a.id, "192.168.2.60", "d499.example.com", "A", "lainnya", "allowed", "none", &t1, 0)
            .await
            .unwrap();
        assert_eq!(
            events::clear_device_events_if_limit_reached(&pool, dev_a.id, 500)
                .await
                .unwrap(),
            500
        );
        let (cnt_a,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM dns_events WHERE device_id = ?")
            .bind(dev_a.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        let (cnt_b,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM dns_events WHERE device_id = ?")
            .bind(dev_b.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(cnt_a, 0);
        assert_eq!(cnt_b, 1);
    }

    #[tokio::test]
    async fn test_delete_single_and_bulk_alerts() {
        let pool = init_db("sqlite::memory:", Path::new("/tmp/wifi_monitor_test_dir"))
            .await
            .expect("init memory sqlite");

        let t1 = Utc::now().to_rfc3339();
        let (dev, _) =
            devices::upsert_device_from_query(&pool, "192.168.2.70", None, None, None, &t1)
                .await
                .unwrap();

        let (a1, _) = alerts::upsert_category_alert(
            &pool, dev.id, "pornografi", "a.example.com", "blocklist", "m1", &t1, 10,
        )
        .await
        .unwrap();
        let (a2, _) = alerts::upsert_category_alert(
            &pool, dev.id, "judi_online", "b.example.com", "blocklist", "m2", &t1, 10,
        )
        .await
        .unwrap();
        let (_a3, _) = alerts::upsert_category_alert(
            &pool, dev.id, "judi_online", "c.example.com", "blocklist", "m3", &t1, 10,
        )
        .await
        .unwrap();

        assert_eq!(alerts::unread_count(&pool).await.unwrap(), 3);
        assert!(alerts::delete_alert(&pool, a1.id).await.unwrap());
        assert!(!alerts::delete_alert(&pool, a1.id).await.unwrap());
        assert_eq!(alerts::unread_count(&pool).await.unwrap(), 2);

        // Mark a2 read, then delete read_only => removes only a2
        assert!(alerts::mark_read(&pool, a2.id).await.unwrap());
        assert_eq!(alerts::delete_alerts(&pool, Some(dev.id), Some("judi_online"), true).await.unwrap(), 1);
        assert_eq!(alerts::unread_count(&pool).await.unwrap(), 1);

        // Clear remaining alerts
        assert_eq!(alerts::delete_alerts(&pool, None, None, false).await.unwrap(), 1);
        assert_eq!(alerts::unread_count(&pool).await.unwrap(), 0);
    }
}
