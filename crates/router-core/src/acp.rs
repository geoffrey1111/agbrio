//! Apps Starling drives over the Agent Client Protocol, one row each. Every conversation id is
//! `<prefix><native session id>`; the interface keeps the same ids in `acpAgents.ts`.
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
];
pub fn by_id(id: &str) -> Option<&'static AcpAgent> {
    AGENTS.iter().find(|agent| agent.id == id)
}
pub fn is_provider(id: &str) -> bool {
    by_id(id).is_some()
}
pub fn valid_native(id: &str) -> bool {
    !id.is_empty() && id.len() <= 256 && !id.chars().any(char::is_control)
}
/// The app and its own session id. `None` for Codex, Claude Code, Pi and malformed ids.
pub fn split(thread_id: &str) -> Option<(&'static AcpAgent, &str)> {
    AGENTS.iter().find_map(|agent| thread_id.strip_prefix(agent.prefix).filter(|native| valid_native(native)).map(|native| (agent, native)))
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
        assert!(can_be_woken("CODEX") && can_be_woken("OPENCODE") && !can_be_woken("CLAUDE_CODE") && !can_be_woken("PI"));
    }
}
