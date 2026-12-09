pub mod alerts;
pub mod devices;
pub mod events;
pub mod marketplace;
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

        // 5. Marketplace pack tracking & rule_pack cleanup
        let inst = marketplace::upsert_installed(
            &pool,
            "whitelist-edukasi-bank-id",
            "Whitelist Edukasi",
            "rule_pack",
            "lainnya",
            "1.0.0",
            "WaLMaN-s",
            None,
            None,
        )
        .await
        .unwrap();
        assert_eq!(inst.pack_id, "whitelist-edukasi-bank-id");
        let note = format!(
            "{} Whitelist Edukasi",
            marketplace::marketplace_rule_note_prefix("whitelist-edukasi-bank-id")
        );
        rules::upsert_domain_rule(&pool, "kemdikbud.go.id", "lainnya", "whitelist", Some(&note))
            .await
            .unwrap();
        assert_eq!(
            marketplace::count_domain_rules_for_pack(&pool, "whitelist-edukasi-bank-id")
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            marketplace::delete_domain_rules_for_pack(&pool, "whitelist-edukasi-bank-id")
                .await
                .unwrap(),
            1
        );
        assert!(marketplace::delete_installed(&pool, "whitelist-edukasi-bank-id")
            .await
            .unwrap());
    }
}
