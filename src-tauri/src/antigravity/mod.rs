//! Agent Client Protocol client. One lazy process per app is shared by that app's sessions.
//! Antigravity came first and keeps its own launch flags, sign-in, defaults and concurrent STEER;
//! every other row of `router_core::acp::AGENTS` follows the published protocol only.
//! Native credentials, tools and permissions stay inside each app. No model proxy.
mod rpc;
mod mcp_readiness;
mod proxy_config;
mod defaults;
mod subagents;
use crate::{
    host_application::RouterCore,
    watch_chat::{ChatCommand, ReplyOptions},
};
use router_core::acp::{self, AcpAgent, ANTIGRAVITY};
use router_core::store::{
    codex_watch::WatchSnapshot, managed_conversations::ManagedConversation,
    watch_reply::WatchReply, RouterStore,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant},
};
pub(crate) const PREFIX: &str = ANTIGRAVITY.prefix;
/// Whether an ACP app holds this conversation.
pub(crate) fn owns(key: &str) -> bool {
    acp::is_thread(key)
}
/// Antigravity alone accepts a second prompt while one is running.
pub(crate) fn can_steer(key: &str) -> bool {
    acp::split(key).is_some_and(|(agent, _)| is_agy(agent))
}
fn is_agy(agent: &AcpAgent) -> bool {
    agent.id == ANTIGRAVITY.id
}
fn agent_of(key: &str) -> Result<&'static AcpAgent, String> {
    acp::split(key).map(|(agent, _)| agent).ok_or_else(|| "CONVERSATION_NOT_FOUND".into())
}
/// One place per app, so a slow start of one never holds up another.
pub(crate) struct Service {
    slots: Vec<Mutex<Option<Arc<Client>>>>,
}
impl Default for Service {
    fn default() -> Self {
        Self { slots: (0..acp::AGENTS.len() + acp::MAX_ADDED).map(|_| Mutex::new(None)).collect() }
    }
}
impl Service {
    fn slot(&self, agent: &AcpAgent) -> &Mutex<Option<Arc<Client>>> {
        &self.slots[acp::all().position(|row| row.id == agent.id).unwrap_or(0)]
    }
}
struct Active {
    reply: String,
    control: String,
    agent_message: String,
    user_message: String,
    user_text: String,
}
struct Live {
    key: String,
    cwd: String,
    active: Option<Active>,
    pending_steers: std::collections::VecDeque<Active>,
    configuration: Value,
    progress: Progress,
    replay: Option<Vec<(String, String)>>,
    replay_error: bool,
    last_used_at: i64,
}
impl Live {
    fn is_busy(&self) -> bool {
        self.active.is_some() || !self.pending_steers.is_empty()
    }
    fn control_token(&self) -> Option<String> {
        self.active
            .as_ref()
            .or_else(|| self.pending_steers.front())
            .map(|a| a.control.clone())
    }
    /// Finishes the specified turn (either the primary active turn or a concurrent STEER).
    /// Returns `(promoted_next_steer, all_done)`.
    /// When the primary turn finishes while a concurrent STEER is still in flight,
    /// promotes the oldest in-flight STEER into `self.active` so subsequent
    /// `session/update` chunks, progress, and snapshots keep tracking the live turn.
    fn finish_turn(&mut self, reply_id: &str) -> (bool, bool) {
        if self.active.as_ref().is_some_and(|a| a.reply == reply_id) {
            self.active = self.pending_steers.pop_front();
            if let Some(next) = self.active.as_ref() {
                self.progress.start(next.reply.clone());
                self.last_used_at = now();
                return (true, false);
            }
            return (false, self.pending_steers.is_empty());
        }
        self.pending_steers.retain(|a| a.reply != reply_id);
        (false, self.active.is_none() && self.pending_steers.is_empty())
    }
    /// Collects all other in-flight reply IDs when the worker exits unexpectedly.
    fn other_in_flight_reply_ids(&self, exclude: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(a) = self.active.as_ref() {
            if a.reply != exclude {
                out.push(a.reply.clone());
            }
        }
        for a in &self.pending_steers {
            if a.reply != exclude && !out.iter().any(|id| id == &a.reply) {
                out.push(a.reply.clone());
            }
        }
        out
    }
}
#[derive(Clone)]
struct ToolActivity {
    id: String,
    title: String,
    kind: Option<String>,
    status: String,
    updated_at: i64,
}
#[derive(Default)]
struct Progress {
    reply_id: Option<String>,
    processing_at: Option<i64>,
    phase: Option<&'static str>,
    public_plan: Vec<Value>,
    thought_text: String,
    recent_tools: Vec<ToolActivity>,
    last_native_event_at: Option<i64>,
    last_public_text_at: Option<i64>,
    active_tools: std::collections::HashSet<String>,
    latest_tool_status: Option<String>,
}
impl Progress {
    fn start(&mut self, reply_id: String) {
        *self = Self {
            reply_id: Some(reply_id),
            processing_at: Some(now()),
            phase: Some("ACCEPTED"),
            ..Self::default()
        };
    }
    fn observe(&mut self, update: &Value) {
        self.last_native_event_at = Some(now());
        let phase=match update["sessionUpdate"].as_str(){
            Some("agent_thought_chunk")=>Some("THINKING"),
            Some("agent_message_chunk")=>Some("PUBLIC_MESSAGE"),
            Some("plan")=>Some("PLAN"),
            Some("user_message_chunk")=>Some("ACCEPTED"),
            Some("tool_call"|"tool_call_update")=>Some("TOOL"),
            _=>None
        };
        if let Some(phase)=phase{self.processing_at.get_or_insert(now());self.phase=Some(phase);}

        match update["sessionUpdate"].as_str() {
            Some("agent_thought_chunk") => {
                if let Some(text) = update["content"]["text"].as_str() {
                    let clean: String = text
                        .chars()
                        .filter(|c| !c.is_control() || matches!(*c, '\n' | '\t'))
                        .collect();
                    if !clean.is_empty() {
                        self.thought_text.push_str(&clean);
                        const MAX_THOUGHT_CHARS: usize = 6000;
                        let count = self.thought_text.chars().count();
                        if count > MAX_THOUGHT_CHARS {
                            self.thought_text = self
                                .thought_text
                                .chars()
                                .skip(count - MAX_THOUGHT_CHARS)
                                .collect();
                        }
                    }
                }
            }
            Some("plan") => {self.public_plan=update["entries"].as_array().into_iter().flatten().take(50).filter_map(|e|{let content=e["content"].as_str()?;let status=e["status"].as_str().filter(|s|matches!(*s,"pending"|"in_progress"|"completed"))?;Some(json!({"content":content.chars().filter(|c|!c.is_control()||*c=='\n').take(500).collect::<String>(),"status":status}))}).collect();},
            Some("agent_message_chunk" | "user_message_chunk") => self.last_public_text_at = Some(now()),
            Some("tool_call" | "tool_call_update") => {
                if let (Some(id), Some(status)) = (update["toolCallId"].as_str().filter(|s| s.len()<=256), update["status"].as_str().filter(|s| matches!(*s,"pending"|"in_progress"|"completed"|"failed"))) {
                    self.latest_tool_status = Some(status.into());
                    if matches!(status,"completed"|"failed") { self.active_tools.remove(id); }
                    else if self.active_tools.len()<128 { self.active_tools.insert(id.into()); }
                    // Record only sanitized tool title/kind/status; never toolCallId, rawInput, arguments or file contents.
                    let clean_str = |s: &str, max: usize| -> String {
                        s.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
                    };
                    let title = update["title"].as_str().map(|s| clean_str(s, 120)).filter(|s| !s.is_empty());
                    let kind = update["kind"].as_str().map(|s| clean_str(s, 40)).filter(|s| !s.is_empty());
                    let at = now();
                    if let Some(existing) = self.recent_tools.iter_mut().find(|t| t.id == id) {
                        if let Some(t) = title { existing.title = t; }
                        if let Some(k) = kind { existing.kind = Some(k); }
                        existing.status = status.into();
                        existing.updated_at = at;
                    } else {
                        let fallback_title = title.or_else(|| kind.clone()).unwrap_or_else(|| "Tool".into());
                        self.recent_tools.push(ToolActivity {
                            id: id.into(),
                            title: fallback_title,
                            kind,
                            status: status.into(),
                            updated_at: at,
                        });
                        if self.recent_tools.len() > 8 {
                            self.recent_tools.remove(0);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    fn view(&self, pending: bool, connected: bool) -> Value {
        // Never expose toolCallId, tool arguments, file contents or credentials.
        let recent_tools: Vec<Value> = self
            .recent_tools
            .iter()
            .map(|t| json!({"title": t.title, "kind": t.kind, "status": t.status, "updatedAt": t.updated_at}))
            .collect();
        let thought = if self.thought_text.trim().is_empty() {
            Value::Null
        } else {
            json!(self.thought_text)
        };
        json!({"publicPlan":self.public_plan,"thoughtText":thought,"recentTools":recent_tools,"replyId":self.reply_id,"processingObservedAt":self.processing_at,"phase":self.phase,"lastNativeEventAt":self.last_native_event_at,"lastPublicTextAt":self.last_public_text_at,"activeTools":self.active_tools.len(),"latestToolStatus":self.latest_tool_status,"promptPending":pending,"transportConnected":connected,"observationBasis":"ACP_CONNECTION_AND_EVENTS_NOT_TASK_SUCCESS","automaticRetry":false})
    }
}
struct Permission {
    native: Value,
    session: String,
    generation: i64,
    options: Vec<Value>,
    attempted: bool,
}
struct Client {
    agent: &'static AcpAgent,
    host_session: Weak<Mutex<crate::host_application::Session>>,
    permission_mode: String,
    rpc: Arc<rpc::Rpc>,
    epoch: String,
    sessions: Mutex<HashMap<String, Live>>,
    permissions: Mutex<HashMap<String, Permission>>,
    gate: Mutex<()>,
    capabilities: Value,
}
pub(crate) fn executable() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("AGBRIO_AGY_EXECUTABLE") {
        let path = PathBuf::from(path);
        if !path.is_absolute() || !path.is_file() {
            return Err("ANTIGRAVITY_CLI_EXPLICIT_PATH_INVALID".into());
        }
        return std::fs::canonicalize(path)
            .map_err(|_| "ANTIGRAVITY_CLI_EXPLICIT_PATH_INVALID".into());
    }
    let path = None::<PathBuf>
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("agy/bin/agy.exe"))
        })
        .ok_or("ANTIGRAVITY_CLI_NOT_INSTALLED")?;
    // The standard agy installer may be owner-directed to another drive. Resolve
    // its executable via PATH only; never run a shell or download a replacement.
    if path.is_absolute() && path.is_file() {
        return std::fs::canonicalize(path).map_err(|_| "ANTIGRAVITY_CLI_NOT_INSTALLED".into());
    }
    let mut paths = std::env::var_os("PATH").into_iter().collect::<Vec<_>>();
    #[cfg(windows)]
    {
        if let Ok(environment) =
            winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey("Environment")
        {
            if let Ok(path) = environment.get_value::<String, _>("Path") {
                paths.push(path.into());
            }
        }
    }
    // Where Windows' own installer puts a command, even before a new PATH reaches this process.
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        paths.push(PathBuf::from(local).join("Microsoft/WinGet/Links").into());
    }
    for paths in paths {
        for p in std::env::split_paths(&paths) {
            let candidate = p.join(if cfg!(windows) { "agy.exe" } else { "agy" });
            if p.is_absolute() && candidate.is_file() {
                return std::fs::canonicalize(candidate)
                    .map_err(|_| "ANTIGRAVITY_CLI_NOT_INSTALLED".into());
            }
        }
    }
    Err("ANTIGRAVITY_CLI_NOT_INSTALLED".into())
}
/// A fixed catalog for one test thread, so no test runs the installed agy.
#[cfg(test)]
thread_local!(static TEST_LAUNCH: std::cell::RefCell<Option<(PathBuf, Vec<String>)>> = const { std::cell::RefCell::new(None) });
#[cfg(test)]
thread_local!(static TEST_MODELS: std::cell::RefCell<Option<Value>> = const { std::cell::RefCell::new(None) });
pub(crate) fn models() -> Result<Value, String> {
    #[cfg(test)]
    if let Some(v) = TEST_MODELS.with(|v| v.borrow().clone()) {
        return Ok(v);
    }
    use std::sync::OnceLock;
    static CACHE: OnceLock<Mutex<Option<(Instant, Value)>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .map_err(|_| "ANTIGRAVITY_MODEL_CATALOG_UNAVAILABLE")?;
    if let Some((at, v)) = cache.as_ref() {
        if at.elapsed() < Duration::from_secs(60) {
            let mut result=v.clone();result["creationDefaults"]=defaults::discovery()?;return Ok(result);
        }
    }
    let mut cmd = Command::new(executable()?);
    cmd.arg("models")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn().map_err(|_| "ANTIGRAVITY_CLI_UNAVAILABLE")?;
    let stdout = child
        .stdout
        .take()
        .ok_or("ANTIGRAVITY_MODEL_CATALOG_UNAVAILABLE")?;
    let reader = std::thread::spawn(move || {
        let mut raw = Vec::new();
        let _ = stdout.take(65537).read_to_end(&mut raw);
        raw
    });
    let deadline = Instant::now() + Duration::from_secs(15);
    let success = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let raw = reader
        .join()
        .map_err(|_| "ANTIGRAVITY_MODEL_CATALOG_UNAVAILABLE")?;
    if !success || raw.len() > 65536 {
        return Err("ANTIGRAVITY_MODEL_CATALOG_UNAVAILABLE".into());
    }
    let mut rows = Vec::new();
    for line in String::from_utf8(raw)
        .map_err(|_| "ANTIGRAVITY_MODEL_CATALOG_INVALID")?
        .lines()
    {
        let Some((id, label)) = line.split_once('\t') else {
            continue;
        };
        if id.is_empty()
            || id.len() > 200
            || !id.bytes().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b':' | b'[' | b']')
            })
        {
            return Err("ANTIGRAVITY_MODEL_CATALOG_INVALID".into());
        }
        let effort = id
            .rsplit('-')
            .next()
            .filter(|v| matches!(*v, "low" | "medium" | "high" | "xhigh" | "max"));
        rows.push(json!({"model":id,"displayName":label,"supportedReasoningEfforts":effort.map(|e|vec![json!({"reasoningEffort":e})]).unwrap_or_default()}));
    }
    if rows.is_empty() || rows.len() > 200 {
        return Err("ANTIGRAVITY_MODEL_CATALOG_UNAVAILABLE".into());
    }
    let v = json!({"models":rows,"selection":"NATIVE_MODEL_VARIANT","startsModelTurn":false});
    *cache = Some((Instant::now(), v.clone()));
    let mut result=v;result["creationDefaults"]=defaults::discovery()?;Ok(result)
}
pub(crate) fn preflight(model: Option<&str>, effort: Option<&str>) -> Result<(), String> {
    let catalog = models()?;
    if model.is_none() && effort.is_some() {
        return Err("ANTIGRAVITY_MODEL_REQUIRED".into());
    }
    if let Some(model) = model {
        let row = catalog["models"]
            .as_array()
            .and_then(|a| a.iter().find(|v| v["model"] == model))
            .ok_or("ANTIGRAVITY_MODEL_UNAVAILABLE")?;
        if let Some(effort) = effort {
            if !row["supportedReasoningEfforts"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v["reasoningEffort"] == effort))
            {
                return Err("ANTIGRAVITY_EFFORT_UNAVAILABLE".into());
            }
        }
    }
    Ok(())
}
fn service(core: &RouterCore) -> Result<Arc<Service>, String> {
    Ok(core
        .session
        .lock()
        .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
        .antigravity
        .clone())
}
fn observed_client(core:&RouterCore,agent:&AcpAgent)->Result<Option<Arc<Client>>,String>{
 let service=service(core)?;
 let slot=service.slot(agent).lock().map_err(|_|"ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
 Ok(slot.as_ref().filter(|c|!c.rpc.closed()).cloned())
}
fn hello() -> Value {
    json!({"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"Starling","version":crate::app_control::version()}})
}
/// Starts an app once and asks whether it speaks the protocol. No conversation, no model.
pub(crate) fn speaks_acp(command: Command) -> Result<(), String> {
    let rpc = rpc::Rpc::start_owned(command, Arc::new(|_| {})).map_err(|_| "ADDED_AGENT_NOT_STARTED")?;
    let (_, answer) = rpc.begin("initialize", hello()).map_err(|_| "ADDED_AGENT_NOT_ACP")?;
    match answer.recv_timeout(Duration::from_secs(60)) {
        Ok(Ok(init)) if init["protocolVersion"] == 1 => Ok(()),
        _ => Err("ADDED_AGENT_NOT_ACP".into()),
    }
}
/// A changed or removed app lets go of the process it was started with, unless it is working.
pub(crate) fn let_go(core: &RouterCore, agent: &AcpAgent) {
    let _ = unload_idle(core, agent, 0);
}
fn client(core: &RouterCore, agent: &'static AcpAgent) -> Result<Arc<Client>, String> {
    let service = service(core)?;
    let mut slot = service
        .slot(agent)
        .lock()
        .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
    if let Some(c) = slot.as_ref().filter(|c| !c.rpc.closed()) {
        return Ok(c.clone());
    }
    // A failed startup must remain retryable, without leaving a live ACP client
    // whose native MCP tool discovery was cached while Host was restarting.
    if is_agy(agent) {
        mcp_readiness::check(&native_mcp_servers()?)?;
    }
    let target: Arc<Mutex<Weak<Client>>> = Arc::new(Mutex::new(Weak::new()));
    let weak = target.clone();
    let store = Arc::downgrade(&core.store);
    let permission_mode = if is_agy(agent) { core.store.antigravity_permission_mode()? } else { "ASK".into() };
    let start = if is_agy(agent) { rpc::Rpc::start } else { rpc::Rpc::start_owned };
    let rpc = start(
        launch(agent, &permission_mode)?,
        Arc::new(move |event| {
            let c = weak.lock().ok().and_then(|v| v.upgrade());
            if let (Some(c), Some(store)) = (c, store.upgrade()) {
                c.event(&store, event);
            }
        }),
    )?;
    let init=rpc.request("initialize",hello())?;
    if init["protocolVersion"] != 1 {
        return Err("ANTIGRAVITY_PROTOCOL_UNSUPPORTED".into());
    }
    if is_agy(agent) {
        authenticate_cached(&rpc, &init)?;
    }
    let c = Arc::new(Client {
        agent,
        host_session:Arc::downgrade(&core.session),
        permission_mode,
        rpc,
        epoch: uuid::Uuid::new_v4().to_string(),
        sessions: Mutex::new(HashMap::new()),
        permissions: Mutex::new(HashMap::new()),
        gate: Mutex::new(()),
        capabilities: init["agentCapabilities"].clone(),
    });
    *target
        .lock()
        .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")? = Arc::downgrade(&c);
    *slot = Some(c.clone());
    let weak_client = Arc::downgrade(&c);
    let weak_store = Arc::downgrade(&core.store);
    std::thread::spawn(move || {
        let mut idle_sleep = Duration::from_secs(5);
        loop {
            std::thread::sleep(idle_sleep);
            let (Some(client), Some(store)) = (weak_client.upgrade(), weak_store.upgrade()) else { break };
            if client.rpc.closed() { break; }
            let active = client.refresh_pending_observations(&store);
            idle_sleep = if active { Duration::from_secs(5) } else { Duration::from_secs(15) };
        }
    });
    Ok(c)
}
/// The app's own ACP command, from the fixed table or as the owner typed it on this computer.
/// Nothing a caller sends becomes part of it.
fn launch(agent: &AcpAgent, permission_mode: &str) -> Result<Command, String> {
    if is_agy(agent) {
        let mut cmd = Command::new(executable()?);
        cmd.args(agent.args);
        configure_permissions(&mut cmd, permission_mode)?;
        return Ok(cmd);
    }
    #[cfg(test)]
    if let Some((program, args)) = TEST_LAUNCH.with(|v| v.borrow().clone()) {
        let mut cmd = Command::new(program);
        cmd.args(args);
        return Ok(cmd);
    }
    let mut cmd = crate::agent_setup::program(agent.program)?;
    cmd.args(agent.args);
    Ok(cmd)
}
/// `-32000` is the protocol's "sign in first". The sign-in itself stays in the app.
fn explain(agent: &AcpAgent, code: String) -> String {
    if !is_agy(agent) && code.ends_with(":-32000") { "AGENT_LOGIN_REQUIRED".into() } else { code }
}
// Initialize alone does not resolve native cached auth. AGY's first auth pass
// may skip MCP reload before the account is ready; finish it before session
// initialization. Explicit mcpServers plus native per-session workers below
// are also required; authentication alone does not reload the skipped plugin.
// Native agy retains all credentials and handles its configured MCP OAuth.
fn authenticate_cached(rpc:&rpc::Rpc, init:&Value)->Result<(),String>{
    let Some(methods)=init["authMethods"].as_array().filter(|m|!m.is_empty()) else{return Ok(());};
    let selected=std::env::var("AGBRIO_AGY_AUTH_METHOD").unwrap_or_else(|_|"oauth-personal".into());
    if !methods.iter().any(|m|m["id"]==selected){return Err("ANTIGRAVITY_NATIVE_AUTH_METHOD_UNAVAILABLE".into());}
    rpc.request("authenticate",json!({"methodId":selected})).map_err(|_|"ANTIGRAVITY_NATIVE_LOGIN_REQUIRED")?;
    Ok(())
}
// Forward only the enabled native Starling endpoint. Native AGY owns OAuth;
// neither credential stores nor configured authorization headers are copied.
fn native_mcp_servers() -> Result<Value,String> {
    let home=std::env::var_os("USERPROFILE").or_else(||std::env::var_os("HOME"))
        .ok_or("ANTIGRAVITY_NATIVE_CONFIG_UNAVAILABLE")?;
    let path=std::path::PathBuf::from(home).join(".gemini/config/mcp_config.json");
    let bytes=match std::fs::read(path){Ok(v)=>v,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(json!([])),Err(_)=>return Err("ANTIGRAVITY_NATIVE_CONFIG_UNAVAILABLE".into())};
    let config:Value=serde_json::from_slice(&bytes).map_err(|_|"ANTIGRAVITY_NATIVE_CONFIG_INVALID")?;
    configured_mcp_servers(&config)
}
fn configured_mcp_servers(config:&Value)->Result<Value,String>{
    let Some(entry)=["/mcpServers/starling","/mcpServers/agbrio"].iter().filter_map(|key|config.pointer(key)).find(|e|e.is_object()) else{return Ok(json!([]))};
    if entry["disabled"]==true{return Ok(json!([]))}
    if entry.get("command").is_some(){
        let root=crate::storage_layout::app_root()?;let home=root.parent().ok_or("ANTIGRAVITY_PROXY_NOT_ACTIVATED")?;
        return proxy_config::configured(entry,&home.join("mcp-proxy/bridge.json"));
    }
    let url=entry["serverUrl"].as_str().or_else(||entry["url"].as_str()).ok_or("ANTIGRAVITY_AGBRIO_MCP_HTTP_REQUIRED")?;
    let parsed=url::Url::parse(url).map_err(|_|"ANTIGRAVITY_AGBRIO_MCP_ENDPOINT_INVALID")?;
    if !matches!(parsed.scheme(),"http"|"https") || !parsed.username().is_empty() || parsed.password().is_some() || parsed.query().is_some() || parsed.fragment().is_some(){return Err("ANTIGRAVITY_AGBRIO_MCP_ENDPOINT_INVALID".into())}
    Ok(json!([{"type":"http","name":"starling","url":url,"headers":[]}]))
}
/// The connection an app gets at the start of a session. The others keep the one in their own settings.
fn mcp_servers(agent: &AcpAgent) -> Result<Value, String> {
    if is_agy(agent) { native_mcp_servers() } else { Ok(json!([])) }
}
/// The protocol names what an option is for in `category`; the id is the app's own.
fn config_option<'a>(config: &'a Value, category: &str) -> Option<&'a Value> {
    let options = config["configOptions"].as_array()?;
    options.iter().find(|o| o["category"] == category).or_else(|| options.iter().find(|o| o["id"] == category))
}
/// `(value, name)` of a select option, whose choices may be grouped.
fn choices(option: &Value) -> Vec<(&str, &str)> {
    let rows = option["options"].as_array().map(Vec::as_slice).unwrap_or_default();
    rows.iter()
        .flat_map(|row| row["options"].as_array().map(Vec::as_slice).unwrap_or(std::slice::from_ref(row)))
        .filter_map(|row| { let value = row["value"].as_str()?; Some((value, row["name"].as_str().unwrap_or(value))) })
        .collect()
}
fn offered<'a>(config: &'a Value, category: &str) -> Vec<(&'a str, &'a str)> {
    if let Some(option) = config_option(config, category) { return choices(option); }
    let (list, id) = match category { "model" => ("/models/availableModels", "modelId"), "mode" => ("/modes/availableModes", "id"), _ => return Vec::new() };
    config.pointer(list).and_then(Value::as_array).into_iter().flatten()
        .filter_map(|row| { let value = row[id].as_str()?; Some((value, row["name"].as_str().unwrap_or(value))) }).collect()
}
/// Asks the app for one of the choices it offered, and keeps only what it confirms.
fn choose(rpc: &rpc::Rpc, sid: &str, config: &Value, category: &str, value: &str) -> Result<Value, String> {
    if !offered(config, category).iter().any(|(id, _)| *id == value) { return Err("AGENT_OPTION_UNAVAILABLE".into()); }
    let mut next;
    if let Some(option) = config_option(config, category) {
        if option["currentValue"] == value { return Ok(config.clone()); }
        let changed = rpc.request("session/set_config_option", json!({"sessionId":sid,"configId":option["id"],"value":value}))?;
        next = merge_native_configuration(config, &changed);
        if config_option(&next, category).is_none_or(|option| option["currentValue"] != value) { return Err("AGENT_OPTION_UNCONFIRMED".into()); }
    } else {
        let (method, id) = if category == "model" { ("session/set_model", "modelId") } else { ("session/set_mode", "modeId") };
        rpc.request(method, json!({"sessionId":sid,id:value}))?;
        next = config.clone();
    }
    match category {
        "model" if next["models"].is_object() => next["models"]["currentModelId"] = json!(value),
        "mode" if next["modes"].is_object() => next["modes"]["currentModeId"] = json!(value),
        _ => {}
    }
    Ok(next)
}
/// Working modes for the reply form, whichever of the two ways the app describes them.
fn session_modes(config: &Value) -> Option<Value> {
    if config["modes"].is_object() { return Some(config["modes"].clone()); }
    let option = config_option(config, "mode")?;
    Some(json!({"currentModeId":option["currentValue"],"availableModes":choices(option).into_iter().map(|(id,name)|json!({"id":id,"name":name})).collect::<Vec<_>>()}))
}
fn model_rows(config: &Value) -> Vec<Value> {
    let efforts: Vec<_> = offered(config, "thought_level").into_iter().map(|(id, _)| json!({"reasoningEffort":id})).collect();
    offered(config, "model").into_iter().map(|(id, name)| json!({"model":id,"displayName":name,"supportedReasoningEfforts":efforts})).collect()
}
/// What each app offers is only known from a conversation, so the newest one answers for the next.
pub(crate) fn agent_models(core: &RouterCore, agent: &AcpAgent) -> Result<Value, String> {
    if is_agy(agent) { return models(); }
    let known = core.store.latest_managed_configuration(agent.id)?;
    Ok(json!({"models":known.as_ref().map(model_rows).unwrap_or_default(),"selection":"NATIVE_SESSION_OPTIONS","knownAfterFirstConversation":known.is_none(),"startsModelTurn":false}))
}
/// Ready to take a new conversation. Looks for the installed program and starts nothing.
pub(crate) fn available(agent: &AcpAgent) -> Result<(), String> {
    if is_agy(agent) { executable().map(|_| ()) } else { crate::agent_setup::program(agent.program).map(|_| ()) }
}
// Native configuration is the only model identity source; never infer from text.
fn config_model(config: &Value) -> Option<&str> {
    let options = config["configOptions"].as_array();
    let model = config
        .pointer("/models/currentModelId")
        .and_then(Value::as_str)
        .or_else(|| {
            options?
                .iter()
                .find(|o| o["category"] == "model" || o["id"] == "model")?["currentValue"]
                .as_str()
        })?;
    if model.is_empty() {
        None
    } else {
        Some(model)
    }
}
fn config_effort(config: &Value) -> Option<&str> {
    let effort = config["configOptions"]
        .as_array()?
        .iter()
        .find(|o| o["category"] == "thought_level" || o["id"] == "thought_level")?["currentValue"]
        .as_str()?;
    if effort.is_empty() {
        None
    } else {
        Some(effort)
    }
}
fn merge_native_configuration(base: &Value, patch: &Value) -> Value {
    let mut out = if base.is_object() {
        base.clone()
    } else {
        json!({})
    };
    for key in ["models", "configOptions", "modes"] {
        if let Some(v) = patch.get(key).filter(|v| !v.is_null()) {
            if key == "models" && v.is_object() && out.get("models").is_some_and(Value::is_object) {
                let mut merged = out["models"].clone();
                if let (Some(dst), Some(src)) = (merged.as_object_mut(), v.as_object()) {
                    for (mk, mv) in src {
                        if !mv.is_null() {
                            dst.insert(mk.clone(), mv.clone());
                        }
                    }
                }
                out["models"] = merged;
            } else {
                out[key] = v.clone();
            }
        }
    }
    out
}
fn apply_model_and_effort(
    rpc: &rpc::Rpc,
    sid: &str,
    base_cfg: &Value,
    observed_native: &Value,
    expected_model: Option<&str>,
    expected_effort: Option<&str>,
) -> Result<Value, String> {
    let mut cfg = merge_native_configuration(base_cfg, observed_native);
    if let Some(model) = expected_model {
        let native_model = config_model(observed_native);
        if native_model != Some(model) {
            let selected = rpc
                .request("session/set_model", json!({"sessionId": sid, "modelId": model}))
                .map_err(|_| "ANTIGRAVITY_NATIVE_MODEL_RESTORE_FAILED".to_string())?;
            if config_model(&selected).is_some_and(|m| m != model) {
                return Err("ANTIGRAVITY_NATIVE_MODEL_UNCONFIRMED".into());
            }
            cfg = merge_native_configuration(&cfg, &selected);
            if !cfg["models"].is_object() {
                cfg["models"] = json!({});
            }
            cfg["models"]["currentModelId"] = json!(model);
            if selected.get("configOptions").is_none() {
                if let Some(opts) = cfg["configOptions"].as_array_mut() {
                    for opt in opts.iter_mut() {
                        if opt["id"] == "model" || opt["category"] == "model" {
                            opt["currentValue"] = json!(model);
                        }
                    }
                }
            }
        }
    }
    if let Some(effort) = expected_effort {
        if config_effort(&cfg).is_some_and(|e| e != effort) {
            let updated = rpc
                .request(
                    "session/set_config_option",
                    json!({"sessionId": sid, "configId": "thought_level", "value": effort}),
                )
                .map_err(|_| "ANTIGRAVITY_NATIVE_EFFORT_UNCONFIRMED".to_string())?;
            cfg = merge_native_configuration(&cfg, &updated);
            if config_effort(&cfg) != Some(effort) {
                return Err("ANTIGRAVITY_NATIVE_EFFORT_UNCONFIRMED".into());
            }
        }
    }
    Ok(cfg)
}
fn runtime_configuration(config: &Value) -> Option<Value> {
    let model = config_model(config)?;
    let label = config.pointer("/models/availableModels").and_then(Value::as_array)
        .and_then(|a| a.iter().find(|v| v["modelId"] == model)).and_then(|v| v["name"].as_str())
        .or_else(|| offered(config, "model").into_iter().find(|(id, _)| *id == model).map(|(_, name)| name));
    let effort = config_effort(config);
    Some(json!({"model":model,"modelLabel":label,"effort":effort,"source":"NATIVE","observedAt":now()}))
}
pub(crate) fn observed_runtime(store: &RouterStore, key: &str) -> Option<Value> {
    let meta = store.managed_conversation(key).ok()?;
    if acp::split(key).is_none_or(|(agent, native)| agent.id != meta.provider || native != meta.native_id) { return None; }
    runtime_configuration(&meta.configuration)
}
fn configuration(v: &Value) -> Value {
    json!({"models":v["models"],"configOptions":v["configOptions"],"modes":v["modes"]})
}
impl Client {
    /// How this app reopens a conversation, or `None` when it only knows the ones it started itself.
    fn reopen(&self) -> Option<&'static str> {
        if is_agy(self.agent) || self.capabilities["loadSession"] == true { return Some("session/load"); }
        self.capabilities.pointer("/sessionCapabilities/resume").filter(|v| !v.is_null()).map(|_| "session/resume")
    }
    fn register(&self,store:&RouterStore,sid:&str,cwd:&str,config:Value)->Result<String,String>{self.register_mode(store,sid,cwd,config,true)}
    fn register_mode(
        &self,
        store: &RouterStore,
        sid: &str,
        cwd: &str,
        config: Value,
        watch:bool,
    ) -> Result<String, String> {
        if !acp::valid_native(sid) {
            return Err("ANTIGRAVITY_NATIVE_IDENTITY_INVALID".into());
        }
        let key = format!("{}{sid}", self.agent.prefix);
        if watch{store.enable_codex_watch(
            &key,
            &format!("新 {} 对话", self.agent.label),
            cwd,
            &WatchSnapshot {
                state: "IDLE".into(),
                turn_id: None,
                item_id: None,
                text: String::new(),
            },
        )?;
        }
        store.register_managed_conversation(&ManagedConversation {
            thread_id: key.clone(),
            native_id: sid.into(),
            provider: self.agent.id.into(),
            cwd: cwd.into(),
            epoch: self.epoch.clone(),
            configuration: config.clone(),
        })?;
        if let Some(runtime) = runtime_configuration(&config) {
            router_core::store::codex_watch::record_runtime(&key, cwd, runtime);
        }
        self.sessions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
            .insert(
                sid.into(),
                Live {
                    key: key.clone(),
                    cwd: cwd.into(),
                    active: None,
                    pending_steers: std::collections::VecDeque::new(),
                    configuration: config,
                    progress: Progress::default(),
                    replay: None,
                    replay_error: false,
                    last_used_at: now(),
                },
            );
        Ok(key)
    }
    fn unload_session(&self, store: &RouterStore, sid: &str) -> Result<bool, String> {
        // Letting go of a conversation that cannot be opened again would end it.
        if self.reopen().is_none() {
            return Ok(false);
        }
        let _gate = self
            .gate
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
        let key = {
            let sessions = self
                .sessions
                .lock()
                .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
            let Some(live) = sessions.get(sid) else {
                return Ok(false);
            };
            if live.is_busy() {
                return Ok(false);
            }
            live.key.clone()
        };
        if self
            .permissions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
            .values()
            .any(|p| p.session == sid)
        {
            return Ok(false);
        }
        if store.managed_next_queued(&key).ok().flatten().is_some() {
            return Ok(false);
        }
        let removed = self
            .sessions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
            .remove(sid)
            .is_some();
        drop(_gate);
        if removed && (is_agy(self.agent) || self.capabilities.pointer("/sessionCapabilities/close").is_some_and(|v| !v.is_null())) {
            let _ = self.rpc.request("session/close", json!({"sessionId": sid}));
        }
        Ok(removed)
    }
    fn ensure(&self, core: &RouterCore, key: &str) -> Result<String, String> {
        let meta = core.store.managed_conversation(key)?;
        if meta.provider != self.agent.id || format!("{}{}", self.agent.prefix, meta.native_id) != key {
            return Err("ANTIGRAVITY_TARGET_CHANGED".into());
        }
        let _gate = self
            .gate
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
        if let Some(live) = self
            .sessions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
            .get_mut(&meta.native_id)
        {
            live.last_used_at = now();
            return Ok(meta.native_id);
        }
        let reopen = self.reopen().ok_or("AGENT_CANNOT_REOPEN")?;
        // Loading the exact native conversation replays its history, never a prompt.
        // Reject a native ownership/load failure; there is no takeover or clone path.
        let desired_model = config_model(&meta.configuration).map(str::to_owned);
        let desired_effort = config_effort(&meta.configuration).map(str::to_owned);
        let stored_config = meta.configuration.clone();
        self.register_mode(&core.store, &meta.native_id, &meta.cwd, stored_config.clone(),false)?;
        self.sessions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
            .get_mut(&meta.native_id)
            .ok_or("ANTIGRAVITY_TARGET_CHANGED")?
            .replay = Some(Vec::new());
        let loaded = match self.rpc.request(
            reopen,
            json!({"sessionId":meta.native_id,"cwd":meta.cwd,"mcpServers":mcp_servers(self.agent)?}),
        ) {
            Ok(v) => v,
            Err(code) => {
                self.sessions
                    .lock()
                    .ok()
                    .map(|mut s| s.remove(&meta.native_id));
                return Err(Some(explain(self.agent, code)).filter(|code| code == "AGENT_LOGIN_REQUIRED").unwrap_or_else(|| "ANTIGRAVITY_NATIVE_LOAD_UNAVAILABLE".into()));
            }
        };
        let observed_on_load = configuration(&loaded);
        let restored = if is_agy(self.agent) {
            apply_model_and_effort(
                &self.rpc,
                &meta.native_id,
                &stored_config,
                &observed_on_load,
                desired_model.as_deref(),
                desired_effort.as_deref(),
            )
        } else {
            // A model the app no longer offers is not a reason to lose the conversation; what runs is shown.
            let mut cfg = merge_native_configuration(&stored_config, &observed_on_load);
            for (category, wanted) in [("model", desired_model.as_deref()), ("thought_level", desired_effort.as_deref())] {
                if let Some(next) = wanted.and_then(|value| choose(&self.rpc, &meta.native_id, &cfg, category, value).ok()) { cfg = next; }
            }
            Ok(cfg)
        };
        let confirmed_cfg = match restored {
            Ok(cfg) => cfg,
            Err(err) => {
                // Never silently fall back to the default model; record the actual native
                // runtime if observed, unload the mismatched session, and fail closed.
                if config_model(&observed_on_load).is_some() {
                    let actual_cfg = merge_native_configuration(&stored_config, &observed_on_load);
                    let mut updated_meta = meta.clone();
                    updated_meta.epoch = self.epoch.clone();
                    updated_meta.configuration = actual_cfg.clone();
                    let _ = core.store.register_managed_conversation(&updated_meta);
                    if let Some(runtime) = runtime_configuration(&actual_cfg) {
                        router_core::store::codex_watch::record_runtime(&key, &meta.cwd, runtime);
                    }
                }
                self.sessions
                    .lock()
                    .ok()
                    .map(|mut s| s.remove(&meta.native_id));
                return Err(err);
            }
        };
        if let Ok(mut sessions) = self.sessions.lock() {
            if let Some(live) = sessions.get_mut(&meta.native_id) {
                live.configuration = confirmed_cfg.clone();
            }
        }
        let mut updated_meta = meta.clone();
        updated_meta.epoch = self.epoch.clone();
        updated_meta.configuration = confirmed_cfg.clone();
        core.store.register_managed_conversation(&updated_meta)?;
        if let Some(runtime) = runtime_configuration(&confirmed_cfg) {
            router_core::store::codex_watch::record_runtime(&key, &meta.cwd, runtime);
        }
        let (replay, invalid) = self
            .sessions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
            .get_mut(&meta.native_id)
            .map(|s| (s.replay.take(), s.replay_error))
            .ok_or("ANTIGRAVITY_NATIVE_HISTORY_UNCONFIRMED")?;
        // Reopening does not have to replay. Without a replay the messages kept here stay.
        if !is_agy(self.agent) && (invalid || replay.as_ref().is_none_or(Vec::is_empty)) {
            return Ok(meta.native_id);
        }
        if invalid {
            self.sessions
                .lock()
                .ok()
                .map(|mut s| s.remove(&meta.native_id));
            return Err("ANTIGRAVITY_NATIVE_HISTORY_LIMIT".into());
        }
        let replay = replay.ok_or("ANTIGRAVITY_NATIVE_HISTORY_UNCONFIRMED")?;
        if let Err(error) = core
            .store
            .replace_managed_history(&key, &self.epoch, &replay)
        {
            self.sessions
                .lock()
                .ok()
                .map(|mut s| s.remove(&meta.native_id));
            return Err(error);
        }
        Ok(meta.native_id)
    }
    // A pending native prompt on the live ACP connection remains executing even
    // when a tool produces no text for minutes. This checks connection ownership,
    // not model progress, and never retries or synthesizes completion.
    fn refresh_pending_observations(&self, store: &RouterStore) -> bool {
        if self.rpc.closed() { return false; }
        let sessions = self.sessions.lock().ok().map(|s| s.iter().filter(|(_,v)|v.active.is_some())
            .map(|(id,_)|id.clone()).collect::<Vec<_>>()).unwrap_or_default();
        let has_active = !sessions.is_empty();
        for sid in sessions {
            let waiting = self.permissions.lock().ok().is_some_and(|p|p.values().any(|p|p.session == sid));
            let _ = self.snapshot(store, &sid, if waiting { "ACTION_REQUIRED" } else { "RUNNING" });
        }
        has_active
    }
    fn snapshot(&self, store: &RouterStore, sid: &str, state: &str) -> Result<(), String> {
        let sessions = self
            .sessions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
        let live = sessions.get(sid).ok_or("ANTIGRAVITY_TARGET_CHANGED")?;
        // Completion may win the race with the periodic pending observation.
        if matches!(state, "RUNNING" | "ACTION_REQUIRED") && live.active.is_none() { return Ok(()); }
        let w = store.send_chat_context(&live.key)?;
        if !w.enabled{return Ok(())}
        let messages = store.managed_public_history(&live.key, None)?;
        let active_item = live.active.as_ref().map(|a| a.agent_message.as_str());
        let last = messages["messages"].as_array().and_then(|a| {
            a.iter().rev().find(|m| m["role"] == "assistant"
                && active_item.is_none_or(|id| m["id"] == id))
        });
        store.record_codex_watch(
            &live.key,
            w.generation,
            &WatchSnapshot {
                state: state.into(),
                turn_id: active_item.map(|id| format!("managed:{id}"))
                    .or_else(|| last.and_then(|m| m["turnId"].as_str()).map(str::to_owned)),
                item_id: last.and_then(|m| m["id"].as_str()).map(str::to_owned),
                text: last
                    .and_then(|m| m["text"].as_str())
                    .unwrap_or_default()
                    .chars()
                    .take(6000)
                    .collect(),
            },
        )?;
        Ok(())
    }
    fn event(&self, store: &RouterStore, event: Value) {
        if event["method"] == "agbrio/disconnected" {
            if let Ok(s) = self.sessions.lock() {
                for live in s.values() {
                    if let Some(active) = &live.active {
                        crate::watch_chat::settle_watch_reply_durable(
                            store,
                            &active.reply,
                            "UNKNOWN",
                            None,
                            Some("ANTIGRAVITY_NATIVE_DISCONNECTED_UNCONFIRMED"),
                        );
                    }
                    for steer in &live.pending_steers {
                        crate::watch_chat::settle_watch_reply_durable(
                            store,
                            &steer.reply,
                            "UNKNOWN",
                            None,
                            Some("ANTIGRAVITY_NATIVE_DISCONNECTED_UNCONFIRMED"),
                        );
                    }
                    if let Ok(w) = store.send_chat_context(&live.key) {
                        let _ = store.codex_watch_unavailable_reason(
                            &live.key,
                            w.generation,
                            "ANTIGRAVITY_NATIVE_DISCONNECTED_UNCONFIRMED",
                        );
                    }
                }
            }
            return;
        }
        if event["method"] == "session/request_permission" {
            let Some(sid) = event["params"]["sessionId"].as_str() else {
                let _ = self.rpc.decline(&event["id"]);
                return;
            };
            let target = self
                .sessions
                .lock()
                .ok()
                .and_then(|s| s.get(sid).map(|v| v.key.clone()));
            let Some(key) = target else {
                let _ = self
                    .rpc
                    .answer(&event["id"], json!({"outcome":{"outcome":"cancelled"}}));
                return;
            };
            if let Ok(w) = store.send_chat_context(&key) {
                let id = uuid::Uuid::new_v4().to_string();
                let options = event["params"]["options"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                if let Ok(mut p) = self.permissions.lock() {
                    p.insert(
                        id.clone(),
                        Permission {
                            native: event["id"].clone(),
                            session: sid.into(),
                            generation: w.generation,
                            options,
                            attempted: false,
                        },
                    );
                }
                let _ = self.snapshot(store, sid, "ACTION_REQUIRED");
                let _=store.notify_antigravity_event(&key,w.generation,w.snapshot.turn_id.as_deref().unwrap_or(""),"QUESTION","ACTION_REQUIRED",Some(&id),now());
            }
            return;
        }
        if event["method"] != "session/update" {
            if event.get("id").is_some() {
                let _ = self.rpc.decline(&event["id"]);
            }
            return;
        }
        let Some(sid) = event["params"]["sessionId"].as_str() else {
            return;
        };
        let update = &event["params"]["update"];
        if let Ok(mut sessions) = self.sessions.lock() {
            if let Some(live) = sessions.get_mut(sid).filter(|l|l.active.is_some()) { live.progress.observe(update); }
        }
        let target = self.sessions.lock().ok().and_then(|s| {
            s.get(sid).map(|v| {
                (
                    v.key.clone(),
                    v.cwd.clone(),
                    v.active.as_ref().map(|a| {
                        (
                            a.agent_message.clone(),
                            a.user_message.clone(),
                            a.control.clone(),
                        )
                    }),
                )
            })
        });
        let Some((key, cwd, active)) = target else {
            return;
        };
        match update["sessionUpdate"].as_str() {
            Some("config_option_update" | "current_mode_update") => {
                let confirmed = self.sessions.lock().ok().and_then(|mut s| {
                    let live = s.get_mut(sid)?;
                    if update["configOptions"].is_array() {
                        live.configuration = merge_native_configuration(&live.configuration, &json!({"configOptions":update["configOptions"]}));
                    }
                    if let Some(mode) = update["currentModeId"].as_str().filter(|_| live.configuration["modes"].is_object()) {
                        live.configuration["modes"]["currentModeId"] = json!(mode);
                    }
                    Some(live.configuration.clone())
                });
                if let (Some(config), Ok(mut meta)) = (confirmed, store.managed_conversation(&key)) {
                    if meta.epoch == self.epoch {
                        if let Some(runtime) = runtime_configuration(&config) {
                            router_core::store::codex_watch::record_runtime(&key, &cwd, runtime);
                        }
                        meta.configuration = config;
                        let _ = store.register_managed_conversation(&meta);
                    }
                }
            }
            Some("session_info_update") => {
                if let Some(title) = update["title"].as_str().filter(|v| {
                    !v.trim().is_empty()
                        && v.chars().count() <= 120
                        && !v.chars().any(char::is_control)
                }) {
                    if let Ok(w) = store.send_chat_context(&key) {
                        let _ = store.refresh_codex_watch_label(&key, w.generation, &cwd, title);
                    }
                }
            }
            Some(kind @ ("agent_message_chunk" | "user_message_chunk")) => {
                let role = if kind == "agent_message_chunk" {
                    "assistant"
                } else {
                    "user"
                };
                if let Some(text) = update["content"]["text"].as_str() {
                    if role == "assistant" {
                        if let Some((id, submitted)) = self.sessions.lock().ok().and_then(|s| {
                            s.get(sid).and_then(|l| {
                                l.active
                                    .as_ref()
                                    .map(|a| (a.user_message.clone(), a.user_text.clone()))
                            })
                        }) {
                            if store.managed_public_history(&key, None).ok().and_then(|v| {
                                v["messages"]
                                    .as_array()
                                    .map(|a| a.iter().any(|v| v["id"] == id))
                            }) != Some(true)
                            {
                                let _ = store.managed_append_text(
                                    &key,
                                    &self.epoch,
                                    &id,
                                    "user",
                                    &submitted,
                                );
                            }
                        }
                    }
                    if active.is_none() {
                        if let Ok(mut sessions) = self.sessions.lock() {
                            if let Some(live) = sessions.get_mut(sid) {
                                if live.replay_error {
                                    return;
                                }
                                let Some(replay) = live.replay.as_mut() else {
                                    return;
                                };
                                let bytes: usize = replay.iter().map(|(_, t)| t.len()).sum();
                                if bytes + text.len() > 8 * 1024 * 1024
                                    || replay.len() > 10000
                                    || replay.last().is_some_and(|(r, t)| {
                                        r == role && t.len() + text.len() > 500000
                                    })
                                {
                                    live.replay_error = true;
                                    return;
                                }
                                if let Some((r, t)) = replay.last_mut().filter(|(r, _)| r == role) {
                                    let _ = r;
                                    t.push_str(text);
                                } else {
                                    replay.push((role.into(), text.into()));
                                }
                            }
                        }
                        return;
                    }
                    let id = active
                        .as_ref()
                        .map(|(agent, user, _)| {
                            if role == "assistant" {
                                agent.clone()
                            } else {
                                user.clone()
                            }
                        })
                        .unwrap_or_else(|| format!("acp-history:{}", uuid::Uuid::new_v4()));
                    if store
                        .managed_append_text(&key, &self.epoch, &id, role, text)
                        .is_err()
                    {
                        if let Ok(w) = store.send_chat_context(&key) {
                            let _ = store.codex_watch_unavailable_reason(
                                &key,
                                w.generation,
                                "ANTIGRAVITY_PUBLIC_MESSAGE_UNCONFIRMED",
                            );
                        }
                        return;
                    }
                }
                if active.is_some() {
                    let _ = self.snapshot(store, sid, "RUNNING");
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn catalog(
    core: &RouterCore,
) -> Result<crate::host_application::ExistingCodexThreadCatalog, String> {
    let mut all = crate::host_application::ExistingCodexThreadCatalog { threads: Vec::new(), complete: true };
    let mut failure = "ANTIGRAVITY_SERVICE_UNAVAILABLE_READ_ONLY".to_string();
    let mut read = false;
    // Only the apps already running are asked; none is started to fill a list.
    for agent in acp::all() {
        let Some(client) = observed_client(core, agent)? else { continue };
        match client_catalog(&client) {
            Ok(rows) => { read = true; all.complete &= rows.complete; all.threads.extend(rows.threads); }
            Err(code) => failure = code,
        }
    }
    if read { Ok(all) } else { Err(failure) }
}
fn client_catalog(c: &Client) -> Result<crate::host_application::ExistingCodexThreadCatalog, String> {
    if c.capabilities
        .pointer("/sessionCapabilities/list")
        .is_none()
    {
        return Err("ANTIGRAVITY_NATIVE_LIST_UNSUPPORTED".into());
    }
    let mut threads = Vec::new();
    let mut cursor: Option<String> = None;
    let mut seen = std::collections::HashSet::new();
    for _ in 0..10 {
        let v = c.rpc.request("session/list", json!({"cursor":cursor}))?;
        let rows = v["sessions"]
            .as_array()
            .filter(|a| a.len() <= 1000)
            .ok_or("ANTIGRAVITY_NATIVE_CATALOG_INVALID")?;
        for row in rows {
            let sid = row["sessionId"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() < 240 && !s.chars().any(char::is_control))
                .ok_or("ANTIGRAVITY_NATIVE_IDENTITY_INVALID")?;
            let cwd = row["cwd"]
                .as_str()
                .filter(|d| std::path::Path::new(d).is_absolute())
                .ok_or("ANTIGRAVITY_NATIVE_ROOT_INVALID")?;
            if !seen.insert(sid.to_string()) {
                continue;
            }
            let label = row["title"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("未命名 {} 对话", c.agent.label));
            threads.push(crate::host_application::ExistingCodexThreadCandidate {
                id: format!("{}{sid}", c.agent.prefix),
                label: label.chars().take(120).collect(),
                preview: Some(c.agent.label.into()),
                updated_at: None,
                project_provenance: Some(cwd.into()),
                recency_at: None,
                project_id: None,
                project_label: None,
                project_status: "PROJECTLESS".into(),
            });
        }
        cursor = v["nextCursor"].as_str().map(str::to_owned);
        if cursor.is_none() {
            return Ok(crate::host_application::ExistingCodexThreadCatalog {
                threads,
                complete: true,
            });
        }
    }
    Ok(crate::host_application::ExistingCodexThreadCatalog {
        threads,
        complete: false,
    })
}
pub(crate) fn enable(core: &RouterCore, key: &str) -> Result<(), String> {
    let (agent, sid) = acp::split(key).ok_or("ANTIGRAVITY_NATIVE_IDENTITY_INVALID")?;
    if core.store.send_chat_context(key).is_ok() {
        client(core, agent)?.ensure(core, key)?;
        return Ok(());
    }
    if core.store.managed_conversation(key).is_ok() {
        let meta = core.store.managed_conversation(key)?;
        let c = client(core, agent)?;
        c.register(&core.store, &meta.native_id, &meta.cwd, meta.configuration)?;
        c.sessions
            .lock()
            .ok()
            .map(|mut s| s.remove(&meta.native_id));
        c.ensure(core, key)?;
        return Ok(());
    }
    let row = catalog(core)?
        .threads
        .into_iter()
        .find(|r| r.id == key)
        .ok_or("ANTIGRAVITY_NATIVE_SESSION_NOT_FOUND")?;
    let c = client(core, agent)?;
    let cwd = row
        .project_provenance
        .ok_or("ANTIGRAVITY_NATIVE_ROOT_INVALID")?;
    c.register(&core.store, sid, &cwd, json!({}))?;
    c.sessions.lock().ok().map(|mut s| s.remove(sid));
    c.ensure(core, key)?;
    let w = core.store.send_chat_context(key)?;
    core.store
        .refresh_codex_watch_label(key, w.generation, &cwd, &row.label)?;
    Ok(())
}
fn apply_creation_label(store: &RouterStore, key: &str, label: Option<&str>) -> Result<(), String> {
    if let Some(label) = label {
        if label.trim().is_empty() || label.chars().count()>120 || label.chars().any(char::is_control) { return Err("WATCH_LABEL_INVALID".into()); }
        let w=store.send_chat_context(key)?;
        store.refresh_codex_watch_label(key,w.generation,&w.cwd,label)?;
    }
    Ok(())
}
pub(crate) fn progress(core: &RouterCore, key: &str) -> Option<Value> {
    // Observe the existing process only. No launch, native read or task mutation.
    let service=service(core).ok()?;
    let client=service.slot(agent_of(key).ok()?).lock().ok()?.clone()?;
    let sessions=client.sessions.lock().ok()?;
    let live=sessions.values().find(|v|v.key==key)?;
    Some(live.progress.view(live.is_busy(),!client.rpc.closed()))
}
pub(crate) fn create_empty(
    core: &RouterCore,
    agent: &'static AcpAgent,
    request: &str,
    directory: &str,
    model: Option<&str>,
    effort: Option<&str>,
) -> Result<Value, String> {
    create_empty_for(core, agent, request, directory, model, effort, None, false)
}
pub(crate) fn create_empty_for(
    core: &RouterCore,
    agent: &'static AcpAgent,
    request: &str,
    directory: &str,
    model: Option<&str>,
    effort: Option<&str>,
    label: Option<&str>,
    assistant: bool,
) -> Result<Value, String> {
    if label.is_some_and(|s|s.trim().is_empty()||s.chars().count()>120||s.chars().any(char::is_control)) { return Err("WATCH_LABEL_INVALID".into()); }
    let owner_default=if model.is_none()&&is_agy(agent){defaults::creation_model()?}else{None};
    let model=model.or(owner_default.as_deref());
    if is_agy(agent) {
        preflight(model, effort)?;
    }
    let c = client(core, agent)?;
    let created = match c.rpc.request("session/new", json!({"cwd":directory,"mcpServers":mcp_servers(agent)?})) {
        Ok(created) => created,
        Err(code) => {
            let code = explain(agent, code);
            drop(c);
            // Signing in happens in the app itself; the next attempt starts it afresh and sees it.
            if code == "AGENT_LOGIN_REQUIRED" { retire(&*service(core)?, agent); }
            return Err(code);
        }
    };
    let sid = created["sessionId"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 256)
        .ok_or("ANTIGRAVITY_NATIVE_IDENTITY_UNCONFIRMED")?;
    let mut offer = configuration(&created);
    if !is_agy(agent) {
        // Before anything is recorded: a model this app does not have never falls back to another.
        for (category, wanted) in [("model", model), ("thought_level", effort)] {
            if let Some(value) = wanted { offer = choose(&c.rpc, sid, &offer, category, value)?; }
        }
    }
    if assistant {
        core.store.checkpoint_assistant_created_chat(request,&json!({"provider":agent.id,"threadId":format!("{}{sid}",agent.prefix),"directory":directory,"firstMessageSent":false,"registration":"PENDING","automaticRetry":false}))?;
    } else {
        core.store
            .checkpoint_owner_conversation_created(request, sid)?;
    }
    let key = c.register(&core.store, sid, directory, offer)?;
    apply_creation_label(&core.store, &key, label)?;
    if let Some(model) = model.filter(|_| is_agy(agent)) {
        let selected = c.rpc.request(
            "session/set_model",
            json!({"sessionId":sid,"modelId":model}),
        )?;
        if selected
            .pointer("/models/currentModelId")
            .and_then(Value::as_str)
            .is_some_and(|m| m != model)
        {
            return Err("ANTIGRAVITY_NATIVE_MODEL_UNCONFIRMED".into());
        }
        let mut meta = core.store.managed_conversation(&key)?;
        meta.configuration["models"]["currentModelId"] = json!(model);
        if let Some(options) = selected["configOptions"].as_array() {
            meta.configuration["configOptions"] = json!(options);
        }
        core.store.register_managed_conversation(&meta)?;
        if let Ok(mut sessions) = c.sessions.lock() {
            if let Some(live) = sessions.get_mut(sid) {
                live.configuration = meta.configuration.clone();
            }
        }
        if let Some(runtime) = runtime_configuration(&meta.configuration) {
            router_core::store::codex_watch::record_runtime(&key, directory, runtime);
        }
        // The requested native variant encodes its advertised reasoning level. A
        // native rejection never falls back to a different model or first prompt.
    }
    let watch = core.store.send_chat_context(&key)?;
    Ok(
        json!({"threadId":key,"watch":watch,"nativeSessionId":sid,"firstMessageSent":false,"model":model,"effort":effort,"automaticRetry":false}),
    )
}
pub(crate) fn auto_continue_state(core:&RouterCore,key:&str)->Result<Value,String>{
 let svc=service(core)?;
 if !svc.slot(agent_of(key)?).lock().map_err(|_|"ANTIGRAVITY_SERVICE_UNAVAILABLE")?.as_ref().is_some_and(|c|!c.rpc.closed()){return Err("AUTO_CONTINUE_ADAPTER_NOT_LOADED".into())}
 state(core,key)
}
// Observe only an existing ACP client. Calling client() here would start a
// provider merely to render the watch list.
pub(crate) fn observe_watch(core:&RouterCore,w:&mut router_core::store::codex_watch::CodexWatch){
 let client=agent_of(&w.thread_id).ok().and_then(|agent|core.session.try_lock().ok().and_then(|s|s.antigravity.slot(agent).try_lock().ok().and_then(|c|c.clone())));
 let Some(c)=client.filter(|c|!c.rpc.closed())else{if w.snapshot.state=="RUNNING"{w.snapshot.state="UNKNOWN".into();}return};
 let Ok(sessions)=c.sessions.try_lock()else{return};
 let live=sessions.values().find(|s|s.key==w.thread_id);
 let Some(live)=live else{if w.snapshot.state=="RUNNING"{w.snapshot.state="UNKNOWN".into();}return};
 let permission=c.permissions.try_lock().ok().is_some_and(|p|p.values().any(|p|sessions.get(&p.session).is_some_and(|s|s.key==w.thread_id)));
 w.snapshot.state=if permission{"ACTION_REQUIRED".into()}else if live.is_busy(){"RUNNING".into()}else if w.snapshot.state=="RUNNING"{"IDLE".into()}else{w.snapshot.state.clone()};
 w.checked_at=now();
}
fn ensure_send_context(core:&RouterCore,key:&str)->Result<(),String>{
 if core.store.managed_conversation(key).is_ok(){return Ok(())}
 let (agent,sid)=acp::split(key).ok_or("CONVERSATION_NOT_FOUND")?;
 let row=catalog(core)?.threads.into_iter().find(|r|r.id==key).ok_or("CONVERSATION_NOT_FOUND")?;
 let cwd=row.project_provenance.ok_or("ANTIGRAVITY_NATIVE_ROOT_INVALID")?;
 core.store.register_managed_conversation(&ManagedConversation{thread_id:key.into(),native_id:sid.into(),provider:agent.id.into(),cwd,epoch:"native-catalog".into(),configuration:json!({})})
}
pub(crate) fn state(core: &RouterCore, key: &str) -> Result<Value, String> {
    ensure_send_context(core,key)?;
    let agent = agent_of(key)?;
    let mut w = core.store.send_chat_context(key)?;
    let meta = core.store.managed_conversation(key)?;
    let c = observed_client(core, agent)?;
    let (loaded, live_runtime, active) = if let Some(c)=&c {
        let sessions = c
            .sessions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
        let live = sessions.get(&meta.native_id);
        (
            live.is_some(),
            live.and_then(|l| runtime_configuration(&l.configuration)),
            live.and_then(Live::control_token),
        )
    }else{(false,None,None)};
    w.runtime = live_runtime.or_else(|| runtime_configuration(&meta.configuration));
    let requests=if let Some(c)=&c {let permissions = c
        .permissions
        .lock()
        .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
    permissions.iter().filter(|(_,p)|p.session==meta.native_id&&p.generation==w.generation).map(|(id,p)|json!({"requestId":id,"revision":1,"kind":"APPROVAL","method":"session/request_permission","reason":if p.attempted{"权限答复送达未确认，请核对原生会话；不会重复发送".into()}else{format!("{} 请求执行权限",agent.label)},"deliveryStatus":if p.attempted{"UNKNOWN"}else{"READY"},"choices":p.options.iter().filter(|_|!p.attempted).filter(|o|matches!(o["kind"].as_str(),Some("allow_once"|"reject_once"))).map(|o|json!({"id":o["optionId"],"label":o["name"]})).collect::<Vec<_>>(),"questions":[],"isBlocking":true,"responseSent":false})).collect::<Vec<_>>() }else{Vec::new()};
    let history = core.store.managed_public_history(key, None)?;
    let task_tree = if is_agy(agent) { json!(subagents::tree(&meta.native_id)) } else { Value::Null };
    Ok(
        json!({"provider":agent.id,"progress":progress(core,key),"runtime":w.runtime,"watch":w,"host":std::env::var("COMPUTERNAME").unwrap_or_default(),"inputReady":loaded,"inputBlocker":if loaded{None}else{Some("ANTIGRAVITY_SESSION_NOT_LOADED_READ_ONLY")},"ownedTurnId":active,"controllableTurnId":active,"externalBusy":active.is_some(),"replies":core.store.watch_replies(key)?,"requests":requests,"goal":null,"publicMessages":history["messages"],"historyRevision":format!("acp:{}",meta.epoch),"taskTree":task_tree,"activity":active.as_ref().map(|_|if progress(core,key).is_some_and(|p|p["phase"]=="THINKING"){"THINKING"}else{"EXECUTING"}),"checkedAt":if loaded{now()}else{w.checked_at},"sendCapabilities":{"queue":true,"steer":is_agy(agent),"permissionBypass":false,"receiptBasis":"NATIVE_PROMPT_RESULT","nativeTurnIdExposed":false,"steerMechanism":if is_agy(agent){Some("NATIVE_CONCURRENT_PROMPT")}else{None}}}),
    )
}
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
pub(crate) fn validate_send(
    core: &RouterCore,
    key: &str,
    generation: i64,
    mode: &str,
    options: &ReplyOptions,
) -> Result<(), String> {
    validate_send_with_turn(core, key, generation, mode, None, options)
}
pub(crate) fn validate_send_with_turn(
    core: &RouterCore,
    key: &str,
    generation: i64,
    mode: &str,
    expected_turn_id: Option<&str>,
    options: &ReplyOptions,
) -> Result<(), String> {
    ensure_send_context(core,key)?;
    let w = core.store.send_chat_context(key)?;
    if w.generation != generation {
        return Err("REPLY_TARGET_CHANGED_REFRESH".into());
    }
    if !matches!(mode, "SEND" | "AUTO" | "QUEUE" | "STEER") {
        return Err("ANTIGRAVITY_SEND_OPTIONS_UNSUPPORTED".into());
    }
    if mode == "STEER" && !can_steer(key) {
        return Err("AGENT_STEER_UNSUPPORTED".into());
    }
    if !can_steer(key) {
        let known = core.store.managed_conversation(key)?.configuration;
        for (category, wanted) in [("model", &options.model), ("thought_level", &options.effort)] {
            if wanted.as_deref().is_some_and(|value| !offered(&known, category).iter().any(|(id, _)| *id == value)) {
                return Err("AGENT_OPTION_UNAVAILABLE".into());
            }
        }
    } else if options.model.is_some() || options.effort.is_some() {
        preflight(options.model.as_deref(), options.effort.as_deref())?;
    }
    let view = state(core, key)?;
    if !view["requests"].as_array().is_none_or(Vec::is_empty) {
        return Err("ANTIGRAVITY_NATIVE_BUSY_OR_PERMISSION_PENDING".into());
    }
    if mode == "STEER" {
        if view["externalBusy"] != true {
            return Err("REPLY_TURN_CHANGED_REFRESH".into());
        }
        if let Some(expected) = expected_turn_id {
            if view["controllableTurnId"].as_str() != Some(expected) {
                return Err("REPLY_TURN_CHANGED_REFRESH".into());
            }
        }
    } else if mode != "QUEUE" && view["externalBusy"] == true {
        return Err("ANTIGRAVITY_NATIVE_BUSY_OR_PERMISSION_PENDING".into());
    }
    Ok(())
}
pub(crate) fn send(
    core: &RouterCore,
    key: &str,
    id: &str,
    generation: i64,
    mode: &str,
    text: String,
    options: ReplyOptions,
    assistant: bool,
) -> Result<Value, String> {
    send_with_turn(core, key, id, generation, mode, None, text, options, assistant)
}
pub(crate) fn send_with_turn(
    core: &RouterCore,
    key: &str,
    id: &str,
    generation: i64,
    mode: &str,
    expected_turn_id: Option<String>,
    text: String,
    options: ReplyOptions,
    assistant: bool,
) -> Result<Value, String> {
    let w = core.store.send_chat_context(key)?;
    let input = WatchReply {
        id: id.into(),
        thread_id: key.into(),
        cwd: w.cwd,
        generation,
        source_sequence: None,
        expected_turn_id: expected_turn_id.clone(),
        mode: if mode == "AUTO" {
            "SEND".into()
        } else {
            mode.into()
        },
        text,
        options: serde_json::to_value(options).map_err(|_| "REPLY_OPTIONS_INVALID")?,
        payload_hash: String::new(),
        status: String::new(),
        turn_id: None,
        error_code: None,
        created_at: 0,
        updated_at: 0,
    };
    if core.store.watch_reply(id)?.is_some() {
        return Ok(json!(core.store.prepare_watch_reply(&input)?));
    }
    let options: ReplyOptions =
        serde_json::from_value(input.options.clone()).map_err(|_| "REPLY_OPTIONS_INVALID")?;
    validate_send_with_turn(core, key, generation, mode, expected_turn_id.as_deref(), &options)?;
    let c = client(core, agent_of(key)?)?;
    let sid = c.ensure(core, key)?;
    // Validate attachments before acquiring c.gate to prevent AB-BA deadlock with pump().
    {
        let _cache = crate::attachment_cache::guard()?;
        let _ = crate::watch_chat::claude_attachment_text(
            &core.store.send_chat_context(key)?,
            &input.text,
            &options,
        )?;
    }
    let _gate = c
        .gate
        .lock()
        .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
    if input.mode == "STEER" {
        let mut sessions = c
            .sessions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
        let Some(live) = sessions.get_mut(&sid) else {
            return Err("ANTIGRAVITY_TARGET_CHANGED".into());
        };
        let Some(control) = live.control_token() else {
            return Err("REPLY_TURN_CHANGED_REFRESH".into());
        };
        if let Some(expected) = expected_turn_id.as_deref() {
            if control != expected {
                return Err("REPLY_TURN_CHANGED_REFRESH".into());
            }
        }
        let native_images = c.capabilities.pointer("/promptCapabilities/image") == Some(&json!(true));
        let (steer_text, steer_blocks) = crate::watch_chat::acp_attachment_blocks(
            &core.store.send_chat_context(key)?,
            &input.text,
            &options,
            native_images,
        )?;
        if assistant {
            core.store.prepare_managed_assistant_reply(&input)?;
        } else {
            core.store.prepare_managed_owner_reply(&input)?;
        }
        core.store.authorize_managed_reply(&input.id, key)?;
        let claimed = core.store.claim_watch_reply(&input.id)?;
        let steer_id = claimed.id.clone();
        let user_message = format!("acp-user:{steer_id}");
        let agent_message = format!("acp-agent:{steer_id}");
        let _ = core
            .store
            .managed_append_text(key, &c.epoch, &user_message, "user", &steer_text);
        let steer_active = Active {
            reply: steer_id.clone(),
            control: control.clone(),
            agent_message,
            user_message,
            user_text: steer_text,
        };
        if live.active.is_none() {
            live.progress.start(steer_id.clone());
            live.active = Some(steer_active);
        } else {
            live.pending_steers.push_back(steer_active);
        }
        live.last_used_at = now();
        drop(sessions);
        // Send concurrent session/prompt directly without cancelling the running turn.
        // Native agy injects it at the next step boundary per queuedMessages=send-immediately.
        let call = c.rpc.begin(
            "session/prompt",
            json!({"sessionId": sid, "prompt": steer_blocks}),
        );
        let (_, rx) = match call {
            Ok(v) => v,
            Err(_) => {
                if let Ok(mut sessions) = c.sessions.lock() {
                    if let Some(live) = sessions.get_mut(&sid) {
                        live.finish_turn(&steer_id);
                    }
                }
                crate::watch_chat::settle_watch_reply_durable(
                    &core.store,
                    &steer_id,
                    "UNKNOWN",
                    None,
                    Some("ANTIGRAVITY_NATIVE_WRITE_UNCONFIRMED"),
                );
                return Ok(json!(core.store.watch_reply(&steer_id)?));
            }
        };
        drop(_gate);
        let store = core.store.clone();
        let key_owned = key.to_string();
        let c_clone = c.clone();
        let sid_clone = sid.clone();
        std::thread::spawn(move || {
            let result = rx.recv();
            let worker_exited =
                matches!(&result, Ok(Err(e)) if e == "ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED");
            let normal = matches!(&result, Ok(Ok(v)) if v["stopReason"] == "end_turn");
            let outcome = match result {
                Ok(Ok(v)) if v["stopReason"].is_string() => {
                    crate::watch_chat::settle_watch_reply_durable(&store, &steer_id, "SENT", Some(&control), None);
                    if v["stopReason"] == "cancelled" {
                        "INTERRUPTED"
                    } else {
                        "RESULT_READY"
                    }
                }
                _ if worker_exited => {
                    crate::watch_chat::settle_watch_reply_durable(
                        &store,
                        &steer_id,
                        "UNKNOWN",
                        None,
                        Some("ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED"),
                    );
                    "WORKER_EXITED"
                }
                _ => {
                    crate::watch_chat::settle_watch_reply_durable(
                        &store,
                        &steer_id,
                        "UNKNOWN",
                        None,
                        Some("ANTIGRAVITY_NATIVE_RESULT_UNCONFIRMED"),
                    );
                    "UNKNOWN"
                }
            };
            if worker_exited {
                let extra_ids = if let Ok(mut s) = c_clone.sessions.lock() {
                    s.remove(&sid_clone)
                        .map(|live| live.other_in_flight_reply_ids(&steer_id))
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                for extra_id in extra_ids {
                    crate::watch_chat::settle_watch_reply_durable(
                        &store,
                        &extra_id,
                        "UNKNOWN",
                        None,
                        Some("ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED"),
                    );
                }
                let _ = store.codex_watch_unavailable_reason(
                    &key_owned,
                    generation,
                    "ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED",
                );
                let _ = store.record_member_auto_terminal(
                    &key_owned,
                    generation,
                    &format!("managed:acp-agent:{steer_id}"),
                    false,
                );
                let _ = store.notify_antigravity_event(
                    &key_owned,
                    generation,
                    &format!("managed:acp-agent:{steer_id}"),
                    "TURN_FAILURE",
                    "WORKER_EXITED",
                    None,
                    now(),
                );
                return;
            }
            let (promoted, all_done) = if let Ok(mut s) = c_clone.sessions.lock() {
                if let Some(live) = s.get_mut(&sid_clone) {
                    live.finish_turn(&steer_id)
                } else {
                    (false, false)
                }
            } else {
                (false, false)
            };
            if promoted {
                let _ = c_clone.snapshot(&store, &sid_clone, "RUNNING");
            }
            if all_done {
                let _ = c_clone.snapshot(&store, &sid_clone, outcome);
                let _ = store.record_member_auto_terminal(
                    &key_owned,
                    generation,
                    &format!("managed:acp-agent:{steer_id}"),
                    normal,
                );
                let kind = if outcome == "UNKNOWN" { "TURN_FAILURE" } else { "TURN_RESULT" };
                let _ = store.notify_antigravity_event(
                    &key_owned,
                    generation,
                    &format!("managed:acp-agent:{steer_id}"),
                    kind,
                    outcome,
                    None,
                    now(),
                );
                if outcome != "UNKNOWN" {
                    pump(store, c_clone, sid_clone);
                }
            }
        });
        return Ok(json!(core.store.watch_reply(&input.id)?));
    }
    if input.mode != "QUEUE"
        && c.sessions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
            .get(&sid)
            .is_none_or(|s| s.is_busy())
    {
        return Err("ANTIGRAVITY_NATIVE_BUSY_OR_PERMISSION_PENDING".into());
    }
    if assistant {
        core.store.prepare_managed_assistant_reply(&input)?;
    } else {
        core.store.prepare_managed_owner_reply(&input)?;
    }
    drop(_gate);
    if input.mode == "QUEUE" {
        let store_bg = core.store.clone();
        let c_bg = c.clone();
        let sid_bg = sid.clone();
        let _ = std::thread::Builder::new()
            .name("agy-queue-pump".into())
            .spawn(move || pump(store_bg, c_bg, sid_bg));
    } else {
        pump(core.store.clone(), c, sid);
    }
    Ok(json!(core.store.watch_reply(&input.id)?))
}
pub(crate) fn notice_preflight(core:&RouterCore,key:&str,idle_only:bool)->Result<(router_core::store::codex_watch::CodexWatch,String,Option<String>),String>{
 let c=client(core,agent_of(key)?)?;let sid=c.ensure(core,key)?;let view=state(core,key)?;
 if view["requests"].as_array().is_some_and(|v|!v.is_empty()){return Err("ANTIGRAVITY_PERMISSION_PENDING".into());}
 let busy=c.sessions.lock().map_err(|_|"ANTIGRAVITY_SERVICE_UNAVAILABLE")?.get(&sid).is_none_or(|l|l.active.is_some());
 if idle_only&&busy{return Err("PATROL_ROOT_CHANGED_NOT_SENT".into());}
 let w=core.store.send_chat_context(key)?;core.store.record_codex_watch(key,w.generation,&w.snapshot)?;let w=core.store.send_chat_context(key)?;let turn=w.snapshot.turn_id.clone();Ok((w,if busy{"QUEUE"}else{"SEND"}.into(),turn))
}
pub(crate) fn submit_prepared(core:&RouterCore,r:&WatchReply)->Result<(),String>{let c=client(core,agent_of(&r.thread_id)?)?;let sid=c.ensure(core,&r.thread_id)?;pump(core.store.clone(),c,sid);Ok(())}
pub(crate) fn active_in(service:&Service,key:&str)->bool{let Ok(agent)=agent_of(key)else{return false};service.slot(agent).lock().ok().and_then(|c|c.as_ref().map(|c|c.sessions.lock().ok().is_none_or(|s|s.values().any(|l|l.key==key&&l.is_busy())))).unwrap_or(false)}
#[derive(Clone, Debug)]
pub(crate) struct ActiveInfo {
    pub control_token: Option<String>,
    pub reply_id: Option<String>,
    pub last_native_event_at: Option<i64>,
    pub has_pending_permission: bool,
}
pub(crate) fn active_info_in(service: &Service, key: &str) -> Option<ActiveInfo> {
    let client = service.slot(agent_of(key).ok()?).try_lock().ok()?.as_ref()?.clone();
    if client.rpc.closed() {
        return None;
    }
    let sessions = client.sessions.try_lock().ok()?;
    let (sid, live) = sessions.iter().find(|(_, l)| l.key == key && l.is_busy())?;
    let has_pending_permission = client
        .permissions
        .try_lock()
        .ok()
        .is_some_and(|p| p.values().any(|req| req.session == *sid));
    Some(ActiveInfo {
        control_token: live.control_token(),
        reply_id: live.active.as_ref().map(|a| a.reply.clone()).or_else(|| live.progress.reply_id.clone()),
        last_native_event_at: live.progress.last_native_event_at.or(live.progress.processing_at),
        has_pending_permission,
    })
}
pub(crate) fn unload_session(core: &RouterCore, key: &str) -> Result<bool, String> {
    let Some((agent, sid)) = acp::split(key) else {
        return Ok(false);
    };
    let svc = service(core)?;
    let existing = svc
        .slot(agent)
        .lock()
        .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
        .as_ref()
        .filter(|c| !c.rpc.closed())
        .cloned();
    let Some(c) = existing else {
        return Ok(false);
    };
    let removed = c.unload_session(&core.store, sid)?;
    drop(c);
    retire(&svc, agent);
    Ok(removed)
}
/// Ends an app's process once Starling holds none of its conversations. Antigravity runs one
/// process per conversation itself, so closing the conversation is already enough there.
fn retire(service: &Service, agent: &AcpAgent) {
    if is_agy(agent) {
        return;
    }
    let ended = service.slot(agent).lock().ok().and_then(|mut slot| {
        // Anyone still using the client holds a reference of its own; the next pass tries again.
        slot.take_if(|c| Arc::strong_count(c) == 1 && c.sessions.lock().is_ok_and(|s| s.is_empty()))
    });
    drop(ended);
}
pub(crate) fn unload_idle_sessions(core: &RouterCore, max_idle_ms: i64) -> Result<Value, String> {
    let mut total = json!({"unloadedCount":0,"unloadedThreadIds":[],"remainingLoadedCount":0,"clientRunning":false});
    for agent in acp::all() {
        let part = unload_idle(core, agent, max_idle_ms)?;
        for key in ["unloadedCount", "remainingLoadedCount"] {
            total[key] = json!(total[key].as_u64().unwrap_or(0) + part[key].as_u64().unwrap_or(0));
        }
        if let (Some(all), Some(ids)) = (total["unloadedThreadIds"].as_array_mut(), part["unloadedThreadIds"].as_array()) { all.extend(ids.iter().cloned()); }
        total["clientRunning"] = json!(total["clientRunning"] == true || part["clientRunning"] == true);
    }
    Ok(total)
}
fn unload_idle(core: &RouterCore, agent: &AcpAgent, max_idle_ms: i64) -> Result<Value, String> {
    let svc = service(core)?;
    let existing = svc
        .slot(agent)
        .lock()
        .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
        .as_ref()
        .filter(|c| !c.rpc.closed())
        .cloned();
    let Some(c) = existing else {
        return Ok(json!({"unloadedCount":0,"unloadedThreadIds":[],"remainingLoadedCount":0,"clientRunning":false}));
    };
    let cutoff = now().saturating_sub(max_idle_ms.max(0));
    let candidates: Vec<(String, String)> = c
        .sessions
        .lock()
        .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
        .iter()
        .filter(|(_, live)| !live.is_busy() && live.last_used_at <= cutoff)
        .map(|(sid, live)| (sid.clone(), live.key.clone()))
        .collect();
    let mut unloaded = Vec::new();
    for (sid, key) in candidates {
        if c.unload_session(&core.store, &sid).unwrap_or(false) {
            unloaded.push(key);
        }
    }
    let remaining = c
        .sessions
        .lock()
        .map(|s| s.len())
        .unwrap_or(0);
    drop(c);
    retire(&svc, agent);
    Ok(json!({
        "unloadedCount": unloaded.len(),
        "unloadedThreadIds": unloaded,
        "remainingLoadedCount": remaining,
        "clientRunning": true,
    }))
}
pub(crate) fn maintain(core: &RouterCore) {
    if cfg!(test) {
        return;
    }
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
    static LAST: AtomicI64 = AtomicI64::new(0);
    static RUNNING: AtomicBool = AtomicBool::new(false);
    let at = now();
    // Periodically unload idle AGY ACP worker sessions (60 min idle) to keep memory bounded
    // without thrashing active multi-line workflows and triggering costly cache re-reads.
    if at - LAST.load(Ordering::Relaxed) < 10 * 60_000 || RUNNING.load(Ordering::Relaxed) {
        return;
    }
    if RUNNING.compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed).is_err() {
        return;
    }
    LAST.store(at, Ordering::Relaxed);
    let core = core.clone();
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            RUNNING.store(false, Ordering::Release);
        }
    }
    if std::thread::Builder::new()
        .name("agy-idle-unload".into())
        .spawn(move || {
            let _reset = Reset;
            for agent in acp::all() {
                // The others keep one whole process alive, and reopening them costs no tokens.
                let _ = unload_idle(&core, agent, if is_agy(agent) { 60 } else { 15 } * 60_000);
            }
        })
        .is_err()
    {
        RUNNING.store(false, Ordering::Release);
    }
}
pub(crate) fn reconcile_orphaned_sending(core: &RouterCore, at: i64) -> usize {
    use std::sync::atomic::{AtomicI64, Ordering};
    static LAST: AtomicI64 = AtomicI64::new(0);
    if !cfg!(test) && at - LAST.load(Ordering::Relaxed) < 30_000 {
        return 0;
    }
    LAST.store(at, Ordering::Relaxed);
    reconcile_orphaned_sending_now(core, at)
}
fn reconcile_orphaned_sending_now(core: &RouterCore, at: i64) -> usize {
    acp::all().map(|agent| reconcile_agent(core, agent, at)).sum()
}
fn reconcile_agent(core: &RouterCore, agent: &AcpAgent, at: i64) -> usize {
    let Ok(stale) = core.store.stale_sending_watch_replies(agent.prefix, at.saturating_sub(60_000)) else {
        return 0;
    };
    if stale.is_empty() {
        return 0;
    }
    let live_client = service(core).ok().and_then(|s| {
        s.slot(agent)
            .lock()
            .ok()
            .and_then(|slot| slot.as_ref().filter(|c| !c.rpc.closed()).cloned())
    });
    let mut reconciled = 0usize;
    for (reply_id, _thread_id) in stale {
        let in_flight = live_client.as_ref().is_some_and(|c| {
            c.sessions.lock().ok().is_some_and(|sessions| {
                sessions.values().any(|live| {
                    live.active.as_ref().is_some_and(|a| a.reply == reply_id)
                        || live.pending_steers.iter().any(|s| s.reply == reply_id)
                })
            })
        });
        if !in_flight {
            crate::watch_chat::settle_watch_reply_durable(
                &core.store,
                &reply_id,
                "UNKNOWN",
                None,
                Some("REPLY_FINISH_PERSIST_LOST"),
            );
            reconciled += 1;
        }
    }
    reconciled
}
pub(crate) fn dispatch_queue(core: &RouterCore, rows: &[WatchReply]) {
    for (r, agent) in rows.iter().filter_map(|r| Some((r, agent_of(&r.thread_id).ok()?))) {
        if core.store.watch_failure_breaker_tripped(&r.thread_id) == Ok(true) {
            continue;
        }
        if let Ok(c) = client(core, agent) {
            if let Ok(sid) = c.ensure(core, &r.thread_id) {
                pump(core.store.clone(), c, sid);
            }
        }
    }
}
fn pump(store: Arc<RouterStore>, c: Arc<Client>, sid: String) {
    let Ok(gate) = c.gate.lock() else { return };
    let key = match c.sessions.lock().ok().and_then(|s| {
        s.get(&sid)
            .filter(|s| !s.is_busy())
            .map(|s| s.key.clone())
    }) {
        Some(v) => v,
        None => return,
    };
    let Some(r) = store.managed_next_queued(&key).ok().flatten() else {
        return;
    };
    let prepared = (|| -> Result<(String, Vec<Value>, WatchReply, Option<String>), String> {
        let w = store.send_chat_context(&key)?;
        if w.generation != r.generation {
            return Err("REPLY_TARGET_CHANGED_REFRESH".into());
        }
        if c.permissions
            .lock()
            .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
            .values()
            .any(|p| p.session == sid)
        {
            return Err("ANTIGRAVITY_NATIVE_BUSY_OR_PERMISSION_PENDING".into());
        }
        store.authorize_managed_reply(&r.id, &key)?;
        if let Some(session)=c.host_session.upgrade(){let core=RouterCore{store:store.clone(),session:session.clone()};let locked=session.lock().map_err(|_|"ANTIGRAVITY_SERVICE_UNAVAILABLE")?;crate::patrol::guard(&core,&r,&locked)?;}else{return Err("ANTIGRAVITY_SERVICE_UNAVAILABLE".into());}
        let options = serde_json::from_value::<ReplyOptions>(r.options.clone())
            .map_err(|_| "REPLY_OPTIONS_INVALID")?;
        let native_images = c.capabilities.pointer("/promptCapabilities/image") == Some(&json!(true));
        let (text, prompt_blocks) = {
            let _cache = crate::attachment_cache::guard()?;
            crate::watch_chat::acp_attachment_blocks(&w, &r.text, &options, native_images)?
        };
        if !is_agy(c.agent) {
            let mut meta = store.managed_conversation(&key)?;
            let mut cfg = c.sessions.lock().map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?.get(&sid).map(|l| l.configuration.clone()).unwrap_or_else(|| meta.configuration.clone());
            for (category, wanted) in [("mode", &options.mode), ("model", &options.model), ("thought_level", &options.effort)] {
                if let Some(value) = wanted.as_deref() { cfg = choose(&c.rpc, &sid, &cfg, category, value)?; }
            }
            if cfg != meta.configuration {
                if let Some(runtime) = runtime_configuration(&cfg) {
                    router_core::store::codex_watch::record_runtime(&key, &w.cwd, runtime);
                }
                if let Some(live) = c.sessions.lock().map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?.get_mut(&sid) { live.configuration = cfg.clone(); }
                meta.configuration = cfg;
                store.register_managed_conversation(&meta)?;
            }
            let claimed = store.claim_watch_reply(&r.id)?;
            return Ok((text, prompt_blocks, claimed, options.model));
        }
        if let Some(requested_mode) = options.mode.as_deref() {
            let mut meta = store.managed_conversation(&key)?;
            let current_mode = meta
                .configuration
                .pointer("/modes/currentModeId")
                .and_then(Value::as_str);
            let allowed_mode = meta
                .configuration
                .pointer("/modes/availableModes")
                .and_then(Value::as_array)
                .is_some_and(|modes| modes.iter().any(|m| m["id"] == requested_mode));
            if allowed_mode && current_mode != Some(requested_mode) {
                let _ = c.rpc.request(
                    "session/set_mode",
                    json!({"sessionId": sid, "modeId": requested_mode}),
                )?;
                meta.configuration["modes"]["currentModeId"] = json!(requested_mode);
                store.register_managed_conversation(&meta)?;
            }
        }
        if let Some(requested_model) = options.model.as_deref() {
            let live_cfg = c
                .sessions
                .lock()
                .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
                .get(&sid)
                .map(|l| l.configuration.clone())
                .unwrap_or_else(|| json!({}));
            let mut meta = store.managed_conversation(&key)?;
            // Compare against live native configuration, never stale stored metadata.
            let confirmed_cfg = apply_model_and_effort(
                &c.rpc,
                &sid,
                &meta.configuration,
                &live_cfg,
                Some(requested_model),
                options.effort.as_deref(),
            )?;
            meta.configuration = confirmed_cfg.clone();
            store.register_managed_conversation(&meta)?;
            if let Ok(mut sessions) = c.sessions.lock() {
                if let Some(live) = sessions.get_mut(&sid) {
                    live.configuration = confirmed_cfg.clone();
                }
            }
            if let Some(runtime) = runtime_configuration(&confirmed_cfg) {
                router_core::store::codex_watch::record_runtime(&key, &w.cwd, runtime);
            }
        }
        let claimed = store.claim_watch_reply(&r.id)?;
        Ok((text, prompt_blocks, claimed, options.model))
    })();
    let (text, prompt_blocks, r, _model) = match prepared {
        Ok(v) => v,
        Err(code) => {
            if !code.contains("PENDING") && !code.contains("PREVIOUS") && !code.contains("UNKNOWN")
            {
                let _ = store.finish_watch_reply(&r.id, "FAILED", None, Some(&code));
            }
            return;
        }
    };
    let generation = r.generation;
    let id = r.id;
    let control = uuid::Uuid::new_v4().to_string();
    let user_message = format!("acp-user:{id}");
    if let Ok(mut s) = c.sessions.lock() {
        if let Some(s) = s.get_mut(&sid) {
            s.progress = Progress{reply_id:Some(id.clone()),..Progress::default()};
            s.active = Some(Active {
                reply: id.clone(),
                control: control.clone(),
                agent_message: format!("acp-agent:{id}"),
                user_message: user_message.clone(),
                user_text: text.clone(),
            });
        }
    }
    let call = c.rpc.begin(
        "session/prompt",
        json!({"sessionId":sid,"prompt":prompt_blocks}),
    );
    let (_, rx) = match call {
        Ok(v) => v,
        Err(_) => {
            crate::watch_chat::settle_watch_reply_durable(
                &store,
                &id,
                "UNKNOWN",
                None,
                Some("ANTIGRAVITY_NATIVE_WRITE_UNCONFIRMED"),
            );
            return;
        }
    };
    let _ = c.snapshot(&store, &sid, "RUNNING");
    drop(gate);
    std::thread::spawn(move || {
        let result = rx.recv();
        let worker_exited =
            matches!(&result, Ok(Err(e)) if e == "ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED");
        let normal=matches!(&result,Ok(Ok(v)) if v["stopReason"]=="end_turn");
        let outcome = match result {
            Ok(Ok(v)) if v["stopReason"].is_string() => {
                crate::watch_chat::settle_watch_reply_durable(&store, &id, "SENT", Some(&control), None);
                if store.managed_public_history(&key, None).ok().and_then(|v| {
                    v["messages"]
                        .as_array()
                        .map(|a| a.iter().any(|v| v["id"] == user_message))
                }) != Some(true)
                {
                    let _ = store.managed_append_text(&key, &c.epoch, &user_message, "user", &text);
                }
                if v["stopReason"] == "cancelled" {
                    "INTERRUPTED"
                } else {
                    "RESULT_READY"
                }
            }
            _ if worker_exited => {
                crate::watch_chat::settle_watch_reply_durable(
                    &store,
                    &id,
                    "UNKNOWN",
                    None,
                    Some("ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED"),
                );
                "WORKER_EXITED"
            }
            _ => {
                crate::watch_chat::settle_watch_reply_durable(
                    &store,
                    &id,
                    "UNKNOWN",
                    None,
                    Some("ANTIGRAVITY_NATIVE_RESULT_UNCONFIRMED"),
                );
                "UNKNOWN"
            }
        };
        if worker_exited {
            let extra_ids = if let Ok(mut s) = c.sessions.lock() {
                s.remove(&sid)
                    .map(|live| live.other_in_flight_reply_ids(&id))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            for extra_id in extra_ids {
                crate::watch_chat::settle_watch_reply_durable(
                    &store,
                    &extra_id,
                    "UNKNOWN",
                    None,
                    Some("ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED"),
                );
            }
            let _ = store.codex_watch_unavailable_reason(
                &key,
                generation,
                "ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED",
            );
            let _ = store.record_member_auto_terminal(&key, generation, &format!("managed:acp-agent:{id}"), false);
            let _ = store.notify_antigravity_event(&key, generation, &format!("managed:acp-agent:{id}"), "TURN_FAILURE", "WORKER_EXITED", None, now());
            return;
        }
        let (promoted, all_done) = if let Ok(mut s) = c.sessions.lock() {
            if let Some(live) = s.get_mut(&sid) {
                live.finish_turn(&id)
            } else {
                (false, false)
            }
        } else {
            (false, false)
        };
        if promoted {
            let _ = c.snapshot(&store, &sid, "RUNNING");
        }
        if all_done {
            let _ = c.snapshot(&store, &sid, outcome);
            let _=store.record_member_auto_terminal(&key,generation,&format!("managed:acp-agent:{id}"),normal);
            let kind=if outcome=="UNKNOWN"{"TURN_FAILURE"}else{"TURN_RESULT"};
            let _ = store.notify_antigravity_event(&key,generation,&format!("managed:acp-agent:{id}"),kind,outcome,None,now());
            if outcome != "UNKNOWN" { pump(store, c, sid); }
        }
    });
}
pub(crate) fn validate_response(
    core: &RouterCore,
    key: &str,
    request: &str,
    input: &crate::host_application::MobileCodexResponseInput,
) -> Result<(), String> {
    let w = core.store.send_chat_context(key)?;
    let sid = core.store.managed_conversation(key)?.native_id;
    let c = client(core, agent_of(key)?)?;
    let permissions = c
        .permissions
        .lock()
        .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
    let p = permissions
        .get(request)
        .ok_or("ANTIGRAVITY_PERMISSION_EXPIRED")?;
    if p.attempted
        || input.revision != 1
        || input.answers.is_some()
        || p.session != sid
        || p.generation != w.generation
        || !input.decision.as_ref().is_some_and(|d| {
            p.options.iter().any(|o| {
                o["optionId"] == *d
                    && matches!(o["kind"].as_str(), Some("allow_once" | "reject_once"))
            })
        })
    {
        return Err("ANTIGRAVITY_PERMISSION_CHANGED".into());
    }
    Ok(())
}
pub(crate) fn command(core: &RouterCore, c: ChatCommand) -> Result<Value, String> {
    let key = c.thread_id().to_string();
    let agent = agent_of(&key)?;
    match c {
        ChatCommand::History { cursor, .. } => {
            let before = cursor
                .map(|v| {
                    v.strip_prefix("managed:")
                        .and_then(|v| v.parse::<i64>().ok())
                        .ok_or("ANTIGRAVITY_HISTORY_CURSOR_INVALID")
                })
                .transpose()?;
            core.store.send_chat_context(&key)?;
            core.store.managed_public_history(&key, before)
        }
        ChatCommand::Send {
            id,
            generation,
            mode,
            text,
            options,
            source_sequence,
            expected_turn_id,
            queue_requested,
            ..
        } => {
            if source_sequence.is_some() || (mode != "STEER" && expected_turn_id.is_some()) {
                return Err("ANTIGRAVITY_SEND_CONTEXT_CHANGED".into());
            }
            if (mode == "QUEUE") != queue_requested {
                return Err("REPLY_EXPLICIT_QUEUE_REQUIRED".into());
            }
            send_with_turn(core, &key, &id, generation, &mode, expected_turn_id, text, options, false)
        }
        ChatCommand::Upload { name, data, .. } => {
            crate::watch_chat::upload(core, &key, &name, &data)
        }
        ChatCommand::Receipt { id, .. } => {
            let r = core.store.watch_reply(&id)?;
            if r.as_ref().is_some_and(|r| r.thread_id != key) {
                return Err("REPLY_TARGET_CHANGED_REFRESH".into());
            }
            Ok(json!(r))
        }
        ChatCommand::Restore { generation, .. } => {
            let w = core.store.send_chat_context(&key)?;
            if w.generation != generation {
                return Err("REPLY_TARGET_CHANGED_REFRESH".into());
            }
            let c = client(core, agent)?;
            c.ensure(core, &key)?;
            state(core, &key)
        }
        ChatCommand::Cancel { id, .. } => {
            core.store.send_chat_context(&key)?;
            core.store.cancel_watch_reply(&key, &id)?;
            Ok(json!({"ok":true}))
        }
        ChatCommand::DiscardReply { id, .. } => {
            core.store.send_chat_context(&key)?;
            core.store.discard_watch_reply(&key, &id)?;
            Ok(json!({"removed":true}))
        }
        ChatCommand::Abandon { id, .. } => {
            core.store.send_chat_context(&key)?;
            Ok(json!({"cancelled":core.store.abandon_watch_reply(&key,&id)?}))
        }
        ChatCommand::AcknowledgeUnknown { id, confirmed, .. } => {
            core.store.send_chat_context(&key)?;
            core.store
                .acknowledge_watch_reply_unknown(&key, &id, confirmed)?;
            Ok(json!({"ok":true,"deliveryConfirmed":false}))
        }
        ChatCommand::Options { .. } => {
            let known = core.store.managed_conversation(&key).ok().map(|m| m.configuration);
            let rows = if is_agy(agent) {
                models().ok().and_then(|v| v["models"].as_array().cloned()).unwrap_or_default()
            } else {
                known.as_ref().map(model_rows).unwrap_or_default()
            };
            let list = rows
                .into_iter()
                .filter_map(|m| {
                    let id = m["model"].as_str()?;
                    Some(json!({
                        "id": id,
                        "model": id,
                        "displayName": m["displayName"].as_str().unwrap_or(id),
                        "supportedReasoningEfforts": m["supportedReasoningEfforts"].clone()
                    }))
                })
                .collect::<Vec<_>>();
            let session_modes = known.as_ref().and_then(session_modes);
            Ok(json!({"models":list,"modes":session_modes,"permissions":"NATIVE_REQUESTS","modelSelection":if is_agy(agent){"NATIVE_MODEL_VARIANT"}else{"NATIVE_SESSION_OPTIONS"}}))
        }
        ChatCommand::Stop { turn_id, .. } => {
            let c = client(core, agent)?;
            let sid = core.store.managed_conversation(&key)?.native_id;
            let valid = c
                .sessions
                .lock()
                .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
                .get(&sid)
                .is_some_and(|s| s.control_token().as_deref() == Some(turn_id.as_str()));
            if !valid {
                return Err("ANTIGRAVITY_ACTIVE_REQUEST_CHANGED".into());
            }
            c.rpc.notify("session/cancel", json!({"sessionId":sid}))?;
            Ok(json!({"requested":true,"completionConfirmed":false}))
        }
        ChatCommand::Respond {
            request_id, input, ..
        } => {
            let c = client(core, agent)?;
            let w = core.store.send_chat_context(&key)?;
            let sid = core.store.managed_conversation(&key)?.native_id;
            if input.revision != 1 || input.answers.is_some() {
                return Err("ANTIGRAVITY_PERMISSION_CHANGED".into());
            }
            let decision = input.decision.ok_or("ANTIGRAVITY_PERMISSION_CHANGED")?;
            let mut permissions = c
                .permissions
                .lock()
                .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
            let p = permissions
                .get(&request_id)
                .ok_or("ANTIGRAVITY_PERMISSION_EXPIRED")?;
            if p.attempted
                || p.session != sid
                || p.generation != w.generation
                || !p.options.iter().any(|o| {
                    o["optionId"] == decision
                        && matches!(o["kind"].as_str(), Some("allow_once" | "reject_once"))
                })
            {
                return Err("ANTIGRAVITY_PERMISSION_CHANGED".into());
            }
            let p = permissions
                .get_mut(&request_id)
                .ok_or("ANTIGRAVITY_PERMISSION_EXPIRED")?;
            p.attempted = true;
            let native = p.native.clone();
            drop(permissions);
            c.rpc.answer(
                &native,
                json!({"outcome":{"outcome":"selected","optionId":decision}}),
            )?;
            c.permissions
                .lock()
                .map_err(|_| "ANTIGRAVITY_SERVICE_UNAVAILABLE")?
                .remove(&request_id);
            let _ = core.store.reconcile_answered_notice_question(&key,w.generation,&request_id);
            let _ = c.snapshot(&core.store, &sid, "RUNNING");
            Ok(json!({"accepted":true,"nativeCompletionConfirmed":false}))
        }
        ChatCommand::ChildHistory {
            generation,
            child_id,
            ..
        } if is_agy(agent) => {
            let w = core.store.send_chat_context(&key)?;
            if w.generation != generation {
                return Err("REPLY_TARGET_CHANGED_REFRESH".into());
            }
            let meta = core.store.managed_conversation(&key)?;
            subagents::child_history(&meta.native_id, &child_id)
        }
        _ => Err("ANTIGRAVITY_OPERATION_UNSUPPORTED".into()),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod acp_tests;

/// Owner setting is durable. Never terminate an old process to change permissions.
pub(crate) fn permissions(core:&RouterCore)->Result<Value,String>{
 let configured=core.store.antigravity_permission_mode()?;let service=service(core)?;
 let slot=service.slot(ANTIGRAVITY).lock().map_err(|_|"ANTIGRAVITY_SERVICE_UNAVAILABLE")?;
 let effective=slot.as_ref().filter(|c|!c.rpc.closed()).map(|c|c.permission_mode.as_str());
 let queued=defaults::queued_messages().unwrap_or_else(|_|"queue".into());
 Ok(json!({"defaultMode":configured,"runningMode":effective,"pendingNextLaunch":effective.is_some_and(|m|m!=configured),"queuedMessages":queued,"automaticRestart":false,"scope":"LOCAL_AGY_PROCESS","administrator":false}))
}

pub(crate) fn set_queued_messages(core:&RouterCore,mode:&str)->Result<Value,String>{
 defaults::set_queued_messages(mode)?;
 permissions(core)
}

fn configure_permissions(cmd:&mut Command,mode:&str)->Result<(),String>{match mode{"ASK"=>{},"FULL_ACCESS"=>{cmd.arg("--dangerously-skip-permissions");},_=>return Err("ANTIGRAVITY_PERMISSION_SETTING_INVALID".into())}Ok(())}
