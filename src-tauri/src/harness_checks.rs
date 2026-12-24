//! Measurements behind the ready-made working rules, so an agent does not have to count by itself:
//! how often a conversation was compacted, and whether a team folder is in order. Read-only: names,
//! counts and verdicts leave this file, never the text of a conversation or a note.
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::SystemTime,
};

const MB: u64 = 1_000_000;
/// (compactions, megabytes). A size of 0 means that size says nothing for that app.
fn limits(provider: &str) -> (u64, u64) {
    match provider {
        "CODEX" => (20, 500),
        "ANTIGRAVITY" => (5, 150),
        _ => (20, 0),
    }
}
fn split(thread: &str) -> (&'static str, &str) {
    match thread.split_once(':') {
        None => ("CODEX", thread),
        Some(("claude_code", id)) => ("CLAUDE_CODE", id),
        Some(("antigravity", id)) => ("ANTIGRAVITY", id),
        Some((_, id)) => ("OTHER", id),
    }
}
/// Entries of a folder that are not links, so a check never leaves the folder it was given.
fn entries(dir: &Path) -> Vec<(PathBuf, bool)> {
    let Ok(read) = fs::read_dir(dir) else { return vec![] };
    let mut found: Vec<_> = read
        .flatten()
        .filter_map(|e| e.file_type().ok().filter(|t| t.is_dir() || t.is_file()).map(|t| (e.path(), t.is_dir())))
        .collect();
    found.sort();
    found
}
fn walk(dir: &Path, depth: usize, keep: &dyn Fn(&str) -> bool, out: &mut Vec<PathBuf>) {
    for (path, folder) in entries(dir) {
        if folder {
            if depth > 0 { walk(&path, depth - 1, keep, out); }
        } else if path.file_name().and_then(|n| n.to_str()).is_some_and(keep) {
            out.push(path);
        }
    }
}
fn home_or(variable: &str, fallback: PathBuf) -> PathBuf {
    std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or(fallback)
}
pub(crate) fn session_file(home: &Path, provider: &str, id: &str) -> Option<PathBuf> {
    // Only a native id may become part of a path.
    if id.len() != 36 || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') { return None; }
    let mut found = vec![];
    match provider {
        "CODEX" => {
            let root = home_or("CODEX_HOME", home.join(".codex"));
            let end = format!("{id}.jsonl");
            let keep = |name: &str| name.starts_with("rollout-") && name.ends_with(&end);
            walk(&root.join("sessions"), 3, &keep, &mut found);
            if found.is_empty() { walk(&root.join("archived_sessions"), 3, &keep, &mut found); }
        }
        "CLAUDE_CODE" => {
            let name = format!("{id}.jsonl");
            let root = home_or("CLAUDE_CONFIG_DIR", home.join(".claude")).join("projects");
            found.extend(entries(&root).into_iter().filter(|e| e.1).map(|e| e.0.join(&name)).filter(|p| p.is_file()));
        }
        "ANTIGRAVITY" => found.extend(Some(home.join(format!(".gemini/antigravity-cli/conversations/{id}.db"))).filter(|p| p.is_file())),
        _ => {}
    }
    found.into_iter().max_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
}
fn has(line: &[u8], needle: &[u8]) -> bool {
    // The marker sits in the first fields of a record; a quoted copy further in never counts.
    line[..line.len().min(4096)].windows(needle.len()).any(|w| w == needle)
}
fn count_lines(path: &Path, needle: &[u8], real: impl Fn(&Value) -> bool) -> Option<u64> {
    let mut reader = BufReader::with_capacity(1 << 20, fs::File::open(path).ok()?);
    let (mut line, mut count) = (Vec::new(), 0);
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line).ok()? == 0 { return Some(count); }
        if has(&line, needle) && serde_json::from_slice::<Value>(&line).is_ok_and(|v| real(&v)) { count += 1; }
    }
}
fn compactions(provider: &str, path: &Path) -> Option<u64> {
    match provider {
        "CODEX" => count_lines(path, br#""type":"compacted""#, |v| v["type"] == "compacted"),
        "CLAUDE_CODE" => count_lines(path, br#""subtype":"compact_boundary""#, |v| v["type"] == "system" && v["subtype"] == "compact_boundary"),
        "ANTIGRAVITY" => {
            let db = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
            db.busy_timeout(std::time::Duration::from_secs(2)).ok()?;
            // Step type 23 is the summary Antigravity writes when it compacts.
            db.query_row("select count(*) from steps where step_type=23", [], |r| r.get::<_, i64>(0)).ok().map(|n| n.max(0) as u64)
        }
        _ => None,
    }
}
/// `max` replaces the usual number of compactions when the owner chose another one.
pub(crate) fn conversation(home: &Path, thread: &str, max: Option<u64>) -> Value {
    let (provider, id) = split(thread);
    let (usual, size_limit) = limits(provider);
    let limit = max.filter(|n| *n > 0).unwrap_or(usual);
    let path = session_file(home, provider, id);
    let size = path.as_ref().and_then(|p| fs::metadata(p).ok()).map(|m| m.len() / MB);
    let count = path.as_ref().and_then(|p| compactions(provider, p));
    let mut reasons = vec![];
    if count.is_some_and(|n| n >= limit) { reasons.push("COMPACTIONS"); }
    if size_limit > 0 && size.is_some_and(|n| n >= size_limit) { reasons.push("SIZE"); }
    let verdict = if !reasons.is_empty() { "HANDOFF" } else if count.is_none() { "UNKNOWN" } else { "OK" };
    json!({"threadId":thread,"verdict":verdict,"reasons":reasons,"compactions":count,"sizeMb":size,
        "limits":{"compactions":limit,"sizeMb":if size_limit>0{json!(size_limit)}else{Value::Null}}})
}
/// Checks one conversation, or the manager and every member of an area. `zones` is the usual area list.
pub(crate) fn handoff(home: &Path, zones: &Value, thread: Option<&str>, zone_id: Option<&str>, max: Option<u64>) -> Result<Value, String> {
    let all = zones["zones"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let place = |id: &str| all.iter().find_map(|z| {
        let role = if z["managerId"] == id { "MANAGER" } else if z["members"].as_array().is_some_and(|m| m.iter().any(|m| m["threadId"] == id)) { "MEMBER" } else { return None };
        Some(json!({"role":role,"zoneId":z["id"],"revision":z["revision"],"managerId":z["managerId"]}))
    });
    let ids: Vec<String> = match (thread, zone_id) {
        (Some(id), None) => vec![id.into()],
        (None, Some(zone)) => {
            let zone = all.iter().find(|z| z["id"] == zone).ok_or("MANAGEMENT_ZONE_NOT_FOUND")?;
            zone["managerId"].as_str().into_iter().chain(zone["members"].as_array().into_iter().flatten().filter_map(|m| m["threadId"].as_str())).map(str::to_owned).collect()
        }
        _ => return Err("HANDOFF_CHECK_ONE_TARGET_REQUIRED".into()),
    };
    let rows: Vec<Value> = ids.iter().map(|id| {
        let mut row = conversation(home, id, max);
        row["area"] = place(id).unwrap_or(Value::Null);
        row
    }).collect();
    Ok(json!({"readOnly":true,"conversations":rows,"handoff":rows.iter().filter(|r|r["verdict"]=="HANDOFF").map(|r|r["threadId"].clone()).collect::<Vec<_>>(),
        "unknown":"Keep the count yourself in CURRENT.md when the verdict is UNKNOWN."}))
}

const NOTE_LIMIT: usize = 2000;
const TIDY_AT: usize = 10;
const SAME: f64 = 0.35;
fn text(path: &Path) -> Option<String> {
    if fs::metadata(path).ok()?.len() > MB { return None; }
    fs::read(path).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// Sections that have both a heading and something under it.
fn sections(body: &str) -> usize {
    let (mut count, mut open) = (0, false);
    for line in body.lines() {
        if line.starts_with("## ") { open = true; } else if open && !line.trim().is_empty() && !line.starts_with('#') { count += 1; open = false; }
    }
    count
}
fn secret(body: &str) -> bool {
    if body.contains("-----BEGIN ") && body.contains("PRIVATE KEY-----") { return true; }
    body.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).any(|word| {
        [("sk-", 24), ("ghp_", 36), ("gho_", 36), ("github_pat_", 40), ("xoxb-", 30), ("AKIA", 20), ("AIza", 35)]
            .iter().any(|(start, length)| word.starts_with(start) && word.len() >= *length && word.bytes().any(|b| b.is_ascii_digit()))
    })
}
/// Words, and pairs of neighbouring characters where a language does not separate words. Headings are the same in every note.
fn terms(body: &str) -> HashMap<String, f64> {
    let mut out: HashMap<String, f64> = HashMap::new();
    for line in body.lines().filter(|l| !l.starts_with("## ")) {
        for word in line.split(|c: char| !c.is_alphanumeric()) {
            if word.is_ascii() { if word.len() > 2 { *out.entry(word.to_lowercase()).or_default() += 1.0; } }
            else { let chars: Vec<char> = word.chars().collect(); for pair in chars.windows(2) { *out.entry(pair.iter().collect()).or_default() += 1.0; } }
        }
    }
    out
}
fn alike(notes: &[(String, String)]) -> Vec<Value> {
    let mut all: Vec<_> = notes.iter().map(|n| terms(&n.1)).collect();
    let mut seen: HashMap<String, f64> = HashMap::new();
    for note in &all { for word in note.keys() { *seen.entry(word.clone()).or_default() += 1.0; } }
    let total = all.len() as f64;
    for note in &mut all {
        for (word, n) in note.iter_mut() { *n = (1.0 + n.ln()) * (1.0 + total / seen[word]).ln(); }
        let length = note.values().map(|x| x * x).sum::<f64>().sqrt();
        if length > 0.0 { note.values_mut().for_each(|x| *x /= length); }
    }
    let mut out = vec![];
    for a in 0..all.len() { for b in a + 1..all.len() {
        let (small, large) = if all[a].len() < all[b].len() { (&all[a], &all[b]) } else { (&all[b], &all[a]) };
        let score: f64 = small.iter().filter_map(|(w, x)| large.get(w).map(|y| x * y)).sum();
        if score >= SAME { out.push((score, json!([notes[a].0, notes[b].0]))); }
    } }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().map(|x| x.1).collect()
}
fn newest(paths: &[PathBuf]) -> Option<SystemTime> { paths.iter().filter_map(|p| fs::metadata(p).ok()?.modified().ok()).max() }
/// Looks at a team folder (`roles`, `knowledge`), or at a knowledge base kept somewhere else.
pub(crate) fn team_folder(folder: &str) -> Result<Value, String> {
    let root = PathBuf::from(folder);
    if !root.is_absolute() || !root.is_dir() { return Err("TEAM_FOLDER_NOT_FOUND".into()); }
    let base = if root.join("INDEX.md").is_file() && !root.join("knowledge").is_dir() { root.clone() } else { root.join("knowledge") };
    let name = |p: &Path| p.strip_prefix(&root).unwrap_or(p).to_string_lossy().replace('\\', "/");
    let mut problems: Vec<Value> = vec![];
    let mut add = |code: &str, files: Vec<Value>| if !files.is_empty() { problems.push(json!({"code":code,"count":files.len(),"files":files.into_iter().take(20).collect::<Vec<_>>()})) };
    let markdown = |n: &str| n.to_ascii_lowercase().ends_with(".md");

    let roles: Vec<PathBuf> = entries(&root.join("roles")).into_iter().filter(|e| e.1).map(|e| e.0).collect();
    let (mut absent, mut long, mut behind, mut leaked) = (vec![], vec![], vec![], vec![]);
    for role in &roles {
        let (now, mut log) = (role.join("CURRENT.md"), vec![]);
        walk(&role.join("log"), 0, &markdown, &mut log);
        match text(&now) {
            None => absent.push(json!(name(&now))),
            Some(body) => {
                if body.chars().count() > 6000 { long.push(json!(name(&now))); }
                // Two minutes: the state is written first and the entry in the log right after it.
                if let (Some(state), Some(entry)) = (newest(&[now.clone()]), newest(&log)) {
                    if entry.duration_since(state).is_ok_and(|d| d.as_secs() > 120) { behind.push(json!(name(&now))); }
                }
                if secret(&body) { leaked.push(json!(name(&now))); }
            }
        }
        leaked.extend(log.iter().filter(|p| text(p).is_some_and(|b| secret(&b))).map(|p| json!(name(p))));
    }

    let mut notes: Vec<(String, String)> = vec![];
    let (mut inbox, mut short, mut unlisted, mut dead) = (0, vec![], vec![], vec![]);
    if base.is_dir() {
        let index = text(&base.join("INDEX.md"));
        let mut files = vec![];
        for part in ["notes", "inbox", "projects"] { walk(&base.join(part), 4, &markdown, &mut files); }
        files.truncate(NOTE_LIMIT);
        let known: HashSet<String> = files.iter().filter_map(|p| p.file_name()?.to_str().map(str::to_owned)).collect();
        for path in &files {
            let Some(body) = text(path) else { continue };
            let label = name(path);
            if path.starts_with(base.join("inbox")) { inbox += 1; }
            if sections(&body) < 5 || !body.lines().any(|l| l.starts_with("# ")) { short.push(json!(label)); }
            if secret(&body) { leaked.push(json!(label)); }
            let file = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if path.starts_with(base.join("notes")) && index.as_ref().is_some_and(|i| !i.contains(file)) { unlisted.push(json!(label)); }
            notes.push((label, body));
        }
        match &index {
            None => add("INDEX_MISSING", vec![json!(name(&base.join("INDEX.md")))]),
            Some(index) => {
                let mut told = HashSet::new();
                for word in index.split(|c: char| c.is_whitespace() || "[]()<>|`\"'，。：；、（）《》「」".contains(c)).filter(|w| w.ends_with(".md") && !w.contains("://")) {
                    let file = word.rsplit(['/', '\\']).next().unwrap_or(word);
                    if file != "INDEX.md" && !known.contains(file) && told.insert(word) { dead.push(json!(word)); }
                }
            }
        }
    }
    let count = notes.len();
    let same = alike(&notes);
    add("POSSIBLE_SECRET", leaked);
    add("ROLE_STATE_MISSING", absent);
    add("ROLE_STATE_BEHIND_LOG", behind);
    add("ROLE_STATE_TOO_LONG", long);
    add("INDEX_POINTS_NOWHERE", dead);
    add("NOTE_NOT_IN_INDEX", unlisted);
    add("NOTE_INCOMPLETE", short);
    add("NOTES_LOOK_ALIKE", same);
    if inbox >= TIDY_AT { add("INBOX_NEEDS_TIDYING", vec![json!(name(&base.join("inbox")))]); }
    Ok(json!({"readOnly":true,"verdict":if problems.is_empty(){"OK"}else{"NEEDS_WORK"},"roles":roles.len(),"knowledgeBase":base.is_dir(),"notes":count,"inbox":inbox,"problems":problems}))
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "10000000-0000-4000-8000-000000000001";
    fn put(root: &Path, path: &str, body: &str) { let p = root.join(path); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, body).unwrap(); }
    fn note(title: &str, body: &str) -> String { format!("# {title}\n\n## a\n{body}\n\n## b\nx\n\n## c\ny\n\n## d\nz\n\n## e\nw\n") }
    fn codes(v: &Value) -> Vec<&str> { v["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect() }

    #[test]
    fn counts_only_real_compactions_and_says_when_it_cannot_know() {
        let home = tempfile::tempdir().unwrap();
        let real = "{\"parentUuid\":null,\"type\":\"system\",\"subtype\":\"compact_boundary\"}\n";
        // A tool result that quotes the marker is not a compaction, whether escaped or as data.
        let quoted = "{\"type\":\"user\",\"text\":\"{\\\"subtype\\\":\\\"compact_boundary\\\"}\"}\n{\"type\":\"user\",\"result\":{\"subtype\":\"compact_boundary\"}}\n";
        put(home.path(), &format!(".claude/projects/p/{ID}.jsonl"), &format!("{}{quoted}", real.repeat(3)));
        let thread = format!("claude_code:{ID}");
        let seen = conversation(home.path(), &thread, None);
        assert_eq!((seen["compactions"].as_u64(), seen["verdict"].as_str()), (Some(3), Some("OK")));
        assert_eq!(conversation(home.path(), &thread, Some(3))["verdict"], "HANDOFF");
        put(home.path(), &format!(".codex/sessions/2026/01/02/rollout-2026-01-02T00-00-00-{ID}.jsonl"), &"{\"timestamp\":\"t\",\"type\":\"compacted\",\"payload\":{}}\n".repeat(20));
        assert_eq!(conversation(home.path(), ID, None)["reasons"], json!(["COMPACTIONS"]));
        for other in ["opencode:abc", "claude_code:../../secret", "claude_code:20000000-0000-4000-8000-000000000002"] { assert_eq!(conversation(home.path(), other, None)["verdict"], "UNKNOWN"); }
    }
    #[test]
    fn reads_antigravity_summaries_from_its_own_database() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".gemini/antigravity-cli/conversations"); fs::create_dir_all(&dir).unwrap();
        let db = rusqlite::Connection::open(dir.join(format!("{ID}.db"))).unwrap();
        db.execute_batch("create table steps(step_type integer); insert into steps values(23),(23),(23),(23),(23),(1);").unwrap();
        let seen = conversation(home.path(), &format!("antigravity:{ID}"), None);
        assert_eq!((seen["compactions"].as_u64(), seen["verdict"].as_str()), (Some(5), Some("HANDOFF")));
    }
    #[test]
    fn a_whole_area_is_checked_with_each_place_in_it() {
        let home = tempfile::tempdir().unwrap();
        put(home.path(), &format!(".codex/sessions/2026/01/02/rollout-x-{ID}.jsonl"), "{}\n");
        let zones = json!({"zones":[{"id":"z","revision":4,"managerId":"claude_code:m","members":[{"threadId":ID}]}]});
        let seen = handoff(home.path(), &zones, None, Some("z"), None).unwrap();
        assert_eq!(seen["conversations"].as_array().unwrap().len(), 2);
        assert_eq!(seen["conversations"][1]["area"], json!({"role":"MEMBER","zoneId":"z","revision":4,"managerId":"claude_code:m"}));
        assert_eq!(seen["conversations"][1]["verdict"], "OK");
        assert!(handoff(home.path(), &zones, None, Some("other"), None).is_err());
        assert!(handoff(home.path(), &zones, None, None, None).is_err());
    }
    #[test]
    fn a_tidy_team_folder_passes_and_each_fault_is_named() {
        let root = tempfile::tempdir().unwrap(); let r = root.path();
        put(r, "roles/writer/CURRENT.md", "管文章");
        put(r, "knowledge/INDEX.md", "- 标题太长时看 [short](notes/2026-01-01-short.md)\n");
        put(r, "knowledge/notes/2026-01-01-short.md", &note("标题写短", "手机上标题超过两行就没人点开"));
        put(r, "knowledge/inbox/2026-01-02-color.md", &note("配色先看对比度", "浅灰文字放在白底上读不清，要先量对比度"));
        let check = || team_folder(r.to_str().unwrap()).unwrap();
        assert_eq!(check()["verdict"], "OK", "{}", check());
        put(r, "knowledge/inbox/2026-01-03-again.md", &note("标题要写短", "手机上标题超过两行就没人点开"));
        put(r, "knowledge/notes/2026-01-04-half.md", "# 只有标题\n\n## 发生了什么\n");
        put(r, "knowledge/INDEX.md", "short: notes/2026-01-01-short.md, 旧的：`notes/gone.md`");
        put(r, "knowledge/projects/p/2026-01-05-key.md", &note("x", &format!("token sk-{}", "a1".repeat(14))));
        fs::create_dir_all(r.join("roles/editor")).unwrap();
        let seen = check();
        assert_eq!(codes(&seen), ["POSSIBLE_SECRET", "ROLE_STATE_MISSING", "INDEX_POINTS_NOWHERE", "NOTE_NOT_IN_INDEX", "NOTE_INCOMPLETE", "NOTES_LOOK_ALIKE"], "{seen}");
        assert_eq!(seen["problems"][5]["files"], json!([["knowledge/notes/2026-01-01-short.md", "knowledge/inbox/2026-01-03-again.md"]]));
        assert!(!seen.to_string().contains("sk-a1"), "a secret is located, never repeated");
        // The base may live somewhere else, on its own.
        assert_eq!(team_folder(r.join("knowledge").to_str().unwrap()).unwrap()["knowledgeBase"], true);
        assert!(team_folder("relative").is_err());
    }
}
