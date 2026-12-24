//! Desktop leaf of ClaudeCodeAdapter: native display metadata and administrative
//! plugin commands only. Never launches, resumes, prompts or interrupts a session.
use router_core::claude_code::Session;
use serde::{de::{self, MapAccess, Visitor}, Deserializer};
use std::{collections::HashMap, fs, io::{BufReader, Read, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{Mutex, OnceLock}, time::{Duration, Instant}};

pub(crate) fn data_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(windows)]{
    if let Some(roaming) = std::env::var_os("APPDATA") { roots.push(PathBuf::from(roaming).join("Claude")); }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude"));
    }
    }
    #[cfg(target_os="macos")]
    if let Ok(home)=router_core::platform::user_home(){roots.push(home.join("Library/Application Support/Claude"));}
    roots.into_iter().filter_map(|p| fs::canonicalize(p).ok()).fold(Vec::new(), |mut result, p| {
        if !result.contains(&p) { result.push(p); } result
    })
}

// Desktop 3.6556.2 also stores its bundled engine outside the legacy Store
// roaming-data root. Engine discovery must not widen transcript discovery.
fn engine_roots_at(mut roots: Vec<PathBuf>, local: Option<&Path>) -> Vec<PathBuf> {
    if let Some(path) = local.and_then(|p| fs::canonicalize(p.join("Claude-Data/claude_pzs8sxrjxfjjc")).ok()) {
        if !roots.contains(&path) { roots.push(path); }
    }
    roots
}
pub(crate) fn engine_roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let local:Option<PathBuf>=None;
    engine_roots_at(data_roots(), local.as_deref())
}

