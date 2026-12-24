//! Read-only Antigravity subagent / orchestrator child conversation tree.
//! Reads `~/.gemini/antigravity-cli/conversation_summaries.db` in read-only mode
//! and bounded child transcripts without starting any ACP or model process.
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::{
    collections::{HashSet, VecDeque},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const MAX_NODES: usize = 64;
const MAX_DEPTH: usize = 8;
const MAX_TRANSCRIPT_BYTES: u64 = 256 * 1024;

fn cli_root() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join(".gemini/antigravity-cli"))
}

fn map_status(raw: &str) -> &'static str {
    match raw {
        "CASCADE_RUN_STATUS_RUNNING" => "RUNNING",
        "CASCADE_RUN_STATUS_IDLE" => "TURN_ENDED",
        _ => "UNKNOWN",
    }
}

fn parse_time_ms(raw: &str) -> i64 {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let normalized = if trimmed.contains(' ') && !trimmed.contains('T') {
        trimmed.replacen(' ', "T", 1)
    } else {
        trimmed.to_string()
    };
    time::OffsetDateTime::parse(&normalized, &time::format_description::well_known::Rfc3339)
        .ok()
        .map(|dt| (dt.unix_timestamp_nanos() / 1_000_000) as i64)
        .unwrap_or(0)
}

fn display_title(id: &str, title: &str, agent_name: &str, preview: &str) -> String {
    let clean = |s: &str, max: usize| -> String {
        s.chars()
            .filter(|c| !c.is_control())
            .take(max)
            .collect::<String>()
            .trim()
            .to_string()
    };
    let t = clean(title, 80);
    if !t.is_empty() {
        return t;
    }
    let a = clean(agent_name, 48);
    if !a.is_empty() {
        return a;
    }
    let p = clean(preview, 48);
    if !p.is_empty() {
        return p;
    }
    let short: String = id.chars().take(8).collect();
    format!("子对话 {short}")
}

fn tree_at(db_path: &Path, root_id: &str) -> Option<Value> {
    if root_id.is_empty() || !db_path.is_file() {
        return None;
    }
    let con = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let _ = con.busy_timeout(std::time::Duration::from_millis(200));

    let mut nodes = Vec::new();
    let mut visited = HashSet::new();
    visited.insert(root_id.to_string());
    let mut queue = VecDeque::new();
    queue.push_back((root_id.to_string(), 0usize));

    let mut running = 0usize;
    let mut unknown = 0usize;
    let mut limited = false;

    let mut stmt = con
        .prepare(
            "SELECT conversation_id, title, preview, status, agent_name, last_modified_time
             FROM conversation_summaries
             WHERE parent_conversation_id = ?1
             ORDER BY last_modified_time DESC
             LIMIT 65",
        )
        .ok()?;

    while let Some((parent, depth)) = queue.pop_front() {
        if depth >= MAX_DEPTH {
            continue;
        }
        let rows = stmt
            .query_map([&parent], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1).unwrap_or_default(),
                    row.get::<_, String>(2).unwrap_or_default(),
                    row.get::<_, String>(3).unwrap_or_default(),
                    row.get::<_, String>(4).unwrap_or_default(),
                    row.get::<_, String>(5).unwrap_or_default(),
                ))
            })
            .ok()?;

        for item in rows.flatten() {
            let (cid, title, preview, status, agent_name, modified) = item;
            if cid.is_empty() || cid.chars().any(char::is_control) || !visited.insert(cid.clone()) {
                continue;
            }
            if nodes.len() >= MAX_NODES {
                limited = true;
                break;
            }
            let state = map_status(&status);
            if state == "RUNNING" {
                running += 1;
            } else if state == "UNKNOWN" {
                unknown += 1;
            }
            let child_depth = depth + 1;
            nodes.push(json!({
                "sessionId": cid,
                "parentSessionId": parent,
                "title": display_title(&cid, &title, &agent_name, &preview),
                "depth": child_depth,
                "state": state,
                "updatedAt": parse_time_ms(&modified),
            }));
            queue.push_back((cid, child_depth));
        }
        if limited {
            break;
        }
    }

    if nodes.is_empty() {
        return None;
    }
    Some(json!({
        "nodes": nodes,
        "running": running,
        "attention": 0,
        "unknown": unknown,
        "limited": limited,
    }))
}

pub(super) fn tree(root_id: &str) -> Option<Value> {
    let db = cli_root()?.join("conversation_summaries.db");
    tree_at(&db, root_id)
}

fn read_transcript_messages(brain_dir: &Path, child_id: &str) -> Vec<Value> {
    let path = brain_dir
        .join(child_id)
        .join(".system_generated/logs/transcript.jsonl");
    let Ok(mut file) = File::open(&path) else {
        return Vec::new();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if len > MAX_TRANSCRIPT_BYTES {
        let _ = file.seek(SeekFrom::Start(len - MAX_TRANSCRIPT_BYTES));
    }
    let mut raw = Vec::new();
    if file.take(MAX_TRANSCRIPT_BYTES).read_to_end(&mut raw).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&raw);
    let mut messages = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let role = match v["role"].as_str().or_else(|| v["type"].as_str()) {
            Some("user" | "USER") => "user",
            Some("assistant" | "model" | "MODEL" | "ASSISTANT") => "assistant",
            _ => continue,
        };
        let body = v["text"]
            .as_str()
            .or_else(|| v["content"].as_str())
            .or_else(|| v.pointer("/message/text").and_then(Value::as_str))
            .unwrap_or("")
            .trim();
        if body.is_empty() {
            continue;
        }
        messages.push(json!({
            "id": format!("agy-child:{child_id}:{idx}"),
            "turnId": format!("agy-child-turn:{idx}"),
            "role": role,
            "text": body.chars().take(8000).collect::<String>(),
        }));
    }
    if messages.len() > 60 {
        messages.split_off(messages.len() - 60)
    } else {
        messages
    }
}

