//! Narrow local installation/process boundary; no Tauri or protocol authority.
use std::{
    cmp::Ordering,
    collections::HashSet,
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};

/// The resident app-server is a Router child, not an owner-facing shell.
/// In particular, npm's Windows `codex.cmd` wrapper otherwise opens a visible
/// console window even though all protocol I/O is piped by `CoreAdapter`.
/// Keeping the process windowless has no effect on its stdin/stdout contract.
pub fn codex_app_server_command() -> Command {
    let mut command = if let Some(override_path) =
        std::env::var_os("AI_WORK_ROUTER_CODEX_EXECUTABLE").filter(|value| !value.is_empty())
    {
        Command::new(override_path)
    } else if let Some(best) = newest_codex_executable() {
        Command::new(best)
    } else if let Some(executable) = macos_codex_executable() {
        Command::new(executable)
    } else if let Some(entrypoint) = current_user_npm_codex_entrypoint() {
        // Do not launch npm's `codex.cmd`: its batch-file trampoline creates a
        // second `cmd.exe`/`conhost.exe` even when the direct child is created
        // with CREATE_NO_WINDOW.  Codex's documented npm wrapper invokes this
        // exact Node entrypoint, so call it directly and preserve the same
        // app-server stdio protocol without an owner-facing console surface.
        let mut command = Command::new("node");
        command.arg(entrypoint);
        command
    } else {
        Command::new(codex_executable())
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    command
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PrePart {
    Num(u64),
    Text(String),
}
impl Ord for PrePart {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (PrePart::Num(a), PrePart::Num(b)) => a.cmp(b),
            (PrePart::Num(_), PrePart::Text(_)) => Ordering::Less,
            (PrePart::Text(_), PrePart::Num(_)) => Ordering::Greater,
            (PrePart::Text(a), PrePart::Text(b)) => a.cmp(b),
        }
    }
}
impl PartialOrd for PrePart {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CodexVersion {
    major: u64,
    minor: u64,
    patch: u64,
    is_stable: bool,
    prerelease: Vec<PrePart>,
}
impl Ord for CodexVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch, self.is_stable)
            .cmp(&(other.major, other.minor, other.patch, other.is_stable))
            .then_with(|| self.prerelease.cmp(&other.prerelease))
    }
}
impl PartialOrd for CodexVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub(crate) fn parse_codex_version(output: &str) -> Option<CodexVersion> {
    for raw_token in output.split_whitespace() {
        let token = raw_token.trim_start_matches('v').trim_matches(|c: char| {
            !c.is_ascii_alphanumeric() && c != '.' && c != '-'
        });
        let (core, pre) = match token.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (token, None),
        };
        let mut nums = core.split('.');
        let (Some(a), Some(b), Some(c), None) = (nums.next(), nums.next(), nums.next(), nums.next()) else {
            continue;
        };
        let (Ok(major), Ok(minor), Ok(patch)) = (a.parse::<u64>(), b.parse::<u64>(), c.parse::<u64>()) else {
            continue;
        };
        let prerelease = match pre {
            Some(p) if !p.is_empty() => p
                .split('.')
                .map(|part| match part.parse::<u64>() {
                    Ok(n) => PrePart::Num(n),
                    Err(_) => PrePart::Text(part.to_ascii_lowercase()),
                })
                .collect(),
            _ => Vec::new(),
        };
        return Some(CodexVersion {
            major,
            minor,
            patch,
            is_stable: prerelease.is_empty(),
            prerelease,
        });
    }
    None
}

fn probe_codex_version(path: &Path) -> Option<CodexVersion> {
    let mut cmd = Command::new(path);
    cmd.arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    parse_codex_version(&String::from_utf8_lossy(&out.stdout))
}

/// Selects the highest-version Codex binary among all discovered local candidates
/// (WindowsApps Desktop package, official CLI, LOCALAPPDATA/OpenAI/Codex/bin, npm, PATH).
/// Never modifies any OpenAI installation directory.
pub fn newest_codex_executable() -> Option<PathBuf> {
    if let Some(override_path) =
        std::env::var_os("AI_WORK_ROUTER_CODEX_EXECUTABLE").filter(|value| !value.is_empty())
    {
        return Some(PathBuf::from(override_path));
    }
    let candidates = discover_codex_candidates();
    select_newest_candidate(candidates, probe_codex_version)
}

