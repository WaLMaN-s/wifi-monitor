use crate::{
    api::auth::{extract_token_from_headers, verify_jwt},
    db::alerts,
    error::AppError,
    state::{AppState, WsMessage},
};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::HeaderMap,
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct WsQuery {
    pub token: Option<String>,
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<WsQuery>,
) -> Result<Response, AppError> {
    let token = q
        .token
        .filter(|t| !t.trim().is_empty())
        .or_else(|| extract_token_from_headers(&headers))
        .ok_or_else(|| AppError::Unauthorized("Token WebSocket diperlukan".to_string()))?;

    if verify_jwt(&token, &state.config.jwt_secret).is_none() {
        return Err(AppError::Unauthorized("Token WebSocket tidak valid".to_string()));
    }

    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state)))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.ws_tx.subscribe();

    // Kirim status awal & jumlah unread begitu tersambung
    let init_health = WsMessage::Health(state.health.read().await.clone());
    if let Ok(json) = serde_json::to_string(&init_health) {
        let _ = sender.send(Message::Text(json.into())).await;
    }
    if let Ok(unread) = alerts::unread_count(&state.db).await {
        if let Ok(json) = serde_json::to_string(&WsMessage::UnreadCount(unread)) {
            let _ = sender.send(Message::Text(json.into())).await;
        }
    }

    let mut send_task = tokio::spawn(async move {
        while let Ok(msg) = rx.recv().await {
            if let Ok(json) = serde_json::to_string(&msg) {
                if sender.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            if matches!(msg, Message::Close(_)) {
                break;
            }
        }
    });

    tokio::select! {
        _ = &mut send_task => recv_task.abort(),
        _ = &mut recv_task => send_task.abort(),
    }
}
