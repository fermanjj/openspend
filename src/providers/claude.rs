use super::Provider;
use crate::error::{OpenSpendError, Result};
use crate::model::{NormalizedSession, NormalizedTurn, ProviderKind};
use crate::pricing::PricingDb;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct ClaudeProvider {
    base_dir: PathBuf,
}

impl ClaudeProvider {
    pub fn new() -> Self {
        let home = dirs::home_dir().unwrap_or_default();
        Self {
            base_dir: home.join(".claude").join("projects"),
        }
    }
}

// ---------------------------------------------------------------------------
// Serde structs for defensive JSONL parsing.
// Every field is optional so malformed lines are silently skipped.
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[allow(dead_code)]
struct RawEvent {
    #[serde(rename = "type", default)]
    event_type: Option<String>,

    #[serde(default)]
    uuid: Option<String>,

    #[serde(default)]
    timestamp: Option<String>,

    #[serde(rename = "sessionId", default)]
    session_id: Option<String>,

    #[serde(default)]
    message: Option<RawMessage>,
}

#[derive(Deserialize, Default)]
#[allow(dead_code)]
struct RawMessage {
    #[serde(default)]
    model: Option<String>,

    #[serde(default)]
    usage: Option<RawUsage>,

    #[serde(default)]
    stop_reason: Option<serde_json::Value>,

    #[serde(default)]
    role: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
struct RawUsage {
    #[serde(default)]
    input_tokens: Option<u64>,

    #[serde(default)]
    output_tokens: Option<u64>,

    #[serde(default)]
    cache_creation_input_tokens: Option<u64>,

    #[serde(default)]
    cache_read_input_tokens: Option<u64>,
}

// ---------------------------------------------------------------------------
// Provider trait implementation
// ---------------------------------------------------------------------------

impl Provider for ClaudeProvider {
    fn name(&self) -> &str {
        "Claude Code"
    }

    fn kind(&self) -> ProviderKind {
        ProviderKind::ClaudeCode
    }

    fn detect(&self) -> bool {
        self.base_dir.exists()
    }

    fn data_dir(&self) -> PathBuf {
        self.base_dir.clone()
    }

    fn parse_sessions(&self, pricing: &PricingDb) -> Result<Vec<NormalizedSession>> {
        let mut sessions = Vec::new();

        for entry in WalkDir::new(&self.base_dir)
            .follow_links(true)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            match parse_session_file(path, pricing) {
                Ok(Some(session)) => sessions.push(session),
                Ok(None) => {} // Empty or no valid turns -- skip silently
                Err(e) => {
                    eprintln!("Warning: skipping {}: {}", path.display(), e);
                }
            }
        }

        Ok(sessions)
    }
}

// ---------------------------------------------------------------------------
// File-level parsing
// ---------------------------------------------------------------------------

