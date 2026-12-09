use crate::{
    classifier,
    db::{marketplace as mp_db, models::MarketplaceInstalled, rules},
    error::{AppError, AppResult},
    state::AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, time::Duration};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MarketplacePackManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(rename = "type")]
    pub pack_type: String,
    pub category: String,
    pub author: String,
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub verified: bool,
    pub source_url: Option<String>,
    pub rule_type: Option<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    pub domain_count: Option<i64>,
    pub homepage: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MarketplaceIndex {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub generated_at: Option<String>,
    pub repository: Option<String>,
    #[serde(default)]
    pub total_packs: usize,
    #[serde(default)]
    pub packs: Vec<MarketplacePackManifest>,
}

fn default_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize)]
pub struct MarketplacePackView {
    #[serde(flatten)]
    pub manifest: MarketplacePackManifest,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub update_available: bool,
    pub installed_at: Option<String>,
    pub active_domain_count: Option<i64>,
    pub last_synced_at: Option<String>,
    pub last_error: Option<String>,
    pub already_in_blocklists: bool,
}

#[derive(Debug, Serialize)]
pub struct MarketplaceCatalogResponse {
    pub registry_url: String,
    pub repository: String,
    pub source: String, // "remote" | "local_fallback"
    pub remote_error: Option<String>,
    pub generated_at: Option<String>,
    pub auto_sync: bool,
    pub installed_count: usize,
    pub updates_available: usize,
    pub packs: Vec<MarketplacePackView>,
}

#[derive(Debug, Deserialize)]
pub struct InstallPackRequest {
    pub pack_id: String,
}

