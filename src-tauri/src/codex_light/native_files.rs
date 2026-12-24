//! Read-only views of Codex's own files. Never takes a lock and never loads a whole rollout.
use serde_json::Value;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

const TAIL_CAP: u64 = 64 * 1024 * 1024;
const TAIL_CHUNK: u64 = 1024 * 1024;
const ERROR_LOCK_VIOLATION: i32 = 33;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BoundaryKind {
    Started,
    Completed,
    Aborted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Boundary {
    pub kind: BoundaryKind,
    pub turn_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Signature {
    pub length: u64,
    pub modified: SystemTime,
}

pub(super) fn signature(path: &Path) -> Option<Signature> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(Signature { length: metadata.len(), modified: metadata.modified().ok()? })
}

pub(super) fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".codex")))
}

/// Reading one byte reports a whole-file `LockFileEx` without ever acquiring it, so a
/// check can never block the writer it is looking at.
pub(super) fn writer_lock_held(home: &Path, thread: &str) -> bool {
    let mut file = match File::open(home.join("thread-writer-locks").join(format!("{thread}.lock"))) {
        Ok(file) => file,
        Err(error) => return error.kind() != std::io::ErrorKind::NotFound,
    };
    let mut byte = [0_u8; 1];
    match file.read(&mut byte) {
        Ok(_) => false,
        Err(error) => error.raw_os_error() == Some(ERROR_LOCK_VIOLATION) || error.kind() != std::io::ErrorKind::UnexpectedEof,
    }
}

/// The newest turn boundary, scanning backward with a hard byte cap.
pub(super) fn latest_boundary(path: &Path) -> Option<Boundary> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    scan_boundary(&mut file, length, 0)
}

fn scan_boundary(file: &mut File, length: u64, floor: u64) -> Option<Boundary> {
    let mut position = length;
    let mut consumed = 0_u64;
    let mut carry: Vec<u8> = Vec::new();
    while position > floor && consumed < TAIL_CAP {
        let length = TAIL_CHUNK.min(position - floor).min(TAIL_CAP - consumed);
        position -= length;
        file.seek(SeekFrom::Start(position)).ok()?;
        let mut chunk = vec![0_u8; length as usize];
        file.read_exact(&mut chunk).ok()?;
        #[cfg(test)] SCANNED_BYTES.with(|n| n.set(n.get() + length));
        consumed += length;
        chunk.extend_from_slice(&carry);
        let mut end = chunk.len();
        while let Some(newline) = chunk[..end].iter().rposition(|byte| *byte == b'\n') {
            if let Some(found) = parse_boundary(&chunk[newline + 1..end]) {
                return Some(found);
            }
            end = newline;
        }
        chunk.truncate(end);
        carry = chunk;
    }
    if position == 0 { parse_boundary(&carry) } else { None }
}

/// Display/follow optimization only. Explicit writer reconciliation keeps using
/// latest_boundary's fresh bounded scan. No timer, native load or persistent state.
#[derive(Default)]
pub(super) struct BoundaryCache(std::sync::Mutex<std::collections::HashMap<PathBuf, CachedBoundary>>);
#[derive(Clone)]
struct CachedBoundary {
    stamp: Signature,
    created: Option<SystemTime>,
    boundary: Option<Boundary>,
    anchor: Vec<u8>,
    complete: bool,
}
impl BoundaryCache {
    pub(super) fn latest(&self, path: &Path) -> Option<Boundary> {
        let mut file = File::open(path).ok()?;
        let meta = file.metadata().ok()?;
        let stamp = Signature { length: meta.len(), modified: meta.modified().ok()? };
        let created = meta.created().ok();
        let prior = self.0.lock().ok()?.get(path).cloned();
        if let Some(old) = prior.as_ref().filter(|old| old.stamp == stamp && old.created == created) {
            return old.boundary.clone();
        }
        let append = prior.as_ref().filter(|old| old.complete && created.is_some() && old.created == created
            && stamp.length > old.stamp.length && stamp.length - old.stamp.length <= TAIL_CHUNK);
        let append = append.filter(|old| {
            let start = old.stamp.length.saturating_sub(old.anchor.len() as u64);
            if file.seek(SeekFrom::Start(start)).is_err() { return false; }
            let mut anchor = vec![0; old.anchor.len()];
            file.read_exact(&mut anchor).is_ok() && anchor == old.anchor
        });
        let boundary = if let Some(old) = append {
            // One maximum boundary-line overlap handles split JSON records. The
            // first fragment at a nonzero floor is never parsed as a full record.
            scan_boundary(&mut file, stamp.length, old.stamp.length.saturating_sub(64 * 1024))
                .or_else(|| old.boundary.clone())
        } else { scan_boundary(&mut file, stamp.length, 0) };
        let anchor_len = stamp.length.min(4096) as usize;
        file.seek(SeekFrom::Start(stamp.length - anchor_len as u64)).ok()?;
        let mut anchor = vec![0; anchor_len]; file.read_exact(&mut anchor).ok()?;
        if signature(path) != Some(stamp) { return None; }
        let complete = anchor.last() == Some(&b'\n');
        let mut cache = self.0.lock().ok()?;
        if cache.len() >= 256 && !cache.contains_key(path) {
            if let Some(key) = cache.keys().next().cloned() { cache.remove(&key); }
        }
        cache.insert(path.to_owned(), CachedBoundary { stamp, created, boundary: boundary.clone(), anchor, complete });
        boundary
    }
}
#[cfg(test)]
thread_local! { static SCANNED_BYTES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }

fn parse_boundary(line: &[u8]) -> Option<Boundary> {
    // Cheap filter: most lines are large items that can never be a boundary.
    if line.len() > 64 * 1024 || !contains(line, b"\"event_msg\"") {
        return None;
    }
    let value: Value = serde_json::from_slice(line).ok()?;
    if value["type"] != "event_msg" {
        return None;
    }
    let kind = match value.pointer("/payload/type")?.as_str()? {
        "task_started" => BoundaryKind::Started,
        "task_complete" => BoundaryKind::Completed,
        "turn_aborted" => BoundaryKind::Aborted,
        _ => return None,
    };
    Some(Boundary { kind, turn_id: value.pointer("/payload/turn_id").and_then(Value::as_str).map(str::to_owned) })
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// Picks the highest-version Codex binary across Desktop WindowsApps package,
/// official CLI, LOCALAPPDATA/OpenAI/Codex/bin cache, npm, and PATH.
/// The owner's registered package is never copied or modified.
pub(super) fn desktop_codex_executable() -> Option<PathBuf> {
    router_core::codex::platform::newest_codex_executable()
}

/// The files a running Codex goes back to disk for: itself, and the helper it starts per turn.
pub(super) fn runtime_files(program: &std::ffi::OsStr) -> Vec<PathBuf> {
    let program = PathBuf::from(program);
    if !program.is_absolute() {
        return Vec::new();
    }
    let helper = program.with_file_name("codex-code-mode-host.exe");
    [program, helper].into_iter().filter(|file| file.is_file()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(lines: &[&str]) -> tempfile::NamedTempFile {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        for line in lines {
            std::io::Write::write_all(&mut file, format!("{line}\n").as_bytes()).unwrap();
        }
        file
    }

    #[test]
    fn newest_boundary_wins_and_text_cannot_forge_one() {
        let file = write(&[
            r#"{"type":"event_msg","payload":{"type":"task_complete","turn_id":"old"}}"#,
            r#"{"type":"event_msg","payload":{"type":"task_started","turn_id":"new"}}"#,
            r#"{"type":"response_item","payload":{"type":"message","text":"\"event_msg\" task_complete"}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count"}}"#,
        ]);
        assert_eq!(latest_boundary(file.path()), Some(Boundary { kind: BoundaryKind::Started, turn_id: Some("new".into()) }));
    }

    #[test]
    fn missing_or_boundaryless_files_report_nothing() {
        assert_eq!(latest_boundary(Path::new("definitely-missing.jsonl")), None);
        assert_eq!(latest_boundary(write(&[r#"{"type":"session_meta"}"#]).path()), None);
    }

    #[test]
    fn a_boundary_across_chunks_is_found() {
        let padding = format!(r#"{{"type":"response_item","payload":"{}"}}"#, "x".repeat(3 * 1024 * 1024));
        let file = write(&[r#"{"type":"event_msg","payload":{"type":"turn_aborted","turn_id":"t"}}"#, &padding]);
        assert_eq!(latest_boundary(file.path()).unwrap().kind, BoundaryKind::Aborted);
    }

    #[test]
    fn follow_cache_reads_only_appends_and_invalidates_partial_truncated_and_replaced_files() {
        use std::io::Write;
        let padding = format!(r#"{{"type":"response_item","payload":"{}"}}"#, "x".repeat(4 * 1024 * 1024));
        let mut file = write(&[r#"{"type":"event_msg","payload":{"type":"task_started","turn_id":"a"}}"#, &padding]);
        let cache = BoundaryCache::default();
        assert_eq!(cache.latest(file.path()), latest_boundary(file.path()));
        let before = SCANNED_BYTES.with(|n| n.get());
        for _ in 0..8 { assert_eq!(cache.latest(file.path()).unwrap().turn_id.as_deref(), Some("a")); }
        assert_eq!(SCANNED_BYTES.with(|n| n.get()), before, "unchanged follows must not rescan a long turn");
        writeln!(file, r#"{{"type":"response_item","payload":{{"type":"token_count"}}}}"#).unwrap(); file.flush().unwrap();
        assert_eq!(cache.latest(file.path()).unwrap().turn_id.as_deref(), Some("a"));
        assert!(SCANNED_BYTES.with(|n| n.get()) - before < 128 * 1024, "a small append must not reread the long turn");
        writeln!(file, r#"{{"type":"event_msg","payload":{{"type":"task_complete","turn_id":"a"}}}}"#).unwrap();file.flush().unwrap();
        assert_eq!(cache.latest(file.path()).unwrap().kind, BoundaryKind::Completed);
        write!(file, r#"{{"type":"event_msg","payload":{{"type":"task_started","turn_id":"b"}}"#).unwrap();file.flush().unwrap();
        assert_eq!(cache.latest(file.path()).unwrap().kind, BoundaryKind::Completed);
        writeln!(file, "}}").unwrap();file.flush().unwrap();
        assert_eq!(cache.latest(file.path()).unwrap().turn_id.as_deref(), Some("b"));
        file.as_file().set_len(0).unwrap();
        assert_eq!(cache.latest(file.path()), None);
        std::fs::write(file.path(), b"{\"type\":\"event_msg\",\"payload\":{\"type\":\"turn_aborted\",\"turn_id\":\"replacement\"}}\n").unwrap();
        assert_eq!(cache.latest(file.path()).unwrap().kind, BoundaryKind::Aborted);
    }

    #[test]
    fn an_absent_lock_file_is_free() {
        let home = tempfile::tempdir().unwrap();
        assert!(!writer_lock_held(home.path(), "missing"));
    }
}