pub(crate) fn select_newest_candidate<F>(
    candidates: Vec<PathBuf>,
    mut probe: F,
) -> Option<PathBuf>
where
    F: FnMut(&Path) -> Option<CodexVersion>,
{
    let mut seen = HashSet::new();
    let mut best: Option<(Option<CodexVersion>, Option<SystemTime>, PathBuf)> = None;
    for path in candidates {
        if !path.is_file() {
            continue;
        }
        let dedup_key = path.to_string_lossy().to_ascii_lowercase();
        if !seen.insert(dedup_key) {
            continue;
        }
        let version = probe(&path);
        let modified = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
        let replace = match &best {
            None => true,
            Some((best_ver, best_mod, _)) => match (&version, best_ver) {
                (Some(v), Some(bv)) => v.cmp(bv).then_with(|| modified.cmp(best_mod)) == Ordering::Greater,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => modified > *best_mod,
            },
        };
        if replace {
            best = Some((version, modified, path));
        }
    }
    best.map(|(_, _, path)| path)
}

fn discover_codex_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    #[cfg(windows)]
    {
        // 1. Official standalone CLI install (%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe)
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let local = PathBuf::from(local);
            candidates.push(local.join("Programs").join("OpenAI").join("Codex").join("bin").join("codex.exe"));
            // 2. Cached Desktop/CLI binaries (%LOCALAPPDATA%\OpenAI\Codex\bin\*\codex.exe)
            if let Ok(entries) = std::fs::read_dir(local.join("OpenAI").join("Codex").join("bin")) {
                for entry in entries.flatten() {
                    let exe = entry.path().join("codex.exe");
                    if exe.is_file() {
                        candidates.push(exe);
                    }
                }
            }
        }
        // 3. Codex Desktop MSIX package (OpenAI.Codex_*\app\resources\codex.exe)
        candidates.extend(windows_apps_codex_executables());
        // 4. Current-user npm native binary
        if let Some(npm_native) = current_user_npm_codex_native_executable() {
            candidates.push(npm_native);
        }
        // 5. PATH-visible codex.exe
        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                let exe = dir.join("codex.exe");
                if exe.is_file() {
                    candidates.push(exe);
                }
            }
        }
    }
    candidates
}

#[cfg(windows)]
fn windows_apps_codex_executables() -> Vec<PathBuf> {
    use std::os::windows::process::CommandExt;
    let mut out = Vec::new();
    let key = r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    let Ok(list) = Command::new("reg.exe")
        .args(["query", key])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .output()
    else {
        return out;
    };
    if !list.status.success() {
        return out;
    }
    let text = String::from_utf8_lossy(&list.stdout);
    for line in text.lines().map(str::trim) {
        let Some(pkg_name) = line.rsplit('\\').next() else {
            continue;
        };
        if !pkg_name.to_ascii_lowercase().starts_with("openai.codex_") {
            continue;
        }
        let Ok(detail) = Command::new("reg.exe")
            .args(["query", line, "/v", "PackageRootFolder"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .output()
        else {
            continue;
        };
        if !detail.status.success() {
            continue;
        }
        for dline in String::from_utf8_lossy(&detail.stdout).lines() {
            if let Some((_, rhs)) = dline.split_once("REG_SZ") {
                let root = rhs.trim();
                if !root.is_empty() {
                    let exe = PathBuf::from(root).join("app").join("resources").join("codex.exe");
                    if exe.is_file() {
                        out.push(exe);
                    }
                }
            }
        }
    }
    out
}

/// Finder-launched apps often have a minimal PATH. Only inspect conventional
/// executable locations; never source a shell profile or run an installer.
fn macos_codex_executable()->Option<PathBuf>{
    #[cfg(target_os="macos")]{
        let mut candidates=std::env::var_os("PATH").map(|p|std::env::split_paths(&p).filter(|p|p.is_absolute()).map(|p|p.join("codex")).collect::<Vec<_>>()).unwrap_or_default();
        if let Some(home)=std::env::var_os("HOME").map(PathBuf::from).filter(|p|p.is_absolute()){
            candidates.push(home.join(".local/bin/codex"));candidates.push(home.join(".npm-global/bin/codex"));
        }
        candidates.extend([PathBuf::from("/opt/homebrew/bin/codex"),PathBuf::from("/usr/local/bin/codex")]);
        first_executable(candidates)
    }
    #[cfg(not(target_os="macos"))]{None}
}
#[cfg(any(target_os="macos",test))]
fn first_executable(candidates:impl IntoIterator<Item=PathBuf>)->Option<PathBuf>{
    candidates.into_iter().find(|path|{
        if !path.is_absolute(){return false;}
        let Ok(meta)=std::fs::metadata(path)else{return false;};
        if !meta.is_file(){return false;}
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;meta.permissions().mode()&0o111!=0}
        #[cfg(not(unix))]{true}
    })
}
#[cfg(test)]
mod discovery_tests{
    use super::*;
    #[test]
    fn discovery_preserves_order_and_never_selects_relative_paths_or_directories(){
        let root=tempfile::tempdir().unwrap();let binary=root.path().join("codex");std::fs::write(&binary,b"fixture only").unwrap();
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;std::fs::set_permissions(&binary,std::fs::Permissions::from_mode(0o700)).unwrap();}
        assert_eq!(first_executable([PathBuf::from("relative/codex"),root.path().into(),binary.clone()]),Some(binary.clone()));
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;std::fs::set_permissions(&binary,std::fs::Permissions::from_mode(0o600)).unwrap();assert_eq!(first_executable([binary]),None);}
    }
}
fn codex_executable() -> OsString {
    std::env::var_os("AI_WORK_ROUTER_CODEX_EXECUTABLE")
        .filter(|value| !value.is_empty())
        .or_else(current_user_npm_codex_executable)
        .unwrap_or_else(|| OsString::from("codex"))
}

