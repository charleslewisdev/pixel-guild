mod server;
mod state;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use clap::Parser;
use guildwire::jsonl::{discover_sessions, parse_line, IncrementalReader};
use guildwire::protocol::{EndReason, Event};
use guildwire::session::SessionTracker;
use tokio::net::TcpListener;
use tracing::{info, warn};

use state::DaemonState;

#[derive(Parser)]
#[command(name = "guildwired", about = "GuildWire daemon — session watcher and event server")]
struct Cli {
    /// Port to listen on
    #[arg(short, long, default_value = "7890")]
    port: u16,

    /// Path to Claude home directory
    #[arg(long, default_value_t = default_claude_home())]
    claude_home: String,

    /// Polling interval in milliseconds
    #[arg(long, default_value = "1000")]
    poll_ms: u64,

    /// Maximum age (in hours) for discovered JSONL sessions
    #[arg(long, default_value = "24")]
    max_session_age_hours: u64,
}

fn default_claude_home() -> String {
    dirs::home_dir()
        .map(|h| h.join(".claude").to_string_lossy().into_owned())
        .unwrap_or_else(|| ".claude".to_string())
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "guildwired=info".into()),
        )
        .init();

    let cli = Cli::parse();

    let state = DaemonState::new();

    let projects_dir = PathBuf::from(&cli.claude_home).join("projects");
    info!(
        "Starting guildwired on port {}, watching {}",
        cli.port,
        projects_dir.display()
    );

    // Spawn the watcher loop.
    let watcher_state = state.clone();
    let poll_ms = cli.poll_ms;
    let max_session_age = std::time::Duration::from_secs(cli.max_session_age_hours * 3600);
    tokio::spawn(async move {
        watcher_loop(watcher_state, projects_dir, poll_ms, max_session_age).await;
    });

    // Build axum router.
    let app = Router::new()
        .route("/ws", get(server::websocket::ws_handler))
        .route("/api/sessions", get(server::rest::list_sessions))
        .route("/api/sessions/{id}", get(server::rest::get_session))
        .route("/api/health", get(server::rest::health))
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], cli.port));
    let listener = TcpListener::bind(addr).await.expect("failed to bind");
    info!("Listening on {addr}");

    axum::serve(listener, app)
        .await
        .expect("server error");
}

async fn watcher_loop(state: Arc<DaemonState>, projects_dir: PathBuf, poll_ms: u64, max_session_age: std::time::Duration) {
    let mut readers: HashMap<String, IncrementalReader> = HashMap::new();
    let mut known_sessions: HashMap<String, ()> = HashMap::new();

    loop {
        let discovered = discover_sessions(&projects_dir, max_session_age);

        // Build a set of currently discovered session IDs.
        let mut current_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
        for ds in &discovered {
            current_ids.insert(ds.session_id.clone());
        }

        // Detect new sessions.
        for ds in &discovered {
            if !known_sessions.contains_key(&ds.session_id) {
                let reader = IncrementalReader::new(ds.jsonl_path.clone());
                let tracker = SessionTracker::new(
                    ds.session_id.clone(),
                    ds.project_dir.clone(),
                    ds.project_name.clone(),
                );

                readers.insert(ds.session_id.clone(), reader);
                state
                    .sessions
                    .write()
                    .await
                    .insert(ds.session_id.clone(), tracker);
                known_sessions.insert(ds.session_id.clone(), ());

                info!("Discovered session: {} ({})", ds.session_id, ds.project_name);
                state.emit(Event::SessionDiscovered {
                    session_id: ds.session_id.clone(),
                    project: ds.project_dir.clone(),
                    project_name: ds.project_name.clone(),
                    started_at: String::new(),
                    pid: None,
                });
            }
        }

        // Detect ended sessions.
        let ended: Vec<String> = known_sessions
            .keys()
            .filter(|id| !current_ids.contains(*id))
            .cloned()
            .collect();

        for id in ended {
            readers.remove(&id);
            state.sessions.write().await.remove(&id);
            known_sessions.remove(&id);

            info!("Session ended: {id}");
            state.emit(Event::SessionEnded {
                session_id: id,
                reason: EndReason::Completed,
                duration_ms: None,
                total_cost_usd: None,
            });
        }

        // Read new lines for all active sessions.
        for (session_id, reader) in &mut readers {
            let lines = match reader.read_new_lines() {
                Ok(l) => l,
                Err(e) => {
                    warn!("Error reading session {session_id}: {e}");
                    continue;
                }
            };

            for line in &lines {
                let record = match parse_line(line) {
                    Ok(r) => r,
                    Err(e) => {
                        warn!("Failed to parse line in {session_id}: {e}");
                        continue;
                    }
                };

                let mut sessions = state.sessions.write().await;
                if let Some(tracker) = sessions.get_mut(session_id) {
                    let events = tracker.process_record(&record);
                    // Drop the lock before emitting to avoid holding it across send.
                    drop(sessions);
                    for event in events {
                        state.emit(event);
                    }
                }
            }
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(poll_ms)).await;
    }
}
