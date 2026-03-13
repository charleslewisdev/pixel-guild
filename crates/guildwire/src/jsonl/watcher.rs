use std::fs;
use std::io::{self, BufRead, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Reads a JSONL file incrementally by tracking byte offset.
/// Only reads new data appended since the last read.
pub struct IncrementalReader {
    path: PathBuf,
    offset: u64,
}

impl IncrementalReader {
    pub fn new(path: PathBuf) -> Self {
        Self { path, offset: 0 }
    }

    /// Read lines appended since the last call. Skips empty lines.
    pub fn read_new_lines(&mut self) -> io::Result<Vec<String>> {
        let metadata = fs::metadata(&self.path)?;
        let file_size = metadata.len();

        if file_size <= self.offset {
            return Ok(Vec::new());
        }

        let file = fs::File::open(&self.path)?;
        let mut reader = io::BufReader::new(file);
        reader.seek(SeekFrom::Start(self.offset))?;

        let mut lines = Vec::new();
        let mut bytes_read: u64 = 0;

        loop {
            let mut line = String::new();
            let n = reader.read_line(&mut line)?;
            if n == 0 {
                break;
            }
            bytes_read += n as u64;
            let trimmed = line.trim_end_matches('\n').trim_end_matches('\r');
            if !trimmed.is_empty() {
                lines.push(trimmed.to_string());
            }
        }

        self.offset += bytes_read;
        Ok(lines)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// A session discovered on disk from the Claude projects directory.
#[derive(Debug, Clone)]
pub struct DiscoveredSession {
    pub session_id: String,
    pub project_dir: String,
    pub project_name: String,
    pub jsonl_path: PathBuf,
}

/// Scan a Claude projects directory and return discovered sessions.
///
/// The expected layout is:
/// ```text
/// projects_dir/
///   -home-user-code-my-app/
///     <uuid>.jsonl
///     <uuid>.jsonl
///   -home-user-code-other/
///     <uuid>.jsonl
/// ```
///
/// Only `.jsonl` files directly inside project subdirectories are considered
/// (sub-agent files live in deeper subdirectories and are intentionally skipped).
pub fn discover_sessions(projects_dir: &Path, max_age: Duration) -> Vec<DiscoveredSession> {
    let mut sessions = Vec::new();

    let entries = match fs::read_dir(projects_dir) {
        Ok(e) => e,
        Err(_) => return sessions,
    };

    for entry in entries.flatten() {
        let subdir = entry.path();
        if !subdir.is_dir() {
            continue;
        }

        let dir_name = match entry.file_name().into_string() {
            Ok(n) => n,
            Err(_) => continue,
        };

        let project_name = extract_project_name(&dir_name);

        let files = match fs::read_dir(&subdir) {
            Ok(f) => f,
            Err(_) => continue,
        };

        for file_entry in files.flatten() {
            let file_path = file_entry.path();
            if !file_path.is_file() {
                continue;
            }
            if file_path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }

            // Skip files older than max_age. On metadata/mtime errors, include the file.
            let dominated_by_age = file_entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|mtime| SystemTime::now().duration_since(mtime).ok())
                .is_some_and(|age| age > max_age);
            if dominated_by_age {
                continue;
            }

            let session_id = file_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();

            sessions.push(DiscoveredSession {
                session_id,
                project_dir: dir_name.clone(),
                project_name: project_name.clone(),
                jsonl_path: file_path,
            });
        }
    }

    sessions
}

/// Extract a human-friendly project name from an encoded directory name.
///
/// Directory names encode the full path by replacing `/` with `-`.
/// For example, `-home-carrot-code-bramble` becomes `bramble`.
///
/// Strategy: split on `-`, find the last occurrence of `code`, then join
/// everything after it. Falls back to the last non-empty segment.
fn extract_project_name(encoded_dir: &str) -> String {
    let parts: Vec<&str> = encoded_dir.split('-').filter(|p| !p.is_empty()).collect();

    if let Some(code_idx) = parts.iter().position(|&p| p == "code")
        && code_idx + 1 < parts.len()
    {
        return parts[code_idx + 1..].join("-");
    }

    // Fallback: last non-empty part
    parts.last().unwrap_or(&"unknown").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_incremental_reader_reads_new_lines() {
        let dir = TempDir::new().unwrap();
        let file_path = dir.path().join("session.jsonl");

        // Write one line
        {
            let mut f = fs::File::create(&file_path).unwrap();
            writeln!(f, r#"{{"type":"message","id":"1"}}"#).unwrap();
        }

        let mut reader = IncrementalReader::new(file_path.clone());

        // First read: 1 line
        let lines = reader.read_new_lines().unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains(r#""type":"message""#));

        // Append another line
        {
            let mut f = fs::OpenOptions::new()
                .append(true)
                .open(&file_path)
                .unwrap();
            writeln!(f, r#"{{"type":"message","id":"2"}}"#).unwrap();
        }

        // Second read: 1 new line
        let lines = reader.read_new_lines().unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains(r#""id":"2""#));

        // Third read: nothing new
        let lines = reader.read_new_lines().unwrap();
        assert_eq!(lines.len(), 0);
    }

    #[test]
    fn test_discover_sessions_in_directory() {
        let dir = TempDir::new().unwrap();
        let project_dir = dir.path().join("-home-user-code-my-app");
        fs::create_dir_all(&project_dir).unwrap();

        // Create 2 .jsonl files and 1 .txt file
        fs::write(
            project_dir.join("aaaa-bbbb-cccc.jsonl"),
            r#"{"type":"test"}"#,
        )
        .unwrap();
        fs::write(
            project_dir.join("dddd-eeee-ffff.jsonl"),
            r#"{"type":"test"}"#,
        )
        .unwrap();
        fs::write(project_dir.join("notes.txt"), "not a session").unwrap();

        let sessions = discover_sessions(dir.path(), Duration::from_secs(3600));
        assert_eq!(sessions.len(), 2);

        // All discovered sessions should have .jsonl paths
        for s in &sessions {
            assert!(s.jsonl_path.extension().unwrap() == "jsonl");
            assert_eq!(s.project_name, "my-app");
        }

        // Verify session IDs are the file stems
        let mut ids: Vec<&str> = sessions.iter().map(|s| s.session_id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, vec!["aaaa-bbbb-cccc", "dddd-eeee-ffff"]);
    }

    #[test]
    fn test_discover_sessions_extracts_project_name() {
        let dir = TempDir::new().unwrap();
        let project_dir = dir.path().join("-home-user-code-my-app");
        fs::create_dir_all(&project_dir).unwrap();

        fs::write(
            project_dir.join("session-1.jsonl"),
            r#"{"type":"test"}"#,
        )
        .unwrap();

        let sessions = discover_sessions(dir.path(), Duration::from_secs(3600));
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].project_name, "my-app");
    }

    #[test]
    fn test_extract_project_name_variants() {
        assert_eq!(
            extract_project_name("-home-carrot-code-bramble"),
            "bramble"
        );
        assert_eq!(
            extract_project_name("-home-carrot-code-claude-code-setup"),
            "claude-code-setup"
        );
        assert_eq!(
            extract_project_name("-home-carrot-code-media-indexer"),
            "media-indexer"
        );
    }
}