fn current_user_npm_codex_executable() -> Option<OsString> {
    #[cfg(windows)]
    {
        let path = PathBuf::from(std::env::var_os("APPDATA")?)
            .join("npm")
            .join("codex.cmd");
        path.is_file().then(|| path.into_os_string())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn current_user_npm_codex_entrypoint() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let path = PathBuf::from(std::env::var_os("APPDATA")?)
            .join("npm")
            .join("node_modules")
            .join("@openai")
            .join("codex")
            .join("bin")
            .join("codex.js");
        path.is_file().then_some(path)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn current_user_npm_codex_native_executable() -> Option<PathBuf> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let path = PathBuf::from(std::env::var_os("APPDATA")?)
            .join("npm")
            .join("node_modules")
            .join("@openai")
            .join("codex")
            .join("node_modules")
            .join("@openai")
            .join("codex-win32-x64")
            .join("vendor")
            .join("x86_64-pc-windows-msvc")
            .join("bin")
            .join("codex.exe");
        path.is_file().then_some(path)
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_orders_codex_semver_including_prerelease() {
        let alpha = parse_codex_version("codex-cli 0.171.0-alpha.13.2\n").unwrap();
        let stable_171 = parse_codex_version("codex-cli 0.171.0").unwrap();
        let desktop = parse_codex_version("codex-cli 0.177.1").unwrap();
        let cli = parse_codex_version("codex-cli 0.177.3").unwrap();
        assert!(alpha < stable_171);
        assert!(stable_171 < desktop);
        assert!(desktop < cli);
        assert!(parse_codex_version("not-a-version").is_none());
    }

    #[test]
    fn selects_highest_version_over_newer_mtime_cache() {
        let dir = tempfile::tempdir().unwrap();
        let old_cache = dir.path().join("cache_codex.exe");
        let desktop_pkg = dir.path().join("desktop_codex.exe");
        let cli_bin = dir.path().join("cli_codex.exe");
        std::fs::write(&cli_bin, b"cli").unwrap();
        std::fs::write(&desktop_pkg, b"desktop").unwrap();
        std::fs::write(&old_cache, b"cache").unwrap();
        let picked = select_newest_candidate(
            vec![old_cache.clone(), desktop_pkg.clone(), cli_bin.clone()],
            |p| {
                if p == old_cache {
                    parse_codex_version("codex-cli 0.171.0-alpha.13.2")
                } else if p == desktop_pkg {
                    parse_codex_version("codex-cli 0.177.1")
                } else {
                    parse_codex_version("codex-cli 0.177.3")
                }
            },
        );
        assert_eq!(picked.as_deref(), Some(cli_bin.as_path()));
    }
}