fn child_history_at(root: &Path, parent_id: &str, child_id: &str) -> Result<Value, String> {
    if child_id.is_empty()
        || child_id.len() > 128
        || !child_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err("ANTIGRAVITY_CHILD_ID_INVALID".into());
    }
    let db_path = root.join("conversation_summaries.db");
    let tree = tree_at(&db_path, parent_id).ok_or("ANTIGRAVITY_CHILD_NOT_FOUND")?;
    let node = tree["nodes"]
        .as_array()
        .and_then(|a| a.iter().find(|n| n["sessionId"] == child_id))
        .ok_or("ANTIGRAVITY_CHILD_NOT_FOUND")?;

    let mut messages = read_transcript_messages(&root.join("brain"), child_id);
    if messages.is_empty() {
        if let Ok(con) = Connection::open_with_flags(
            &db_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ) {
            let preview: Option<String> = con
                .query_row(
                    "SELECT preview FROM conversation_summaries WHERE conversation_id = ?1",
                    [child_id],
                    |r| r.get(0),
                )
                .ok();
            let fallback = preview
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| node["title"].as_str())
                .unwrap_or("");
            if !fallback.is_empty() {
                messages.push(json!({
                    "id": format!("agy-child-preview:{child_id}"),
                    "turnId": "agy-child-preview",
                    "role": "assistant",
                    "text": fallback,
                }));
            }
        }
    }
    Ok(json!({
        "messages": messages,
        "nextCursor": null,
    }))
}

pub(super) fn child_history(parent_id: &str, child_id: &str) -> Result<Value, String> {
    let root = cli_root().ok_or("ANTIGRAVITY_CHILD_NOT_FOUND")?;
    child_history_at(&root, parent_id, child_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_db(dir: &Path) -> PathBuf {
        let db = dir.join("conversation_summaries.db");
        let con = Connection::open(&db).unwrap();
        con.execute_batch(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                title TEXT NOT NULL DEFAULT '',
                preview TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT '',
                agent_name TEXT NOT NULL DEFAULT '',
                parent_conversation_id TEXT NOT NULL DEFAULT '',
                last_modified_time TEXT NOT NULL DEFAULT ''
            );
            INSERT INTO conversation_summaries VALUES
                ('root-1','Main Task','','CASCADE_RUN_STATUS_IDLE','','','2026-12-08T10:00:00Z'),
                ('child-1','Planner Step','Plan details','CASCADE_RUN_STATUS_RUNNING','planner','root-1','2026-12-08T10:01:00Z'),
                ('child-2','','Run build and verify','CASCADE_RUN_STATUS_IDLE','','root-1','2026-12-08T10:02:00Z'),
                ('grand-1','Nested Check','','CASCADE_RUN_STATUS_IDLE','','child-1','2026-12-08T10:03:00Z'),
                ('other-1','Unrelated','','CASCADE_RUN_STATUS_IDLE','','other-root','2026-12-08T10:04:00Z');",
        )
        .unwrap();
        db
    }

    #[test]
    fn builds_nested_tree_and_enforces_parent_scope_for_child_history() {
        let dir = tempfile::tempdir().unwrap();
        let db = fixture_db(dir.path());
        let t = tree_at(&db, "root-1").unwrap();
        assert_eq!(t["running"], 1);
        assert_eq!(t["nodes"].as_array().unwrap().len(), 3);
        assert_eq!(t["nodes"][0]["depth"], 1);
        assert!(t["nodes"].as_array().unwrap().iter().any(|n| n["sessionId"] == "grand-1" && n["depth"] == 2));
        assert!(tree_at(&db, "no-children").is_none());

        // Unrelated child is rejected fail-closed.
        assert!(child_history_at(dir.path(), "root-1", "other-1").is_err());
        assert!(child_history_at(dir.path(), "root-1", "../escape").is_err());

        // Descendant falls back to preview when transcript is absent, and reads transcript when present.
        let preview_hist = child_history_at(dir.path(), "root-1", "child-2").unwrap();
        assert_eq!(preview_hist["messages"][0]["text"], "Run build and verify");

        let log_dir = dir.path().join("brain/child-1/.system_generated/logs");
        std::fs::create_dir_all(&log_dir).unwrap();
        std::fs::write(
            log_dir.join("transcript.jsonl"),
            "{\"role\":\"user\",\"text\":\"Inspect layout\"}\n{\"role\":\"assistant\",\"text\":\"Found 2 issues\"}\n",
        )
        .unwrap();
        let hist = child_history_at(dir.path(), "root-1", "child-1").unwrap();
        assert_eq!(hist["messages"].as_array().unwrap().len(), 2);
        assert_eq!(hist["messages"][1]["text"], "Found 2 issues");
    }
}
