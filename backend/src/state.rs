use crate::{
    adguard::AdGuardClient,
    classifier::Classifier,
    config::AppConfig,
    db::models::{AlertWithDevice, DnsEventWithDevice},
    server_monitor::ServerMetricsSnapshot,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::{collections::HashMap, sync::Arc, time::Instant};
use tokio::sync::{broadcast, Mutex, RwLock};

#[derive(Debug, Default)]
pub struct NetSamplerState {
    pub last_traffic: Option<(Instant, String, u64, u64)>,
    pub last_cpu: Option<(u64, u64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SystemHealth {
    pub adguard_ok: bool,
    pub adguard_running: bool,
    pub adguard_version: String,
    pub collector_ok: bool,
    pub last_poll_at: Option<String>,
    pub last_error: Option<String>,
    pub total_processed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum WsMessage {
    DnsEvent(DnsEventWithDevice),
    AlertCreated(AlertWithDevice),
    AlertUpdated(AlertWithDevice),
    UnreadCount(i64),
    Health(SystemHealth),
}

#[derive(Debug, Clone)]
pub struct RawDnsQuery {
    pub timestamp: String,
    pub client_ip: String,
    pub mac: Option<String>,
    pub hint_name: Option<String>,
    pub domain: String,
    pub query_type: String,
    pub status: String,
}

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub config: Arc<AppConfig>,
    pub classifier: Arc<RwLock<Classifier>>,
    pub adguard: Arc<AdGuardClient>,
    pub ws_tx: broadcast::Sender<WsMessage>,
    pub health: Arc<RwLock<SystemHealth>>,
    pub server_metrics: Arc<RwLock<ServerMetricsSnapshot>>,
    /// (device_id, category) -> last Telegram alert sent timestamp (FR-18)
    pub telegram_dedup: Arc<Mutex<HashMap<(i64, String), DateTime<Utc>>>>,
    /// device_id -> last randomized MAC warning timestamp
    pub rand_mac_warned: Arc<Mutex<HashMap<i64, DateTime<Utc>>>>,
    /// Sampler state for live network RX/TX rate and CPU usage %
    pub net_sampler: Arc<Mutex<NetSamplerState>>,
    /// Lock to avoid concurrent internet speedtests
    pub speedtest_lock: Arc<Mutex<()>>,
}

impl AppState {
    pub fn new(
        db: SqlitePool,
        config: Arc<AppConfig>,
        classifier: Classifier,
        adguard: AdGuardClient,
    ) -> Self {
        let (ws_tx, _) = broadcast::channel(512);
        Self {
            db,
            config,
            classifier: Arc::new(RwLock::new(classifier)),
            adguard: Arc::new(adguard),
            ws_tx,
            health: Arc::new(RwLock::new(SystemHealth::default())),
            server_metrics: Arc::new(RwLock::new(ServerMetricsSnapshot::default())),
            telegram_dedup: Arc::new(Mutex::new(HashMap::new())),
            rand_mac_warned: Arc::new(Mutex::new(HashMap::new())),
            net_sampler: Arc::new(Mutex::new(NetSamplerState::default())),
            speedtest_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn broadcast(&self, msg: WsMessage) {
        let _ = self.ws_tx.send(msg);
    }
}
