mod adguard;
mod alerts;
mod api;
mod classifier;
mod collector;
mod config;
mod db;
mod error;
mod jobs;
mod server_monitor;
mod state;
mod telegram;

use crate::{
    adguard::AdGuardClient,
    api::auth::hash_password,
    config::AppConfig,
    db::rules,
    state::AppState,
};
use anyhow::Context;
use std::{net::SocketAddr, sync::Arc};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,wifi_monitor_backend=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cfg = Arc::new(AppConfig::load().context("Gagal memuat konfigurasi")?);
    tracing::info!(
        host = %cfg.host,
        port = cfg.port,
        adguard_url = %cfg.adguard_url,
        static_dir = %cfg.static_dir.display(),
        "Memulai Monitor WiFi Backend"
    );

    let pool = db::init_db(&cfg.database_url, &cfg.data_dir).await?;

    // Seed akun admin awal jika belum ada di database
    let admin_hash = hash_password(&cfg.admin_password)?;
    rules::ensure_default_admin(&pool, &cfg.admin_username, &admin_hash).await?;

    // Sinkronkan sumber blocklist bawaan dari config/blocklists.toml
    rules::sync_blocklist_sources_from_config(&pool, &cfg.blocklist_sources).await?;

    // Muat classifier awal
    let initial_classifier = classifier::build_classifier_from_sources(&pool, &cfg).await?;

    // AdGuard Home API client
    let adguard = AdGuardClient::new(
        &cfg.adguard_url,
        &cfg.adguard_username,
        &cfg.adguard_password,
        cfg.adguard_timeout_secs,
    )?;

    let state = AppState::new(pool, cfg.clone(), initial_classifier, adguard);

    // Jalankan task Telegram, Collector/Processor, dan Background Jobs
    let tg_handle = telegram::spawn_telegram_tasks(state.clone());
    collector::spawn_collector_and_processor(state.clone(), tg_handle.alert_tx.clone());
    jobs::spawn_background_jobs(state.clone());
    server_monitor::spawn_server_monitor(state.clone(), tg_handle.alert_tx.clone());

    let app = api::build_router(state);
    let addr: SocketAddr = format!("{}:{}", cfg.host, cfg.port)
        .parse()
        .context("Alamat bind server tidak valid")?;

    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(addr = %addr, "Server HTTP & WebSocket berjalan");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Menerima sinyal shutdown, menutup server...");
}
