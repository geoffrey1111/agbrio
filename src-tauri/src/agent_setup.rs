//! Finds and installs the AI apps on this computer, and keeps Starling's working rules in the files
//! each of them reads. Desktop only: nothing here is reachable from a phone or through MCP.
//! Never reads credentials, conversations or accounts.
use crate::managed_rules::{self, State};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{mpsc, Mutex}, time::Duration};

enum Source { Npm(&'static str), Winget(&'static str), Page }
struct Agent { id: &'static str, command: &'static str, source: Source, page: &'static str }
const AGENTS: &[Agent] = &[
    Agent { id: "CLAUDE_CODE", command: "claude", source: Source::Winget("Anthropic.Claude"), page: "https://claude.com/download" },
    Agent { id: "CODEX", command: "codex", source: Source::Npm("@openai/codex"), page: "https://github.com/openai/codex" },
    Agent { id: "ANTIGRAVITY", command: "agy", source: Source::Winget("Google.AntigravityCLI"), page: "https://antigravity.google/download" },
    Agent { id: "OPENCODE", command: "opencode", source: Source::Npm("opencode-ai"), page: "https://github.com/anomalyco/opencode" },
    Agent { id: "GEMINI", command: "gemini", source: Source::Npm("@google/gemini-cli"), page: "https://github.com/google-gemini/gemini-cli" },
    Agent { id: "COPILOT", command: "copilot", source: Source::Npm("@github/copilot"), page: "https://github.com/github/copilot-cli" },
    Agent { id: "QWEN", command: "qwen", source: Source::Npm("@qwen-code/qwen-code"), page: "https://github.com/QwenLM/qwen-code" },
    Agent { id: "KIMI", command: "kimi", source: Source::Npm("@moonshot-ai/kimi-code"), page: "https://github.com/MoonshotAI/kimi-code" },
    Agent { id: "CODEBUDDY", command: "codebuddy", source: Source::Npm("@tencent-ai/codebuddy-code"), page: "https://www.codebuddy.cn/cli" },
    Agent { id: "GROK", command: "grok", source: Source::Npm("@xai-official/grok"), page: "https://x.ai/cli" },
    Agent { id: "PI", command: "pi", source: Source::Npm("@earendil-works/pi-coding-agent"), page: "https://github.com/earendil-works/pi" },
    Agent { id: "CURSOR", command: "cursor-agent", source: Source::Page, page: "https://cursor.com/docs/cli" },
    Agent { id: "GOOSE", command: "goose", source: Source::Page, page: "https://github.com/block/goose" },
    Agent { id: "KIRO", command: "kiro-cli", source: Source::Page, page: "https://kiro.dev/cli" },
    Agent { id: "HERMES", command: "hermes", source: Source::Page, page: "https://hermesagent.com" },
    Agent { id: "DROID", command: "droid", source: Source::Npm("droid"), page: "https://factory.ai/product/cli" },
    Agent { id: "CLINE", command: "cline", source: Source::Npm("cline"), page: "https://cline.bot/cli" },
    Agent { id: "KILO", command: "kilo", source: Source::Npm("@kilocode/cli"), page: "https://kilo.ai/docs/code-with-ai/platforms/cli" },
    Agent { id: "JUNIE", command: "junie", source: Source::Npm("@jetbrains/junie"), page: "https://junie.jetbrains.com/docs/junie-cli.html" },
    Agent { id: "DEVIN", command: "devin", source: Source::Page, page: "https://docs.devin.ai/cli" },
    Agent { id: "MUSE", command: "muse", source: Source::Page, page: "https://dev.meta.ai/docs/muse-code" },
    Agent { id: "VIBE", command: "vibe", source: Source::Page, page: "https://github.com/mistralai/mistral-vibe" },
    Agent { id: "AUGGIE", command: "auggie", source: Source::Page, page: "https://docs.augmentcode.com/cli/overview" },
    Agent { id: "QODER", command: "qodercli", source: Source::Npm("@qoder-ai/qodercli"), page: "https://qoder.com/cli" },
    Agent { id: "MINIMAX", command: "mcode", source: Source::Npm("@minimax-ai/code"), page: "https://agent.minimax.io" },
    Agent { id: "OPENCLAW", command: "openclaw", source: Source::Npm("openclaw"), page: "https://github.com/openclaw/openclaw" },
    Agent { id: "DUO", command: "duo", source: Source::Page, page: "https://docs.gitlab.com/user/gitlab_duo_cli/set_up/" },
    Agent { id: "BOB", command: "bob", source: Source::Npm("@ibm/bob"), page: "https://bob.ibm.com/docs/shell/getting-started/install-and-setup" },
    Agent { id: "POOLSIDE", command: "pool", source: Source::Page, page: "https://github.com/poolsideai/pool" },
    Agent { id: "COMMANDCODE", command: "command-code", source: Source::Npm("command-code"), page: "https://commandcode.ai/docs/quickstart" },
    Agent { id: "STAKPAK", command: "stakpak", source: Source::Page, page: "https://github.com/stakpak/agent" },
    Agent { id: "AUTOHAND", command: "autohand", source: Source::Npm("autohand-cli"), page: "https://github.com/autohandai/code-cli" },
    Agent { id: "DIMCODE", command: "dimcode", source: Source::Npm("dimcode"), page: "https://dimagent.cn/docs" },
    Agent { id: "DIRAC", command: "dirac", source: Source::Npm("dirac-cli"), page: "https://dirac.run" },
    Agent { id: "KIMCHI", command: "kimchi", source: Source::Page, page: "https://kimchi.dev" },
];
/// Needed by the npm-based installs. Offered on its own, never installed silently.
const NODE: Agent = Agent { id: "NODE", command: "npm", source: Source::Winget("OpenJS.NodeJS.LTS"), page: "https://nodejs.org/" };
fn agent(id: &str) -> Result<&'static Agent, String> {
    AGENTS.iter().chain(std::iter::once(&NODE)).find(|agent| agent.id == id).ok_or_else(|| "AGENT_SETUP_UNKNOWN".into())
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).filter(|path| path.is_absolute()).ok_or_else(|| "AGENT_SETUP_HOME_UNAVAILABLE".into())
}
fn hidden(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000); }
    command
}
/// The saved user PATH is read again, so something installed a moment ago is found without a restart.
fn search_path() -> Vec<PathBuf> {
    let mut lists: Vec<std::ffi::OsString> = std::env::var_os("PATH").into_iter().collect();
    #[cfg(windows)]
    {
        use winreg::{enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}, RegKey};
        for (root, key) in [(HKEY_CURRENT_USER, "Environment"), (HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment")] {
            if let Ok(path) = RegKey::predef(root).open_subkey(key).and_then(|key| key.get_value::<String, _>("Path")) { lists.push(path.into()); }
        }
    }
    let mut folders: Vec<PathBuf> = lists.iter().flat_map(|list| std::env::split_paths(list).collect::<Vec<_>>()).collect();
    folders.extend(std::env::var_os("APPDATA").map(|path| PathBuf::from(path).join("npm")));
    folders.extend(std::env::var_os("ProgramFiles").map(|path| PathBuf::from(path).join("nodejs")));
    folders.extend(home().ok().map(|path| path.join(".local/bin")));
    // An app opened from the Dock is not given the PATH a terminal has.
    #[cfg(target_os = "macos")]
    folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    let mut seen = HashSet::new();
    folders.retain(|folder| folder.is_absolute() && seen.insert(folder.clone()));
    folders
}
fn find(folders: &[PathBuf], name: &str) -> Option<PathBuf> {
    if name.is_empty() { return None; }
    if Path::new(name).is_absolute() { return Some(PathBuf::from(name)).filter(|path| path.is_file()); }
    let names: &[&str] = if cfg!(windows) { &["exe", "cmd"] } else { &[""] };
    folders.iter().flat_map(|folder| names.iter().map(move |extension| folder.join(name).with_extension(extension))).find(|path| path.is_file())
}
/// An installed app, ready to be started with the same search path it was found on.
pub(crate) fn program(name: &str) -> Result<Command, String> {
    let folders = search_path();
    let mut command = Command::new(find(&folders, name).ok_or("AGENT_NOT_INSTALLED")?);
    // An npm command starts `node` by name, and it may have been installed a moment ago.
    if let Ok(path) = std::env::join_paths(&folders) { command.env("PATH", path); }
    command.current_dir(home()?);
    Ok(command)
}
fn locate(agent: &Agent, folders: &[PathBuf]) -> Option<PathBuf> {
    match agent.id {
        // Starling works with the engine inside the Claude desktop app.
        "CLAUDE_CODE" => crate::claude_code_desktop::engine_at(&crate::claude_code_desktop::engine_roots()).ok(),
        "CODEX" => router_core::codex::platform::newest_codex_executable(),
        "ANTIGRAVITY" => crate::antigravity::executable().ok(),
        _ => find(folders, agent.command),
    }
}
/// "Antigravity 2.43.1" or "Antigravity IDE", not the command line that Starling itself starts.
fn is_antigravity_window(name: &str) -> bool {
    let name = name.trim();
    (name == "Antigravity" || name.starts_with("Antigravity ")) && !name.starts_with("Antigravity CLI") && !name.starts_with("Antigravity Tools")
}
/// The maker's window app is on this computer. It has no command line, so it cannot be handed work by itself.
fn window_app(agent: &Agent) -> bool {
    if agent.id != "ANTIGRAVITY" { return false; }
    #[cfg(windows)]
    {
        use winreg::{enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}, RegKey};
        if [("LOCALAPPDATA", "Programs"), ("ProgramFiles", "")].iter().any(|(root, folder)| std::env::var_os(root).is_some_and(|root| PathBuf::from(root).join(folder).join("Antigravity/Antigravity.exe").is_file())) { return true; }
        // Installed to a folder of the owner's choice.
        [(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), (HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall")].iter().any(|(root, key)| {
            RegKey::predef(*root).open_subkey(key).is_ok_and(|list| list.enum_keys().flatten().any(|name| list.open_subkey(name).and_then(|app| app.get_value::<String, _>("DisplayName")).is_ok_and(|name| is_antigravity_window(&name))))
        })
    }
    #[cfg(not(windows))]
    { Path::new("/Applications/Antigravity.app").is_dir() }
}
/// npm keeps the installed package beside its command.
fn npm_version(command: &Path, package: &str) -> Option<String> {
    let path = command.parent()?.join("node_modules").join(package).join("package.json");
    if fs::metadata(&path).ok()?.len() > 1024 * 1024 { return None; }
    let version = serde_json::from_slice::<serde_json::Value>(&fs::read(path).ok()?).ok()?["version"].as_str()?.to_owned();
    semver::Version::parse(&version).is_ok().then_some(version)
}
fn version(agent: &Agent, path: &Path) -> Option<String> {
    match (agent.id, &agent.source) {
        ("CLAUDE_CODE", _) => path.ancestors().filter_map(|folder| folder.file_name()?.to_str()).find(|name| semver::Version::parse(name).is_ok()).map(str::to_owned),
        (_, Source::Npm(package)) => npm_version(path, package),
        _ => None,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Found { id: &'static str, installed: bool, version: Option<String>, signed_in: Option<bool>, installing: bool, /// Only its window app is here; the command line Starling needs is not.
    window_only: bool, source: &'static str, package: Option<&'static str>, page: &'static str, /// How the owner starts an app they added.
    #[serde(skip_serializing_if = "Option::is_none")] command: Option<String> }
static INSTALLING: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
fn installing(id: &str) -> bool { INSTALLING.lock().is_ok_and(|running| running.as_ref().is_some_and(|ids| ids.contains(id))) }

/// The official program answers with its exit code; what it stores is never read here.
fn codex_signed_in(path: &Path) -> Option<bool> {
    let mut child = hidden(path).args(["login", "status"]).spawn().ok()?;
    for _ in 0..100 {
        match child.try_wait() { Ok(Some(status)) => return Some(status.success()), Ok(None) => std::thread::sleep(Duration::from_millis(100)), Err(_) => break }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}
fn look(agent: &'static Agent, folders: &[PathBuf]) -> Found {
    let path = locate(agent, folders);
    let (source, package) = match agent.source { Source::Npm(name) => ("NPM", Some(name)), Source::Winget(name) => ("WINGET", Some(name)), Source::Page => ("PAGE", None) };
    Found {
        id: agent.id, installed: path.is_some(), version: path.as_deref().and_then(|path| version(agent, path)),
        signed_in: path.as_deref().filter(|_| agent.id == "CODEX").and_then(codex_signed_in),
        installing: installing(agent.id), window_only: path.is_none() && window_app(agent), source, package, page: agent.page, command: None,
    }
}
fn scan() -> Vec<Found> {
    let folders = search_path();
    std::thread::scope(|scope| {
        // Only these two may start a program; the rest is a file lookup.
        let codex = scope.spawn(|| look(&AGENTS[1], &folders));
        let mut rows: Vec<Found> = AGENTS.iter().chain(std::iter::once(&NODE)).filter(|agent| agent.id != "CODEX").map(|agent| look(agent, &folders)).collect();
        if let Ok(row) = codex.join() { rows.insert(1, row); }
        rows.extend(crate::added_agents::in_use().into_iter().map(|(agent, command)| Found {
            id: agent.id, installed: find(&folders, agent.program).is_some(), version: None, signed_in: None, installing: false, window_only: false, source: "ADDED", package: None, page: "", command: Some(command),
        }));
        rows
    })
}
#[tauri::command]
pub(crate) async fn agent_setup_scan() -> Result<Vec<Found>, String> {
    tauri::async_runtime::spawn_blocking(scan).await.map_err(|_| "AGENT_SETUP_UNAVAILABLE".into())
}

fn winget() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA").map(|path| PathBuf::from(path).join("Microsoft/WindowsApps/winget.exe")).filter(|path| fs::symlink_metadata(path).is_ok()).ok_or_else(|| "AGENT_SETUP_WINGET_MISSING".into())
}
/// Fixed official packages only. Nothing the caller sends becomes part of the command.
fn installer(agent: &Agent) -> Result<Command, String> {
    match agent.source {
        Source::Npm(package) => {
            let npm = find(&search_path(), "npm").ok_or("AGENT_SETUP_NODE_MISSING")?;
            let mut command = hidden(&npm);
            // npm starts `node` by name, and it may have been installed a moment ago.
            if let Ok(path) = std::env::join_paths(search_path()) { command.env("PATH", path); }
            command.args(["install", "-g", "--no-fund", "--no-audit", &format!("{package}@latest")]);
            Ok(command)
        }
        Source::Winget(package) => {
            let mut command = hidden(&winget()?);
            command.args(["install", "--id", package, "--exact", "--source", "winget", "--silent", "--disable-interactivity", "--accept-source-agreements", "--accept-package-agreements"]);
            Ok(command)
        }
        Source::Page => Err("AGENT_SETUP_PAGE_ONLY".into()),
    }
}
/// npm names its reason, such as EACCES or ENOTFOUND. Only that word is passed on.
fn reason(text: &str) -> Option<&str> {
    text.lines().filter_map(|line| line.trim().strip_prefix("npm error code ")).map(str::trim).find(|code| (2..=40).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
}
fn install(id: &str) -> Result<Found, String> {
    let agent = agent(id)?;
    let mut command = installer(agent)?;
    {
        let mut running = INSTALLING.lock().map_err(|_| "AGENT_SETUP_UNAVAILABLE")?;
        if !running.get_or_insert_with(HashSet::new).insert(agent.id) { return Err("AGENT_SETUP_INSTALL_RUNNING".into()); }
    }
    let (done, outcome) = mpsc::channel();
    // The installer is never killed half way: if it outlives the wait it finishes on its own.
    std::thread::spawn(move || {
        let result = command.current_dir(home().unwrap_or_else(|_| std::env::temp_dir())).stderr(Stdio::piped()).spawn().map_err(|_| "AGENT_SETUP_INSTALL_FAILED".to_owned()).and_then(|mut child| {
            let mut text = Vec::new();
            if let Some(mut errors) = child.stderr.take() { let _ = errors.read_to_end(&mut text); }
            match child.wait() {
                Ok(status) if status.success() => Ok(()),
                _ => Err(match reason(&String::from_utf8_lossy(&text)) { Some(code) => format!("AGENT_SETUP_INSTALL_FAILED:{code}"), None => "AGENT_SETUP_INSTALL_FAILED".into() }),
            }
        });
        if let Ok(mut running) = INSTALLING.lock() { if let Some(ids) = running.as_mut() { ids.remove(agent.id); } }
        let _ = done.send(result);
    });
    let result = outcome.recv_timeout(Duration::from_secs(540)).map_err(|_| "AGENT_SETUP_INSTALL_RUNNING")?;
    let found = look(agent, &search_path());
    // winget also reports "already installed" as a failure, so what is really there decides.
    if found.installed { return Ok(found); }
    match result { Ok(()) => Ok(found), Err(code) => Err(code) }
}
#[tauri::command]
pub(crate) async fn agent_setup_install(id: String) -> Result<Found, String> {
    tauri::async_runtime::spawn_blocking(move || install(&id)).await.map_err(|_| "AGENT_SETUP_UNAVAILABLE".to_string())?
}

/// Opens the app's own sign-in in a window of its own, or its official page. Starling never sees the account.
fn open(id: &str, page: bool) -> Result<(), String> {
    let agent = agent(id)?;
    if !cfg!(any(windows, target_os = "macos")) { return Err("PLATFORM_NOT_YET_SUPPORTED".into()); }
    let program = if page { None } else { locate(agent, &search_path()) };
    let sign_in = agent.id == "CODEX" && program.as_deref().and_then(codex_signed_in) == Some(false);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let system = PathBuf::from(std::env::var_os("SystemRoot").ok_or("AGENT_SETUP_OPEN_FAILED")?).join("System32");
        let mut command = match program.filter(|_| agent.id != "CLAUDE_CODE") {
            Some(path) => {
                let path = path.to_str().map(|path| path.trim_start_matches(r"\\?\").to_owned()).filter(|path| !path.contains(['"', '%', '!', '&', '^'])).ok_or("AGENT_SETUP_OPEN_FAILED")?;
                let mut command = hidden(&system.join("cmd.exe"));
                command.raw_arg(format!("/d /c \"start \"Starling\" \"{path}\"{}\"", if sign_in { " login" } else { "" })).current_dir(home()?);
                command
            }
            None => {
                let target = if agent.id == "CLAUDE_CODE" && !page { "claude://code/new" } else { agent.page };
                let mut command = hidden(&system.join("rundll32.exe"));
                command.args(["url.dll,FileProtocolHandler", target]);
                command
            }
        };
        command.spawn().map_err(|_| "AGENT_SETUP_OPEN_FAILED")?;
    }
    #[cfg(target_os = "macos")]
    {
        let target = if agent.id == "CLAUDE_CODE" && !page { "claude://code/new" } else { agent.page };
        hidden(Path::new("/usr/bin/open")).arg(target).spawn().map_err(|_| "AGENT_SETUP_OPEN_FAILED")?;
    }
    #[cfg(not(windows))]
    let _ = (program, sign_in);
    Ok(())
}
#[tauri::command]
pub(crate) async fn agent_setup_open(id: String, page: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || open(&id, page)).await.map_err(|_| "AGENT_SETUP_UNAVAILABLE".to_string())?
}

/// The file every conversation of that app starts from. `None`: the app has no documented one.
fn rules_path(id: &str, home: &Path, variable: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let folder = |name: &str, fallback: &str| variable(name).filter(|path| path.is_absolute()).unwrap_or_else(|| home.join(fallback));
    Some(match id {
        "CLAUDE_CODE" => folder("CLAUDE_CONFIG_DIR", ".claude").join("CLAUDE.md"),
        "CODEX" => {
            let folder = folder("CODEX_HOME", ".codex");
            // Codex reads only the override while it has content.
            let first = folder.join("AGENTS.override.md");
            if fs::metadata(&first).is_ok_and(|meta| meta.len() > 0) { first } else { folder.join("AGENTS.md") }
        }
        "ANTIGRAVITY" | "GEMINI" => home.join(".gemini/GEMINI.md"),
        "OPENCODE" => home.join(".config/opencode/AGENTS.md"),
        "QWEN" => home.join(".qwen/QWEN.md"),
        "COPILOT" => home.join(".copilot/copilot-instructions.md"),
        "CODEBUDDY" => home.join(".codebuddy/CODEBUDDY.md"),
        "PI" => home.join(".pi/agent/AGENTS.md"),
        "QODER" => home.join(".qoder/AGENTS.md"),
        "JUNIE" => home.join(".junie/AGENTS.md"),
        "COMMANDCODE" => home.join(".commandcode/AGENTS.md"),
        "CLINE" => home.join(".agents/AGENTS.md"),
        _ => return None,
    })
}
/// Claude reads its own folder; the others share one.
fn skills_root(id: &str, home: &Path) -> PathBuf {
    if id == "CLAUDE_CODE" { std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).filter(|path| path.is_absolute()).unwrap_or_else(|| home.join(".claude")).join("skills") } else { home.join(".agents/skills") }
}
const SKILLS: &[&str] = &["starling-cli", "starling-setup", "starling-tools", "starling-lead", "starling-work", "starling-inquiry", "starling-memory", "starling-knowledge"];
#[derive(Deserialize)]
pub(crate) struct Skill { name: String, description: String, body: String }
#[derive(Deserialize)]
pub(crate) struct Rules { text: String, skills: Vec<Skill> }
impl Rules {
    fn check(&self) -> Result<(), String> {
        let valid = self.skills.len() <= SKILLS.len() && self.skills.iter().all(|skill| SKILLS.contains(&skill.name.as_str()) && !skill.description.trim().is_empty() && skill.description.len() <= 1024 && skill.body.len() <= 32 * 1024 && !skill.body.contains("<!-- starling:") && !skill.description.contains([':', '<', '#']));
        if valid { Ok(()) } else { Err("RULES_TEXT_INVALID".into()) }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RulesRow { id: &'static str, state: String, skills: &'static str, path: Option<String> }
fn row(agent: &'static Agent, home: &Path, rules: &Rules, write: bool) -> RulesRow {
    let Some(path) = rules_path(agent.id, home, |name| std::env::var_os(name).map(PathBuf::from)) else { return RulesRow { id: agent.id, state: "UNSUPPORTED".into(), skills: "MISSING", path: None }; };
    let state = if write { managed_rules::install(&path, &rules.text) } else { managed_rules::inspect(&path, &rules.text) };
    let root = skills_root(agent.id, home);
    // A choice the owner turned off takes its skill away again.
    if write { for name in SKILLS.iter().filter(|name| !rules.skills.iter().any(|skill| skill.name == **name)) { let _ = managed_rules::uninstall_skill(&root, name); } }
    let found: Vec<State> = rules.skills.iter().map(|skill| {
        let step = if write { managed_rules::install_skill } else { managed_rules::inspect_skill };
        step(&root, &skill.name, &skill.description, &skill.body).unwrap_or(State::Edited)
    }).collect();
    let skills = [State::Edited, State::Missing, State::Outdated].into_iter().find(|state| found.contains(state)).unwrap_or(State::Current);
    RulesRow { id: agent.id, state: state.map_or_else(|code| code, |state| state.name().into()), skills: skills.name(), path: Some(path.display().to_string()) }
}
fn rules_lock() -> Result<std::sync::MutexGuard<'static, ()>, String> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().map_err(|_| "AGENT_SETUP_UNAVAILABLE".into())
}
#[tauri::command]
pub(crate) async fn agent_rules_status(rules: Rules) -> Result<Vec<RulesRow>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = rules_lock()?;
        let home = home()?;
        Ok(AGENTS.iter().map(|agent| row(agent, &home, &rules, false)).collect())
    }).await.map_err(|_| "AGENT_SETUP_UNAVAILABLE".to_string())?
}
#[tauri::command]
pub(crate) async fn agent_rules_apply(agents: Vec<String>, rules: Rules) -> Result<Vec<RulesRow>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        rules.check()?;
        let _lock = rules_lock()?;
        let home = home()?;
        Ok(AGENTS.iter().filter(|agent| agents.iter().any(|id| id == agent.id)).map(|agent| row(agent, &home, &rules, true)).collect())
    }).await.map_err(|_| "AGENT_SETUP_UNAVAILABLE".to_string())?
}
/// Takes out everything Starling wrote and nothing else. Every file is tried even if one fails.
fn remove_all(home: &Path) -> Result<(), String> {
    let mut failed = None;
    for agent in AGENTS {
        if let Some(path) = rules_path(agent.id, home, |name| std::env::var_os(name).map(PathBuf::from)).filter(|path| path.exists()) {
            if let Err(code) = managed_rules::uninstall(&path) { failed = Some(code); }
        }
    }
    for root in [skills_root("CLAUDE_CODE", home), skills_root("CODEX", home)] {
        for name in SKILLS { if let Err(code) = managed_rules::uninstall_skill(&root, name) { failed = Some(code); } }
    }
    failed.map_or(Ok(()), Err)
}
#[tauri::command]
pub(crate) async fn agent_rules_remove() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| { let _lock = rules_lock()?; remove_all(&home()?) }).await.map_err(|_| "AGENT_SETUP_UNAVAILABLE".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_listed_official_packages_can_be_installed() {
        assert!(agent("CODEX; whoami").is_err());
        assert!(matches!(installer(agent("KIRO").unwrap()), Err(code) if code == "AGENT_SETUP_PAGE_ONLY"));
        let mut ids: Vec<_> = AGENTS.iter().map(|agent| agent.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), AGENTS.len());
        assert_eq!(AGENTS[1].id, "CODEX");
        assert!(AGENTS.iter().all(|agent| agent.page.starts_with("https://")));
    }
    #[test]
    fn the_antigravity_window_app_is_told_apart_from_its_command_line() {
        for name in ["Antigravity", "Antigravity 2.43.1", "Antigravity IDE", "Antigravity (User)"] { assert!(is_antigravity_window(name), "{name}"); }
        for name in ["Antigravity CLI", "Antigravity CLI 1.6.4", "Antigravity Tools Lite", "AntigravityX", "My Antigravity", ""] { assert!(!is_antigravity_window(name), "{name}"); }
        assert!(matches!(agent("ANTIGRAVITY").unwrap().source, Source::Winget("Google.AntigravityCLI")));
        assert!(!window_app(agent("CODEX").unwrap()));
    }
    #[test]
    fn an_npm_failure_passes_on_its_reason_word_only() {
        assert_eq!(reason("npm error code EACCES\nnpm error path C:\\Users\\me"), Some("EACCES"));
        assert_eq!(reason("npm error code C:\\Users\\me"), None);
        assert_eq!(reason("anything else"), None);
    }
    #[test]
    fn rules_go_to_the_file_each_app_really_reads() {
        let folder = tempfile::tempdir().unwrap();
        let home = folder.path();
        assert_eq!(rules_path("CLAUDE_CODE", home, |_| None), Some(home.join(".claude/CLAUDE.md")));
        assert_eq!(rules_path("CLAUDE_CODE", home, |_| Some(home.join("elsewhere"))), Some(home.join("elsewhere/CLAUDE.md")));
        assert_eq!(rules_path("ANTIGRAVITY", home, |_| None), rules_path("GEMINI", home, |_| None));
        assert_eq!(rules_path("CURSOR", home, |_| None), None);
        fs::create_dir_all(home.join(".codex")).unwrap();
        fs::write(home.join(".codex/AGENTS.override.md"), "").unwrap();
        assert_eq!(rules_path("CODEX", home, |_| None), Some(home.join(".codex/AGENTS.md")));
        fs::write(home.join(".codex/AGENTS.override.md"), "mine").unwrap();
        assert_eq!(rules_path("CODEX", home, |_| None), Some(home.join(".codex/AGENTS.override.md")));
    }
    #[test]
    fn a_version_comes_from_the_installed_package() {
        let folder = tempfile::tempdir().unwrap();
        let package = folder.path().join("node_modules/@openai/codex");
        fs::create_dir_all(&package).unwrap();
        fs::write(package.join("package.json"), r#"{"version":"1.2.3"}"#).unwrap();
        assert_eq!(npm_version(&folder.path().join("codex.cmd"), "@openai/codex").as_deref(), Some("1.2.3"));
        fs::write(package.join("package.json"), r#"{"version":"<b>"}"#).unwrap();
        assert_eq!(npm_version(&folder.path().join("codex.cmd"), "@openai/codex"), None);
    }
}
