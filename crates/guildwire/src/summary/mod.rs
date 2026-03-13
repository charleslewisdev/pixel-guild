use serde_json::Value;

/// Returns `true` if the tool name is a read-category tool.
pub fn is_read_tool(name: &str) -> bool {
    matches!(name, "Read" | "Glob" | "WebFetch" | "WebSearch")
}

/// Extracts `file_path` from tool input JSON, if present and a string.
pub fn extract_file_path(input: &Value) -> Option<&str> {
    input.get("file_path").and_then(Value::as_str)
}

/// Truncates `s` to at most `max` characters, appending "..." if truncated.
pub fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max])
    }
}

/// Categorize a tool for grouping purposes.
enum ToolCategory {
    Read,
    Edit,
    Search,
    Bash,
    Agent,
    Other,
}

fn categorize(name: &str) -> ToolCategory {
    if is_read_tool(name) {
        ToolCategory::Read
    } else {
        match name {
            "Edit" | "Write" | "NotebookEdit" => ToolCategory::Edit,
            "Grep" => ToolCategory::Search,
            "Bash" => ToolCategory::Bash,
            "Agent" | "Task" => ToolCategory::Agent,
            _ => ToolCategory::Other,
        }
    }
}

/// Describe a single tool usage.
fn describe_single(name: &str, input: &Value) -> String {
    match categorize(name) {
        ToolCategory::Read => {
            let file = extract_file_path(input).unwrap_or("files");
            format!("Reading {file}")
        }
        ToolCategory::Edit => {
            let file = extract_file_path(input).unwrap_or("file");
            format!("Editing {file}")
        }
        ToolCategory::Search => {
            let pattern = input
                .get("pattern")
                .and_then(Value::as_str)
                .unwrap_or("code");
            format!("Searching for {pattern}")
        }
        ToolCategory::Bash => {
            let cmd = input
                .get("command")
                .and_then(Value::as_str)
                .unwrap_or("command");
            format!("Running {}", truncate(cmd, 50))
        }
        ToolCategory::Agent => "Spawning subagent".to_string(),
        ToolCategory::Other => format!("Using {name}"),
    }
}

/// A segment produced while walking the tool list.
enum Segment {
    ReadGroup(usize),
    Single(String),
}

impl Segment {
    fn render(&self, lowercase: bool) -> String {
        let s = match self {
            Segment::ReadGroup(n) => {
                if *n == 1 {
                    "Reading files".to_string()
                } else {
                    format!("Reading {n} files")
                }
            }
            Segment::Single(desc) => desc.clone(),
        };
        if lowercase {
            // Lowercase only the first character.
            let mut chars = s.chars();
            match chars.next() {
                Some(c) => {
                    let lower: String = c.to_lowercase().collect();
                    format!("{lower}{}", chars.as_str())
                }
                None => s,
            }
        } else {
            s
        }
    }
}

/// Generate a human-readable summary from a turn's tool usage.
///
/// See module-level docs for the complete summarization rules.
pub fn summarize_turn(tools: &[(&str, Value)]) -> String {
    if tools.is_empty() {
        return "Working...".to_string();
    }

    // Special case: exactly one tool.
    if tools.len() == 1 {
        let (name, input) = &tools[0];
        return describe_single(name, input);
    }

    // Special case: exactly two tools — read then edit of same file.
    if tools.len() == 2 {
        let (name0, input0) = &tools[0];
        let (name1, input1) = &tools[1];
        if is_read_tool(name0) && matches!(name1, &"Edit" | &"Write" | &"NotebookEdit") {
            let path0 = extract_file_path(input0);
            let path1 = extract_file_path(input1);
            if let (Some(p0), Some(p1)) = (path0, path1)
                && p0 == p1
            {
                return format!("Reading then editing {p0}");
            }
        }
    }

    // General case: walk tools, collapsing consecutive reads.
    let mut segments: Vec<Segment> = Vec::new();
    let mut i = 0;
    while i < tools.len() {
        let (name, input) = &tools[i];
        if is_read_tool(name) {
            // Count consecutive reads.
            let start = i;
            while i < tools.len() && is_read_tool(tools[i].0) {
                i += 1;
            }
            let count = i - start;
            segments.push(Segment::ReadGroup(count));
        } else {
            segments.push(Segment::Single(describe_single(name, input)));
            i += 1;
        }
    }

    segments
        .iter()
        .enumerate()
        .map(|(idx, seg)| seg.render(idx > 0))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_summarize_single_edit() {
        let tools = vec![("Edit", json!({"file_path": "src/auth.ts"}))];
        assert_eq!(summarize_turn(&tools), "Editing src/auth.ts");
    }

    #[test]
    fn test_summarize_multiple_reads() {
        let tools = vec![
            ("Read", json!({"file_path": "a.rs"})),
            ("Read", json!({"file_path": "b.rs"})),
            ("Read", json!({"file_path": "c.rs"})),
        ];
        assert_eq!(summarize_turn(&tools), "Reading 3 files");
    }

    #[test]
    fn test_summarize_read_then_edit() {
        let tools = vec![
            ("Read", json!({"file_path": "src/auth.ts"})),
            ("Edit", json!({"file_path": "src/auth.ts"})),
        ];
        assert_eq!(summarize_turn(&tools), "Reading then editing src/auth.ts");
    }

    #[test]
    fn test_summarize_bash_command() {
        let tools = vec![("Bash", json!({"command": "npm test"}))];
        assert_eq!(summarize_turn(&tools), "Running npm test");
    }

    #[test]
    fn test_summarize_grep_search() {
        let tools = vec![("Grep", json!({"pattern": "TODO"}))];
        assert_eq!(summarize_turn(&tools), "Searching for TODO");
    }

    #[test]
    fn test_summarize_empty() {
        let tools: Vec<(&str, Value)> = vec![];
        assert_eq!(summarize_turn(&tools), "Working...");
    }

    #[test]
    fn test_summarize_mixed_complex() {
        let tools = vec![
            ("Read", json!({"file_path": "src/a.ts"})),
            ("Read", json!({"file_path": "src/b.ts"})),
            ("Edit", json!({"file_path": "src/a.ts"})),
            ("Bash", json!({"command": "cargo test"})),
        ];
        assert_eq!(
            summarize_turn(&tools),
            "Reading 2 files, editing src/a.ts, running cargo test"
        );
    }

    #[test]
    fn test_truncate_short() {
        assert_eq!(truncate("hello", 10), "hello");
    }

    #[test]
    fn test_truncate_long() {
        let long_cmd = "a]".repeat(30);
        let result = truncate(&long_cmd, 50);
        assert_eq!(result.len(), 53); // 50 + "..."
        assert!(result.ends_with("..."));
    }

    #[test]
    fn test_is_read_tool() {
        assert!(is_read_tool("Read"));
        assert!(is_read_tool("Glob"));
        assert!(is_read_tool("WebFetch"));
        assert!(is_read_tool("WebSearch"));
        assert!(!is_read_tool("Edit"));
        assert!(!is_read_tool("Bash"));
    }

    #[test]
    fn test_summarize_other_tool() {
        let tools = vec![("CustomTool", json!({}))];
        assert_eq!(summarize_turn(&tools), "Using CustomTool");
    }

    #[test]
    fn test_summarize_agent() {
        let tools = vec![("Agent", json!({}))];
        assert_eq!(summarize_turn(&tools), "Spawning subagent");
    }
}