// Stop at transcript, MCP configuration or approval data. Metadata fields can
// appear in any order; retain archive/activity fields even after the title.
// Other prefix values are skipped without being kept. The sentinel
// returns the captured prefix without requiring the rest of the JSON.
const PAYLOAD_KEYS: &[&str] = &["remoteMcpServersConfig","enabledMcpTools","messages","transcript","completedTurns","sessionPermissionUpdates","alwaysAllowedReasons","promptAppendSnapshot","spawnSeed"];
#[derive(Default, Clone)]
struct Prefix { local_id: Option<String>, id: Option<String>, cwd: Option<String>, title: Option<String>, archived: bool, last_activity: i64 }
impl<'de> Visitor<'de> for &mut Prefix {
    type Value = ();
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Desktop session metadata prefix") }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "sessionId" => { self.local_id = map.next_value::<Option<String>>()?; }
                "cliSessionId" => { self.id = map.next_value::<Option<String>>()?; }
                "cwd" => { self.cwd = map.next_value::<Option<String>>()?; }
                "isArchived" => { self.archived = map.next_value::<Option<bool>>()?.unwrap_or(false); }
                "lastActivityAt" => { self.last_activity = map.next_value::<Option<i64>>()?.unwrap_or(0); }
                // Claude can place this reminder ahead of the title. Skip the
                // value inside the bounded prefix; never retain or expose it.
                "pendingSystemReminder" => { map.next_value::<de::IgnoredAny>()?; }
                "title" => {
                    let title: Option<String> = map.next_value()?;
                    self.title = title.filter(|v| !v.trim().is_empty() && v.chars().count() <= 512 && !v.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')));
                }
                k if PAYLOAD_KEYS.contains(&k) => return Err(de::Error::custom("METADATA_PREFIX_ENDED")),
                _ => { map.next_value::<de::IgnoredAny>()?; }
            }
        }
        Ok(())
    }
}
fn read_prefix(path: &Path) -> Prefix {
    let mut prefix = Prefix::default();
    let Ok(file) = fs::File::open(path) else { return prefix; };
    let mut reader = serde_json::Deserializer::from_reader(BufReader::with_capacity(1024, file.take(64 * 1024)));
    let _ = reader.deserialize_map(&mut prefix);
    prefix
}
/// Activation is stricter than display: never pick one of ambiguous copies.
pub(crate) fn activation_local_id(native: &str, cwd: &str) -> Option<String> {
    let mut found = None;
    for (path, archived) in session_files(&session_roots()) {
        let p = read_prefix(&path);
        if p.id.as_deref() != Some(native) { continue; }
        let local = p.local_id?;
        if p.archived || archived.contains(&local) || !p.cwd.as_deref().is_some_and(|root|router_core::claude_code::same_root(root,cwd)) { return None; }
        if found.as_ref().is_some_and(|old|old != &local) { return None; }
        found = Some(local);
    }
    found
}
fn read_name(path: &Path, wanted: &HashMap<String,String>) -> Option<(String,String)> {
    let prefix = read_prefix(path);
    let (id, cwd, title) = (prefix.id?, prefix.cwd?, prefix.title?);
    let expected = wanted.get(&id)?;
    let exact = router_core::claude_code::same_root(&cwd, expected);
    exact.then_some((id, title))
}
fn children(path: &Path, budget: &mut usize) -> Vec<fs::DirEntry> {
    let Ok(entries) = fs::read_dir(path) else { return Vec::new(); };
    let mut result = Vec::new();
    for entry in entries.flatten() {
        if *budget == 0 { break; }
        *budget -= 1;
        if entry.file_type().is_ok_and(|t| !t.is_symlink()) { result.push(entry); }
    }
    result
}
/// Every desktop session metadata file under every account partition, with that
/// partition folder's archived index.
pub(crate) fn session_files(roots: &[PathBuf]) -> Vec<(PathBuf, std::collections::HashSet<String>)> {
    let mut files = Vec::new();
    let mut budget = 4096;
    for root in roots {
        let Ok(boundary) = fs::canonicalize(root.join("claude-code-sessions")) else { continue; };
        if !fs::canonicalize(root).is_ok_and(|root| boundary.starts_with(root)) { continue; }
        for account in children(&boundary, &mut budget).into_iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
            for project in children(&account.path(), &mut budget).into_iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
                let archived: std::collections::HashSet<String> = fs::File::open(project.path().join("archived-sessions.idx")).ok()
                    .and_then(|f| serde_json::from_reader::<_, serde_json::Value>(f.take(256 * 1024)).ok())
                    .and_then(|v| v.get("archived").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()))
                    .unwrap_or_default();
                for entry in children(&project.path(), &mut budget).into_iter().filter(|e| e.file_type().is_ok_and(|t| t.is_file())) {
                    let file_name = entry.file_name(); let Some(file_name) = file_name.to_str() else { continue; };
                    if !file_name.starts_with("local_") || !file_name.ends_with(".json") { continue; }
                    let Ok(path) = fs::canonicalize(entry.path()) else { continue; };
                    if path.starts_with(&boundary) { files.push((path, archived.clone())); }
                }
            }
        }
    }
    files
}
pub(crate) fn names_at(roots: &[PathBuf], sessions: &[Session]) -> HashMap<String,String> {
    let wanted: HashMap<_,_> = sessions.iter().map(|s| (s.session_id.clone(), s.cwd.clone())).collect();
    if wanted.is_empty() { return HashMap::new(); }
    let mut names = HashMap::<String, Option<String>>::new();
    for (path, _) in session_files(roots) {
        if let Some((id,title)) = read_name(&path, &wanted) {
            names.entry(id).and_modify(|old| { if old.as_ref() != Some(&title) { *old = None; } }).or_insert(Some(title));
        }
    }
    names.into_iter().filter_map(|(id,title)| title.map(|title| (id,title))).collect()
}
/// A conversation the Claude desktop app lists, from any account partition.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DesktopSession { pub local_id: Option<String>, pub session_id: String, pub cwd: String, pub title: Option<String>, pub archived: bool, pub last_activity: i64 }
pub(crate) fn native_uuid(v: &str) -> bool { v.len() == 36 && uuid::Uuid::parse_str(v).is_ok() }
/// One entry per native session id: the copy with the latest activity wins, so a
/// stale copy in another partition never hides or resurrects a conversation.
pub(crate) fn sessions_at(roots: &[PathBuf]) -> Vec<DesktopSession> {
    let mut by_id = HashMap::<String, DesktopSession>::new();
    for (path, archived_index) in session_files(roots) {
        let p = read_prefix(&path);
        let (Some(id), Some(cwd)) = (p.id, p.cwd) else { continue; };
        if !native_uuid(&id) || cwd.trim().is_empty() { continue; }
        let archived = p.archived || p.local_id.as_ref().is_some_and(|l| archived_index.contains(l));
        let next = DesktopSession { local_id: p.local_id, session_id: id.clone(), cwd, title: p.title, archived, last_activity: p.last_activity };
        match by_id.get(&id) { Some(old) if old.last_activity >= next.last_activity => {}, _ => { by_id.insert(id, next); } }
    }
    let mut list: Vec<_> = by_id.into_values().collect();
    list.sort_by(|a, b| b.last_activity.cmp(&a.last_activity).then_with(|| a.session_id.cmp(&b.session_id)));
    list
}
#[cfg(test)]
pub(crate) static TEST_ROOTS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
fn session_roots() -> Vec<PathBuf> {
    #[cfg(test)] { TEST_ROOTS.lock().map(|r|r.clone()).unwrap_or_default() }
    #[cfg(not(test))] { data_roots() }
}

