use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use guildwire::protocol::SessionState;
use serde::Serialize;

use crate::state::DaemonState;

#[derive(Serialize)]
pub struct SessionInfo {
    pub session_id: String,
    pub project: String,
    pub project_name: String,
    pub state: SessionState,
    pub tools_this_turn: Vec<String>,
    pub last_activity: Option<String>,
}

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub active_sessions: usize,
}

pub async fn list_sessions(State(state): State<Arc<DaemonState>>) -> Json<Vec<SessionInfo>> {
    let sessions = state.sessions.read().await;
    let infos: Vec<SessionInfo> = sessions
        .values()
        .map(|tracker| SessionInfo {
            session_id: tracker.session_id().to_string(),
            project: tracker.project().to_string(),
            project_name: tracker.project_name().to_string(),
            state: tracker.state(),
            tools_this_turn: tracker.tools_used_this_turn().to_vec(),
            last_activity: tracker.last_activity_timestamp().map(String::from),
        })
        .collect();
    Json(infos)
}

pub async fn get_session(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let sessions = state.sessions.read().await;
    match sessions.get(&id) {
        Some(tracker) => {
            let info = SessionInfo {
                session_id: tracker.session_id().to_string(),
                project: tracker.project().to_string(),
                project_name: tracker.project_name().to_string(),
                state: tracker.state(),
                tools_this_turn: tracker.tools_used_this_turn().to_vec(),
                last_activity: tracker.last_activity_timestamp().map(String::from),
            };
            (StatusCode::OK, Json(serde_json::to_value(info).unwrap())).into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "session not found"})),
        )
            .into_response(),
    }
}

pub async fn health(State(state): State<Arc<DaemonState>>) -> Json<HealthResponse> {
    let sessions = state.sessions.read().await;
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        active_sessions: sessions.len(),
    })
}
