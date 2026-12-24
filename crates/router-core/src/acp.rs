//! Apps Starling drives over the Agent Client Protocol, one row each. Every conversation id is
//! `<prefix><native session id>`; the interface keeps the same ids in `acpAgents.ts`.
//! The owner can add apps of their own: those rows join the table while the Host runs.
use std::sync::RwLock;
pub struct AcpAgent {
    pub id: &'static str,
    pub prefix: &'static str,
    pub label: &'static str,
    pub program: &'static str,
    /// Starts the ACP server on stdin and stdout, as the app's own documentation gives it.
    pub args: &'static [&'static str],
}
const fn row(id: &'static str, prefix: &'static str, label: &'static str, program: &'static str, args: &'static [&'static str]) -> AcpAgent {
    AcpAgent { id, prefix, label, program, args }
}
pub const ANTIGRAVITY: &AcpAgent = &AGENTS[0];
pub const AGENTS: &[AcpAgent] = &[
    row("ANTIGRAVITY", "antigravity:", "Antigravity", "agy", &["acp", "--stdio", "--disable-telemetry", "--process-per-session"]),
    row("OPENCODE", "opencode:", "OpenCode", "opencode", &["acp"]),
    row("GEMINI", "gemini:", "Gemini CLI", "gemini", &["--acp"]),
    row("COPILOT", "copilot:", "GitHub Copilot CLI", "copilot", &["--acp"]),
    row("QWEN", "qwen:", "Qwen Code", "qwen", &["--acp"]),
    row("KIMI", "kimi:", "Kimi Code", "kimi", &["acp"]),
    row("CODEBUDDY", "codebuddy:", "CodeBuddy", "codebuddy", &["--acp"]),
    row("GROK", "grok:", "Grok Build", "grok", &["agent", "stdio"]),
    row("CURSOR", "cursor:", "Cursor CLI", "cursor-agent", &["acp"]),
    row("GOOSE", "goose:", "goose", "goose", &["acp"]),
    row("KIRO", "kiro:", "Kiro CLI", "kiro-cli", &["acp"]),
    row("HERMES", "hermes:", "Hermes Agent", "hermes", &["acp"]),
    row("DROID", "droid:", "Factory Droid", "droid", &["exec", "--output-format", "acp-daemon"]),
    row("CLINE", "cline:", "Cline", "cline", &["--acp"]),
    row("KILO", "kilo:", "Kilo Code", "kilo", &["acp"]),
    row("JUNIE", "junie:", "Junie", "junie", &["--acp=true"]),
    row("DEVIN", "devin:", "Devin CLI", "devin", &["acp"]),
    row("MUSE", "muse:", "Muse Code", "muse", &["acp"]),
    row("VIBE", "vibe:", "Mistral Vibe", "vibe-acp", &[]),
    row("AUGGIE", "auggie:", "Auggie CLI", "auggie", &["--acp"]),
    row("QODER", "qoder:", "Qoder CLI", "qodercli", &["--acp"]),
    row("MINIMAX", "minimax:", "MiniMax Code", "mcode", &["acp"]),
    row("OPENCLAW", "openclaw:", "OpenClaw", "openclaw", &["acp"]),
    row("DUO", "duo:", "GitLab Duo CLI", "duo", &["acp"]),
    row("BOB", "bob:", "IBM Bob", "bob", &["acp"]),
    row("POOLSIDE", "poolside:", "Poolside", "pool", &["acp"]),
    row("COMMANDCODE", "commandcode:", "Command Code", "command-code", &["acp"]),
    row("STAKPAK", "stakpak:", "Stakpak", "stakpak", &["acp"]),
    row("AUTOHAND", "autohand:", "Autohand Code", "autohand", &["--acp"]),
    row("DIMCODE", "dimcode:", "DimCode", "dimcode", &["acp"]),
    row("DIRAC", "dirac:", "Dirac", "dirac", &["--acp"]),
    row("KIMCHI", "kimchi:", "Kimchi", "kimchi", &["--mode", "acp"]),
];
/// Rows are only ever appended or replaced in place, so a position stays with its app.
static ADDED: RwLock<Vec<&'static AcpAgent>> = RwLock::new(Vec::new());
pub const MAX_ADDED: usize = 64;
fn added() -> Vec<&'static AcpAgent> {
    ADDED.read().map(|rows| rows.clone()).unwrap_or_default()
}
/// The built-in table, then the owner's own apps, including the ones taken out again.
pub fn all() -> impl Iterator<Item = &'static AcpAgent> {
    AGENTS.iter().chain(added())
}
/// Letters, digits and single spaces: the name can be read back from the id everywhere.
pub fn added_id(name: &str) -> Option<String> {
    let valid = (2..=32).contains(&name.len())
        && name.split(' ').all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric()))
        && name.bytes().any(|b| b.is_ascii_alphabetic());
    valid.then(|| format!("ADDED_{}", name.replace(' ', "_")))
}
/// Adds or changes one of the owner's apps. Without a program it takes no new work, and its
/// conversations keep their name and history.
pub fn add(name: &str, program: &str, args: &[String]) -> Option<&'static AcpAgent> {
    let id = added_id(name)?;
    let mut rows = ADDED.write().ok()?;
    let place = rows.iter().position(|row| row.id.eq_ignore_ascii_case(&id));
    if let Some(same) = place.map(|at| rows[at]).filter(|row| row.program == program && row.args.iter().eq(args.iter())) {
        return Some(same);
    }
    if place.is_none() && rows.len() >= MAX_ADDED {
        return None;
    }
    let keep = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
    let (id, prefix, label) = match place {
        Some(at) => (rows[at].id, rows[at].prefix, rows[at].label),
        None => (keep(id), keep(format!("added_{}:", name.replace(' ', "_"))), keep(name.into())),
    };
    let args: Vec<&'static str> = args.iter().map(|arg| keep(arg.clone())).collect();
    let row: &'static AcpAgent = Box::leak(Box::new(AcpAgent { id, prefix, label, program: keep(program.into()), args: Box::leak(args.into_boxed_slice()) }));
    match place {
        Some(at) => rows[at] = row,
        None => rows.push(row),
    }
    Some(row)
}
pub fn by_id(id: &str) -> Option<&'static AcpAgent> {
    all().find(|agent| agent.id == id)
}
pub fn is_provider(id: &str) -> bool {
    by_id(id).is_some()
}
pub fn valid_native(id: &str) -> bool {
    !id.is_empty() && id.len() <= 256 && !id.chars().any(char::is_control)
}
/// The app and its own session id. `None` for Codex, Claude Code, Pi and malformed ids.
pub fn split(thread_id: &str) -> Option<(&'static AcpAgent, &str)> {
    all().find_map(|agent| thread_id.strip_prefix(agent.prefix).filter(|native| valid_native(native)).map(|native| (agent, native)))
}
pub fn is_thread(thread_id: &str) -> bool {
    split(thread_id).is_some()
}
/// Codex and every ACP app: Starling starts the turn itself.
pub fn can_be_woken(provider: &str) -> bool {
    provider == "CODEX" || is_provider(provider)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_app_has_its_own_id_and_prefix_and_never_claims_the_others() {
        for agent in AGENTS {
            let id = format!("{}ses_1", agent.prefix);
            assert_eq!(split(&id).map(|(found, native)| (found.id, native)), Some((agent.id, "ses_1")));
            assert_eq!(AGENTS.iter().filter(|other| other.id == agent.id || other.prefix == agent.prefix).count(), 1);
        }
        for id in ["01a2", "claude_code:01a2", "pi:01a2", "opencode:", "unknown:01a2", "opencode:a\nb"] {
            assert!(!is_thread(id), "{id}");
        }
        assert!(AGENTS.iter().all(|agent| !agent.id.starts_with("ADDED_")));
        assert!(can_be_woken("CODEX") && can_be_woken("OPENCODE") && !can_be_woken("CLAUDE_CODE") && !can_be_woken("PI"));
    }
    #[test]
    fn an_app_the_owner_adds_works_like_the_built_in_ones_and_keeps_its_conversations_when_removed() {
        for name in ["", "x", "12", " My", "My  Agent", "我的", "a:b", "a_b", &"a".repeat(33)] {
            assert!(added_id(name).is_none(), "{name}");
        }
        assert!(!is_thread("added_My_Agent:ses_1"));
        let row = add("My Agent", "my-agent", &["acp".into()]).unwrap();
        assert_eq!((row.id, row.prefix, row.label, row.args), ("ADDED_My_Agent", "added_My_Agent:", "My Agent", &["acp"][..]));
        assert_eq!(split("added_My_Agent:ses_1").map(|(agent, native)| (agent.id, native)), Some(("ADDED_My_Agent", "ses_1")));
        assert!(can_be_woken("ADDED_My_Agent"));
        let place = all().position(|agent| agent.id == row.id);
        let removed = add("my agent", "", &[]).unwrap();
        assert_eq!((removed.id, removed.program), ("ADDED_My_Agent", ""));
        assert!(is_thread("added_My_Agent:ses_1"));
        assert_eq!(all().position(|agent| agent.id == row.id), place);
    }
}
