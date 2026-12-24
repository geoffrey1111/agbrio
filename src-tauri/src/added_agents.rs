//! AI apps the owner adds with a name and a start command, when Starling does not list them yet.
//! Desktop only: a phone or an MCP client can give them work, never add one or change its command.
use crate::host_application::RouterCore;
use router_core::acp::{self, AcpAgent};
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}, sync::Mutex};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Saved { name: String, command: String, #[serde(default)] removed: bool }
static ROWS: Mutex<Vec<Saved>> = Mutex::new(Vec::new());

fn file() -> Result<PathBuf, String> {
    router_core::platform::local_data_base().map(|base| base.join("AIWorkRouter").join("data").join("added-agents.json"))
}
fn read(path: &Path) -> Vec<Saved> {
    fs::read(path).ok().filter(|bytes| bytes.len() <= 256 * 1024).and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}
fn write(path: &Path, rows: &[Saved]) -> Result<(), String> {
    let failed = |_| "ADDED_AGENT_NOT_SAVED".to_string();
    if let Some(folder) = path.parent() { fs::create_dir_all(folder).map_err(failed)?; }
    let next = path.with_extension("json.tmp");
    fs::write(&next, serde_json::to_vec_pretty(rows).map_err(|_| "ADDED_AGENT_NOT_SAVED")?).map_err(failed)?;
    fs::rename(&next, path).map_err(failed)
}
/// Program and arguments. Quotes keep a path with spaces together; no shell ever reads the line.
fn parts(command: &str) -> Result<(String, Vec<String>), String> {
    let invalid = || "ADDED_AGENT_COMMAND_INVALID".to_string();
    if command.len() > 1000 || command.chars().any(char::is_control) { return Err(invalid()); }
    let (mut words, mut word, mut quoted) = (Vec::new(), None::<String>, false);
    for letter in command.chars() {
        match letter {
            '"' => { quoted = !quoted; word.get_or_insert_default(); }
            ' ' if !quoted => words.extend(word.take()),
            _ => word.get_or_insert_default().push(letter),
        }
    }
    words.extend(word);
    if quoted || words.is_empty() || words.len() > 32 { return Err(invalid()); }
    let program = words.remove(0);
    let bare = program.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if program.is_empty() || !(bare || Path::new(&program).is_absolute()) { return Err(invalid()); }
    Ok((program, words))
}
fn register(row: &Saved) -> Option<&'static AcpAgent> {
    if row.removed { return acp::add(&row.name, "", &[]); }
    let (program, args) = parts(&row.command).ok()?;
    acp::add(&row.name, &program, &args)
}
/// Before anything reads a conversation, so its app is already known.
pub(crate) fn load() {
    let Ok(path) = file() else { return };
    let rows = read(&path);
    for row in &rows { let _ = register(row); }
    if let Ok(mut held) = ROWS.lock() { *held = rows; }
}
pub(crate) fn in_use() -> Vec<(&'static AcpAgent, String)> {
    let Ok(rows) = ROWS.lock() else { return Vec::new() };
    rows.iter().filter(|row| !row.removed).filter_map(|row| Some((register(row)?, row.command.clone()))).collect()
}
fn taken(rows: &[Saved], name: &str) -> bool {
    acp::AGENTS.iter().any(|agent| agent.label.eq_ignore_ascii_case(name)) || ["Codex", "Claude Code", "Pi"].iter().any(|label| label.eq_ignore_ascii_case(name))
        || rows.iter().any(|row| !row.removed && row.name.eq_ignore_ascii_case(name))
}
fn save(path: &Path, name: &str, command: &str, speaks: impl Fn(std::process::Command) -> Result<(), String>) -> Result<&'static AcpAgent, String> {
    let (name, command) = (name.trim(), command.trim());
    acp::added_id(name).ok_or("ADDED_AGENT_NAME_INVALID")?;
    let (program, args) = parts(command)?;
    if taken(&*ROWS.lock().map_err(|_| "AGENT_SETUP_UNAVAILABLE")?, name) { return Err("ADDED_AGENT_NAME_TAKEN".into()); }
    let mut start = crate::agent_setup::program(&program)?;
    start.args(&args);
    speaks(start)?;
    let mut rows = ROWS.lock().map_err(|_| "AGENT_SETUP_UNAVAILABLE")?;
    if taken(&rows, name) { return Err("ADDED_AGENT_NAME_TAKEN".into()); }
    let mut next = rows.clone();
    let full = next.len() >= acp::MAX_ADDED;
    match next.iter_mut().find(|row| row.name.eq_ignore_ascii_case(name)) {
        // The same app coming back finds its earlier conversations again.
        Some(row) => { row.command = command.into(); row.removed = false; }
        None if full => return Err("ADDED_AGENT_LIMIT".into()),
        None => next.push(Saved { name: name.into(), command: command.into(), removed: false }),
    }
    write(path, &next)?;
    *rows = next;
    acp::add(name, &program, &args).ok_or_else(|| "ADDED_AGENT_LIMIT".into())
}
fn remove(path: &Path, id: &str) -> Result<&'static AcpAgent, String> {
    let mut rows = ROWS.lock().map_err(|_| "AGENT_SETUP_UNAVAILABLE")?;
    let mut next = rows.clone();
    let row = next.iter_mut().find(|row| acp::added_id(&row.name).as_deref() == Some(id)).ok_or("AGENT_SETUP_UNKNOWN")?;
    row.removed = true;
    let name = row.name.clone();
    write(path, &next)?;
    *rows = next;
    acp::add(&name, "", &[]).ok_or_else(|| "AGENT_SETUP_UNKNOWN".into())
}
/// Saved only after the program has started and answered in the protocol.
#[tauri::command]
pub(crate) async fn added_agent_save(name: String, command: String, state: tauri::State<'_, RouterCore>) -> Result<&'static str, String> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let agent = save(&file()?, &name, &command, crate::antigravity::speaks_acp)?;
        crate::antigravity::let_go(&core, agent);
        Ok(agent.id)
    }).await.map_err(|_| "AGENT_SETUP_UNAVAILABLE".to_string())?
}
/// Takes it off the list. The app itself and its conversations stay.
#[tauri::command]
pub(crate) async fn added_agent_remove(id: String, state: tauri::State<'_, RouterCore>) -> Result<(), String> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let agent = remove(&file()?, &id)?;
        crate::antigravity::let_go(&core, agent);
        Ok(())
    }).await.map_err(|_| "AGENT_SETUP_UNAVAILABLE".to_string())?
}

