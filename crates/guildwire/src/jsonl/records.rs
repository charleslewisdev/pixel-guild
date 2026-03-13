/// A parsed JSONL record from a Claude Code transcript.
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
