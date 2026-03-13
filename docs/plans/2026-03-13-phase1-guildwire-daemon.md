# GuildWire Daemon — Phase 1 Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Build the GuildWire daemon that watches Claude Code JSONL transcripts, maintains session state, and serves real-time events over WebSocket + session state over REST. Validate with a CLI test client.

**Architecture:** Rust workspace with three crates — `guildwire` (core library), `guildwired` (daemon binary), `guildwire-cli` (test client). The core library handles JSONL parsing, session state machine, and protocol type definitions. The daemon orchestrates file watching, WebSocket serving, and REST endpoints. The CLI connects to the daemon and prints events for validation.

**Tech Stack:** Rust 1.93, tokio (async runtime), axum (HTTP/WebSocket), notify 7 (file watching), serde/serde_json (serialization), clap (CLI args), tempfile (test fixtures)

---

## Task 1: Cargo Workspace Scaffold

**Files:**
- Create: `Cargo.toml` (workspace root)
- Create: `crates/guildwire/Cargo.toml`
- Create: `crates/guildwire/src/lib.rs`
- Create: `crates/guildwired/Cargo.toml`
- Create: `crates/guildwired/src/main.rs`
- Create: `crates/guildwire-cli/Cargo.toml`
- Create: `crates/guildwire-cli/src/main.rs`

**Step 1: Create workspace Cargo.toml**

```toml
[workspace]
resolver = "2"
members = [
    "crates/guildwire",
    "crates/guildwired",
    "crates/guildwire-cli",
]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT"
repository = "https://github.com/charles-lewis/pixel-guild"

[workspace.dependencies]
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
axum = { version = "0.8", features = ["ws"] }
tokio-tungstenite = "0.26"
futures-util = "0.3"
notify = "7"
clap = { version = "4", features = ["derive"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["v4", "serde"] }
tempfile = "3"
```

**Step 2: Create guildwire core library crate**

`crates/guildwire/Cargo.toml`:
```toml
[package]
name = "guildwire"
version.workspace = true
edition.workspace = true

[dependencies]
tokio = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
notify = { workspace = true }
tracing = { workspace = true }
chrono = { workspace = true }
uuid = { workspace = true }
futures-util = { workspace = true }

[dev-dependencies]
tempfile = { workspace = true }
tokio = { workspace = true, features = ["test-util"] }
```

`crates/guildwire/src/lib.rs`:
```rust
pub mod jsonl;
pub mod protocol;
pub mod session;
pub mod summary;
```

**Step 3: Create guildwired daemon crate**

`crates/guildwired/Cargo.toml`:
```toml
[package]
name = "guildwired"
version.workspace = true
edition.workspace = true

[[bin]]
name = "guildwired"
path = "src/main.rs"

[dependencies]
guildwire = { path = "../guildwire" }
tokio = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
axum = { workspace = true }
tokio-tungstenite = { workspace = true }
futures-util = { workspace = true }
tracing = { workspace = true }
tracing-subscriber = { workspace = true }
clap = { workspace = true }
uuid = { workspace = true }
```

`crates/guildwired/src/main.rs`:
```rust
fn main() {
    println!("guildwired - GuildWire daemon");
}
```

**Step 4: Create guildwire-cli crate**

`crates/guildwire-cli/Cargo.toml`:
```toml
[package]
name = "guildwire-cli"
version.workspace = true
edition.workspace = true

[[bin]]
name = "guildwire-cli"
path = "src/main.rs"

[dependencies]
guildwire = { path = "../guildwire" }
tokio = { workspace = true }
serde_json = { workspace = true }
tokio-tungstenite = { workspace = true }
futures-util = { workspace = true }
tracing = { workspace = true }
tracing-subscriber = { workspace = true }
clap = { workspace = true }
```

`crates/guildwire-cli/src/main.rs`:
```rust
fn main() {
    println!("guildwire-cli - GuildWire test client");
}
```

**Step 5: Verify it compiles**

Run: `cd ~/code/pixel-guild && cargo build`
Expected: Compiles with no errors. Three binaries built.

**Step 6: Commit**

```bash
git add -A
git commit -m "feat: scaffold Cargo workspace with three crates"
```

---

## Task 2: Protocol Types

Define the WebSocket message types as Rust structs with serde serialization. These are the contract between daemon and any client.

**Files:**
- Create: `crates/guildwire/src/protocol/mod.rs`
- Create: `crates/guildwire/src/protocol/events.rs`
- Create: `crates/guildwire/src/protocol/commands.rs`
- Test: inline unit tests

**Step 1: Write the failing test**

In `crates/guildwire/src/protocol/events.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_discovered_serializes() {
        let event = Event::SessionDiscovered(SessionDiscovered {
            session_id: "abc-123".to_string(),
            project: "/home/user/code/my-app".to_string(),
            project_name: "my-app".to_string(),
            started_at: "2026-03-13T10:00:00Z".to_string(),
            pid: Some(12345),
        });
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("\"type\":\"session.discovered\""));
        assert!(json.contains("\"session_id\":\"abc-123\""));
    }

    #[test]
    fn test_state_changed_serializes() {
        let event = Event::SessionStateChanged(SessionStateChanged {
            session_id: "abc-123".to_string(),
            state: SessionState::Coding,
            previous_state: SessionState::Thinking,
            tool: Some("Edit".to_string()),
            tool_input_summary: Some("Editing src/auth.ts".to_string()),
            raw: None,
            timestamp: "2026-03-13T10:01:23Z".to_string(),
        });
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("\"type\":\"session.state_changed\""));
        assert!(json.contains("\"state\":\"coding\""));
    }

    #[test]
    fn test_permission_requested_serializes() {
        let event = Event::SessionPermissionRequested(SessionPermissionRequested {
            session_id: "abc-123".to_string(),
            request_id: "req-456".to_string(),
            tool: "Bash".to_string(),
            tool_input: serde_json::json!({"command": "npm test"}),
            tool_input_summary: "Run: npm test".to_string(),
            timestamp: "2026-03-13T10:02:00Z".to_string(),
        });
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("\"type\":\"session.permission_requested\""));
        assert!(json.contains("\"request_id\":\"req-456\""));
    }

    #[test]
    fn test_daemon_status_serializes() {
        let event = Event::DaemonStatus(DaemonStatus {
            version: "0.1.0".to_string(),
            uptime_ms: 3600000,
            active_sessions: 3,
            hostname: "dev-vm-1".to_string(),
            platform: "linux".to_string(),
            timestamp: "2026-03-13T10:00:00Z".to_string(),
        });
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("\"type\":\"daemon.status\""));
        assert!(json.contains("\"active_sessions\":3"));
    }

    #[test]
    fn test_event_roundtrip() {
        let event = Event::SessionDiscovered(SessionDiscovered {
            session_id: "abc-123".to_string(),
            project: "/home/user/code/my-app".to_string(),
            project_name: "my-app".to_string(),
            started_at: "2026-03-13T10:00:00Z".to_string(),
            pid: Some(12345),
        });
        let json = serde_json::to_string(&event).unwrap();
        let parsed: Event = serde_json::from_str(&json).unwrap();
        let json2 = serde_json::to_string(&parsed).unwrap();
        assert_eq!(json, json2);
    }
}
```

**Step 2: Run test to verify it fails**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire`
Expected: FAIL — module and types don't exist yet.

**Step 3: Implement protocol types**

`crates/guildwire/src/protocol/mod.rs`:
```rust
pub mod commands;
pub mod events;

pub use commands::*;
pub use events::*;
```

`crates/guildwire/src/protocol/events.rs`:
```rust
use serde::{Deserialize, Serialize};

/// All possible session states
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Idle,
    Thinking,
    Coding,
    Reading,
    RunningCommand,
    RunningTests,
    WaitingPermission,
    WaitingInput,
    SpawningSubagent,
    Error,
    Success,
    Wandering,
    Confused,
    Worried,
    Dead,
    LongRunning,
}