/// The list is one per process: tests that add to it, or compare it with the table, take turns.
#[cfg(test)]
pub(crate) fn test_turn() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock().unwrap_or_else(|held| held.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_command_is_split_without_a_shell() {
        let split = |line: &str| parts(line).map(|(program, args)| (program, args.join("|")));
        assert_eq!(split("my-agent  acp --stdio").unwrap(), ("my-agent".into(), "acp|--stdio".into()));
        let path = if cfg!(windows) { r"C:\Program Files\Mine\a.exe" } else { "/opt/my apps/a" };
        assert_eq!(split(&format!("\"{path}\" --name \"two words\" & del")).unwrap(), (path.into(), "--name|two words|&|del".into()));
        for line in ["", "  ", "\"open", "..\\a.exe acp", "a;b", "a&b", "a\nb"] { assert!(parts(line).is_err(), "{line}"); }
    }
    #[test]
    fn an_app_is_kept_only_after_it_answers_and_removing_it_keeps_its_conversations() {
        let _turn = test_turn();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("data/added-agents.json");
        let node = "node -e 0";
        let yes = |_: std::process::Command| Ok(());
        assert_eq!(save(&path, "Test Added", node, |_| Err("ADDED_AGENT_NOT_ACP".into())).err().unwrap(), "ADDED_AGENT_NOT_ACP");
        assert!(!path.exists() && acp::by_id("ADDED_Test_Added").is_none());
        for (name, command, code) in [("我的", node, "ADDED_AGENT_NAME_INVALID"), ("opencode", node, "ADDED_AGENT_NAME_TAKEN"), ("codex", node, "ADDED_AGENT_NAME_TAKEN"), ("Test Added", "starling-no-such-program acp", "AGENT_NOT_INSTALLED")] {
            assert_eq!(save(&path, name, command, yes).err().unwrap(), code);
        }
        let agent = save(&path, " Test Added ", node, yes).unwrap();
        assert_eq!((agent.id, agent.args), ("ADDED_Test_Added", &["-e", "0"][..]));
        assert!(crate::antigravity::available(agent).is_ok());
        assert_eq!(save(&path, "test added", node, yes).err().unwrap(), "ADDED_AGENT_NAME_TAKEN");
        assert!(in_use().iter().any(|(row, command)| row.id == agent.id && command == node));
        let gone = remove(&path, agent.id).unwrap();
        assert!(crate::antigravity::available(gone).is_err() && acp::is_thread("added_Test_Added:ses_1"));
        assert!(!in_use().iter().any(|(row, _)| row.id == agent.id));
        assert!(read(&path)[0].removed);
        // Coming back under the same name, written differently, it is the same app.
        assert_eq!(save(&path, "test added", node, yes).unwrap().id, "ADDED_Test_Added");
        assert!(!read(&path)[0].removed);
        remove(&path, "ADDED_Test_Added").unwrap();
    }
}