type SessionCache = Option<(Instant, Vec<DesktopSession>)>;
static SESSION_CACHE: Mutex<SessionCache> = Mutex::new(None);

pub(crate) fn fresh_sessions() -> Vec<DesktopSession> {
    load_sessions(true)
}

pub(crate) fn resolve_local(local:&str)->Result<String,String>{
    let filename=format!("{local}.json");
    let mut matched=None::<(String,String,i64,bool)>;
    for (path,archive) in session_files(&session_roots()) {
        if path.file_name().and_then(|s|s.to_str())!=Some(filename.as_str()){continue;}
        let p=read_prefix(&path);
        if p.local_id.as_deref()!=Some(local){continue;}
        let (Some(id),Some(cwd))=(p.id,p.cwd)else{continue;};
        if !native_uuid(&id){continue;}
        if matched.as_ref().is_some_and(|(old,root,_,_)|old!=&id||!router_core::claude_code::same_root(root,&cwd)){
            return Err("MANAGEMENT_CONVERSATION_AMBIGUOUS".into());
        }
        let archived=p.archived||archive.contains(local);
        if matched.as_ref().is_none_or(|(_,_,at,_)|p.last_activity>=*at) {
            let archived=archived||matched.as_ref().is_some_and(|(_,_,at,old)|*at==p.last_activity&&*old);
            matched=Some((id,cwd,p.last_activity,archived));
        }
    }
    matched.filter(|(_,_,_,archived)|!*archived).map(|(id,_,_,_)|id).ok_or_else(||"MANAGEMENT_CONVERSATION_UNAVAILABLE".into())
}

pub(crate) fn sessions() -> Vec<DesktopSession> {
    load_sessions(false)
}
fn load_sessions(fresh: bool) -> Vec<DesktopSession> {
    // Tests never read the real desktop app's files or share stale fixtures.
    #[cfg(test)] { let _ = fresh; return sessions_at(&session_roots()); }
    #[allow(unreachable_code)]
    let Ok(mut cache) = SESSION_CACHE.lock() else { return sessions_at(&session_roots()); };
    if let Some((_, list)) = cache.as_ref().filter(|(at, _)| !fresh && at.elapsed() < Duration::from_secs(10)) { return list.clone(); }
    let list = sessions_at(&session_roots());
    *cache = Some((Instant::now(), list.clone())); list
}
struct NameCache { key: Vec<(String,String)>, roots: Vec<PathBuf>, at: Instant, names: HashMap<String,String> }
pub(crate) fn names(sessions: &[Session]) -> HashMap<String,String> {
    static CACHE: OnceLock<Mutex<Option<NameCache>>> = OnceLock::new();
    let roots = data_roots();
    let mut key: Vec<_> = sessions.iter().map(|s| (s.session_id.clone(),s.cwd.clone())).collect(); key.sort();
    let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(None)).lock() else { return HashMap::new(); };
    if let Some(old) = cache.as_ref().filter(|c| c.key == key && c.roots == roots && c.at.elapsed() < Duration::from_secs(60)) { return old.names.clone(); }
    let names = names_at(&roots, sessions);
    *cache = Some(NameCache { key, roots, at: Instant::now(), names: names.clone() }); names
}

