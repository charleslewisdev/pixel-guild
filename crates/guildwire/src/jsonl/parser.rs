use serde_json::Value;

use super::records::*;

/// Parse a single JSONL line from a Claude Code transcript into a structured [`Record`].
pub fn parse_line(line: &str) -> Result<Record, serde_json::Error> {
    let v: Value = serde_json::from_str(line)?;

    let record_type = v
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let record = match record_type.as_str() {
        "assistant" => Record::Assistant(parse_assistant(&v)),
        "user" => Record::User(parse_user(&v)),
        "system" => Record::System(parse_system(&v)),
        "progress" => Record::Progress(parse_progress(&v)),
        _ => Record::Other(v),
    };

    Ok(record)
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn opt_str(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(String::from)
}

fn parse_assistant(v: &Value) -> AssistantRecord {
    let msg = v.get("message").cloned().unwrap_or(Value::Null);
    let content = msg.get("content").cloned().unwrap_or(Value::Null);

    let mut tool_uses = Vec::new();
    let mut text_parts: Vec<String> = Vec::new();

    if let Some(arr) = content.as_array() {
        for item in arr {
            match item.get("type").and_then(Value::as_str) {
                Some("tool_use") => {
                    tool_uses.push(ToolUse {
                        id: str_field(item, "id"),
                        name: str_field(item, "name"),
                        input: item.get("input").cloned().unwrap_or(Value::Null),
                    });
                }
                Some("text") => {
                    if let Some(t) = item.get("text").and_then(Value::as_str) {
                        text_parts.push(t.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    let text_content = if text_parts.is_empty() {
        None
    } else {
        Some(text_parts.join("\n"))
    };

    AssistantRecord {
        session_id: str_field(v, "sessionId"),
        uuid: str_field(v, "uuid"),
        timestamp: opt_str(v, "timestamp"),
        model: opt_str(&msg, "model"),
        tool_uses,
        text_content,
        stop_reason: opt_str(&msg, "stop_reason"),
        usage: msg.get("usage").cloned(),
    }
}

fn parse_user(v: &Value) -> UserRecord {
    let msg = v.get("message").cloned().unwrap_or(Value::Null);
    let content = msg.get("content").cloned().unwrap_or(Value::Null);

    let mut tool_results = Vec::new();
    let mut prompt_text = None;

    if let Some(s) = content.as_str() {
        prompt_text = Some(s.to_string());
    } else if let Some(arr) = content.as_array() {
        for item in arr {
            if item.get("type").and_then(Value::as_str) == Some("tool_result") {
                tool_results.push(ToolResult {
                    tool_use_id: str_field(item, "tool_use_id"),
                    content: item.get("content").cloned().unwrap_or(Value::Null),
                });
            }
        }
    }

    UserRecord {
        session_id: str_field(v, "sessionId"),
        uuid: str_field(v, "uuid"),
        timestamp: opt_str(v, "timestamp"),
        tool_results,
        prompt_text,
    }
}

fn parse_system(v: &Value) -> SystemRecord {
    let subtype_str = str_field(v, "subtype");

    let subtype = match subtype_str.as_str() {
        "turn_duration" => {
            let duration_ms = v
                .get("durationMs")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            SystemSubtype::TurnDuration { duration_ms }
        }
        "stop_hook_summary" => SystemSubtype::StopHookSummary,
        other => SystemSubtype::Other(other.to_string()),
    };

    SystemRecord {
        session_id: str_field(v, "sessionId"),
        uuid: str_field(v, "uuid"),
        timestamp: opt_str(v, "timestamp"),
        subtype,
    }
}

fn parse_progress(v: &Value) -> ProgressRecord {
    let data = v.get("data").cloned().unwrap_or(Value::Null);
    let data_type = data
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let progress_type = match data_type.as_str() {
        "agent_progress" => ProgressType::AgentProgress { data: data.clone() },
        "bash_progress" => ProgressType::BashProgress { data: data.clone() },
        "hook_progress" => {
            let hook_event = data
                .get("hookEvent")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            ProgressType::HookProgress { hook_event }
        }
        other => ProgressType::Other(other.to_string()),
    };

    ProgressRecord {
        session_id: str_field(v, "sessionId"),
        uuid: str_field(v, "uuid"),
        timestamp: opt_str(v, "timestamp"),
        progress_type,
        parent_tool_use_id: opt_str(v, "parentToolUseID"),
        tool_use_id: opt_str(v, "toolUseID"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_assistant_with_tool_use() {
        let line = r#"{"type":"assistant","sessionId":"abc-123","message":{"model":"claude-opus-4-6","role":"assistant","content":[{"type":"tool_use","id":"toolu_123","name":"Edit","input":{"file_path":"src/auth.ts"}}],"stop_reason":"tool_use","usage":{"input_tokens":3,"output_tokens":106}},"timestamp":"2026-03-13T10:00:00Z","uuid":"u1"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::Assistant(a) => {
                assert_eq!(a.session_id, "abc-123");
                assert_eq!(a.tool_uses.len(), 1);
                assert_eq!(a.tool_uses[0].name, "Edit");
                assert_eq!(a.tool_uses[0].id, "toolu_123");
                assert_eq!(a.model.as_deref(), Some("claude-opus-4-6"));
                assert_eq!(a.stop_reason.as_deref(), Some("tool_use"));
                assert!(a.text_content.is_none());
            }
            other => panic!("Expected Assistant, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_assistant_with_text_only() {
        let line = r#"{"type":"assistant","sessionId":"s1","message":{"model":"claude-opus-4-6","role":"assistant","content":[{"type":"text","text":"Hello world"}],"stop_reason":"end_turn","usage":{"input_tokens":1,"output_tokens":5}},"timestamp":"2026-03-13T10:00:00Z","uuid":"u1"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::Assistant(a) => {
                assert!(a.tool_uses.is_empty());
                assert_eq!(a.text_content.as_deref(), Some("Hello world"));
            }
            other => panic!("Expected Assistant, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_user_with_tool_result() {
        let line = r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_123","content":"file written"}]},"timestamp":"2026-03-13T10:00:01Z","uuid":"u2"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::User(u) => {
                assert_eq!(u.session_id, "abc-123");
                assert_eq!(u.tool_results.len(), 1);
                assert_eq!(u.tool_results[0].tool_use_id, "toolu_123");
                assert!(u.prompt_text.is_none());
            }
            other => panic!("Expected User, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_user_with_text_prompt() {
        let line = r#"{"type":"user","sessionId":"abc-123","message":{"role":"user","content":"Fix the login bug"},"timestamp":"2026-03-13T10:00:00Z","uuid":"u3"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::User(u) => {
                assert_eq!(u.prompt_text.as_deref(), Some("Fix the login bug"));
                assert!(u.tool_results.is_empty());
            }
            other => panic!("Expected User, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_system_turn_duration() {
        let line = r#"{"type":"system","subtype":"turn_duration","sessionId":"abc-123","durationMs":5000,"timestamp":"2026-03-13T10:00:05Z","uuid":"u4"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::System(s) => {
                assert_eq!(s.session_id, "abc-123");
                match s.subtype {
                    SystemSubtype::TurnDuration { duration_ms } => {
                        assert_eq!(duration_ms, 5000);
                    }
                    other => panic!("Expected TurnDuration, got {other:?}"),
                }
            }
            other => panic!("Expected System, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_progress_agent() {
        let line = r#"{"type":"progress","sessionId":"abc-123","data":{"type":"agent_progress","message":{"type":"user"}},"parentToolUseID":"toolu_parent","toolUseID":"toolu_agent","timestamp":"2026-03-13T10:00:00Z","uuid":"u5"}"#;
        let record = parse_line(line).unwrap();
        match record {
            Record::Progress(p) => {
                assert_eq!(p.session_id, "abc-123");
                assert_eq!(p.parent_tool_use_id.as_deref(), Some("toolu_parent"));
                assert_eq!(p.tool_use_id.as_deref(), Some("toolu_agent"));
                assert!(matches!(p.progress_type, ProgressType::AgentProgress { .. }));
            }
            other => panic!("Expected Progress, got {other:?}"),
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
        let result = parse_line("not valid json {{{");
        assert!(result.is_err());
    }
}
