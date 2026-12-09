use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FileConfig {
    pub server: ServerConfig,
    pub adguard: AdGuardFileConfig,
    pub collector: CollectorConfig,
    pub alerts: AlertsConfig,
    pub retention: RetentionConfig,
    pub blocklists: BlocklistsConfig,
    #[serde(default)]
    pub bypass_detection: BypassDetectionConfig,
    #[serde(default)]
    pub marketplace: MarketplaceConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub static_dir: String,
    pub data_dir: String,
    pub config_dir: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AdGuardFileConfig {
    pub url: String,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CollectorConfig {
    pub poll_interval_secs: u64,
    pub batch_limit: usize,
    pub event_collapse_secs: i64,
    pub outage_alert_after_secs: u64,
    pub device_sync_interval_secs: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AlertsConfig {
    pub dedup_window_minutes: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RetentionConfig {
    pub default_days: i64,
    pub cleanup_interval_hours: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BlocklistsConfig {
    pub update_interval_hours: u64,
    pub cache_dir: String,
    pub download_timeout_secs: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct BypassDetectionConfig {
    #[serde(default)]
    pub silence_warning_minutes: i64,
    #[serde(default)]
    pub canary_domains: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MarketplaceConfig {
    #[serde(default = "default_marketplace_registry_url")]
    pub registry_url: String,
    #[serde(default = "default_marketplace_fallback_path")]
    pub fallback_index_path: String,
    #[serde(default = "default_marketplace_timeout_secs")]
    pub timeout_secs: u64,
}

impl Default for MarketplaceConfig {
    fn default() -> Self {
        Self {
            registry_url: default_marketplace_registry_url(),
            fallback_index_path: default_marketplace_fallback_path(),
            timeout_secs: default_marketplace_timeout_secs(),
        }
    }
}

fn default_marketplace_registry_url() -> String {
    "https://raw.githubusercontent.com/WaLMaN-s/wifi-monitor/main/marketplace/index.json".to_string()
}

fn default_marketplace_fallback_path() -> String {
    "/app/marketplace/index.json".to_string()
}

fn default_marketplace_timeout_secs() -> u64 {
    20
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BlocklistFileEntry {
    pub name: String,
    pub url: String,
    pub category: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct BlocklistsManifest {
    #[serde(default)]
    pub sources: Vec<BlocklistFileEntry>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub static_dir: PathBuf,
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub blocklist_cache_dir: PathBuf,
    pub adguard_url: String,
    pub adguard_username: String,
    pub adguard_password: String,
    pub adguard_timeout_secs: u64,
    pub admin_username: String,
    pub admin_password: String,
    pub jwt_secret: String,
    pub telegram_bot_token: String,
    pub telegram_admin_chat_ids: Vec<i64>,
    pub dashboard_public_url: String,
    pub collector: CollectorConfig,
    pub alerts: AlertsConfig,
    pub retention: RetentionConfig,
    pub blocklist_update_interval_hours: u64,
    pub blocklist_download_timeout_secs: u64,
    pub bypass_detection: BypassDetectionConfig,
    pub blocklist_sources: Vec<BlocklistFileEntry>,
    pub marketplace_registry_url: String,
    pub marketplace_fallback_index_path: PathBuf,
    pub marketplace_timeout_secs: u64,
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let _ = dotenvy::dotenv();

        let config_dir = resolve_dir(
            env::var("CONFIG_DIR").ok().as_deref(),
            &["/app/config", "./config", "../config"],
            "./config",
        );

        let config_path = config_dir.join("config.toml");
        let file_cfg: FileConfig = if config_path.exists() {
            let raw = fs::read_to_string(&config_path)
                .with_context(|| format!("Gagal membaca {}", config_path.display()))?;
            toml::from_str(&raw)
                .with_context(|| format!("Format TOML tidak valid di {}", config_path.display()))?
        } else {
            default_file_config(&config_dir)
        };

        let blocklists_path = config_dir.join("blocklists.toml");
        let manifest: BlocklistsManifest = if blocklists_path.exists() {
            let raw = fs::read_to_string(&blocklists_path)
                .with_context(|| format!("Gagal membaca {}", blocklists_path.display()))?;
            toml::from_str(&raw)
                .with_context(|| format!("Format TOML tidak valid di {}", blocklists_path.display()))?
        } else {
            BlocklistsManifest::default()
        };

        let host = env::var("SERVER_HOST").unwrap_or(file_cfg.server.host);
        let port = env::var("SERVER_PORT")
            .ok()
            .or_else(|| env::var("DASHBOARD_PORT").ok())
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(file_cfg.server.port);

        let data_dir = PathBuf::from(
            env::var("DATA_DIR").unwrap_or_else(|_| file_cfg.server.data_dir.clone()),
        );
        let static_dir = resolve_dir(
            env::var("STATIC_DIR").ok().as_deref(),
            &[
                &file_cfg.server.static_dir,
                "/app/frontend/dist",
                "./frontend/dist",
                "../frontend/dist",
            ],
            &file_cfg.server.static_dir,
        );

        let blocklist_cache_dir = env::var("BLOCKLIST_CACHE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                if Path::new(&file_cfg.blocklists.cache_dir).is_absolute() {
                    PathBuf::from(&file_cfg.blocklists.cache_dir)
                } else {
                    data_dir.join("blocklists")
                }
            });

        let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| {
            format!(
                "sqlite:{}/wifi_monitor.db?mode=rwc",
                data_dir.to_string_lossy()
            )
        });

        let adguard_url = env::var("ADGUARD_URL")
            .unwrap_or(file_cfg.adguard.url)
            .trim_end_matches('/')
            .to_string();
        let adguard_username = env::var("ADGUARD_USERNAME").unwrap_or_default();
        let adguard_password = env::var("ADGUARD_PASSWORD").unwrap_or_default();

        let admin_username = env::var("ADMIN_USERNAME").unwrap_or_else(|_| "admin".to_string());
        let admin_password =
            env::var("ADMIN_PASSWORD").unwrap_or_else(|_| "admin123456!".to_string());

        let jwt_secret = env::var("JWT_SECRET").unwrap_or_else(|_| {
            tracing::warn!("JWT_SECRET belum disetel; gunakan JWT_SECRET acak yang kuat di .env!");
            "wifi-monitor-dev-secret-change-in-env-file".to_string()
        });

        let telegram_bot_token = env::var("TELEGRAM_BOT_TOKEN").unwrap_or_default();
        let telegram_admin_chat_ids =
            parse_chat_ids(&env::var("TELEGRAM_ADMIN_CHAT_IDS").unwrap_or_default());
        let dashboard_public_url = env::var("DASHBOARD_PUBLIC_URL").unwrap_or_default();

        let marketplace_registry_url = env::var("MARKETPLACE_REGISTRY_URL")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| file_cfg.marketplace.registry_url.clone());

        let marketplace_fallback_index_path = resolve_dir(
            env::var("MARKETPLACE_FALLBACK_INDEX").ok().as_deref(),
            &[
                &file_cfg.marketplace.fallback_index_path,
                "/app/marketplace/index.json",
                "./marketplace/index.json",
                "../marketplace/index.json",
            ],
            "./marketplace/index.json",
        );

        Ok(Self {
            host,
            port,
            database_url,
            static_dir,
            data_dir,
            config_dir,
            blocklist_cache_dir,
            adguard_url,
            adguard_username,
            adguard_password,
            adguard_timeout_secs: file_cfg.adguard.timeout_secs,
            admin_username,
            admin_password,
            jwt_secret,
            telegram_bot_token,
            telegram_admin_chat_ids,
            dashboard_public_url,
            collector: file_cfg.collector,
            alerts: file_cfg.alerts,
            retention: file_cfg.retention,
            blocklist_update_interval_hours: file_cfg.blocklists.update_interval_hours,
            blocklist_download_timeout_secs: file_cfg.blocklists.download_timeout_secs,
            bypass_detection: file_cfg.bypass_detection,
            blocklist_sources: manifest.sources,
            marketplace_registry_url,
            marketplace_fallback_index_path,
            marketplace_timeout_secs: file_cfg.marketplace.timeout_secs,
        })
    }
}

pub fn parse_chat_ids(raw: &str) -> Vec<i64> {
    raw.split(',')
        .filter_map(|s| s.trim().parse::<i64>().ok())
        .collect()
}

fn resolve_dir(override_val: Option<&str>, candidates: &[&str], fallback: &str) -> PathBuf {
    if let Some(val) = override_val {
        if !val.trim().is_empty() {
            return PathBuf::from(val);
        }
    }
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return p;
        }
    }
    PathBuf::from(fallback)
}

fn default_file_config(config_dir: &Path) -> FileConfig {
    FileConfig {
        server: ServerConfig {
            host: "0.0.0.0".to_string(),
            port: 8090,
            static_dir: "./frontend/dist".to_string(),
            data_dir: "./data".to_string(),
            config_dir: config_dir.to_string_lossy().to_string(),
        },
        adguard: AdGuardFileConfig {
            url: "http://127.0.0.1:3053".to_string(),
            timeout_secs: 5,
        },
        collector: CollectorConfig {
            poll_interval_secs: 3,
            batch_limit: 200,
            event_collapse_secs: 30,
            outage_alert_after_secs: 30,
            device_sync_interval_secs: 30,
        },
        alerts: AlertsConfig {
            dedup_window_minutes: 10,
        },
        retention: RetentionConfig {
            default_days: 30,
            cleanup_interval_hours: 1,
        },
        blocklists: BlocklistsConfig {
            update_interval_hours: 24,
            cache_dir: "./data/blocklists".to_string(),
            download_timeout_secs: 45,
        },
        bypass_detection: BypassDetectionConfig {
            silence_warning_minutes: 0,
            canary_domains: vec![
                "use-application-dns.net".to_string(),
                "mask.icloud.com".to_string(),
                "mask-h2.icloud.com".to_string(),
            ],
        },
        marketplace: MarketplaceConfig::default(),
    }
}