pub(crate) fn engine_at(roots: &[PathBuf]) -> Result<PathBuf,String> {
    let mut engines = Vec::new(); let mut budget = 128; let mut older_engine = false;
    for root in roots {
        let Ok(boundary) = fs::canonicalize(root.join("claude-code")) else { continue; };
        if !fs::canonicalize(root).is_ok_and(|root| boundary.starts_with(root)) { continue; }
        for version in children(&boundary, &mut budget) {
            let Some(name) = version.file_name().to_str().map(str::to_owned) else { continue; };
            let Ok(version_number) = semver::Version::parse(&name) else { continue; };
            let mut candidates=Vec::new();
            #[cfg(target_os="macos")]candidates.push(version.path().join(engine_filename()));
            candidates.extend(children(&version.path(), &mut budget).into_iter().map(|build|build.path().join(engine_filename())));
            for candidate in candidates {
                let Ok(executable) = fs::canonicalize(candidate) else { continue; };
                if executable.is_file() && executable.starts_with(&boundary) && executable_mode(&executable) {
                    if version_number < semver::Version::new(2,1,286) { older_engine = true; }
                    else { engines.push((version_number.clone(),executable)); }
                }
            }
        }
    }
    engines.sort_by(|a,b| a.0.cmp(&b.0));
    engines.pop().map(|(_,path)| path).ok_or_else(|| if older_engine { "CLAUDE_DESKTOP_ENGINE_TOO_OLD" } else { "CLAUDE_DESKTOP_ENGINE_NOT_FOUND" }.into())
}
fn engine_filename()->&'static str{
    if cfg!(target_os="macos"){"claude.app/Contents/MacOS/claude"}else{"claude.exe"}
}
fn executable_mode(path:&Path)->bool{
    #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::metadata(path).is_ok_and(|m|m.permissions().mode()&0o111!=0)}
    #[cfg(not(unix))]{let _=path;true}
}

