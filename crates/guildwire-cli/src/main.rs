use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use guildwire::protocol::{Command, Event};
use tokio_tungstenite::tungstenite::Message;

#[derive(Parser)]
#[command(name = "guildwire-cli", about = "GuildWire CLI test client")]
struct Cli {
    /// WebSocket URL to connect to
    #[arg(short = 'H', long, default_value = "ws://localhost:7890/ws")]
    host: String,

    /// Print raw JSON (no formatting)
    #[arg(long)]
    raw: bool,

    /// Send a ping and exit
    #[arg(long)]
    ping: bool,
}

fn print_event(event: &Event) {
    match event {
        Event::SessionDiscovered {
            session_id,
            project_name,
            project,
            ..
        } => {
            let short_id = truncate_id(session_id);
            println!("[discovered] {short_id} \u{2014} {project_name} ({project})");
        }
        Event::SessionEnded {
            session_id, reason, ..
        } => {
            let short_id = truncate_id(session_id);
            println!("[ended] {short_id} \u{2014} {reason:?}");
        }
        Event::SessionStateChanged {
            session_id,
            state,
            previous_state,
            tool_input_summary,
            ..
        } => {
            let short_id = truncate_id(session_id);
            let summary = tool_input_summary
                .as_deref()
                .map(|s| format!(" \u{2014} {s}"))
                .unwrap_or_default();
            println!(
                "[state] {short_id} {previous_state:?} \u{2192} {state:?}{summary}"
            );
        }
        Event::SessionActivitySummary {
            session_id,
            summary,
            ..
        } => {
            let short_id = truncate_id(session_id);
            println!("[summary] {short_id} \u{2014} {summary}");
        }
        Event::SessionPermissionRequested {
            session_id,
            tool,
            tool_input_summary,
            ..
        } => {
            let short_id = truncate_id(session_id);
            println!("[permission] {short_id} \u{2014} {tool} \u{2014} {tool_input_summary}");
        }
        Event::SessionPermissionResolved {
            session_id,
            decision,
            source,
            ..
        } => {
            let short_id = truncate_id(session_id);
            println!("[resolved] {short_id} \u{2014} {decision:?} ({source:?})");
        }
        Event::SessionAskUser {
            session_id,
            question,
            ..
        } => {
            let short_id = truncate_id(session_id);
            println!("[question] {short_id} \u{2014} {question}");
        }
        Event::SessionSubagentSpawned {
            session_id,
            subagent_id,
            ..
        } => {
            let short_id = truncate_id(session_id);
            println!("[subagent+] {short_id} \u{2192} {subagent_id}");
        }
        Event::SessionSubagentEnded {
            subagent_id,
            result,
            ..
        } => {
            println!("[subagent-] {subagent_id} \u{2014} {result:?}");
        }
        Event::DaemonStatus {
            version,
            active_sessions,
            hostname,
            ..
        } => {
            println!(
                "[status] v{version} \u{2014} {active_sessions} sessions \u{2014} {hostname}"
            );
        }
        Event::DaemonPong => {
            println!("[pong]");
        }
    }
}

/// Truncate a session ID for display (show first 7 chars if it's long).
fn truncate_id(id: &str) -> &str {
    if id.len() > 12 {
        &id[..7]
    } else {
        id
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "guildwire_cli=info".parse().unwrap()),
        )
        .init();

    let cli = Cli::parse();

    tracing::info!("Connecting to {}", cli.host);

    let (ws_stream, _response) = match tokio_tungstenite::connect_async(&cli.host).await {
        Ok(conn) => conn,
        Err(e) => {
            eprintln!("Failed to connect to {}: {e}", cli.host);
            std::process::exit(1);
        }
    };

    tracing::info!("Connected");

    let (mut write, mut read) = ws_stream.split();

    if cli.ping {
        let ping_cmd = Command::DaemonPing;
        let json = serde_json::to_string(&ping_cmd).expect("failed to serialize ping");
        if let Err(e) = write.send(Message::Text(json.into())).await {
            eprintln!("Failed to send ping: {e}");
            std::process::exit(1);
        }

        // Wait for one response
        match read.next().await {
            Some(Ok(Message::Text(text))) => {
                if cli.raw {
                    println!("{text}");
                } else {
                    match serde_json::from_str::<Event>(&text) {
                        Ok(event) => print_event(&event),
                        Err(_) => println!("{text}"),
                    }
                }
            }
            Some(Ok(msg)) => {
                println!("Unexpected message: {msg:?}");
            }
            Some(Err(e)) => {
                eprintln!("WebSocket error: {e}");
                std::process::exit(1);
            }
            None => {
                eprintln!("Connection closed before receiving response");
                std::process::exit(1);
            }
        }
        return;
    }

    // Main event loop
    while let Some(msg) = read.next().await {
        match msg {
            Ok(Message::Text(text)) => {
                if cli.raw {
                    println!("{text}");
                } else {
                    match serde_json::from_str::<Event>(&text) {
                        Ok(event) => print_event(&event),
                        Err(e) => {
                            tracing::warn!("Failed to parse event: {e}");
                            println!("{text}");
                        }
                    }
                }
            }
            Ok(Message::Close(_)) => {
                println!("Connection closed");
                break;
            }
            Ok(_) => {
                // Ignore binary, ping, pong frames
            }
            Err(e) => {
                tracing::warn!("WebSocket error: {e}");
                break;
            }
        }
    }
}
