use serde::{Deserialize, Serialize};

use super::events::PermissionDecision;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Command {
    #[serde(rename = "session.spawn")]
    SessionSpawn {
        request_id: String,
        project_dir: String,
        prompt: String,
        model: Option<String>,
        permission_mode: Option<String>,
    },

    #[serde(rename = "session.send_input")]
    SessionSendInput {
        session_id: String,
        text: String,
    },

    #[serde(rename = "session.permission_decide")]
    SessionPermissionDecide {
        request_id: String,
        decision: PermissionDecision,
        message: Option<String>,
    },

    #[serde(rename = "session.interrupt")]
    SessionInterrupt {
        session_id: String,
    },

    #[serde(rename = "session.kill")]
    SessionKill {
        session_id: String,
    },

    #[serde(rename = "daemon.ping")]
    DaemonPing,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spawn_command_deserializes() {
        let json = r#"{
            "type": "session.spawn",
            "request_id": "req-001",
            "project_dir": "/home/user/project",
            "prompt": "Fix the bug",
            "model": null,
            "permission_mode": null
        }"#;
        let cmd: Command = serde_json::from_str(json).unwrap();
        match cmd {
            Command::SessionSpawn { request_id, .. } => {
                assert_eq!(request_id, "req-001");
            }
            _ => panic!("Expected SessionSpawn"),
        }
    }

    #[test]
    fn test_permission_decide_deserializes() {
        let json = r#"{
            "type": "session.permission_decide",
            "request_id": "req-002",
            "decision": "allow",
            "message": null
        }"#;
        let cmd: Command = serde_json::from_str(json).unwrap();
        match cmd {
            Command::SessionPermissionDecide { decision, .. } => {
                assert_eq!(decision, PermissionDecision::Allow);
            }
            _ => panic!("Expected SessionPermissionDecide"),
        }
    }

    #[test]
    fn test_ping_roundtrip() {
        let cmd = Command::DaemonPing;
        let json = serde_json::to_string(&cmd).unwrap();
        let deserialized: Command = serde_json::from_str(&json).unwrap();
        let json2 = serde_json::to_string(&deserialized).unwrap();
        assert_eq!(json, json2);
    }
}
