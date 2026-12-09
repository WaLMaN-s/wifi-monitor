use crate::adguard::models::{
    AdGuardStats, AdGuardStatus, ClientsResponse, DhcpStatusResponse, QueryLogItem,
    QueryLogResponse,
};
use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use reqwest::{
    header::{HeaderMap, HeaderValue, AUTHORIZATION},
    Client,
};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct AdGuardClient {
    base_url: String,
    http: Client,
    auth_header: Option<HeaderValue>,
}

impl AdGuardClient {
    pub fn new(base_url: &str, username: &str, password: &str, timeout_secs: u64) -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(timeout_secs.max(2)))
            .build()
            .context("Gagal membangun HTTP client AdGuard")?;

        let auth_header = if !username.is_empty() {
            let token = BASE64.encode(format!("{}:{}", username, password));
            Some(HeaderValue::from_str(&format!("Basic {}", token))?)
        } else {
            None
        };

        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            http,
            auth_header,
        })
    }

    fn apply_auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Some(ref val) = self.auth_header {
            let mut headers = HeaderMap::new();
            headers.insert(AUTHORIZATION, val.clone());
            req.headers(headers)
        } else {
            req
        }
    }

    pub async fn get_status(&self) -> Result<AdGuardStatus> {
        let url = format!("{}/control/status", self.base_url);
        let resp = self
            .apply_auth(self.http.get(&url))
            .send()
            .await
            .with_context(|| format!("Gagal menghubungi AdGuard status di {}", url))?;

        if !resp.status().is_success() {
            anyhow::bail!("AdGuard /control/status HTTP {}", resp.status());
        }
        let parsed: AdGuardStatus = resp.json().await?;
        Ok(parsed)
    }

    pub async fn get_querylog(&self, limit: usize) -> Result<Vec<QueryLogItem>> {
        let url = format!(
            "{}/control/querylog?limit={}&response_status=all",
            self.base_url,
            limit.clamp(10, 1000)
        );
        let resp = self
            .apply_auth(self.http.get(&url))
            .send()
            .await
            .with_context(|| format!("Gagal mengambil querylog AdGuard dari {}", url))?;

        if !resp.status().is_success() {
            anyhow::bail!("AdGuard /control/querylog HTTP {}", resp.status());
        }
        let parsed: QueryLogResponse = resp.json().await?;
        Ok(parsed.data)
    }

    pub async fn get_clients(&self) -> Result<ClientsResponse> {
        let url = format!("{}/control/clients", self.base_url);
        let resp = self.apply_auth(self.http.get(&url)).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("AdGuard /control/clients HTTP {}", resp.status());
        }
        Ok(resp.json().await?)
    }

    pub async fn get_dhcp_status(&self) -> Result<DhcpStatusResponse> {
        let url = format!("{}/control/dhcp/status", self.base_url);
        let resp = self.apply_auth(self.http.get(&url)).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("AdGuard /control/dhcp/status HTTP {}", resp.status());
        }
        Ok(resp.json().await?)
    }

    pub async fn get_stats(&self) -> Result<AdGuardStats> {
        let url = format!("{}/control/stats", self.base_url);
        let resp = self.apply_auth(self.http.get(&url)).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("AdGuard /control/stats HTTP {}", resp.status());
        }
        Ok(resp.json().await?)
    }
}