/// Fixed administrative argv only. Secret values, stdout and stderr are never
/// logged or returned. Only this child may be stopped on a bounded timeout.
pub(crate) trait PluginAdmin { fn run(&self, args: &[String], input: Option<&[u8]>) -> Result<serde_json::Value,String>; }
pub(crate) struct OfficialCli { pub executable: PathBuf }
fn admin_refusal(args: &[String], exit: Option<i32>) -> String {
    let tail=args.iter().position(|a|a=="plugin").map(|i|&args[i+1..]).unwrap_or(&[]);
    let stage=match tail.first().map(String::as_str) {
        Some("list")=>"LIST",Some("install")=>"INSTALL",Some("update")=>"UPDATE",Some("enable")=>"ENABLE",Some("uninstall")=>"REMOVE_EARLIER",
        Some("marketplace") if tail.get(1).is_some_and(|a|a=="add")=>"ADD_MARKETPLACE",
        Some("configure") if tail.iter().any(|a|a=="--values-stdin")=>"SAVE_CONFIGURATION",
        Some("configure")=>"READ_CONFIGURATION",_=>"UNKNOWN",
    };
    format!("CLAUDE_PLUGIN_ADMIN_REFUSED:{stage}:{}",exit.map(|v|v.to_string()).unwrap_or_else(||"UNKNOWN".into()))
}
impl PluginAdmin for OfficialCli {
    fn run(&self, args: &[String], input: Option<&[u8]>) -> Result<serde_json::Value,String> {
        let mut command = Command::new(&self.executable);
        command.args(args).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
        let mut child = command.spawn().map_err(|_| "CLAUDE_PLUGIN_ADMIN_UNAVAILABLE")?;
        let output = child.stdout.take().ok_or("CLAUDE_PLUGIN_ADMIN_UNAVAILABLE")?;
        let reader = std::thread::spawn(move || { let mut bytes = Vec::new(); let _ = output.take(64 * 1024).read_to_end(&mut bytes); bytes });
        if let Some(input) = input {
            let write = child.stdin.take().ok_or("CLAUDE_PLUGIN_ADMIN_UNAVAILABLE").and_then(|mut stdin| stdin.write_all(input).map_err(|_| "CLAUDE_PLUGIN_ADMIN_UNAVAILABLE"));
            if write.is_err() { let _ = child.kill(); let _ = child.wait(); let _ = reader.join(); return Err("CLAUDE_PLUGIN_ADMIN_UNAVAILABLE".into()); }
        }
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Err(_) => { let _ = child.kill(); let _ = child.wait(); let _ = reader.join(); return Err("CLAUDE_PLUGIN_ADMIN_UNAVAILABLE".into()); }
                Ok(None) if start.elapsed() < Duration::from_secs(20) => std::thread::sleep(Duration::from_millis(25)),
                Ok(None) => { let _ = child.kill(); let _ = child.wait(); let _ = reader.join(); return Err("CLAUDE_PLUGIN_ADMIN_TIMEOUT".into()); }
            }
        };
        let bytes = reader.join().map_err(|_| "CLAUDE_PLUGIN_ADMIN_UNAVAILABLE")?;
        if !status.success() { return Err(admin_refusal(args,status.code())); }
        serde_json::from_slice(&bytes).or_else(|_| {
            // Some official install commands announce progress before their
            // documented last-line JSON result. Never return that raw output.
            let last=bytes.split(|b|*b==b'\n').rev().find(|line|!line.iter().all(u8::is_ascii_whitespace)).unwrap_or(&[]);
            serde_json::from_slice(last)
        }).map_err(|_| "CLAUDE_PLUGIN_ADMIN_INVALID_RESULT".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn write_engine(path:&Path){
        fs::create_dir_all(path.parent().unwrap()).unwrap();fs::write(path,b"fixture").unwrap();
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::set_permissions(path,fs::Permissions::from_mode(0o700)).unwrap();}
    }
    #[cfg(target_os="macos")]
    #[test]fn direct_mac_bundle_is_bounded_executable_and_versioned(){
        let root=tempfile::tempdir().unwrap();let file=root.path().join("claude-code/2.1.310").join(engine_filename());write_engine(&file);
        assert_eq!(engine_at(&[root.path().into()]).unwrap(),fs::canonicalize(&file).unwrap());
        use std::os::unix::fs::PermissionsExt;fs::set_permissions(&file,fs::Permissions::from_mode(0o600)).unwrap();assert!(engine_at(&[root.path().into()]).is_err());
        fs::remove_file(&file).unwrap();let foreign=tempfile::tempdir().unwrap();let target=foreign.path().join("foreign");write_engine(&target);std::os::unix::fs::symlink(&target,&file).unwrap();assert!(engine_at(&[root.path().into()]).is_err());
    }
    #[test] fn admin_refusal_reports_fixed_stage_and_exit_without_paths_or_values() {
        let args=|v:&[&str]|v.iter().map(|v|v.to_string()).collect::<Vec<_>>();
        assert_eq!(admin_refusal(&args(&["plugin","install","private-id","--scope","user","--json"]),Some(1)),"CLAUDE_PLUGIN_ADMIN_REFUSED:INSTALL:1");
        assert_eq!(admin_refusal(&args(&["--plugin-dir","private-path","plugin","configure","private-id","--values-stdin","--json"]),Some(125)),"CLAUDE_PLUGIN_ADMIN_REFUSED:SAVE_CONFIGURATION:125");
        assert_eq!(admin_refusal(&args(&["plugin","marketplace","add","private-path","--json"]),Some(2)),"CLAUDE_PLUGIN_ADMIN_REFUSED:ADD_MARKETPLACE:2");
        assert_eq!(admin_refusal(&args(&["unexpected","private-value"]),None),"CLAUDE_PLUGIN_ADMIN_REFUSED:UNKNOWN:UNKNOWN");
    }
    fn session(root: &Path, id: &str) -> Session { Session { session_id:id.into(), instance_id:"fixture".into(), cwd:root.to_string_lossy().into(), version:"2.1.295".into(), state:"SESSION_START".into(), turn_id:None,checked_at:0,lease_until:1,title:None,latest_reply:None } }
    #[test] fn only_exact_registered_identity_and_root_supply_titles_without_reading_transcript() {
        let temp = tempfile::tempdir().unwrap(); let project = temp.path().join("project"); fs::create_dir(&project).unwrap();
        let id = "10000000-0000-4000-8000-000000000001"; let current = session(&project,id);
        let folder = temp.path().join("claude-code-sessions/account/project"); fs::create_dir_all(&folder).unwrap();
        let prefix = format!("{{\"cliSessionId\":\"{id}\",\"cwd\":{},\"title\":\"真实标题 🌱\",\"completedTurns\":NOT_JSON_DO_NOT_READ",serde_json::to_string(&current.cwd).unwrap());
        fs::write(folder.join("local_fixture.json"),prefix).unwrap();
        let names = names_at(&[temp.path().into()],&[current.clone()]); assert_eq!(names[id],"真实标题 🌱");
        let mut wrong = current.clone(); wrong.session_id = "other".into(); assert!(names_at(&[temp.path().into()],&[wrong]).is_empty());
        let other = temp.path().join("other"); fs::create_dir(&other).unwrap(); let wrong = session(&other,id); assert!(names_at(&[temp.path().into()],&[wrong]).is_empty());
        fs::write(folder.join("local_duplicate.json"),serde_json::json!({"cliSessionId":id,"cwd":current.cwd,"title":"Another"}).to_string()).unwrap();
        // serde_json's sorted map writes cliSessionId/cwd before title; no title
        // arbitrarily wins when multiple native files disagree.
        assert!(names_at(&[temp.path().into()],&[current]).is_empty());
    }
    #[test] fn payload_keys_before_title_fail_closed_and_unrelated_files_are_ignored() {
        let temp = tempfile::tempdir().unwrap(); let current = session(temp.path(),"native"); let wanted=HashMap::from([("native".into(),current.cwd.clone())]);
        let file=temp.path().join("local_fixture.json");
        fs::write(&file,format!("{{\"cliSessionId\":\"native\",\"cwd\":{},\"remoteMcpServersConfig\":INVALID,\"title\":\"not read\"}}",serde_json::to_string(&current.cwd).unwrap())).unwrap();
        assert!(read_name(&file,&wanted).is_none());
        fs::write(&file,format!("{{\"cliSessionId\":\"unregistered\",\"cwd\":{},\"title\":INVALID}}",serde_json::to_string(&current.cwd).unwrap())).unwrap(); assert!(read_name(&file,&wanted).is_none());
    }
    #[test] fn title_before_identity_is_kept_but_payload_boundary_still_applies() {
        let temp=tempfile::tempdir().unwrap();let current=session(temp.path(),"native");
        let wanted=HashMap::from([("native".into(),current.cwd.clone())]);
        let file=temp.path().join("local_fixture.json");let cwd=serde_json::to_string(&current.cwd).unwrap();
        fs::write(&file,format!("{{\"title\":\"标题在前\",\"cliSessionId\":\"native\",\"cwd\":{cwd},\"isArchived\":true,\"lastActivityAt\":42,\"sessionId\":\"local_native\",\"completedTurns\":INVALID")).unwrap();
        assert_eq!(read_name(&file,&wanted),Some(("native".into(),"标题在前".into())));
        let prefix=read_prefix(&file);assert!(prefix.archived);assert_eq!(prefix.last_activity,42);assert_eq!(prefix.local_id.as_deref(),Some("local_native"));
        fs::write(&file,format!("{{\"title\":\"不得越界\",\"messages\":INVALID,\"cliSessionId\":\"native\",\"cwd\":{cwd}}}")).unwrap();
        assert!(read_name(&file,&wanted).is_none());
    }
    #[test] fn newer_app_keys_before_title_are_skipped_and_all_partitions_are_listed() {
        let temp = tempfile::tempdir().unwrap(); let project = temp.path().join("project"); fs::create_dir(&project).unwrap();
        let cwd = serde_json::to_string(&project.to_string_lossy()).unwrap();
        let a = "10000000-0000-4000-8000-00000000000a"; let b = "10000000-0000-4000-8000-00000000000b"; let c = "10000000-0000-4000-8000-00000000000c";
        let file = |account: &str, local: &str, body: String| { let d = temp.path().join(format!("claude-code-sessions/{account}/org")); fs::create_dir_all(&d).unwrap(); fs::write(d.join(format!("local_{local}.json")), body).unwrap(); };
        file("one", "a", format!("{{\"sessionId\":\"local_a\",\"cliSessionId\":\"{a}\",\"cwd\":{cwd},\"gitAnchorsLookupOnly\":true,\"pendingSystemReminder\":\"ignored reminder\",\"lastActivityAt\":5,\"isArchived\":false,\"title\":\"新标题\",\"enabledMcpTools\":NOT_JSON"));
        file("two", "b", format!("{{\"sessionId\":\"local_b\",\"cliSessionId\":\"{b}\",\"cwd\":{cwd},\"lastActivityAt\":9,\"isArchived\":false,\"title\":\"另一个账号\"}}"));
        file("two", "c", format!("{{\"sessionId\":\"local_c\",\"cliSessionId\":\"{c}\",\"cwd\":{cwd},\"lastActivityAt\":7,\"isArchived\":false,\"title\":\"已归档\"}}"));
        fs::write(temp.path().join("claude-code-sessions/two/org/archived-sessions.idx"), r#"{"v":1,"archived":["local_c"]}"#).unwrap();
        // The same native session copied into another partition: the newer copy wins.
        file("one", "b-old", format!("{{\"sessionId\":\"local_b\",\"cliSessionId\":\"{b}\",\"cwd\":{cwd},\"lastActivityAt\":1,\"isArchived\":true,\"title\":\"旧副本\"}}"));
        let list = sessions_at(&[temp.path().into()]);
        assert_eq!(list.iter().map(|s| (s.session_id.as_str(), s.title.as_deref(), s.archived)).collect::<Vec<_>>(), vec![(b, Some("另一个账号"), false), (c, Some("已归档"), true), (a, Some("新标题"), false)]);
        // A payload key before the title still stops reading without a title.
        file("one", "d", format!("{{\"cliSessionId\":\"{a}\",\"cwd\":{cwd},\"remoteMcpServersConfig\":[],\"title\":\"不应读取\"}}"));
        assert!(read_prefix(&temp.path().join("claude-code-sessions/one/org/local_d.json")).title.is_none());
    }
    #[test] fn engine_discovery_is_bounded_to_supported_desktop_versions() {
        let temp=tempfile::tempdir().unwrap();
        for version in ["2.1.285","2.1.295","2.1.300"] {let p=temp.path().join(format!("claude-code/{version}/build"));fs::create_dir_all(&p).unwrap();write_engine(&p.join(engine_filename()));}
        assert!(engine_at(&[temp.path().into()]).unwrap().to_string_lossy().contains("2.1.300"));
    }
    #[test] fn engine_discovery_supports_claude_data_without_widening_metadata_roots() {
        let temp=tempfile::tempdir().unwrap();
        let local=temp.path().join("Local");
        let root=local.join("Claude-Data/claude_pzs8sxrjxfjjc");
        let executable=root.join("claude-code/2.1.308/c17a819afb40").join(engine_filename());
        fs::create_dir_all(executable.parent().unwrap()).unwrap();write_engine(&executable);
        // This is the legacy-only lookup which failed on the reported machine.
        assert_eq!(engine_at(&[]).unwrap_err(),"CLAUDE_DESKTOP_ENGINE_NOT_FOUND");
        let roots=engine_roots_at(Vec::new(),Some(&local));
        assert_eq!(engine_at(&roots).unwrap(),fs::canonicalize(&executable).unwrap());
        assert_eq!(engine_roots_at(roots.clone(),Some(&local)),roots);
        assert!(engine_roots_at(Vec::new(),Some(temp.path())).is_empty());
    }
    #[test] fn engine_discovery_keeps_legacy_roots_and_selects_newest_supported_engine() {
        let temp=tempfile::tempdir().unwrap();
        let legacy=temp.path().join("Roaming/Claude");
        let local=temp.path().join("Local");
        for root in [&legacy,&local.join("Claude-Data/claude_pzs8sxrjxfjjc")] {
            let executable=root.join("claude-code/2.1.308/build").join(engine_filename());
            fs::create_dir_all(executable.parent().unwrap()).unwrap();fs::write(executable,b"fixture").unwrap();
        }
        let newer=legacy.join("claude-code/2.1.309/build").join(engine_filename());
        fs::create_dir_all(newer.parent().unwrap()).unwrap();write_engine(&newer);
        let roots=engine_roots_at(vec![fs::canonicalize(&legacy).unwrap()],Some(&local));
        assert_eq!(roots.len(),2);
        assert_eq!(engine_at(&roots).unwrap(),fs::canonicalize(newer).unwrap());
    }
    #[test] fn engine_discovery_distinguishes_old_runtime_from_missing_runtime() {
        let temp=tempfile::tempdir().unwrap();
        assert_eq!(engine_at(&[temp.path().into()]).unwrap_err(),"CLAUDE_DESKTOP_ENGINE_NOT_FOUND");
        let executable=temp.path().join("claude-code/2.1.285/build").join(engine_filename());
        write_engine(&executable);
        assert_eq!(engine_at(&[temp.path().into()]).unwrap_err(),"CLAUDE_DESKTOP_ENGINE_TOO_OLD");
    }
    #[test]
    #[ignore = "owner's existing desktop metadata only; no provider call or write"]
    fn live_registered_desktop_title_metadata() {
        let db=PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("AIWorkRouter/data/router.db");
        let connection=rusqlite::Connection::open_with_flags(db,rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let mut statement=connection.prepare("SELECT session_id,instance_id,cwd,version,state,turn_id,checked_at,lease_until FROM claude_sessions").unwrap();
        let sessions=statement.query_map([],|r|Ok(Session{session_id:r.get(0)?,instance_id:r.get(1)?,cwd:r.get(2)?,version:r.get(3)?,state:r.get(4)?,turn_id:r.get(5)?,checked_at:r.get(6)?,lease_until:r.get(7)?,title:None,latest_reply:None})).unwrap().collect::<Result<Vec<_>,_>>().unwrap();
        assert!(!sessions.is_empty());
        let names=names_at(&data_roots(),&sessions);
        assert!(!names.is_empty(),"Registered native metadata did not yield a title");
        for id in names.keys(){assert!(sessions.iter().any(|s|&s.session_id==id));}
        assert!(engine_at(&data_roots()).unwrap().is_file());
    }
}