/// Parse a single .jsonl session file into a NormalizedSession.
/// Returns Ok(None) if the file contains no valid assistant turns.
fn parse_session_file(path: &Path, pricing: &PricingDb) -> Result<Option<NormalizedSession>> {
    let file = std::fs::File::open(path)
        .map_err(|e| OpenSpendError::Provider(format!("{}: {}", path.display(), e)))?;
    let reader = std::io::BufReader::new(file);

    // -----------------------------------------------------------------------
    // 1. Read all lines, group by uuid, keep the LAST event per uuid.
    //    Multiple lines can share a uuid (streaming updates). The last one
    //    has the final token counts.
    // -----------------------------------------------------------------------
    let mut events_by_uuid: HashMap<String, RawEvent> = HashMap::new();
    // For events without a uuid, collect them separately keyed by line number
    // so we don't lose them.
    let mut anonymous_events: Vec<RawEvent> = Vec::new();

    for line_result in reader.lines() {
        let line = match line_result {
            Ok(l) => l,
            Err(_) => continue, // skip unreadable lines
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let event: RawEvent = match serde_json::from_str(trimmed) {
            Ok(e) => e,
            Err(_) => continue, // skip malformed JSON
        };

        match &event.uuid {
            Some(uuid) if !uuid.is_empty() => {
                events_by_uuid.insert(uuid.clone(), event);
            }
            _ => {
                anonymous_events.push(event);
            }
        }
    }

    // -----------------------------------------------------------------------
    // 2. Collect only "assistant" events that have message.usage
    // -----------------------------------------------------------------------
    let all_events = events_by_uuid.into_values().chain(anonymous_events);

    let mut assistant_events: Vec<(DateTime<Utc>, String, RawUsage)> = Vec::new();

    for event in all_events {
        // Must be an assistant event
        let event_type = match &event.event_type {
            Some(t) => t.as_str(),
            None => continue,
        };
        if event_type != "assistant" {
            continue;
        }

        let message = match event.message {
            Some(m) => m,
            None => continue,
        };

        let usage = match message.usage {
            Some(u) => u,
            None => continue,
        };

        // Must have at least some token count to be meaningful
        let total = usage.input_tokens.unwrap_or(0)
            + usage.output_tokens.unwrap_or(0)
            + usage.cache_read_input_tokens.unwrap_or(0)
            + usage.cache_creation_input_tokens.unwrap_or(0);
        if total == 0 {
            continue;
        }

        let model = message.model.unwrap_or_else(|| "unknown".to_string());

        let timestamp = match &event.timestamp {
            Some(ts) => match ts.parse::<DateTime<Utc>>() {
                Ok(dt) => dt,
                Err(_) => continue, // skip events with unparseable timestamps
            },
            None => continue,
        };

        assistant_events.push((timestamp, model, usage));
    }

    if assistant_events.is_empty() {
        return Ok(None);
    }

    // -----------------------------------------------------------------------
    // 3. Sort by timestamp and build NormalizedTurns
    // -----------------------------------------------------------------------
    assistant_events.sort_by_key(|(ts, _, _)| *ts);

    let mut turns: Vec<NormalizedTurn> = Vec::with_capacity(assistant_events.len());

    for (idx, (timestamp, model, usage)) in assistant_events.iter().enumerate() {
        let input_tokens = usage.input_tokens.unwrap_or(0);
        let output_tokens = usage.output_tokens.unwrap_or(0);
        let cache_write_tokens = usage.cache_creation_input_tokens.unwrap_or(0);
        let cache_read_tokens = usage.cache_read_input_tokens.unwrap_or(0);

        let cost = pricing.calculate_turn_cost(
            model,
            input_tokens,
            output_tokens,
            cache_read_tokens,
            cache_write_tokens,
        );

        turns.push(NormalizedTurn {
            timestamp: *timestamp,
            model: model.clone(),
            input_tokens,
            output_tokens,
            cache_write_tokens,
            cache_read_tokens,
            cost_usd: cost,
            turn_index: idx,
        });
    }

    // -----------------------------------------------------------------------
    // 4. Build session metadata
    // -----------------------------------------------------------------------
    let session_id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();

    let project = extract_project_name(path);

    let start_time = turns.first().map(|t| t.timestamp).unwrap_or_else(Utc::now);
    let end_time = turns.last().map(|t| t.timestamp).unwrap_or(start_time);
    let total_cost: f64 = turns.iter().map(|t| t.cost_usd).sum();

    Ok(Some(NormalizedSession {
        id: session_id,
        provider: ProviderKind::ClaudeCode,
        project,
        turns,
        start_time,
        end_time,
        total_cost,
    }))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Derive a human-readable project name from the parent directory of a session
/// JSONL file.
///
/// Claude Code stores sessions under directories whose names are the project
/// path with slashes replaced by hyphens:
///   ~/.claude/projects/-Users-jj-code-myproject/abc123.jsonl
///
/// We want to extract "myproject" from that.
fn extract_project_name(session_path: &Path) -> Option<String> {
    let parent = session_path.parent()?;
    let dir_name = parent.file_name()?.to_str()?;

    // The directory name looks like "-Users-jj-code-myproject".
    // Strip the leading hyphen (if present) then split on hyphens and take
    // the last non-empty component.  This is a heuristic -- it works for
    // typical paths like /Users/jj/code/projectname.
    let stripped = dir_name.strip_prefix('-').unwrap_or(dir_name);

    // Edge case: the "projects" dir itself -- skip it
    if stripped.is_empty() || stripped == "projects" {
        return None;
    }

    // Split on hyphens and take the last non-empty segment.
    // For "-Users-jj-code-my-cool-project" this gives "project" which is
    // imperfect. A better approach: try to reconstruct the path and take
    // the final path component.
    //
    // Reconstruct: replace hyphens with slashes -> "/Users/jj/code/myproject"
    // Then take the last component.  This works as long as the *original*
    // directory name didn't contain hyphens.  For hyphenated project names
    // (e.g. "my-project") we'd get an incorrect split.  But since Claude
    // Code's encoding is lossy, this is the best we can do without the
    // original path.
    //
    // Strategy: replace the first occurrence pattern to reconstruct a path.
    // The encoding turns "/" -> "-", so "-Users-jj-code-foo" -> "/Users/jj/code/foo".
    let reconstructed = format!("/{}", stripped.replace('-', "/"));
    let as_path = Path::new(&reconstructed);
    let last = as_path
        .file_name()
        .and_then(|f| f.to_str())
        .map(|s| s.to_string());

    // If reconstruction yields an empty or trivial name, fall back to the
    // raw directory name.
    match last {
        Some(name) if !name.is_empty() => Some(name),
        _ => Some(dir_name.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_extract_project_name_typical() {
        let path = Path::new("/home/user/.claude/projects/-Users-jj-code-myproject/abc.jsonl");
        assert_eq!(extract_project_name(path), Some("myproject".to_string()));
    }

    #[test]
    fn test_extract_project_name_deep_path() {
        let path = Path::new("/home/user/.claude/projects/-Users-jj-work-org-repo/sess.jsonl");
        assert_eq!(extract_project_name(path), Some("repo".to_string()));
    }

    #[test]
    fn test_extract_project_name_no_leading_hyphen() {
        let path = Path::new("/home/user/.claude/projects/Users-jj-code-foo/sess.jsonl");
        assert_eq!(extract_project_name(path), Some("foo".to_string()));
    }

    #[test]
    fn test_raw_event_deserialize_minimal() {
        let json = r#"{"type":"user","uuid":"abc","timestamp":"2026-03-09T00:00:00Z"}"#;
        let event: RawEvent = serde_json::from_str(json).unwrap();
        assert_eq!(event.event_type, Some("user".to_string()));
        assert!(event.message.is_none());
    }

    #[test]
    fn test_raw_event_deserialize_assistant_with_usage() {
        let json = r#"{
            "type": "assistant",
            "uuid": "abc-123",
            "timestamp": "2026-03-09T00:12:31.455Z",
            "sessionId": "sess-1",
            "message": {
                "model": "claude-opus-4-6",
                "usage": {
                    "input_tokens": 1000,
                    "output_tokens": 500,
                    "cache_creation_input_tokens": 200,
                    "cache_read_input_tokens": 300
                },
                "stop_reason": null
            }
        }"#;
        let event: RawEvent = serde_json::from_str(json).unwrap();
        assert_eq!(event.event_type, Some("assistant".to_string()));
        let msg = event.message.unwrap();
        assert_eq!(msg.model, Some("claude-opus-4-6".to_string()));
        let usage = msg.usage.unwrap();
        assert_eq!(usage.input_tokens, Some(1000));
        assert_eq!(usage.output_tokens, Some(500));
        assert_eq!(usage.cache_creation_input_tokens, Some(200));
        assert_eq!(usage.cache_read_input_tokens, Some(300));
    }

    #[test]
    fn test_raw_event_deserialize_extra_fields_ignored() {
        // Ensure unknown fields don't cause deserialization failure
        let json = r#"{
            "type": "assistant",
            "uuid": "x",
            "timestamp": "2026-01-01T00:00:00Z",
            "parentUuid": "parent",
            "isSidechain": false,
            "userType": "external",
            "cwd": "/some/path",
            "version": "1.0",
            "gitBranch": "main",
            "message": {
                "model": "claude-opus-4-6",
                "usage": { "input_tokens": 10, "output_tokens": 5 },
                "role": "assistant"
            }
        }"#;
        let event: RawEvent = serde_json::from_str(json).unwrap();
        assert_eq!(event.event_type, Some("assistant".to_string()));
    }
}
