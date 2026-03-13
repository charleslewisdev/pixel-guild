use crate::jsonl::{Record, SystemSubtype};
use crate::protocol::{Event, SessionState};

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
    pub fn new(session_id: String, project: String, project_name: String) -> Self {
        Self {
            session_id,
            project,
            project_name,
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

    pub fn process_record(&mut self, record: &Record) -> Vec<Event> {
        match record {
            Record::User(user) => {
                if let Some(ts) = &user.timestamp {
                    self.last_activity = Some(ts.clone());
                }

                if user.prompt_text.is_some() && user.tool_results.is_empty() {
                    // New user input = start of turn
                    self.tools_this_turn.clear();
                    if let Some(ev) = self.transition(SessionState::Thinking, None, None) {
                        return vec![ev];
                    }
                } else if !user.tool_results.is_empty() && user.prompt_text.is_none() {
                    // Tool results coming back — remove completed tool IDs
                    for result in &user.tool_results {
                        self.active_tool_ids
                            .retain(|id| id != &result.tool_use_id);
                    }
                    if let Some(ev) = self.transition(SessionState::Thinking, None, None) {
                        return vec![ev];
                    }
                }

                Vec::new()
            }

            Record::Assistant(assistant) => {
                if let Some(ts) = &assistant.timestamp {
                    self.last_activity = Some(ts.clone());
                }

                if assistant.tool_uses.is_empty() {
                    return Vec::new();
                }

                // Track tool IDs and names
                for tool in &assistant.tool_uses {
                    self.active_tool_ids.push(tool.id.clone());
                    self.tools_this_turn.push(tool.name.clone());
                }

                // Classify based on the primary (first) tool
                let primary = &assistant.tool_uses[0];
                let (new_state, summary) = classify_tool(&primary.name, &primary.input);

                if let Some(ev) =
                    self.transition(new_state, Some(primary.name.clone()), Some(summary))
                {
                    return vec![ev];
                }

                Vec::new()
            }

            Record::System(system) => {
                if let Some(ts) = &system.timestamp {
                    self.last_activity = Some(ts.clone());
                }

                if matches!(system.subtype, SystemSubtype::TurnDuration { .. }) {
                    self.tools_this_turn.clear();
                    self.active_tool_ids.clear();
                    if let Some(ev) = self.transition(SessionState::Idle, None, None) {
                        return vec![ev];
                    }
                }

                Vec::new()
            }

            Record::Progress(progress) => {
                if let Some(ts) = &progress.timestamp {
                    self.last_activity = Some(ts.clone());
                }
                Vec::new()
            }

            Record::Other(_) => Vec::new(),
        }
    }

    fn transition(
        &mut self,
        new_state: SessionState,
        tool: Option<String>,
        tool_input_summary: Option<String>,
    ) -> Option<Event> {
        if new_state == self.current_state {
            return None;
        }

        let previous_state = self.current_state.clone();
        self.current_state = new_state.clone();

        Some(Event::SessionStateChanged {
            session_id: self.session_id.clone(),
            state: new_state,
            previous_state,
            tool,
            tool_input_summary,
            raw: None,
            timestamp: self
                .last_activity
                .clone()
                .unwrap_or_default(),
        })
    }
}

fn classify_tool(tool_name: &str, input: &serde_json::Value) -> (SessionState, String) {
    match tool_name {
        "Read" => {
            let file = input
                .get("file_path")
                .and_then(|v| v.as_str())
                .unwrap_or("file");
            (SessionState::Reading, format!("Reading {file}"))
        }
        "Grep" => {
            let detail = input
                .get("file_path")
                .or_else(|| input.get("pattern"))
                .or_else(|| input.get("path"))
                .and_then(|v| v.as_str())
                .unwrap_or("files");
            (SessionState::Reading, format!("Reading {detail}"))
        }
        "Glob" => {
            let pattern = input
                .get("pattern")
                .or_else(|| input.get("path"))
                .and_then(|v| v.as_str())
                .unwrap_or("files");
            (SessionState::Reading, format!("Reading {pattern}"))
        }
        "WebFetch" | "WebSearch" | "Explore" => {
            (SessionState::Reading, "Reading files".to_string())
        }
        "Edit" => {
            let file = input
                .get("file_path")
                .and_then(|v| v.as_str())
                .unwrap_or("file");
            (SessionState::Coding, format!("Editing {file}"))
        }
        "Write" => {
            let file = input
                .get("file_path")
                .and_then(|v| v.as_str())
                .unwrap_or("file");
            (SessionState::Coding, format!("Writing {file}"))
        }
        "NotebookEdit" => (SessionState::Coding, "Editing notebook".to_string()),
        "Bash" => {
            let cmd = input
                .get("command")
                .and_then(|v| v.as_str())
                .unwrap_or("command");
            let display = if cmd.len() > 60 {
                format!("{}...", &cmd[..60])
            } else {
                cmd.to_string()
            };
            (SessionState::RunningCommand, format!("Running: {display}"))
        }
        "Agent" | "Task" => (
            SessionState::SpawningSubagent,
            "Spawning subagent".to_string(),
        ),
        "AskUserQuestion" => (
            SessionState::WaitingInput,
            "Waiting for user input".to_string(),
        ),
        _ => {
            // Fallback to Coding
            (SessionState::Coding, format!("Using {tool_name}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jsonl::{
        AssistantRecord, SystemRecord, SystemSubtype, ToolResult, ToolUse, UserRecord,
    };

    fn make_tool_use(name: &str) -> ToolUse {
        ToolUse {
            id: format!("tool_{name}"),
            name: name.to_string(),
            input: serde_json::json!({}),
        }
    }

    fn make_tool_result(id: &str) -> ToolResult {
        ToolResult {
            tool_use_id: id.to_string(),
            content: serde_json::json!({}),
        }
    }

    fn new_tracker() -> SessionTracker {
        SessionTracker::new(
            "sess-001".to_string(),
            "/home/user/project".to_string(),
            "my-project".to_string(),
        )
    }

    fn user_prompt_record(text: &str) -> Record {
        Record::User(UserRecord {
            session_id: "sess-001".to_string(),
            uuid: "u1".to_string(),
            timestamp: Some("2026-03-13T00:00:00Z".to_string()),
            tool_results: vec![],
            prompt_text: Some(text.to_string()),
        })
    }

    fn assistant_with_tools(tools: Vec<ToolUse>) -> Record {
        Record::Assistant(AssistantRecord {
            session_id: "sess-001".to_string(),
            uuid: "a1".to_string(),
            timestamp: Some("2026-03-13T00:00:01Z".to_string()),
            model: None,
            tool_uses: tools,
            text_content: None,
            stop_reason: None,
            usage: None,
        })
    }

    fn system_turn_duration() -> Record {
        Record::System(SystemRecord {
            session_id: "sess-001".to_string(),
            uuid: "s1".to_string(),
            timestamp: Some("2026-03-13T00:00:02Z".to_string()),
            subtype: SystemSubtype::TurnDuration { duration_ms: 5000 },
        })
    }

    fn user_tool_result_record(results: Vec<ToolResult>) -> Record {
        Record::User(UserRecord {
            session_id: "sess-001".to_string(),
            uuid: "u2".to_string(),
            timestamp: Some("2026-03-13T00:00:01Z".to_string()),
            tool_results: results,
            prompt_text: None,
        })
    }

    #[test]
    fn test_new_session_starts_idle() {
        let tracker = new_tracker();
        assert_eq!(tracker.state(), SessionState::Idle);
    }

    #[test]
    fn test_user_prompt_transitions_to_thinking() {
        let mut tracker = new_tracker();
        let events = tracker.process_record(&user_prompt_record("Hello"));
        assert_eq!(events.len(), 1);
        assert_eq!(tracker.state(), SessionState::Thinking);
    }

    #[test]
    fn test_edit_tool_transitions_to_coding() {
        let mut tracker = new_tracker();
        tracker.process_record(&user_prompt_record("Fix the bug"));

        let mut edit_tool = make_tool_use("Edit");
        edit_tool.input = serde_json::json!({"file_path": "src/auth.ts"});
        let events = tracker.process_record(&assistant_with_tools(vec![edit_tool]));

        assert_eq!(events.len(), 1);
        assert_eq!(tracker.state(), SessionState::Coding);
    }

    #[test]
    fn test_read_tool_transitions_to_reading() {
        let mut tracker = new_tracker();
        tracker.process_record(&user_prompt_record("Show me the code"));

        let mut read_tool = make_tool_use("Read");
        read_tool.input = serde_json::json!({"file_path": "src/config.rs"});
        let events = tracker.process_record(&assistant_with_tools(vec![read_tool]));

        assert_eq!(events.len(), 1);
        assert_eq!(tracker.state(), SessionState::Reading);
    }

    #[test]
    fn test_bash_tool_transitions_to_running_command() {
        let mut tracker = new_tracker();
        tracker.process_record(&user_prompt_record("Run tests"));

        let mut bash_tool = make_tool_use("Bash");
        bash_tool.input = serde_json::json!({"command": "npm test"});
        let events = tracker.process_record(&assistant_with_tools(vec![bash_tool]));

        assert_eq!(events.len(), 1);
        assert_eq!(tracker.state(), SessionState::RunningCommand);
    }

    #[test]
    fn test_tool_result_after_coding_stays_thinking() {
        let mut tracker = new_tracker();
        // User prompt -> Thinking
        tracker.process_record(&user_prompt_record("Fix the bug"));
        // Assistant with Edit -> Coding
        let edit_tool = make_tool_use("Edit");
        tracker.process_record(&assistant_with_tools(vec![edit_tool]));
        assert_eq!(tracker.state(), SessionState::Coding);

        // User with tool_result -> Thinking
        let events =
            tracker.process_record(&user_tool_result_record(vec![make_tool_result("tool_Edit")]));
        assert_eq!(events.len(), 1);
        assert_eq!(tracker.state(), SessionState::Thinking);
    }

    #[test]
    fn test_turn_duration_transitions_to_idle() {
        let mut tracker = new_tracker();
        tracker.process_record(&user_prompt_record("Hello"));
        assert_eq!(tracker.state(), SessionState::Thinking);

        let events = tracker.process_record(&system_turn_duration());
        assert_eq!(events.len(), 1);
        assert_eq!(tracker.state(), SessionState::Idle);
    }

    #[test]
    fn test_tools_used_this_turn_tracked() {
        let mut tracker = new_tracker();
        tracker.process_record(&user_prompt_record("Do stuff"));

        let read_tool = make_tool_use("Read");
        let edit_tool = make_tool_use("Edit");
        tracker.process_record(&assistant_with_tools(vec![read_tool, edit_tool]));

        assert_eq!(tracker.tools_used_this_turn(), &["Read", "Edit"]);
    }

    #[test]
    fn test_turn_duration_resets_tools_used() {
        let mut tracker = new_tracker();
        tracker.process_record(&user_prompt_record("Do stuff"));

        let read_tool = make_tool_use("Read");
        tracker.process_record(&assistant_with_tools(vec![read_tool]));
        assert!(!tracker.tools_used_this_turn().is_empty());

        tracker.process_record(&system_turn_duration());
        assert!(tracker.tools_used_this_turn().is_empty());
    }
}
