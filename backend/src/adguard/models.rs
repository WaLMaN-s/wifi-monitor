use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdGuardStatus {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub protection_enabled: bool,
    #[serde(default)]
    pub dns_port: u16,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdGuardStats {
    #[serde(default)]
    pub num_dns_queries: u64,
    #[serde(default)]
    pub num_blocked_filtering: u64,
    #[serde(default)]
    pub avg_processing_time: f64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct QueryLogResponse {
    #[serde(default)]
    pub data: Vec<QueryLogItem>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct QueryLogItem {
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub question: QueryQuestion,
    #[serde(default)]
    pub client: String,
    #[serde(default)]
    pub client_info: Option<QueryClientInfo>,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct QueryQuestion {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub qtype: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct QueryClientInfo {
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ClientsResponse {
    #[serde(default)]
    pub clients: Vec<ConfiguredClient>,
    #[serde(default)]
    pub auto_clients: Vec<AutoClient>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ConfiguredClient {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct AutoClient {
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DhcpStatusResponse {
    #[serde(default)]
    pub leases: Vec<DhcpLease>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DhcpLease {
    #[serde(default)]
    pub mac: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub hostname: String,
}
