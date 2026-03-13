use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::response::IntoResponse;
use futures_util::{SinkExt, StreamExt};
use tracing::{info, warn};

use guildwire::protocol::{Command, Event};

use crate::state::DaemonState;

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<DaemonState>>,
) -> impl IntoResponse {
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: Arc<DaemonState>) {
    let (mut sender, mut receiver) = socket.split();

    // Send state sync: emit SessionDiscovered for each active session.
    {
        let sessions = state.sessions.read().await;
        for tracker in sessions.values() {
            let event = Event::SessionDiscovered {
                session_id: tracker.session_id().to_string(),
                project: tracker.project().to_string(),
                project_name: tracker.project_name().to_string(),
                started_at: tracker
                    .last_activity_timestamp()
                    .unwrap_or("")
                    .to_string(),
                pid: None,
            };
            let json = match serde_json::to_string(&event) {
                Ok(j) => j,
                Err(e) => {
                    warn!("Failed to serialize sync event: {e}");
                    continue;
                }
            };
            if sender.send(Message::Text(json.into())).await.is_err() {
                return;
            }
        }
    }

    let mut rx = state.subscribe();

    // Send task: forward broadcast events to WebSocket.
    let send_task = tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(event) => {
                    let json = match serde_json::to_string(&event) {
                        Ok(j) => j,
                        Err(e) => {
                            warn!("Failed to serialize event: {e}");
                            continue;
                        }
                    };
                    if sender.send(Message::Text(json.into())).await.is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    warn!("WebSocket receiver lagged by {n} messages");
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                    break;
                }
            }
        }
    });

    let state_clone = state.clone();

    // Receive task: parse incoming messages as Command.
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            let text = match msg {
                Message::Text(t) => t,
                Message::Close(_) => break,
                _ => continue,
            };

            match serde_json::from_str::<Command>(&text) {
                Ok(Command::DaemonPing) => {
                    info!("Received DaemonPing, emitting DaemonPong");
                    state_clone.emit(Event::DaemonPong);
                }
                Ok(_cmd) => {
                    warn!("Command not yet implemented (Phase 2)");
                }
                Err(e) => {
                    warn!("Failed to parse command: {e}");
                }
            }
        }
    });

    // When either task completes, abort the other.
    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }
}
