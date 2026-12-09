use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Device {
    pub id: i64,
    pub identifier: String,
    pub mac: Option<String>,
    pub name: Option<String>,
    pub last_ip: String,
    pub vendor: Option<String>,
    pub first_seen: String,
    pub last_seen: String,
    pub is_monitored: i64,
    pub is_randomized_mac: i64,
    pub is_custom_name: i64,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSummary {
    #[serde(flatten)]
    pub device: Device,
    pub display_name: String,
    pub is_named: bool,
    pub is_online: bool,
    pub query_count_today: i64,
    pub alert_count_today: i64,
    pub top_category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DnsEvent {
    pub id: i64,
    pub timestamp: String,
    pub last_seen: String,
    pub device_id: i64,
    pub client_ip: String,
    pub domain: String,
    pub query_type: String,
    pub category: String,
    pub status: String,
    pub category_source: String,
    pub hit_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DnsEventWithDevice {
    pub id: i64,
    pub timestamp: String,
    pub last_seen: String,
    pub device_id: i64,
    pub device_name: Option<String>,
    pub device_mac: Option<String>,
    pub client_ip: String,
    pub domain: String,
    pub query_type: String,
    pub category: String,
    pub status: String,
    pub category_source: String,
    pub hit_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Alert {
    pub id: i64,
    pub created_at: String,
    pub updated_at: String,
    pub device_id: Option<i64>,
    pub alert_type: String,
    pub category: String,
    pub domain: String,
    pub category_source: String,
    pub message: String,
    pub hit_count: i64,
    pub telegram_sent: i64,
    pub is_read: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AlertWithDevice {
    pub id: i64,
    pub created_at: String,
    pub updated_at: String,
    pub device_id: Option<i64>,
    pub device_name: Option<String>,
    pub device_ip: Option<String>,
    pub alert_type: String,
    pub category: String,
    pub domain: String,
    pub category_source: String,
    pub message: String,
    pub hit_count: i64,
    pub telegram_sent: i64,
    pub is_read: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct CategoryRule {
    pub id: String,
    pub display_name: String,
    pub is_monitored: i64,
    pub notify_dashboard: i64,
    pub notify_telegram: i64,
    pub is_blocked: i64,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DomainRule {
    pub id: i64,
    pub pattern: String,
    pub category: String,
    pub rule_type: String,
    pub note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct BlocklistSource {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub category: String,
    pub enabled: i64,
    pub last_updated: Option<String>,
    pub domain_count: i64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct MarketplaceInstalled {
    pub pack_id: String,
    pub name: String,
    pub pack_type: String,
    pub category: String,
    pub version: String,
    pub author: String,
    pub source_url: Option<String>,
    pub blocklist_source_id: Option<i64>,
    pub installed_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Schedule {
    pub id: i64,
    pub category: String,
    pub device_id: Option<i64>,
    pub days: String,
    pub start_time: String,
    pub end_time: String,
    pub enabled: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AdminUser {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct HourlyStat {
    pub hour: String,
    pub total: i64,
    pub violations: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct CategoryStat {
    pub category: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct TopDomainStat {
    pub domain: String,
    pub category: String,
    pub category_source: String,
    pub hits: i64,
    pub last_seen: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DeviceReportRow {
    pub device_id: i64,
    pub device_name: Option<String>,
    pub last_ip: String,
    pub total_queries: i64,
    pub pornografi_hits: i64,
    pub judol_hits: i64,
    pub malware_hits: i64,
    pub sosmed_hits: i64,
    pub game_hits: i64,
    pub streaming_hits: i64,
}