#[derive(Debug, Serialize)]
pub struct InstallPackResponse {
    pub ok: bool,
    pub pack_id: String,
    pub version: String,
    pub pack_type: String,
    pub applied_domains: usize,
    pub warning: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMarketplaceSettingsRequest {
    pub registry_url: Option<String>,
    pub auto_sync: Option<bool>,
}

async fn resolve_registry_url(state: &AppState) -> String {
    match rules::get_setting(&state.db, "marketplace_registry_url").await {
        Ok(Some(v)) if !v.trim().is_empty() => v.trim().to_string(),
        _ => state.config.marketplace_registry_url.clone(),
    }
}

async fn resolve_auto_sync(state: &AppState) -> bool {
    match rules::get_setting(&state.db, "marketplace_auto_sync").await {
        Ok(Some(v)) => v.trim() != "false",
        _ => true,
    }
}

async fn fetch_catalog_index(
    state: &AppState,
    registry_url: &str,
) -> AppResult<(MarketplaceIndex, String, Option<String>)> {
    let client = Client::builder()
        .timeout(Duration::from_secs(
            state.config.marketplace_timeout_secs.max(5),
        ))
        .user_agent("wifi-monitor-marketplace-client/1.0")
        .build()
        .map_err(|e| AppError::Internal(e.into()))?;

    let remote_err = match client.get(registry_url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.json::<MarketplaceIndex>().await {
            Ok(idx) => return Ok((idx, "remote".to_string(), None)),
            Err(e) => Some(format!("Format JSON katalog GitHub tidak valid: {}", e)),
        },
        Ok(resp) => Some(format!("HTTP {} saat mengambil katalog GitHub", resp.status())),
        Err(e) => Some(format!("Tidak dapat terhubung ke GitHub Registry: {}", e)),
    };

    // Fallback ke katalog lokal yang dibundel di repo/container
    let fallback_path = &state.config.marketplace_fallback_index_path;
    if fallback_path.exists() {
        let raw = fs::read_to_string(fallback_path).map_err(|e| {
            AppError::Internal(anyhow::anyhow!(
                "Gagal membaca fallback katalog {}: {}",
                fallback_path.display(),
                e
            ))
        })?;
        let idx: MarketplaceIndex = serde_json::from_str(&raw).map_err(|e| {
            AppError::Internal(anyhow::anyhow!(
                "Format fallback marketplace/index.json tidak valid: {}",
                e
            ))
        })?;
        return Ok((idx, "local_fallback".to_string(), remote_err));
    }

    Err(AppError::External(remote_err.unwrap_or_else(|| {
        "Katalog Marketplace tidak tersedia".to_string()
    })))
}

async fn build_catalog_response(state: &AppState) -> AppResult<MarketplaceCatalogResponse> {
    let registry_url = resolve_registry_url(state).await;
    let auto_sync = resolve_auto_sync(state).await;
    let (index, source, remote_error) = fetch_catalog_index(state, &registry_url).await?;

    let installed_list = mp_db::list_installed(&state.db).await?;
    let installed_map: HashMap<String, MarketplaceInstalled> = installed_list
        .into_iter()
        .map(|i| (i.pack_id.clone(), i))
        .collect();

    let bl_sources = rules::list_blocklist_sources(&state.db).await?;
    let bl_by_id: HashMap<i64, _> = bl_sources.iter().map(|s| (s.id, s)).collect();
    let bl_by_url: HashMap<String, _> = bl_sources
        .iter()
        .map(|s| (s.url.trim().to_string(), s))
        .collect();

    let mut installed_count = 0usize;
    let mut updates_available = 0usize;
    let mut packs = Vec::with_capacity(index.packs.len());

    for manifest in index.packs {
        let inst = installed_map.get(&manifest.id);
        let url_match = manifest
            .source_url
            .as_deref()
            .and_then(|u| bl_by_url.get(u.trim()).copied());

        let (
            installed,
            installed_version,
            update_available,
            installed_at,
            active_domain_count,
            last_synced_at,
            last_error,
        ) = if let Some(item) = inst {
            installed_count += 1;
            let upd = item.version != manifest.version;
            if upd {
                updates_available += 1;
            }
            let (dom_cnt, synced, err) = if manifest.pack_type == "blocklist" {
                let bl = item
                    .blocklist_source_id
                    .and_then(|id| bl_by_id.get(&id).copied())
                    .or(url_match);
                match bl {
                    Some(s) => (
                        Some(s.domain_count),
                        s.last_updated.clone(),
                        s.last_error.clone(),
                    ),
                    None => (manifest.domain_count, Some(item.updated_at.clone()), None),
                }
            } else {
                let cnt = mp_db::count_domain_rules_for_pack(&state.db, &manifest.id)
                    .await
                    .unwrap_or(manifest.domains.len() as i64);
                (Some(cnt), Some(item.updated_at.clone()), None)
            };
            (
                true,
                Some(item.version.clone()),
                upd,
                Some(item.installed_at.clone()),
                dom_cnt,
                synced,
                err,
            )
        } else {
            let cnt = if manifest.pack_type == "rule_pack" {
                Some(manifest.domains.len() as i64)
            } else {
                url_match
                    .map(|s| s.domain_count)
                    .or(manifest.domain_count)
            };
            (false, None, false, None, cnt, None, None)
        };

        packs.push(MarketplacePackView {
            already_in_blocklists: !installed && url_match.is_some(),
            manifest,
            installed,
            installed_version,
            update_available,
            installed_at,
            active_domain_count,
            last_synced_at,
            last_error,
        });
    }

    let repository = index
        .repository
        .unwrap_or_else(|| "https://github.com/WaLMaN-s/wifi-monitor".to_string());

    Ok(MarketplaceCatalogResponse {
        registry_url,
        repository,
        source,
        remote_error,
        generated_at: index.generated_at,
        auto_sync,
        installed_count,
        updates_available,
        packs,
    })
}

pub async fn get_catalog(
    State(state): State<AppState>,
) -> AppResult<Json<MarketplaceCatalogResponse>> {
    let res = build_catalog_response(&state).await?;
    Ok(Json(res))
}

async fn apply_pack_install(
    state: &AppState,
    pack: &MarketplacePackManifest,
) -> AppResult<InstallPackResponse> {
    let mut warning: Option<String> = None;
    let applied_domains: usize;

    if pack.pack_type == "blocklist" {
        let Some(url) = pack
            .source_url
            .as_deref()
            .filter(|u| u.starts_with("http"))
        else {
            return Err(AppError::BadRequest(format!(
                "Pack '{}' tidak memiliki source_url http(s) yang valid",
                pack.id
            )));
        };

        let src = rules::add_blocklist_source(&state.db, &pack.name, url, &pack.category, true)
            .await?;

        applied_domains = match classifier::updater::download_single_source_by_id(
            &state.db,
            &state.config.blocklist_cache_dir,
            state.config.blocklist_download_timeout_secs,
            src.id,
        )
        .await
        {
            Ok(cnt) => cnt,
            Err(e) => {
                warning = Some(format!(
                    "Pack terdaftar, namun pengunduhan domain gagal sementara ({}). Akan dicoba ulang saat sync berikutnya.",
                    e
                ));
                0
            }
        };

        mp_db::upsert_installed(
            &state.db,
            &pack.id,
            &pack.name,
            &pack.pack_type,
            &pack.category,
            &pack.version,
            &pack.author,
            Some(url),
            Some(src.id),
        )
        .await?;
    } else if pack.pack_type == "rule_pack" {
        let rule_type = pack.rule_type.as_deref().unwrap_or("custom");
        if !matches!(rule_type, "whitelist" | "blacklist" | "custom") {
            return Err(AppError::BadRequest(format!(
                "rule_type '{}' tidak valid pada pack '{}'",
                rule_type, pack.id
            )));
        }

        // Bersihkan aturan lama dari pack yang sama agar update berjalan bersih
        mp_db::delete_domain_rules_for_pack(&state.db, &pack.id).await?;

        let note = format!(
            "{} {}",
            mp_db::marketplace_rule_note_prefix(&pack.id),
            pack.name
        );
        let mut count = 0usize;
        for raw_dom in &pack.domains {
            let pat = classifier::normalize_domain(raw_dom);
            if pat.is_empty() || !pat.contains('.') {
                continue;
            }
            let cat = if rule_type == "whitelist" {
                "lainnya"
            } else {
                &pack.category
            };
            rules::upsert_domain_rule(&state.db, &pat, cat, rule_type, Some(&note)).await?;
            count += 1;
        }
        applied_domains = count;

        mp_db::upsert_installed(
            &state.db,
            &pack.id,
            &pack.name,
            &pack.pack_type,
            &pack.category,
            &pack.version,
            &pack.author,
            pack.homepage.as_deref(),
            None,
        )
        .await?;
    } else {
        return Err(AppError::BadRequest(format!(
            "Tipe pack '{}' tidak didukung",
            pack.pack_type
        )));
    }

    classifier::reload_classifier(&state.db, &state.config, &state.classifier)
        .await
        .map_err(AppError::Internal)?;

    Ok(InstallPackResponse {
        ok: true,
        pack_id: pack.id.clone(),
        version: pack.version.clone(),
        pack_type: pack.pack_type.clone(),
        applied_domains,
        warning,
    })
}

pub async fn install_pack(
    State(state): State<AppState>,
    Json(body): Json<InstallPackRequest>,
) -> AppResult<Json<InstallPackResponse>> {
    let pack_id = body.pack_id.trim();
    if pack_id.is_empty() {
        return Err(AppError::BadRequest("pack_id wajib diisi".to_string()));
    }

    let registry_url = resolve_registry_url(&state).await;
    let (index, _, _) = fetch_catalog_index(&state, &registry_url).await?;
    let Some(pack) = index.packs.into_iter().find(|p| p.id == pack_id) else {
        return Err(AppError::NotFound(format!(
            "Pack '{}' tidak ditemukan di katalog Marketplace",
            pack_id
        )));
    };

    let res = apply_pack_install(&state, &pack).await?;
    Ok(Json(res))
}

pub async fn uninstall_pack(
    State(state): State<AppState>,
    Path(pack_id): Path<String>,
) -> AppResult<Json<serde_json::Value>> {
    let Some(installed) = mp_db::get_installed(&state.db, &pack_id).await? else {
        return Err(AppError::NotFound(format!(
            "Pack '{}' belum terpasang",
            pack_id
        )));
    };

    if installed.pack_type == "blocklist" {
        if let Some(src_id) = installed.blocklist_source_id {
            let _ = rules::delete_blocklist_source(&state.db, src_id).await?;
            let _ = fs::remove_file(classifier::updater::cache_file_for_source(
                &state.config.blocklist_cache_dir,
                src_id,
            ));
        }
    } else if installed.pack_type == "rule_pack" {
        let _ = mp_db::delete_domain_rules_for_pack(&state.db, &pack_id).await?;
    }

    mp_db::delete_installed(&state.db, &pack_id).await?;
    classifier::reload_classifier(&state.db, &state.config, &state.classifier)
        .await
        .map_err(AppError::Internal)?;

    Ok(Json(serde_json::json!({ "ok": true, "pack_id": pack_id })))
}

pub async fn sync_marketplace(
    State(state): State<AppState>,
) -> AppResult<Json<serde_json::Value>> {
    let registry_url = resolve_registry_url(&state).await;
    let (index, _, _) = fetch_catalog_index(&state, &registry_url).await?;
    let installed_list = mp_db::list_installed(&state.db).await?;

    let pack_map: HashMap<String, MarketplacePackManifest> = index
        .packs
        .into_iter()
        .map(|p| (p.id.clone(), p))
        .collect();

    let mut updated_packs: Vec<String> = Vec::new();
    let mut refreshed_blocklists = 0usize;

    for inst in installed_list {
        if let Some(latest) = pack_map.get(&inst.pack_id) {
            if latest.version != inst.version {
                if apply_pack_install(&state, latest).await.is_ok() {
                    updated_packs.push(inst.pack_id.clone());
                }
            } else if inst.pack_type == "blocklist" {
                if let Some(src_id) = inst.blocklist_source_id {
                    if classifier::updater::download_single_source_by_id(
                        &state.db,
                        &state.config.blocklist_cache_dir,
                        state.config.blocklist_download_timeout_secs,
                        src_id,
                    )
                    .await
                    .is_ok()
                    {
                        refreshed_blocklists += 1;
                    }
                }
            }
        }
    }

    if refreshed_blocklists > 0 {
        let _ = classifier::reload_classifier(&state.db, &state.config, &state.classifier).await;
    }

    let catalog = build_catalog_response(&state).await?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "updated_packs": updated_packs,
        "refreshed_blocklists": refreshed_blocklists,
        "catalog": catalog
    })))
}

pub async fn update_settings(
    State(state): State<AppState>,
    Json(body): Json<UpdateMarketplaceSettingsRequest>,
) -> AppResult<Json<MarketplaceCatalogResponse>> {
    if let Some(url) = body.registry_url {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            rules::set_setting(
                &state.db,
                "marketplace_registry_url",
                &state.config.marketplace_registry_url,
            )
            .await?;
        } else if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            rules::set_setting(&state.db, "marketplace_registry_url", trimmed).await?;
        } else {
            return Err(AppError::BadRequest(
                "URL Registry Marketplace harus diawali https:// atau http://".to_string(),
            ));
        }
    }
    if let Some(auto_sync) = body.auto_sync {
        rules::set_setting(
            &state.db,
            "marketplace_auto_sync",
            if auto_sync { "true" } else { "false" },
        )
        .await?;
    }

    let catalog = build_catalog_response(&state).await?;
    Ok(Json(catalog))
}
