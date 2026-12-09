pub mod client;
pub mod commands;

use crate::{db::models::AlertWithDevice, state::AppState};
use client::TelegramClient;
use std::time::Duration;
use tokio::sync::mpsc;

#[derive(Clone)]
pub struct TelegramHandle {
    pub alert_tx: mpsc::Sender<AlertWithDevice>,
}

pub fn spawn_telegram_tasks(state: AppState) -> TelegramHandle {
    let client = TelegramClient::new(&state.config.telegram_bot_token)
        .expect("Telegram reqwest client");
    let (alert_tx, mut alert_rx) = mpsc::channel::<AlertWithDevice>(256);

    let send_client = client.clone();
    let send_state = state.clone();
    tokio::spawn(async move {
        while let Some(alert) = alert_rx.recv().await {
            commands::send_alert_notification(&send_client, &send_state, &alert).await;
        }
    });

    let poll_client = client;
    let poll_state = state;
    tokio::spawn(async move {
        if !poll_client.is_configured() {
            tracing::info!("TELEGRAM_BOT_TOKEN kosong; polling bot Telegram tidak aktif");
            return;
        }
        tracing::info!("Bot Telegram aktif mendengarkan perintah admin");
        if let Err(e) = poll_client
            .set_my_commands(&commands::default_bot_commands())
            .await
        {
            tracing::warn!(error = %e, "Gagal mendaftarkan menu perintah bot Telegram (setMyCommands)");
        } else {
            tracing::info!("Menu perintah bot Telegram berhasil didaftarkan");
        }

        let mut offset: i64 = 0;
        let mut session = commands::BotSessionState::default();
        loop {
            if !commands::is_telegram_enabled(&poll_state).await {
                tokio::time::sleep(Duration::from_secs(10)).await;
                continue;
            }
            match poll_client.get_updates(offset).await {
                Ok(updates) => {
                    for upd in updates {
                        offset = upd.update_id + 1;
                        commands::handle_update(&poll_client, &poll_state, &mut session, upd).await;
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "Telegram getUpdates error");
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            }
        }
    });

    TelegramHandle { alert_tx }
}
