pub mod matcher;
pub mod updater;

pub use matcher::{normalize_domain, ClassificationResult, Classifier};

use crate::{config::AppConfig, db::rules};
use anyhow::Result;
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio::sync::RwLock;

pub async fn build_classifier_from_sources(
    pool: &SqlitePool,
    cfg: &AppConfig,
) -> Result<Classifier> {
    let custom_dir = cfg.config_dir.join("custom");
    let file_whitelist = updater::load_lines_file(&custom_dir.join("whitelist.txt"));
    let porn_keywords = updater::load_lines_file(&custom_dir.join("porn_keywords.txt"));
    let judol_keywords = updater::load_lines_file(&custom_dir.join("judol_keywords.txt"));
    let db_rules = rules::list_domain_rules(pool).await?;
    let blocklist = updater::load_compact_blocklist(pool, &cfg.blocklist_cache_dir).await?;

    let clf = Classifier::build_with_compact(
        file_whitelist,
        porn_keywords,
        judol_keywords,
        &db_rules,
        blocklist,
    );
    let (wl, mr, bl, kw) = clf.stats();
    tracing::info!(
        whitelist = wl,
        manual_rules = mr,
        blocklist_domains = bl,
        keywords = kw,
        "Classifier berhasil dimuat"
    );
    Ok(clf)
}

pub async fn reload_classifier(
    pool: &SqlitePool,
    cfg: &AppConfig,
    target: &Arc<RwLock<Classifier>>,
) -> Result<()> {
    let next = build_classifier_from_sources(pool, cfg).await?;
    let mut guard = target.write().await;
    *guard = next;
    Ok(())
}