/// All events the daemon can emit to clients
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    #[serde(rename = "session.discovered")]
    SessionDiscovered(SessionDiscovered),
    #[serde(rename = "session.ended")]
    SessionEnded(SessionEnded),
    #[serde(rename = "session.state_changed")]
    SessionStateChanged(SessionStateChanged),
    #[serde(rename = "session.activity_summary")]
    SessionActivitySummary(SessionActivitySummary),
    #[serde(rename = "session.permission_requested")]
    SessionPermissionRequested(SessionPermissionRequested),
    #[serde(rename = "session.permission_resolved")]
    SessionPermissionResolved(SessionPermissionResolved),
    #[serde(rename = "session.ask_user")]
    SessionAskUser(SessionAskUser),
    #[serde(rename = "session.subagent_spawned")]
    SessionSubagentSpawned(SessionSubagentSpawned),
    #[serde(rename = "session.subagent_ended")]
    SessionSubagentEnded(SessionSubagentEnded),
    #[serde(rename = "daemon.status")]
    DaemonStatus(DaemonStatus),
    #[serde(rename = "daemon.pong")]
    DaemonPong,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDiscovered {
    pub session_id: String,
    pub project: String,
    pub project_name: String,
    pub started_at: String,
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionEnded {
    pub session_id: String,
    pub reason: EndReason,
    pub duration_ms: Option<u64>,
    pub total_cost_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndReason {
    Completed,
    Crashed,
    Killed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStateChanged {
    pub session_id: String,
    pub state: SessionState,
    pub previous_state: SessionState,
    pub tool: Option<String>,
    pub tool_input_summary: Option<String>,
    pub raw: Option<serde_json::Value>,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionActivitySummary {
    pub session_id: String,
    pub summary: String,
    pub tools_used_this_turn: Vec<String>,
    pub turn_cost_usd: Option<f64>,
    pub context_usage_fraction: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionPermissionRequested {
    pub session_id: String,
    pub request_id: String,
    pub tool: String,
    pub tool_input: serde_json::Value,
    pub tool_input_summary: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionPermissionResolved {
    pub session_id: String,
    pub request_id: String,
    pub decision: PermissionDecision,
    pub source: DecisionSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    Allow,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionSource {
    Client,
    Auto,
    Timeout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionAskUser {
    pub session_id: String,
    pub request_id: String,
    pub question: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSubagentSpawned {
    pub session_id: String,
    pub subagent_id: String,
    pub parent_session_id: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSubagentEnded {
    pub session_id: String,
    pub subagent_id: String,
    pub result: SubagentResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubagentResult {
    Completed,
    Stopped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub version: String,
    pub uptime_ms: u64,
    pub active_sessions: usize,
    pub hostname: String,
    pub platform: String,
    pub timestamp: String,
}
```

`crates/guildwire/src/protocol/commands.rs`:
```rust
use serde::{Deserialize, Serialize};

use super::PermissionDecision;

/// All commands a client can send to the daemon
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    #[serde(rename = "session.spawn")]
    SessionSpawn(SessionSpawn),
    #[serde(rename = "session.send_input")]
    SessionSendInput(SessionSendInput),
    #[serde(rename = "session.permission_decide")]
    SessionPermissionDecide(SessionPermissionDecide),
    #[serde(rename = "session.interrupt")]
    SessionInterrupt(SessionInterrupt),
    #[serde(rename = "session.kill")]
    SessionKill(SessionKill),
    #[serde(rename = "daemon.ping")]
    DaemonPing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSpawn {
    pub request_id: String,
    pub project_dir: String,
    pub prompt: String,
    pub model: Option<String>,
    pub permission_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSendInput {
    pub session_id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionPermissionDecide {
    pub request_id: String,
    pub decision: PermissionDecision,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInterrupt {
    pub session_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionKill {
    pub session_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spawn_command_deserializes() {
        let json = r#"{"type":"session.spawn","request_id":"cmd-1","project_dir":"/home/user/code","prompt":"Fix the bug","model":null,"permission_mode":null}"#;
        let cmd: Command = serde_json::from_str(json).unwrap();
        match cmd {
            Command::SessionSpawn(spawn) => {
                assert_eq!(spawn.request_id, "cmd-1");
                assert_eq!(spawn.prompt, "Fix the bug");
            }
            _ => panic!("Expected SessionSpawn"),
        }
    }

    #[test]
    fn test_permission_decide_deserializes() {
        let json = r#"{"type":"session.permission_decide","request_id":"req-1","decision":"allow","message":null}"#;
        let cmd: Command = serde_json::from_str(json).unwrap();
        match cmd {
            Command::SessionPermissionDecide(decide) => {
                assert_eq!(decide.request_id, "req-1");
                assert!(matches!(decide.decision, PermissionDecision::Allow));
            }
            _ => panic!("Expected SessionPermissionDecide"),
        }
    }

    #[test]
    fn test_ping_roundtrip() {
        let cmd = Command::DaemonPing;
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"type\":\"daemon.ping\""));
        let parsed: Command = serde_json::from_str(&json).unwrap();
        assert!(matches!(parsed, Command::DaemonPing));
    }
}
```

**Step 4: Run tests to verify they pass**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire`
Expected: All tests pass.

**Step 5: Commit**

```bash
git add -A
git commit -m "feat: define WebSocket protocol types (events + commands)"
```

---

## Task 3: JSONL Parser

Parse Claude Code JSONL transcript records into structured Rust types. This is the core data ingestion layer.

**Files:**
- Create: `crates/guildwire/src/jsonl/mod.rs`
- Create: `crates/guildwire/src/jsonl/records.rs`
- Create: `crates/guildwire/src/jsonl/parser.rs`
- Test: inline unit tests + test fixtures

**Step 1: Write the failing test**

In `crates/guildwire/src/jsonl/parser.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_assistant_with_tool_use() {
        let line = r#"{"type":"assistant","sessionId":"abc-123","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_123","name":"Edit","input":{"file_path":"src/auth.ts","old_string":"foo","new_string":"bar"}}],"stop_reason":"tool_use"},"timestamp":"2026-03-13T10:00:00Z","uuid":"u1"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::Assistant(a) => {
                assert_eq!(a.session_id, "abc-123");
                assert_eq!(a.tool_uses.len(), 1);
                assert_eq!(a.tool_uses[0].name, "Edit");
            }
            _ => panic!("Expected Assistant record"),
        }
    }

    #[test]
    fn test_parse_user_with_tool_result() {
        let line = r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_123","content":"file written"}]},"timestamp":"2026-03-13T10:00:01Z","uuid":"u2"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::User(u) => {
                assert_eq!(u.session_id, "abc-123");
                assert!(u.tool_results.len() == 1);
                assert_eq!(u.tool_results[0].tool_use_id, "toolu_123");
            }
            _ => panic!("Expected User record"),
        }
    }

    #[test]
    fn test_parse_user_with_text_prompt() {
        let line = r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":"Fix the login bug"},"timestamp":"2026-03-13T10:00:00Z","uuid":"u3"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::User(u) => {
                assert_eq!(u.session_id, "abc-123");
                assert!(u.prompt_text.is_some());
                assert!(u.tool_results.is_empty());
            }
            _ => panic!("Expected User record"),
        }
    }

    #[test]
    fn test_parse_system_turn_duration() {
        let line = r#"{"type":"system","subtype":"turn_duration","sessionId":"abc-123","durationMs":5000,"timestamp":"2026-03-13T10:00:05Z","uuid":"u4"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::System(s) => {
                assert_eq!(s.session_id, "abc-123");
                assert!(matches!(s.subtype, SystemSubtype::TurnDuration { duration_ms: 5000 }));
            }
            _ => panic!("Expected System record"),
        }
    }

    #[test]
    fn test_parse_progress_agent() {
        let line = r#"{"type":"progress","sessionId":"abc-123","data":{"type":"agent_progress","message":{"type":"user"}},"parentToolUseID":"toolu_parent","toolUseID":"toolu_agent","timestamp":"2026-03-13T10:00:00Z","uuid":"u5"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::Progress(p) => {
                assert_eq!(p.session_id, "abc-123");
                assert!(matches!(p.progress_type, ProgressType::AgentProgress { .. }));
            }
            _ => panic!("Expected Progress record"),
        }
    }

    #[test]
    fn test_parse_unknown_type_returns_other() {
        let line = r#"{"type":"file-history-snapshot","messageId":"m1"}"#;
        let record = parse_line(line).unwrap();
        assert!(matches!(record, Record::Other(_)));
    }

    #[test]
    fn test_parse_invalid_json_returns_error() {
        let line = "not json at all";
        assert!(parse_line(line).is_err());
    }
}
```

**Step 2: Run test to verify it fails**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire -- jsonl`
Expected: FAIL — module doesn't exist.

**Step 3: Implement JSONL record types and parser**

`crates/guildwire/src/jsonl/mod.rs`:
```rust
pub mod parser;
pub mod records;

pub use parser::*;
pub use records::*;
```

`crates/guildwire/src/jsonl/records.rs`:
```rust
use serde::{Deserialize, Serialize};

/// A parsed JSONL record from a Claude Code transcript
#[derive(Debug, Clone)]
pub enum Record {
    Assistant(AssistantRecord),
    User(UserRecord),
    System(SystemRecord),
    Progress(ProgressRecord),
    Other(serde_json::Value),
}

#[derive(Debug, Clone)]
pub struct AssistantRecord {
    pub session_id: String,
    pub uuid: String,
    pub timestamp: Option<String>,
    pub model: Option<String>,
    pub tool_uses: Vec<ToolUse>,
    pub text_content: Option<String>,
    pub stop_reason: Option<String>,
    pub usage: Option<serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct ToolUse {
    pub id: String,
    pub name: String,
    pub input: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub session_id: String,
    pub uuid: String,
    pub timestamp: Option<String>,
    pub tool_results: Vec<ToolResult>,
    pub prompt_text: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ToolResult {
    pub tool_use_id: String,
    pub content: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct SystemRecord {
    pub session_id: String,
    pub uuid: String,
    pub timestamp: Option<String>,
    pub subtype: SystemSubtype,
}

#[derive(Debug, Clone)]
pub enum SystemSubtype {
    TurnDuration { duration_ms: u64 },
    StopHookSummary,
    Other(String),
}

#[derive(Debug, Clone)]
pub struct ProgressRecord {
    pub session_id: String,
    pub uuid: String,
    pub timestamp: Option<String>,
    pub progress_type: ProgressType,
    pub parent_tool_use_id: Option<String>,
    pub tool_use_id: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ProgressType {
    AgentProgress { data: serde_json::Value },
    BashProgress { data: serde_json::Value },
    HookProgress { hook_event: String },
    Other(String),
}
```

`crates/guildwire/src/jsonl/parser.rs`:
```rust
use super::records::*;

/// Parse a single JSONL line into a Record
pub fn parse_line(line: &str) -> Result<Record, serde_json::Error> {
    let value: serde_json::Value = serde_json::from_str(line)?;

    let record_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");

    match record_type {
        "assistant" => Ok(Record::Assistant(parse_assistant(&value))),
        "user" => Ok(Record::User(parse_user(&value))),
        "system" => Ok(Record::System(parse_system(&value))),
        "progress" => Ok(Record::Progress(parse_progress(&value))),
        _ => Ok(Record::Other(value)),
    }
}

fn get_session_id(value: &serde_json::Value) -> String {
    value
        .get("sessionId")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string()
}

fn get_uuid(value: &serde_json::Value) -> String {
    value
        .get("uuid")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string()
}

fn get_timestamp(value: &serde_json::Value) -> Option<String> {
    value.get("timestamp").and_then(|s| s.as_str()).map(String::from)
}

fn parse_assistant(value: &serde_json::Value) -> AssistantRecord {
    let message = value.get("message").cloned().unwrap_or_default();
    let content = message.get("content").cloned().unwrap_or_default();

    let mut tool_uses = Vec::new();
    let mut text_content = None;

    if let Some(blocks) = content.as_array() {
        for block in blocks {
            match block.get("type").and_then(|t| t.as_str()) {
                Some("tool_use") => {
                    tool_uses.push(ToolUse {
                        id: block.get("id").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                        name: block
                            .get("name")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string(),
                        input: block.get("input").cloned().unwrap_or_default(),
                    });
                }
                Some("text") => {
                    if let Some(text) = block.get("text").and_then(|s| s.as_str()) {
                        text_content = Some(text.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    AssistantRecord {
        session_id: get_session_id(value),
        uuid: get_uuid(value),
        timestamp: get_timestamp(value),
        model: message
            .get("model")
            .and_then(|s| s.as_str())
            .map(String::from),
        tool_uses,
        text_content,
        stop_reason: message
            .get("stop_reason")
            .and_then(|s| s.as_str())
            .map(String::from),
        usage: message.get("usage").cloned(),
    }
}

fn parse_user(value: &serde_json::Value) -> UserRecord {
    let message = value.get("message").cloned().unwrap_or_default();
    let content = message.get("content").cloned().unwrap_or_default();

    let mut tool_results = Vec::new();
    let mut prompt_text = None;

    if let Some(text) = content.as_str() {
        prompt_text = Some(text.to_string());
    } else if let Some(blocks) = content.as_array() {
        for block in blocks {
            match block.get("type").and_then(|t| t.as_str()) {
                Some("tool_result") => {
                    tool_results.push(ToolResult {
                        tool_use_id: block
                            .get("tool_use_id")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string(),
                        content: block.get("content").cloned().unwrap_or_default(),
                    });
                }
                Some("text") => {
                    if let Some(text) = block.get("text").and_then(|s| s.as_str()) {
                        prompt_text = Some(text.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    UserRecord {
        session_id: get_session_id(value),
        uuid: get_uuid(value),
        timestamp: get_timestamp(value),
        tool_results,
        prompt_text,
    }
}

fn parse_system(value: &serde_json::Value) -> SystemRecord {
    let subtype_str = value
        .get("subtype")
        .and_then(|s| s.as_str())
        .unwrap_or("");

    let subtype = match subtype_str {
        "turn_duration" => {
            let duration_ms = value.get("durationMs").and_then(|d| d.as_u64()).unwrap_or(0);
            SystemSubtype::TurnDuration { duration_ms }
        }
        "stop_hook_summary" => SystemSubtype::StopHookSummary,
        other => SystemSubtype::Other(other.to_string()),
    };

    SystemRecord {
        session_id: get_session_id(value),
        uuid: get_uuid(value),
        timestamp: get_timestamp(value),
        subtype,
    }
}

fn parse_progress(value: &serde_json::Value) -> ProgressRecord {
    let data = value.get("data").cloned().unwrap_or_default();
    let data_type = data.get("type").and_then(|t| t.as_str()).unwrap_or("");

    let progress_type = match data_type {
        "agent_progress" => ProgressType::AgentProgress { data: data.clone() },
        "bash_progress" => ProgressType::BashProgress { data: data.clone() },
        "hook_progress" => ProgressType::HookProgress {
            hook_event: data
                .get("hookEvent")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string(),
        },
        other => ProgressType::Other(other.to_string()),
    };

    ProgressRecord {
        session_id: get_session_id(value),
        uuid: get_uuid(value),
        timestamp: get_timestamp(value),
        progress_type,
        parent_tool_use_id: value
            .get("parentToolUseID")
            .and_then(|s| s.as_str())
            .map(String::from),
        tool_use_id: value
            .get("toolUseID")
            .and_then(|s| s.as_str())
            .map(String::from),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_assistant_with_tool_use() {
        let line = r#"{"type":"assistant","sessionId":"abc-123","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_123","name":"Edit","input":{"file_path":"src/auth.ts","old_string":"foo","new_string":"bar"}}],"stop_reason":"tool_use"},"timestamp":"2026-03-13T10:00:00Z","uuid":"u1"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::Assistant(a) => {
                assert_eq!(a.session_id, "abc-123");
                assert_eq!(a.tool_uses.len(), 1);
                assert_eq!(a.tool_uses[0].name, "Edit");
            }
            _ => panic!("Expected Assistant record"),
        }
    }

    #[test]
    fn test_parse_user_with_tool_result() {
        let line = r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_123","content":"file written"}]},"timestamp":"2026-03-13T10:00:01Z","uuid":"u2"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::User(u) => {
                assert_eq!(u.session_id, "abc-123");
                assert!(u.tool_results.len() == 1);
                assert_eq!(u.tool_results[0].tool_use_id, "toolu_123");
            }
            _ => panic!("Expected User record"),
        }
    }

    #[test]
    fn test_parse_user_with_text_prompt() {
        let line = r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":"Fix the login bug"},"timestamp":"2026-03-13T10:00:00Z","uuid":"u3"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::User(u) => {
                assert_eq!(u.session_id, "abc-123");
                assert!(u.prompt_text.is_some());
                assert!(u.tool_results.is_empty());
            }
            _ => panic!("Expected User record"),
        }
    }

    #[test]
    fn test_parse_system_turn_duration() {
        let line = r#"{"type":"system","subtype":"turn_duration","sessionId":"abc-123","durationMs":5000,"timestamp":"2026-03-13T10:00:05Z","uuid":"u4"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::System(s) => {
                assert_eq!(s.session_id, "abc-123");
                assert!(matches!(
                    s.subtype,
                    SystemSubtype::TurnDuration { duration_ms: 5000 }
                ));
            }
            _ => panic!("Expected System record"),
        }
    }

    #[test]
    fn test_parse_progress_agent() {
        let line = r#"{"type":"progress","sessionId":"abc-123","data":{"type":"agent_progress","message":{"type":"user"}},"parentToolUseID":"toolu_parent","toolUseID":"toolu_agent","timestamp":"2026-03-13T10:00:00Z","uuid":"u5"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::Progress(p) => {
                assert_eq!(p.session_id, "abc-123");
                assert!(matches!(p.progress_type, ProgressType::AgentProgress { .. }));
            }
            _ => panic!("Expected Progress record"),
        }
    }

    #[test]
    fn test_parse_unknown_type_returns_other() {
        let line = r#"{"type":"file-history-snapshot","messageId":"m1"}"#;
        let record = parse_line(line).unwrap();
        assert!(matches!(record, Record::Other(_)));
    }

    #[test]
    fn test_parse_invalid_json_returns_error() {
        let line = "not json at all";
        assert!(parse_line(line).is_err());
    }

    #[test]
    fn test_parse_assistant_with_text_only() {
        let line = r#"{"type":"assistant","sessionId":"abc-123","message":{"role":"assistant","content":[{"type":"text","text":"Here is my analysis..."}],"stop_reason":"end_turn"},"timestamp":"2026-03-13T10:00:00Z","uuid":"u6"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::Assistant(a) => {
                assert!(a.tool_uses.is_empty());
                assert_eq!(a.text_content.as_deref(), Some("Here is my analysis..."));
                assert_eq!(a.stop_reason.as_deref(), Some("end_turn"));
            }
            _ => panic!("Expected Assistant record"),
        }
    }
}
```

**Step 4: Run tests**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire -- jsonl`
Expected: All tests pass.

**Step 5: Commit**

```bash
git add -A
git commit -m "feat: JSONL transcript parser with record type extraction"
```

---

## Task 4: Session State Machine

Takes parsed JSONL records and maintains session state, emitting state change events.

**Files:**
- Create: `crates/guildwire/src/session/mod.rs`
- Create: `crates/guildwire/src/session/state.rs`
- Test: inline unit tests

**Step 1: Write the failing test**

In `crates/guildwire/src/session/state.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::jsonl::*;

    fn make_tool_use(name: &str) -> ToolUse {
        ToolUse {
            id: "toolu_1".to_string(),
            name: name.to_string(),
            input: serde_json::json!({}),
        }
    }

    fn make_tool_result(id: &str) -> ToolResult {
        ToolResult {
            tool_use_id: id.to_string(),
            content: serde_json::Value::Null,
        }
    }

    #[test]
    fn test_new_session_starts_idle() {
        let session = SessionTracker::new("abc-123", "/home/user/code/app", "app");
        assert_eq!(session.state(), SessionState::Idle);
    }

    #[test]
    fn test_user_prompt_transitions_to_thinking() {
        let mut session = SessionTracker::new("abc-123", "/home/user/code/app", "app");
        let events = session.process_record(&Record::User(UserRecord {
            session_id: "abc-123".to_string(),
            uuid: "u1".to_string(),
            timestamp: Some("2026-03-13T10:00:00Z".to_string()),
            tool_results: vec![],
            prompt_text: Some("Fix the bug".to_string()),
        }));
        assert_eq!(session.state(), SessionState::Thinking);
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn test_edit_tool_transitions_to_coding() {
        let mut session = SessionTracker::new("abc-123", "/home/user/code/app", "app");
        // First go to thinking
        session.process_record(&Record::User(UserRecord {
            session_id: "abc-123".to_string(),
            uuid: "u1".to_string(),
            timestamp: Some("2026-03-13T10:00:00Z".to_string()),
            tool_results: vec![],
            prompt_text: Some("Fix the bug".to_string()),
        }));
        // Then tool use
        let events = session.process_record(&Record::Assistant(AssistantRecord {
            session_id: "abc-123".to_string(),
            uuid: "u2".to_string(),
            timestamp: Some("2026-03-13T10:00:01Z".to_string()),
            model: None,
            tool_uses: vec![make_tool_use("Edit")],
            text_content: None,
            stop_reason: Some("tool_use".to_string()),
            usage: None,
        }));
        assert_eq!(session.state(), SessionState::Coding);
        assert!(!events.is_empty());
    }

    #[test]
    fn test_read_tool_transitions_to_reading() {
        let mut session = SessionTracker::new("abc-123", "/home/user/code/app", "app");
        session.process_record(&Record::User(UserRecord {
            session_id: "abc-123".to_string(),
            uuid: "u1".to_string(),
            timestamp: Some("2026-03-13T10:00:00Z".to_string()),
            tool_results: vec![],
            prompt_text: Some("Read the file".to_string()),
        }));
        session.process_record(&Record::Assistant(AssistantRecord {
            session_id: "abc-123".to_string(),
            uuid: "u2".to_string(),
            timestamp: Some("2026-03-13T10:00:01Z".to_string()),
            model: None,
            tool_uses: vec![make_tool_use("Read")],
            text_content: None,
            stop_reason: Some("tool_use".to_string()),
            usage: None,
        }));
        assert_eq!(session.state(), SessionState::Reading);
    }

    #[test]
    fn test_bash_tool_transitions_to_running_command() {
        let mut session = SessionTracker::new("abc-123", "/home/user/code/app", "app");
        session.process_record(&Record::User(UserRecord {
            session_id: "abc-123".to_string(),
            uuid: "u1".to_string(),
            timestamp: Some("2026-03-13T10:00:00Z".to_string()),
            tool_results: vec![],
            prompt_text: Some("Run tests".to_string()),
        }));
        session.process_record(&Record::Assistant(AssistantRecord {
            session_id: "abc-123".to_string(),
            uuid: "u2".to_string(),
            timestamp: Some("2026-03-13T10:00:01Z".to_string()),
            model: None,
            tool_uses: vec![make_tool_use("Bash")],
            text_content: None,
            stop_reason: Some("tool_use".to_string()),
            usage: None,
        }));
        assert_eq!(session.state(), SessionState::RunningCommand);
    }

    #[test]
    fn test_tool_result_after_coding_stays_thinking() {
        let mut session = SessionTracker::new("abc-123", "/home/user/code/app", "app");
        // Prompt → Thinking
        session.process_record(&Record::User(UserRecord {
            session_id: "abc-123".to_string(),
            uuid: "u1".to_string(),
            timestamp: Some("2026-03-13T10:00:00Z".to_string()),
            tool_results: vec![],
            prompt_text: Some("Fix it".to_string()),
        }));
        // Tool use → Coding
        session.process_record(&Record::Assistant(AssistantRecord {
            session_id: "abc-123".to_string(),
            uuid: "u2".to_string(),
            timestamp: Some("2026-03-13T10:00:01Z".to_string()),
            model: None,
            tool_uses: vec![make_tool_use("Edit")],
            text_content: None,
            stop_reason: Some("tool_use".to_string()),
            usage: None,
        }));
        // Tool result → back to Thinking (waiting for next assistant message)
        session.process_record(&Record::User(UserRecord {
            session_id: "abc-123".to_string(),
            uuid: "u3".to_string(),
            timestamp: Some("2026-03-13T10:00:02Z".to_string()),
            tool_results: vec![make_tool_result("toolu_1")],
            prompt_text: None,
        }));
        assert_eq!(session.state(), SessionState::Thinking);
    }

    #[test]
    fn test_turn_duration_transitions_to_idle() {
        let mut session = SessionTracker::new("abc-123", "/home/user/code/app", "app");
        session.process_record(&Record::User(UserRecord {
            session_id: "abc-123".to_string(),
            uuid: "u1".to_string(),
            timestamp: Some("2026-03-13T10:00:00Z".to_string()),
            tool_results: vec![],
            prompt_text: Some("Do something".to_string()),
        }));
        session.process_record(&Record::System(SystemRecord {
            session_id: "abc-123".to_string(),
            uuid: "u2".to_string(),
            timestamp: Some("2026-03-13T10:00:05Z".to_string()),
            subtype: SystemSubtype::TurnDuration { duration_ms: 5000 },
        }));
        assert_eq!(session.state(), SessionState::Idle);
    }

    #[test]
    fn test_tools_used_this_turn_tracked() {
        let mut session = SessionTracker::new("abc-123", "/home/user/code/app", "app");
        session.process_record(&Record::User(UserRecord {
            session_id: "abc-123".to_string(),
            uuid: "u1".to_string(),
            timestamp: Some("2026-03-13T10:00:00Z".to_string()),
            tool_results: vec![],
            prompt_text: Some("Do stuff".to_string()),
        }));
        session.process_record(&Record::Assistant(AssistantRecord {
            session_id: "abc-123".to_string(),
            uuid: "u2".to_string(),
            timestamp: Some("2026-03-13T10:00:01Z".to_string()),
            model: None,
            tool_uses: vec![make_tool_use("Read"), make_tool_use("Edit")],
            text_content: None,
            stop_reason: Some("tool_use".to_string()),
            usage: None,
        }));
        assert_eq!(session.tools_used_this_turn(), &["Read", "Edit"]);
    }

    #[test]
    fn test_turn_duration_resets_tools_used() {
        let mut session = SessionTracker::new("abc-123", "/home/user/code/app", "app");
        session.process_record(&Record::User(UserRecord {
            session_id: "abc-123".to_string(),
            uuid: "u1".to_string(),
            timestamp: Some("2026-03-13T10:00:00Z".to_string()),
            tool_results: vec![],
            prompt_text: Some("Do stuff".to_string()),
        }));
        session.process_record(&Record::Assistant(AssistantRecord {
            session_id: "abc-123".to_string(),
            uuid: "u2".to_string(),
            timestamp: Some("2026-03-13T10:00:01Z".to_string()),
            model: None,
            tool_uses: vec![make_tool_use("Edit")],
            text_content: None,
            stop_reason: Some("tool_use".to_string()),
            usage: None,
        }));
        session.process_record(&Record::System(SystemRecord {
            session_id: "abc-123".to_string(),
            uuid: "u3".to_string(),
            timestamp: Some("2026-03-13T10:00:05Z".to_string()),
            subtype: SystemSubtype::TurnDuration { duration_ms: 5000 },
        }));
        assert!(session.tools_used_this_turn().is_empty());
    }
}
```

**Step 2: Run test to verify it fails**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire -- session`
Expected: FAIL — module doesn't exist.

**Step 3: Implement session state machine**

`crates/guildwire/src/session/mod.rs`:
```rust
pub mod state;
pub use state::*;
```

`crates/guildwire/src/session/state.rs`:
```rust
use crate::jsonl::*;
use crate::protocol::{Event, SessionState, SessionStateChanged};

const READING_TOOLS: &[&str] = &["Read", "Grep", "Glob", "WebFetch", "WebSearch", "Explore"];
const CODING_TOOLS: &[&str] = &["Edit", "Write", "NotebookEdit"];

/// Tracks the state of a single Claude Code session
pub struct SessionTracker {
    session_id: String,
    project: String,
    project_name: String,
    current_state: SessionState,
    tools_this_turn: Vec<String>,
    active_tool_ids: Vec<String>,
    last_activity: Option<String>,
}

impl SessionTracker {
    pub fn new(session_id: &str, project: &str, project_name: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            project: project.to_string(),
            project_name: project_name.to_string(),
            current_state: SessionState::Idle,
            tools_this_turn: Vec::new(),
            active_tool_ids: Vec::new(),
            last_activity: None,
        }
    }

    pub fn state(&self) -> SessionState {
        self.current_state.clone()
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn project(&self) -> &str {
        &self.project
    }

    pub fn project_name(&self) -> &str {
        &self.project_name
    }

    pub fn tools_used_this_turn(&self) -> &[String] {
        &self.tools_this_turn
    }

    pub fn last_activity_timestamp(&self) -> Option<&str> {
        self.last_activity.as_deref()
    }

    /// Process a JSONL record and return any events to emit
    pub fn process_record(&mut self, record: &Record) -> Vec<Event> {
        let mut events = Vec::new();

        match record {
            Record::User(user) => {
                self.update_timestamp(&user.timestamp);

                if !user.tool_results.is_empty() {
                    // Tool results — mark tools as completed
                    for result in &user.tool_results {
                        self.active_tool_ids.retain(|id| id != &result.tool_use_id);
                    }
                    // Back to thinking while assistant processes results
                    if let Some(event) = self.transition(SessionState::Thinking, None, None) {
                        events.push(event);
                    }
                } else if user.prompt_text.is_some() {
                    // New user prompt — start of a turn
                    if let Some(event) = self.transition(SessionState::Thinking, None, None) {
                        events.push(event);
                    }
                }
            }
            Record::Assistant(assistant) => {
                self.update_timestamp(&assistant.timestamp);

                if !assistant.tool_uses.is_empty() {
                    // Track active tools
                    for tool in &assistant.tool_uses {
                        self.active_tool_ids.push(tool.id.clone());
                        self.tools_this_turn.push(tool.name.clone());
                    }

                    // Determine state from the primary tool (first one)
                    let primary_tool = &assistant.tool_uses[0].name;
                    let (new_state, summary) = classify_tool(primary_tool, &assistant.tool_uses[0].input);

                    if let Some(event) = self.transition(
                        new_state,
                        Some(primary_tool.clone()),
                        Some(summary),
                    ) {
                        events.push(event);
                    }
                }
                // Text-only responses don't change state (still thinking/processing)
            }
            Record::System(system) => {
                self.update_timestamp(&system.timestamp);

                if let SystemSubtype::TurnDuration { .. } = &system.subtype {
                    // Turn ended — go idle, reset turn tracking
                    self.tools_this_turn.clear();
                    self.active_tool_ids.clear();
                    if let Some(event) = self.transition(SessionState::Idle, None, None) {
                        events.push(event);
                    }
                }
            }
            Record::Progress(progress) => {
                self.update_timestamp(&progress.timestamp);
                // Progress records don't change state directly (yet)
                // bash_progress could extend a RunningCommand state
            }
            Record::Other(_) => {}
        }

        events
    }

    fn transition(
        &mut self,
        new_state: SessionState,
        tool: Option<String>,
        tool_input_summary: Option<String>,
    ) -> Option<Event> {
        if self.current_state == new_state {
            return None;
        }
        let previous = self.current_state.clone();
        self.current_state = new_state.clone();
        Some(Event::SessionStateChanged(SessionStateChanged {
            session_id: self.session_id.clone(),
            state: new_state,
            previous_state: previous,
            tool,
            tool_input_summary,
            raw: None,
            timestamp: self.last_activity.clone().unwrap_or_default(),
        }))
    }

    fn update_timestamp(&mut self, timestamp: &Option<String>) {
        if let Some(ts) = timestamp {
            self.last_activity = Some(ts.clone());
        }
    }
}

fn classify_tool(tool_name: &str, input: &serde_json::Value) -> (SessionState, String) {
    if READING_TOOLS.contains(&tool_name) {
        let target = input
            .get("file_path")
            .or_else(|| input.get("pattern"))
            .or_else(|| input.get("path"))
            .and_then(|v| v.as_str())
            .unwrap_or("files");
        (SessionState::Reading, format!("Reading {target}"))
    } else if CODING_TOOLS.contains(&tool_name) {
        let target = input
            .get("file_path")
            .and_then(|v| v.as_str())
            .unwrap_or("file");
        (SessionState::Coding, format!("Editing {target}"))
    } else if tool_name == "Bash" {
        let command = input
            .get("command")
            .and_then(|v| v.as_str())
            .unwrap_or("command");
        // Truncate long commands
        let short_cmd = if command.len() > 60 {
            format!("{}...", &command[..57])
        } else {
            command.to_string()
        };
        (SessionState::RunningCommand, format!("Running: {short_cmd}"))
    } else if tool_name == "Agent" || tool_name == "Task" {
        (
            SessionState::SpawningSubagent,
            "Spawning subagent".to_string(),
        )
    } else if tool_name == "AskUserQuestion" {
        (
            SessionState::WaitingInput,
            "Asking a question".to_string(),
        )
    } else {
        // Unknown tool — treat as coding
        (SessionState::Coding, format!("Using {tool_name}"))
    }
}
```

**Step 4: Run tests**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire -- session`
Expected: All tests pass.

**Step 5: Commit**

```bash
git add -A
git commit -m "feat: session state machine with tool classification"
```

---

## Task 5: Activity Summarizer

Generates human-readable summaries from tool calls (rule-based, no LLM).

**Files:**
- Create: `crates/guildwire/src/summary/mod.rs`
- Test: inline unit tests

**Step 1: Write the failing test**

In `crates/guildwire/src/summary/mod.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_summarize_single_edit() {
        let tools = vec![("Edit", serde_json::json!({"file_path": "src/auth.ts"}))];
        assert_eq!(summarize_turn(&tools), "Editing src/auth.ts");
    }

    #[test]
    fn test_summarize_multiple_reads() {
        let tools = vec![
            ("Read", serde_json::json!({"file_path": "src/a.ts"})),
            ("Read", serde_json::json!({"file_path": "src/b.ts"})),
            ("Read", serde_json::json!({"file_path": "src/c.ts"})),
        ];
        assert_eq!(summarize_turn(&tools), "Reading 3 files");
    }

    #[test]
    fn test_summarize_read_then_edit() {
        let tools = vec![
            ("Read", serde_json::json!({"file_path": "src/auth.ts"})),
            ("Edit", serde_json::json!({"file_path": "src/auth.ts"})),
        ];
        assert_eq!(summarize_turn(&tools), "Reading then editing src/auth.ts");
    }

    #[test]
    fn test_summarize_bash_command() {
        let tools = vec![("Bash", serde_json::json!({"command": "npm test"}))];
        assert_eq!(summarize_turn(&tools), "Running npm test");
    }

    #[test]
    fn test_summarize_grep_search() {
        let tools = vec![("Grep", serde_json::json!({"pattern": "TODO"}))];
        assert_eq!(summarize_turn(&tools), "Searching for TODO");
    }

    #[test]
    fn test_summarize_empty() {
        let tools: Vec<(&str, serde_json::Value)> = vec![];
        assert_eq!(summarize_turn(&tools), "Working...");
    }

    #[test]
    fn test_summarize_mixed_complex() {
        let tools = vec![
            ("Read", serde_json::json!({"file_path": "src/a.ts"})),
            ("Read", serde_json::json!({"file_path": "src/b.ts"})),
            ("Edit", serde_json::json!({"file_path": "src/a.ts"})),
            ("Bash", serde_json::json!({"command": "cargo test"})),
        ];
        assert_eq!(
            summarize_turn(&tools),
            "Reading 2 files, editing src/a.ts, running cargo test"
        );
    }
}
```

**Step 2: Run test to verify it fails**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire -- summary`
Expected: FAIL.

**Step 3: Implement summarizer**

`crates/guildwire/src/summary/mod.rs`:
```rust
/// Summarize a turn's tool usage into a human-readable string.
/// Input: list of (tool_name, tool_input) pairs in order of execution.
pub fn summarize_turn(tools: &[(&str, serde_json::Value)]) -> String {
    if tools.is_empty() {
        return "Working...".to_string();
    }

    // Group consecutive same-category tools
    let mut segments: Vec<String> = Vec::new();
    let mut i = 0;

    while i < tools.len() {
        let (name, input) = &tools[i];
        match *name {
            "Read" | "Glob" | "WebFetch" | "WebSearch" => {
                // Count consecutive reads
                let mut count = 1;
                while i + count < tools.len() && is_read_tool(tools[i + count].0) {
                    count += 1;
                }
                if count == 1 {
                    let target = extract_file_path(input).unwrap_or("files");
                    segments.push(format!("Reading {target}"));
                } else {
                    segments.push(format!("Reading {count} files"));
                }
                i += count;
            }
            "Grep" => {
                let pattern = input
                    .get("pattern")
                    .and_then(|v| v.as_str())
                    .unwrap_or("pattern");
                segments.push(format!("Searching for {pattern}"));
                i += 1;
            }
            "Edit" | "Write" | "NotebookEdit" => {
                let target = extract_file_path(input).unwrap_or("file");
                segments.push(format!("Editing {target}"));
                i += 1;
            }
            "Bash" => {
                let command = input
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("command");
                let short = truncate(command, 50);
                segments.push(format!("Running {short}"));
                i += 1;
            }
            "Agent" | "Task" => {
                segments.push("Spawning subagent".to_string());
                i += 1;
            }
            _ => {
                segments.push(format!("Using {name}"));
                i += 1;
            }
        }
    }

    // Check for read-then-edit of same file pattern
    if segments.len() == 2 {
        if let (Some(read_target), Some(edit_target)) =
            (strip_prefix(&segments[0], "Reading "), strip_prefix(&segments[1], "Editing "))
        {
            if read_target == edit_target {
                return format!("Reading then editing {read_target}");
            }
        }
    }

    // Join with commas, lowercase subsequent segments
    let mut result = String::new();
    for (idx, seg) in segments.iter().enumerate() {
        if idx == 0 {
            result.push_str(seg);
        } else {
            result.push_str(", ");
            // Lowercase first char of subsequent segments
            let mut chars = seg.chars();
            if let Some(first) = chars.next() {
                result.push(first.to_lowercase().next().unwrap_or(first));
                result.extend(chars);
            }
        }
    }

    result
}

fn is_read_tool(name: &str) -> bool {
    matches!(name, "Read" | "Glob" | "WebFetch" | "WebSearch")
}

fn extract_file_path(input: &serde_json::Value) -> Option<&str> {
    input.get("file_path").and_then(|v| v.as_str())
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() > max {
        format!("{}...", &s[..max.saturating_sub(3)])
    } else {
        s.to_string()
    }
}

fn strip_prefix<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    s.strip_prefix(prefix)
}
```

Then add the tests from Step 1 below the implementation in the same file.

**Step 4: Run tests**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire -- summary`
Expected: All tests pass.

**Step 5: Commit**

```bash
git add -A
git commit -m "feat: rule-based activity summarizer for tool usage"
```

---

## Task 6: File Watcher

Watches `~/.claude/projects/` for JSONL files, reads new lines incrementally, feeds them to the parser.

**Files:**
- Create: `crates/guildwire/src/jsonl/watcher.rs`
- Modify: `crates/guildwire/src/jsonl/mod.rs` — add `pub mod watcher;`
- Test: integration test with tempfile

**Step 1: Write the failing test**

In `crates/guildwire/src/jsonl/watcher.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_incremental_reader_reads_new_lines() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("test.jsonl");
        std::fs::write(&path, "").unwrap();

        let mut reader = IncrementalReader::new(path.clone());

        // Write first line
        {
            let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
            writeln!(f, r#"{{"type":"user","sessionId":"s1","message":{{"role":"user","content":"hello"}},"uuid":"u1","timestamp":"2026-03-13T10:00:00Z"}}"#).unwrap();
        }

        let lines = reader.read_new_lines().unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("\"type\":\"user\""));

        // Write second line
        {
            let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
            writeln!(f, r#"{{"type":"system","subtype":"turn_duration","sessionId":"s1","durationMs":1000,"uuid":"u2","timestamp":"2026-03-13T10:00:01Z"}}"#).unwrap();
        }

        let lines = reader.read_new_lines().unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("turn_duration"));

        // No new data
        let lines = reader.read_new_lines().unwrap();
        assert_eq!(lines.len(), 0);
    }

    #[test]
    fn test_discover_sessions_in_directory() {
        let dir = TempDir::new().unwrap();
        let project_dir = dir.path().join("-home-user-code-app");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("abc-123.jsonl"),
            r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":"hi"},"uuid":"u1"}"#,
        )
        .unwrap();
        std::fs::write(
            project_dir.join("def-456.jsonl"),
            r#"{"type":"user","sessionId":"def-456","message":{"role":"user","content":"hi"},"uuid":"u2"}"#,
        )
        .unwrap();
        // Non-jsonl file should be ignored
        std::fs::write(project_dir.join("notes.txt"), "ignore me").unwrap();

        let sessions = discover_sessions(dir.path());
        assert_eq!(sessions.len(), 2);
        assert!(sessions.iter().any(|s| s.session_id == "abc-123"));
        assert!(sessions.iter().any(|s| s.session_id == "def-456"));
    }

    #[test]
    fn test_discover_sessions_extracts_project_name() {
        let dir = TempDir::new().unwrap();
        let project_dir = dir.path().join("-home-user-code-my-app");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("abc-123.jsonl"),
            r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":"hi"},"uuid":"u1"}"#,
        )
        .unwrap();

        let sessions = discover_sessions(dir.path());
        assert_eq!(sessions[0].project_name, "my-app");
    }
}
```

**Step 2: Run test to verify it fails**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire -- watcher`
Expected: FAIL.

**Step 3: Implement file watcher**

`crates/guildwire/src/jsonl/watcher.rs`:
```rust
use std::fs;
use std::io::{self, BufRead, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Reads a JSONL file incrementally, tracking byte offset
pub struct IncrementalReader {
    path: PathBuf,
    offset: u64,
}

impl IncrementalReader {
    pub fn new(path: PathBuf) -> Self {
        Self { path, offset: 0 }
    }

    /// Read any new complete lines since last read
    pub fn read_new_lines(&mut self) -> io::Result<Vec<String>> {
        let mut file = fs::File::open(&self.path)?;
        let metadata = file.metadata()?;
        let file_size = metadata.len();

        if file_size <= self.offset {
            return Ok(Vec::new());
        }

        file.seek(SeekFrom::Start(self.offset))?;
        let reader = io::BufReader::new(&file);

        let mut lines = Vec::new();
        let mut bytes_read = 0u64;

        for line_result in reader.lines() {
            let line = line_result?;
            // +1 for the newline character
            bytes_read += line.len() as u64 + 1;
            if !line.trim().is_empty() {
                lines.push(line);
            }
        }

        self.offset += bytes_read;
        Ok(lines)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Info about a discovered session
#[derive(Debug, Clone)]
pub struct DiscoveredSession {
    pub session_id: String,
    pub project_dir: String,
    pub project_name: String,
    pub jsonl_path: PathBuf,
}

/// Scan a claude projects directory for JSONL session files
pub fn discover_sessions(projects_dir: &Path) -> Vec<DiscoveredSession> {
    let mut sessions = Vec::new();

    let entries = match fs::read_dir(projects_dir) {
        Ok(entries) => entries,
        Err(_) => return sessions,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let project_dir_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();

        let project_name = extract_project_name(&project_dir_name);

        // Scan for .jsonl files directly in this project directory
        if let Ok(files) = fs::read_dir(&path) {
            for file_entry in files.flatten() {
                let file_path = file_entry.path();
                if file_path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                    let session_id = file_path
                        .file_stem()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();

                    sessions.push(DiscoveredSession {
                        session_id,
                        project_dir: project_dir_name.clone(),
                        project_name: project_name.clone(),
                        jsonl_path: file_path,
                    });
                }
            }
        }
    }

    sessions
}

/// Extract the last path component from an encoded project directory name
/// e.g., "-home-user-code-my-app" -> "my-app"
fn extract_project_name(encoded_dir: &str) -> String {
    // The encoding replaces / with -. The last segment is the project name.
    // But project names can contain hyphens too. Best heuristic: take the last
    // segment after common prefixes like -home-<user>-code-
    // Simpler approach: just take everything after the last known separator pattern
    encoded_dir
        .rsplit('-')
        .take_while(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .first()
        .map(|s| {
            // Actually, just take the last segment by splitting and getting the last non-empty part
            // after removing common prefix patterns
            s.to_string()
        })
        .unwrap_or_else(|| encoded_dir.to_string());

    // Simpler: split by known path patterns
    // -home-user-code-my-app -> last meaningful segment
    let parts: Vec<&str> = encoded_dir.split('-').filter(|s| !s.is_empty()).collect();
    if let Some(code_idx) = parts.iter().rposition(|&p| p == "code") {
        // Everything after "code" is the project name
        parts[code_idx + 1..].join("-")
    } else {
        // Fallback: last part
        parts.last().unwrap_or(&encoded_dir).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_incremental_reader_reads_new_lines() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("test.jsonl");
        std::fs::write(&path, "").unwrap();

        let mut reader = IncrementalReader::new(path.clone());

        {
            let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
            writeln!(f, r#"{{"type":"user","sessionId":"s1","message":{{"role":"user","content":"hello"}},"uuid":"u1","timestamp":"2026-03-13T10:00:00Z"}}"#).unwrap();
        }

        let lines = reader.read_new_lines().unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("\"type\":\"user\""));

        {
            let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
            writeln!(f, r#"{{"type":"system","subtype":"turn_duration","sessionId":"s1","durationMs":1000,"uuid":"u2","timestamp":"2026-03-13T10:00:01Z"}}"#).unwrap();
        }

        let lines = reader.read_new_lines().unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("turn_duration"));

        let lines = reader.read_new_lines().unwrap();
        assert_eq!(lines.len(), 0);
    }

    #[test]
    fn test_discover_sessions_in_directory() {
        let dir = TempDir::new().unwrap();
        let project_dir = dir.path().join("-home-user-code-app");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("abc-123.jsonl"),
            r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":"hi"},"uuid":"u1"}"#,
        )
        .unwrap();
        std::fs::write(
            project_dir.join("def-456.jsonl"),
            r#"{"type":"user","sessionId":"def-456","message":{"role":"user","content":"hi"},"uuid":"u2"}"#,
        )
        .unwrap();
        std::fs::write(project_dir.join("notes.txt"), "ignore me").unwrap();

        let sessions = discover_sessions(dir.path());
        assert_eq!(sessions.len(), 2);
        assert!(sessions.iter().any(|s| s.session_id == "abc-123"));
        assert!(sessions.iter().any(|s| s.session_id == "def-456"));
    }

    #[test]
    fn test_discover_sessions_extracts_project_name() {
        let dir = TempDir::new().unwrap();
        let project_dir = dir.path().join("-home-user-code-my-app");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("abc-123.jsonl"),
            r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":"hi"},"uuid":"u1"}"#,
        )
        .unwrap();

        let sessions = discover_sessions(dir.path());
        assert_eq!(sessions[0].project_name, "my-app");
    }

    #[test]
    fn test_extract_project_name_variants() {
        assert_eq!(extract_project_name("-home-user-code-my-app"), "my-app");
        assert_eq!(extract_project_name("-home-carrot-code-bramble"), "bramble");
        assert_eq!(
            extract_project_name("-home-carrot-code-claude-code-setup"),
            "claude-code-setup"
        );
    }
}
```

Update `crates/guildwire/src/jsonl/mod.rs`:
```rust
pub mod parser;
pub mod records;
pub mod watcher;

pub use parser::*;
pub use records::*;
pub use watcher::*;
```

**Step 4: Run tests**

Run: `cd ~/code/pixel-guild && cargo test -p guildwire -- watcher`
Expected: All tests pass.

**Step 5: Commit**

```bash
git add -A
git commit -m "feat: incremental JSONL file reader and session discovery"
```

---

## Task 7: WebSocket + REST Server (Daemon)

The daemon binary: starts file watching, serves WebSocket events, and REST endpoints.

**Files:**
- Create: `crates/guildwired/src/server/mod.rs`
- Create: `crates/guildwired/src/server/websocket.rs`
- Create: `crates/guildwired/src/server/rest.rs`
- Create: `crates/guildwired/src/state.rs`
- Modify: `crates/guildwired/src/main.rs`

**Step 1: Implement shared daemon state**

`crates/guildwired/src/state.rs`:
```rust
use guildwire::protocol::{Command, Event};
use guildwire::session::SessionTracker;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};

pub struct DaemonState {
    pub sessions: RwLock<HashMap<String, SessionTracker>>,
    pub event_tx: broadcast::Sender<Event>,
}

impl DaemonState {
    pub fn new() -> Arc<Self> {
        let (event_tx, _) = broadcast::channel(1024);
        Arc::new(Self {
            sessions: RwLock::new(HashMap::new()),
            event_tx,
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.event_tx.subscribe()
    }

    pub fn emit(&self, event: Event) {
        // Ignore send errors (no receivers)
        let _ = self.event_tx.send(event);
    }
}
```

**Step 2: Implement REST endpoints**

`crates/guildwired/src/server/rest.rs`:
```rust
use axum::{extract::State, extract::Path, Json};
use guildwire::protocol::SessionState;
use serde::Serialize;
use std::sync::Arc;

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

pub async fn list_sessions(
    State(state): State<Arc<DaemonState>>,
) -> Json<Vec<SessionInfo>> {
    let sessions = state.sessions.read().await;
    let list: Vec<SessionInfo> = sessions
        .values()
        .map(|s| SessionInfo {
            session_id: s.session_id().to_string(),
            project: s.project().to_string(),
            project_name: s.project_name().to_string(),
            state: s.state(),
            tools_this_turn: s.tools_used_this_turn().to_vec(),
            last_activity: s.last_activity_timestamp().map(String::from),
        })
        .collect();
    Json(list)
}

pub async fn get_session(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<SessionInfo>, axum::http::StatusCode> {
    let sessions = state.sessions.read().await;
    sessions
        .get(&id)
        .map(|s| {
            Json(SessionInfo {
                session_id: s.session_id().to_string(),
                project: s.project().to_string(),
                project_name: s.project_name().to_string(),
                state: s.state(),
                tools_this_turn: s.tools_used_this_turn().to_vec(),
                last_activity: s.last_activity_timestamp().map(String::from),
            })
        })
        .ok_or(axum::http::StatusCode::NOT_FOUND)
}

pub async fn health(
    State(state): State<Arc<DaemonState>>,
) -> Json<HealthResponse> {
    let sessions = state.sessions.read().await;
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        active_sessions: sessions.len(),
    })
}
```

**Step 3: Implement WebSocket handler**

`crates/guildwired/src/server/websocket.rs`:
```rust
use axum::{
    extract::{
        ws::{Message, WebSocket},
        State, WebSocketUpgrade,
    },
    response::IntoResponse,
};
use futures_util::{SinkExt, StreamExt};
use guildwire::protocol::{Command, Event, SessionDiscovered, SessionState};
use std::sync::Arc;
use tracing::{info, warn};

use crate::state::DaemonState;

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<DaemonState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: Arc<DaemonState>) {
    let (mut sender, mut receiver) = socket.split();
    let mut event_rx = state.subscribe();

    info!("WebSocket client connected");

    // Send current state sync (all active sessions)
    {
        let sessions = state.sessions.read().await;
        for tracker in sessions.values() {
            let event = Event::SessionDiscovered(SessionDiscovered {
                session_id: tracker.session_id().to_string(),
                project: tracker.project().to_string(),
                project_name: tracker.project_name().to_string(),
                started_at: tracker
                    .last_activity_timestamp()
                    .unwrap_or("")
                    .to_string(),
                pid: None,
            });
            if let Ok(json) = serde_json::to_string(&event) {
                if sender.send(Message::Text(json.into())).await.is_err() {
                    return;
                }
            }
        }
    }

    // Spawn task to forward events to client
    let mut send_task = tokio::spawn(async move {
        while let Ok(event) = event_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&event) {
                if sender.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    // Handle incoming commands from client
    let state_clone = state.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            if let Message::Text(text) = msg {
                match serde_json::from_str::<Command>(&text) {
                    Ok(cmd) => {
                        handle_command(cmd, &state_clone).await;
                    }
                    Err(e) => {
                        warn!("Invalid command: {e}");
                    }
                }
            }
        }
    });

    // Wait for either task to finish
    tokio::select! {
        _ = &mut send_task => { recv_task.abort(); }
        _ = &mut recv_task => { send_task.abort(); }
    }

    info!("WebSocket client disconnected");
}

async fn handle_command(cmd: Command, state: &Arc<DaemonState>) {
    match cmd {
        Command::DaemonPing => {
            state.emit(Event::DaemonPong);
        }
        // Other commands will be implemented in Phase 2
        _ => {
            warn!("Command not yet implemented: {:?}", cmd);
        }
    }
}
```

`crates/guildwired/src/server/mod.rs`:
```rust
pub mod rest;
pub mod websocket;
```

**Step 4: Implement main with watcher loop**

`crates/guildwired/src/main.rs`:
```rust
mod server;
mod state;

use axum::{routing::get, Router};
use clap::Parser;
use guildwire::jsonl::{discover_sessions, parse_line, IncrementalReader};
use guildwire::protocol::{Event, SessionDiscovered, SessionEnded, EndReason};
use guildwire::session::SessionTracker;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use tracing::{info, warn, debug};

use state::DaemonState;

#[derive(Parser)]
#[command(name = "guildwired", about = "GuildWire daemon — Claude Code session monitor")]
struct Cli {
    /// Port for WebSocket + REST server
    #[arg(short, long, default_value = "7890")]
    port: u16,

    /// Claude home directory
    #[arg(long, default_value_t = default_claude_home())]
    claude_home: String,

    /// Poll interval in milliseconds for file watching
    #[arg(long, default_value = "1000")]
    poll_ms: u64,
}

fn default_claude_home() -> String {
    dirs::home_dir()
        .map(|h| h.join(".claude").to_string_lossy().to_string())
        .unwrap_or_else(|| "~/.claude".to_string())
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
    info!("Watching: {}", projects_dir.display());
    info!("Serving on port {}", cli.port);

    // Start the watcher loop
    let watcher_state = state.clone();
    let poll_ms = cli.poll_ms;
    tokio::spawn(async move {
        watcher_loop(watcher_state, projects_dir, poll_ms).await;
    });

    // Build axum router
    let app = Router::new()
        .route("/ws", get(server::websocket::ws_handler))
        .route("/api/sessions", get(server::rest::list_sessions))
        .route("/api/sessions/{id}", get(server::rest::get_session))
        .route("/api/health", get(server::rest::health))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", cli.port))
        .await
        .expect("Failed to bind port");

    info!("GuildWire daemon running on 0.0.0.0:{}", cli.port);
    axum::serve(listener, app).await.expect("Server failed");
}

async fn watcher_loop(state: Arc<DaemonState>, projects_dir: PathBuf, poll_ms: u64) {
    let mut readers: HashMap<String, IncrementalReader> = HashMap::new();
    let mut known_sessions: HashSet<String> = HashSet::new();

    loop {
        // Discover sessions
        let discovered = discover_sessions(&projects_dir);

        // Check for new sessions
        for session_info in &discovered {
            if !known_sessions.contains(&session_info.session_id) {
                known_sessions.insert(session_info.session_id.clone());
                readers.insert(
                    session_info.session_id.clone(),
                    IncrementalReader::new(session_info.jsonl_path.clone()),
                );

                // Create session tracker
                let tracker = SessionTracker::new(
                    &session_info.session_id,
                    &session_info.project_dir,
                    &session_info.project_name,
                );
                state
                    .sessions
                    .write()
                    .await
                    .insert(session_info.session_id.clone(), tracker);

                // Emit discovered event
                state.emit(Event::SessionDiscovered(SessionDiscovered {
                    session_id: session_info.session_id.clone(),
                    project: session_info.project_dir.clone(),
                    project_name: session_info.project_name.clone(),
                    started_at: String::new(),
                    pid: None,
                }));

                info!(
                    "Discovered session {} in {}",
                    session_info.session_id, session_info.project_name
                );
            }
        }

        // Check for ended sessions (JSONL file deleted or project dir gone)
        let current_ids: HashSet<String> = discovered.iter().map(|s| s.session_id.clone()).collect();
        let ended: Vec<String> = known_sessions
            .difference(&current_ids)
            .cloned()
            .collect();
        for session_id in ended {
            known_sessions.remove(&session_id);
            readers.remove(&session_id);
            state.sessions.write().await.remove(&session_id);
            state.emit(Event::SessionEnded(SessionEnded {
                session_id: session_id.clone(),
                reason: EndReason::Completed,
                duration_ms: None,
                total_cost_usd: None,
            }));
            info!("Session ended: {session_id}");
        }

        // Read new lines from all active sessions
        for (session_id, reader) in readers.iter_mut() {
            match reader.read_new_lines() {
                Ok(lines) => {
                    for line in lines {
                        match parse_line(&line) {
                            Ok(record) => {
                                let mut sessions = state.sessions.write().await;
                                if let Some(tracker) = sessions.get_mut(session_id) {
                                    let events = tracker.process_record(&record);
                                    for event in events {
                                        debug!("Event: {:?}", event);
                                        state.emit(event);
                                    }
                                }
                            }
                            Err(e) => {
                                warn!("Failed to parse JSONL line in {session_id}: {e}");
                            }
                        }
                    }
                }
                Err(e) => {
                    warn!("Failed to read {session_id}: {e}");
                }
            }
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(poll_ms)).await;
    }
}
```

Add `dirs` to guildwired dependencies in `crates/guildwired/Cargo.toml`:
```toml
[dependencies]
# ... existing deps ...
dirs = "6"
```

**Step 5: Verify it compiles and runs**

Run: `cd ~/code/pixel-guild && cargo build`
Expected: Compiles.

Run: `cd ~/code/pixel-guild && cargo run --bin guildwired -- --help`
Expected: Shows help with --port, --claude-home, --poll-ms options.

**Step 6: Commit**

```bash
git add -A
git commit -m "feat: daemon with WebSocket events, REST API, and file watcher loop"
```

---

## Task 8: CLI Test Client

Connects to the daemon WebSocket and prints events as JSON. The validation tool.

**Files:**
- Modify: `crates/guildwire-cli/src/main.rs`

**Step 1: Implement CLI client**

`crates/guildwire-cli/src/main.rs`:
```rust
use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use guildwire::protocol::{Command, Event};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{info, warn, error};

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

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "guildwire_cli=info".into()),
        )
        .init();

    let cli = Cli::parse();

    info!("Connecting to {}", cli.host);

    let (ws_stream, _) = match connect_async(&cli.host).await {
        Ok(conn) => conn,
        Err(e) => {
            error!("Failed to connect: {e}");
            std::process::exit(1);
        }
    };

    info!("Connected!");

    let (mut write, mut read) = ws_stream.split();

    if cli.ping {
        let ping = serde_json::to_string(&Command::DaemonPing).unwrap();
        write.send(Message::Text(ping.into())).await.unwrap();
        if let Some(Ok(msg)) = read.next().await {
            if let Message::Text(text) = msg {
                println!("{text}");
            }
        }
        return;
    }

    // Print all events
    while let Some(msg) = read.next().await {
        match msg {
            Ok(Message::Text(text)) => {
                if cli.raw {
                    println!("{text}");
                } else {
                    match serde_json::from_str::<Event>(&text) {
                        Ok(event) => {
                            print_event(&event);
                        }
                        Err(_) => {
                            println!("[unknown] {text}");
                        }
                    }
                }
            }
            Ok(Message::Close(_)) => {
                info!("Connection closed");
                break;
            }
            Err(e) => {
                warn!("WebSocket error: {e}");
                break;
            }
            _ => {}
        }
    }
}

fn print_event(event: &Event) {
    match event {
        Event::SessionDiscovered(s) => {
            println!(
                "[discovered] {} — {} ({})",
                s.session_id, s.project_name, s.project
            );
        }
        Event::SessionEnded(s) => {
            println!("[ended] {} — {:?}", s.session_id, s.reason);
        }
        Event::SessionStateChanged(s) => {
            let tool_info = s
                .tool_input_summary
                .as_deref()
                .map(|t| format!(" — {t}"))
                .unwrap_or_default();
            println!(
                "[state] {} {:?} → {:?}{tool_info}",
                s.session_id, s.previous_state, s.state
            );
        }
        Event::SessionPermissionRequested(s) => {
            println!(
                "[permission] {} — {} — {}",
                s.session_id, s.tool, s.tool_input_summary
            );
        }
        Event::SessionPermissionResolved(s) => {
            println!(
                "[resolved] {} — {:?} ({:?})",
                s.session_id, s.decision, s.source
            );
        }
        Event::SessionAskUser(s) => {
            println!("[question] {} — {}", s.session_id, s.question);
        }
        Event::SessionSubagentSpawned(s) => {
            println!(
                "[subagent+] {} → {}",
                s.parent_session_id, s.subagent_id
            );
        }
        Event::SessionSubagentEnded(s) => {
            println!(
                "[subagent-] {} — {:?}",
                s.subagent_id, s.result
            );
        }
        Event::DaemonStatus(s) => {
            println!(
                "[status] v{} — {} sessions — {}",
                s.version, s.active_sessions, s.hostname
            );
        }
        Event::DaemonPong => {
            println!("[pong]");
        }
        Event::SessionActivitySummary(s) => {
            println!("[summary] {} — {}", s.session_id, s.summary);
        }
    }
}
```

**Step 2: Verify it compiles**

Run: `cd ~/code/pixel-guild && cargo build`
Expected: Compiles.

**Step 3: Commit**

```bash
git add -A
git commit -m "feat: CLI test client for WebSocket event monitoring"
```

---

## Task 9: End-to-End Validation

Test the full pipeline: daemon watches real JSONL files, CLI client shows events.

**Step 1: Start the daemon in one terminal**

Run: `cd ~/code/pixel-guild && cargo run --bin guildwired`
Expected: "GuildWire daemon running on 0.0.0.0:7890" + discovers existing sessions.

**Step 2: Connect CLI client in another terminal**

Run: `cd ~/code/pixel-guild && cargo run --bin guildwire-cli`
Expected: "Connected!" + prints `[discovered]` lines for any active sessions.

**Step 3: Test with a live Claude session**

Start a Claude Code session in any project. The CLI should show:
- `[discovered]` when the session starts
- `[state]` transitions as the session works (thinking → coding → reading → idle)

**Step 4: Test REST API**

Run: `curl http://localhost:7890/api/health`
Expected: `{"status":"ok","version":"0.1.0","active_sessions":N}`

Run: `curl http://localhost:7890/api/sessions`
Expected: JSON array of active sessions with state info.

**Step 5: Test ping**

Run: `cd ~/code/pixel-guild && cargo run --bin guildwire-cli -- --ping`
Expected: `[pong]`

**Step 6: Commit any fixes from testing**

```bash
git add -A
git commit -m "fix: adjustments from end-to-end validation"
```

---

## Task 10: Create GitHub Repo & Initial Release

**Step 1: Create GitHub repo**

```bash
cd ~/code/pixel-guild
gh repo create pixel-guild --public --source . --push
```

**Step 2: Verify remote**

Run: `git remote -v`
Expected: Shows github.com origin.

**Step 3: Push**

```bash
git push -u origin main
```

---

## Summary

After completing all 10 tasks, you will have:

1. A **Cargo workspace** with three crates (library, daemon, CLI)
2. **Protocol types** — full WebSocket message contract (events + commands) with serde serialization
3. **JSONL parser** — extracts tool calls, prompts, turn boundaries from Claude Code transcripts
4. **Session state machine** — maps parsed records to states (idle, thinking, coding, reading, etc.)
5. **Activity summarizer** — rule-based human-readable summaries of tool usage
6. **File watcher** — incremental JSONL reader + session discovery
7. **Daemon** — axum server with WebSocket event streaming + REST API
8. **CLI client** — connects to daemon, prints formatted events
9. **End-to-end validation** — proven working with real Claude Code sessions
10. **GitHub repo** — public, ready for Phase 2
