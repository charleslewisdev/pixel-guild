use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EndReason {
    Completed,
    Crashed,
    Killed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    Allow,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DecisionSource {
    Client,
    Auto,
    Timeout,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SubagentResult {
    Completed,
    Stopped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Event {
    #[serde(rename = "session.discovered")]
    SessionDiscovered {
        session_id: String,
        project: String,
        project_name: String,
        started_at: String,
        pid: Option<u32>,
    },

    #[serde(rename = "session.ended")]
    SessionEnded {
        session_id: String,
        reason: EndReason,
        duration_ms: Option<u64>,
        total_cost_usd: Option<f64>,
    },

    #[serde(rename = "session.state_changed")]
    SessionStateChanged {
        session_id: String,
        state: SessionState,
        previous_state: SessionState,
        tool: Option<String>,
        tool_input_summary: Option<String>,
        raw: Option<serde_json::Value>,
        timestamp: String,
    },

    #[serde(rename = "session.activity_summary")]
    SessionActivitySummary {
        session_id: String,
        summary: String,
        tools_used_this_turn: Vec<String>,
        turn_cost_usd: Option<f64>,
        context_usage_fraction: Option<f64>,
    },

    #[serde(rename = "session.permission_requested")]
    SessionPermissionRequested {
        session_id: String,
        request_id: String,
        tool: String,
        tool_input: serde_json::Value,
        tool_input_summary: String,
        timestamp: String,
    },

    #[serde(rename = "session.permission_resolved")]
    SessionPermissionResolved {
        session_id: String,
        request_id: String,
        decision: PermissionDecision,
        source: DecisionSource,
    },

    #[serde(rename = "session.ask_user")]
    SessionAskUser {
        session_id: String,
        request_id: String,
        question: String,
        timestamp: String,
    },

    #[serde(rename = "session.subagent_spawned")]
    SessionSubagentSpawned {
        session_id: String,
        subagent_id: String,
        parent_session_id: String,
        description: Option<String>,
    },

    #[serde(rename = "session.subagent_ended")]
    SessionSubagentEnded {
        session_id: String,
        subagent_id: String,
        result: SubagentResult,
    },

    #[serde(rename = "daemon.status")]
    DaemonStatus {
        version: String,
        hostname: String,
        platform: String,
        timestamp: String,
        uptime_ms: u64,
        active_sessions: usize,
    },

    #[serde(rename = "daemon.pong")]
    DaemonPong,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_discovered_serializes() {
        let event = Event::SessionDiscovered {
            session_id: "abc-123".into(),
            project: "/home/user/project".into(),
            project_name: "my-project".into(),
            started_at: "2026-03-13T00:00:00Z".into(),
            pid: Some(1234),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains(r#""type":"session.discovered""#));
        assert!(json.contains(r#""session_id""#));
    }

    #[test]
    fn test_state_changed_serializes() {
        let event = Event::SessionStateChanged {
            session_id: "abc-123".into(),
            state: SessionState::Coding,
            previous_state: SessionState::Thinking,
            tool: None,
            tool_input_summary: None,
            raw: None,
            timestamp: "2026-03-13T00:00:00Z".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains(r#""coding""#));
        assert!(!json.contains(r#""Coding""#));
    }

    #[test]
    fn test_permission_requested_serializes() {
        let event = Event::SessionPermissionRequested {
            session_id: "abc-123".into(),
            request_id: "req-456".into(),
            tool: "bash".into(),
            tool_input: serde_json::json!({"command": "ls"}),
            tool_input_summary: "ls".into(),
            timestamp: "2026-03-13T00:00:00Z".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains(r#""request_id""#));
    }

    #[test]
    fn test_daemon_status_serializes() {
        let event = Event::DaemonStatus {
            version: "0.1.0".into(),
            hostname: "localhost".into(),
            platform: "linux".into(),
            timestamp: "2026-03-13T00:00:00Z".into(),
            uptime_ms: 5000,
            active_sessions: 3,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains(r#""active_sessions""#));
    }

    #[test]
    fn test_event_roundtrip() {
        let event = Event::SessionDiscovered {
            session_id: "abc-123".into(),
            project: "/home/user/project".into(),
            project_name: "my-project".into(),
            started_at: "2026-03-13T00:00:00Z".into(),
            pid: Some(1234),
        };
        let json1 = serde_json::to_string(&event).unwrap();
        let deserialized: Event = serde_json::from_str(&json1).unwrap();
        let json2 = serde_json::to_string(&deserialized).unwrap();
        assert_eq!(json1, json2);
    }
}
