use crate::db::models::MarketplaceInstalled;
use chrono::Utc;
use sqlx::SqlitePool;

pub async fn list_installed(pool: &SqlitePool) -> Result<Vec<MarketplaceInstalled>, sqlx::Error> {
    sqlx::query_as::<_, MarketplaceInstalled>(
        "SELECT * FROM marketplace_installed ORDER BY installed_at DESC",
    )
    .fetch_all(pool)
    .await
}

pub async fn get_installed(
    pool: &SqlitePool,
    pack_id: &str,
) -> Result<Option<MarketplaceInstalled>, sqlx::Error> {
    sqlx::query_as::<_, MarketplaceInstalled>(
        "SELECT * FROM marketplace_installed WHERE pack_id = ?",
    )
    .bind(pack_id)
    .fetch_optional(pool)
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_installed(
    pool: &SqlitePool,
    pack_id: &str,
    name: &str,
    pack_type: &str,
    category: &str,
    version: &str,
    author: &str,
    source_url: Option<&str>,
    blocklist_source_id: Option<i64>,
) -> Result<MarketplaceInstalled, sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO marketplace_installed (
            pack_id, name, pack_type, category, version, author, source_url, blocklist_source_id, installed_at, updated_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(pack_id) DO UPDATE SET
            name = excluded.name,
            pack_type = excluded.pack_type,
            category = excluded.category,
            version = excluded.version,
            author = excluded.author,
            source_url = excluded.source_url,
            blocklist_source_id = excluded.blocklist_source_id,
            updated_at = excluded.updated_at",
    )
    .bind(pack_id)
    .bind(name)
    .bind(pack_type)
    .bind(category)
    .bind(version)
    .bind(author)
    .bind(source_url)
    .bind(blocklist_source_id)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    sqlx::query_as::<_, MarketplaceInstalled>(
        "SELECT * FROM marketplace_installed WHERE pack_id = ?",
    )
    .bind(pack_id)
    .fetch_one(pool)
    .await
}

pub async fn delete_installed(pool: &SqlitePool, pack_id: &str) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM marketplace_installed WHERE pack_id = ?")
        .bind(pack_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub fn marketplace_rule_note_prefix(pack_id: &str) -> String {
    format!("[marketplace:{}]", pack_id)
}

pub async fn delete_domain_rules_for_pack(
    pool: &SqlitePool,
    pack_id: &str,
) -> Result<u64, sqlx::Error> {
    let like_pat = format!("{}%", marketplace_rule_note_prefix(pack_id));
    let res = sqlx::query("DELETE FROM domain_rules WHERE note LIKE ?")
        .bind(like_pat)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

pub async fn count_domain_rules_for_pack(
    pool: &SqlitePool,
    pack_id: &str,
) -> Result<i64, sqlx::Error> {
    let like_pat = format!("{}%", marketplace_rule_note_prefix(pack_id));
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM domain_rules WHERE note LIKE ?")
        .bind(like_pat)
        .fetch_one(pool)
        .await?;
    Ok(count)
}
