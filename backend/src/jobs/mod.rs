use crate::{
    classifier::{self, updater},
    db::{alerts, events, rules},
    state::AppState,
};
use chrono::{Duration, Utc};
use std::time::Duration as StdDuration;

pub fn spawn_background_jobs(state: AppState) {
    // Job 1: Retensi otomatis (hapus data lebih lama dari N hari, default 30 hari)
    let ret_state = state.clone();
    tokio::spawn(async move {
        let interval = StdDuration::from_secs(
            ret_state.config.retention.cleanup_interval_hours.max(1) * 3600,
        );
        loop {
            run_retention_once(&ret_state).await;
            tokio::time::sleep(interval).await;
        }
    });

    // Job 2: Pembaruan blocklist otomatis minimal sekali sehari (FR-14)
    let bl_state = state;
    tokio::spawn(async move {
        let interval = StdDuration::from_secs(
            bl_state.config.blocklist_update_interval_hours.max(1) * 3600,
        );
        // Cek apakah ada source yang belum pernah diperbarui saat start
        if let Ok(sources) = rules::list_blocklist_sources(&bl_state.db).await {
            let needs_initial = sources
                .iter()
                .any(|s| s.enabled == 1 && s.last_updated.is_none());
            if needs_initial {
                tracing::info!("Menjalankan pengunduhan blocklist awal...");
                run_blocklist_refresh_once(&bl_state).await;
            }
        }

        loop {
            tokio::time::sleep(interval).await;
            run_blocklist_refresh_once(&bl_state).await;
        }
    });
}

async fn run_retention_once(state: &AppState) {
    let days = match rules::get_setting(&state.db, "retention_days").await {
        Ok(Some(v)) => v.parse::<i64>().unwrap_or(state.config.retention.default_days),
        _ => state.config.retention.default_days,
    }
    .clamp(1, 3650);

    let cutoff = (Utc::now() - Duration::days(days)).to_rfc3339();
    match events::delete_events_older_than(&state.db, &cutoff).await {
        Ok(deleted) if deleted > 0 => {
            tracing::info!(deleted = deleted, retention_days = days, "Pembersihan retensi dns_events selesai");
        }
        Err(e) => tracing::warn!(error = %e, "Gagal menjalankan pembersihan retensi dns_events"),
        _ => {}
    }

    let _ = alerts::delete_old_read_alerts(&state.db, &cutoff).await;

    let max_logs = state.config.retention.max_logs_per_device;
    match events::clear_all_devices_over_limit(&state.db, max_logs).await {
        Ok(deleted) if deleted > 0 => {
            tracing::info!(
                deleted = deleted,
                max_logs_per_device = max_logs,
                "Auto-hapus log perangkat yang mencapai batas selesai"
            );
        }
        Err(e) => tracing::warn!(error = %e, "Gagal membersihkan log perangkat yang melebihi batas"),
        _ => {}
    }
}

pub async fn run_blocklist_refresh_once(state: &AppState) {
    match updater::download_and_cache_all(
        &state.db,
        &state.config.blocklist_cache_dir,
        state.config.blocklist_download_timeout_secs,
    )
    .await
    {
        Ok((ok, err)) => {
            tracing::info!(ok = ok, failed = err, "Siklus pembaruan blocklist selesai");
            if let Err(e) =
                classifier::reload_classifier(&state.db, &state.config, &state.classifier).await
            {
                tracing::error!(error = %e, "Gagal memuat ulang classifier setelah update blocklist");
            }
        }
        Err(e) => {
            tracing::warn!(error = %e, "Gagal memperbarui blocklist");
        }
    }
}
