//! Owner-configured idle or chain-focus patrol on the existing Host clock.
//! Only guarded native SEND/QUEUE to exact current Codex or AGY managers;
//! no Claude API, executor dispatch, chain mutation or uncertain replay.
use crate::host_application::RouterCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Mutex,
};
#[cfg(not(test))]
use std::sync::OnceLock;
mod blockers;
mod chain_patrol;
use blockers::Blocker;
const MINUTE: i64 = 60_000;
const MESSAGE:&str="巡检：工程区和特效区现在都没有线在跑。按守则“窗口不断档”检查 Main 和工程2：队列里有能做的就当轮派出去；要交给特效或数值的窗口，当轮通知对方。如果确实卡在用户或决策上，这一轮回复第一行写 `【停：等用户】<要用户定什么>` 或 `【停：等决策】<等谁定什么>`，其余照常推进。";
#[cfg(not(test))]
static GATE: OnceLock<Mutex<()>> = OnceLock::new();
#[cfg(not(test))]
fn gate() -> &'static Mutex<()> {
    GATE.get_or_init(Default::default)
}
/// Each test owns its own store, so patrols in parallel tests are unrelated
/// and must not refuse each other with PATROL_BUSY.
#[cfg(test)]
fn gate() -> &'static Mutex<()> {
    thread_local!(static OWN: &'static Mutex<()> = Box::leak(Default::default()));
    OWN.with(|gate| *gate)
}
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Config {
    #[serde(default)]
    pub root_thread_id: String,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub chain_root:Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_zone_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wake_zone_ids: Vec<String>,
    pub zone_ids: Vec<String>,
    #[serde(default = "interval")]
    pub interval_minutes: u32,
    #[serde(default = "quiet")]
    pub quiet_minutes: u32,
    #[serde(default="blocked_alert")]
    pub blocked_alert_minutes:u32,
}
fn blocked_alert()->u32{30}
fn interval() -> u32 {
    30
}
fn quiet() -> u32 {
    10
}
impl Config {
    pub(crate) fn effective_wake_zones(&self) -> Vec<String> {
        if !self.wake_zone_ids.is_empty() {
            self.wake_zone_ids.clone()
        } else if let Some(id) = &self.root_zone_id {
            vec![id.clone()]
        } else {
            Vec::new()
        }
    }
    fn validate(&self) -> Result<(), String> {
        let wake_zones_valid = self.wake_zone_ids.len() <= 8
            && self.wake_zone_ids.iter().all(|id| uuid::Uuid::parse_str(id).is_ok() && self.zone_ids.contains(id))
            && self.wake_zone_ids.iter().collect::<HashSet<_>>().len() == self.wake_zone_ids.len();
        let root_thread_valid = if self.root_thread_id.is_empty() {
            !self.wake_zone_ids.is_empty() || self.root_zone_id.is_some()
        } else {
            uuid::Uuid::parse_str(self.root_thread_id.strip_prefix(crate::antigravity::PREFIX).unwrap_or(&self.root_thread_id)).is_ok()
        };
        if self.chain_root.as_ref().is_some_and(|p|!std::path::Path::new(p).is_absolute()||!(30..=60).contains(&self.interval_minutes)){return Err("PATROL_CHAIN_CONFIG_INVALID".into())}
        if !root_thread_valid
            || !wake_zones_valid
            || self.root_zone_id.as_ref().is_some_and(|id| uuid::Uuid::parse_str(id).is_err() || !self.zone_ids.contains(id))
            || self.zone_ids.is_empty()
            || self.zone_ids.len() > 8
            || self
                .zone_ids
                .iter()
                .any(|id| uuid::Uuid::parse_str(id).is_err())
            || self.zone_ids.iter().collect::<HashSet<_>>().len() != self.zone_ids.len()
            || !(1..=1440).contains(&self.interval_minutes)
            || !(1..=1440).contains(&self.quiet_minutes)
            || !(1..=1440).contains(&self.blocked_alert_minutes)
        {
            return Err("PATROL_CONFIG_INVALID".into());
        }
        Ok(())
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Wake {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thread_id: Option<String>,
    at: i64,
    source_turn: Option<String>,
    native_turn: Option<String>,
    status: String,
    #[serde(default)]
    shape: String,
    #[serde(default)]
    followup_checked: bool,
    #[serde(default)]
    blockers:Vec<Blocker>,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct State {
    #[serde(default,skip_serializing_if="chain_patrol::ChainState::empty")]
    chain:chain_patrol::ChainState,
    last_check_at: i64,
    idle_since: Option<i64>,
    wake: Option<Wake>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    extra_wakes: Vec<Wake>,
    hour_wakes: Vec<i64>,
    #[serde(default)]
    blockers:Vec<Blocker>,
    #[serde(default)]
    blocked_since:BTreeMap<String,i64>,
    #[serde(default)]
    read_error_streak:u32,
    #[serde(default)]
    error_episode:Option<i64>,
}
impl State {
    fn has_wake(&self) -> bool {
        self.wake.is_some() || !self.extra_wakes.is_empty()
    }
    fn all_wakes(&self) -> impl Iterator<Item = &Wake> {
        self.wake.iter().chain(self.extra_wakes.iter())
    }
    fn all_wakes_mut(&mut self) -> impl Iterator<Item = &mut Wake> {
        self.wake.iter_mut().chain(self.extra_wakes.iter_mut())
    }
    fn all_wakes_sent(&self) -> bool {
        self.all_wakes().all(|w| w.status == "SENT")
    }
    fn clear_wakes(&mut self) {
        self.wake = None;
        self.extra_wakes.clear();
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Document {
    enabled: bool,
    config: Option<Config>,
    state: State,
    #[serde(default)]
    last_change: Option<Value>,
}
fn load(core: &RouterCore) -> Result<(i64, Document), String> {
    match core.store.patrol_read()? {
        Some((r, v)) => Ok((
            r,
            serde_json::from_value(v).map_err(|_| "PATROL_STATE_INVALID")?,
        )),
        None => Ok((0, Document::default())),
    }
}
fn save(core: &RouterCore, rev: i64, d: &Document, audit: Option<Value>) -> Result<i64, String> {
    core.store.patrol_save(
        rev,
        &serde_json::to_value(d).map_err(|_| "PATROL_STATE_INVALID")?,
        audit.as_ref(),
    )
}
// Resolve owner-selected seat(s). Existing wakes remain pinned to their original
// recipients; a handover cannot replay them or clear their uncertain receipts.
fn resolve(core: &RouterCore, c: &Config, wakes: &[&Wake]) -> Result<(Config, Vec<String>), String> {
    let mut next = c.clone();
    let wake_zones = c.effective_wake_zones();
    let mut resolved_threads = Vec::new();
    if !wake_zones.is_empty() {
        let view = core.store.management_zones()?;
        let zones = view["zones"].as_array().ok_or("PATROL_ZONES_UNAVAILABLE")?;
        for zone_id in &wake_zones {
            let z = zones.iter().find(|z| z["id"] == *zone_id).ok_or("PATROL_ZONE_NOT_FOUND")?;
            let manager = &z["manager"];
            if manager["provider"] != "CODEX" && manager["provider"] != "ANTIGRAVITY" {
                return Err("PATROL_CODEX_MANAGER_REQUIRED".into());
            }
            let tid = manager["threadId"].as_str().ok_or("PATROL_MANAGER_UNAVAILABLE")?.to_string();
            if !resolved_threads.contains(&tid) {
                resolved_threads.push(tid);
            }
        }
        next.root_zone_id = wake_zones.first().cloned();
        next.root_thread_id = resolved_threads.first().cloned().ok_or("PATROL_MANAGER_UNAVAILABLE")?;
        if !wakes.is_empty() {
            let previous_targets: Vec<&str> = wakes.iter().map(|w| w.thread_id.as_deref().unwrap_or(&c.root_thread_id)).collect();
            if previous_targets.iter().any(|t| !resolved_threads.iter().any(|r| r == t))
                || (c.wake_zone_ids.is_empty() && next.root_thread_id != c.root_thread_id)
            {
                return Err("PATROL_HANDOVER_EXISTING_WAKE".into());
            }
        }
        topology(&view, &next)?;
    } else if !next.root_thread_id.is_empty() {
        if c.chain_root.is_some()&&!core.store.management_zones()?["zones"].as_array().is_some_and(|zones|zones.iter().any(|z|z["managerId"]==next.root_thread_id)) {return Err("PATROL_ROOT_MANAGER_RETIRED_SELECT_CURRENT_SEAT".into());}
        resolved_threads.push(next.root_thread_id.clone());
    }
    Ok((next, resolved_threads))
}
pub(crate) fn status(core: &RouterCore) -> Result<Value, String> {
    let (r, d) = load(core)?;
    let checks = core.store.patrol_history(false)?;
    let undelivered=core.store.undelivered_manager_questions()?;
    let mut all_blockers=serde_json::to_value(&d.state.blockers).map_err(|_|"PATROL_STATE_INVALID")?.as_array().cloned().unwrap_or_default();
    for q in &undelivered { all_blockers.push(json!({"threadId":q["threadId"],"label":q["threadLabel"],"kind":"UNDELIVERED_QUESTION","identity":q["requestId"],"summary":q["summary"],"noticeId":q["noticeId"],"receiverId":q["receiverId"]})); }

    let wakes: Vec<&Wake> = d.state.all_wakes().collect();
    let resolved = d.config.as_ref().map(|c| {let (c, roots)=resolve(core,c,if c.chain_root.is_some(){&[]}else{&wakes})?;topology(&core.store.management_zones()?,&c)?;Ok::<_,String>((c, roots))}).transpose();
    let reason = resolved.as_ref().err().cloned();
    // Chain findings route independently to each freshly appointed zone PM.
    // A retired legacy root must be visible without falsely claiming that those
    // checks have paused, or silently changing the owner's stored configuration.
    let root_warning=d.config.as_ref().is_some_and(|c|c.chain_root.is_some())&&reason.as_deref()==Some("PATROL_ROOT_MANAGER_RETIRED_SELECT_CURRENT_SEAT");
    let (root, roots) = match resolved.ok().flatten() {
        Some((c, roots)) => (Some(c.root_thread_id), roots),
        None => (None, Vec::new()),
    };
    let mut next = d.config.as_ref().filter(|_| d.enabled).map(|c| if d.state.last_check_at == 0 { now() } else { d.state.last_check_at + i64::from(c.interval_minutes)*MINUTE });
    if d.enabled&&d.config.as_ref().is_none_or(|c|c.chain_root.is_none()) { for since in d.state.blocked_since.values() {let due=*since+d.config.as_ref().map(|c|i64::from(c.blocked_alert_minutes)*MINUTE).unwrap_or(30*MINUTE);if due>d.state.last_check_at{next=Some(next.unwrap_or(i64::MAX).min(due));}} }
    if d.enabled&&d.config.as_ref().is_none_or(|c|c.chain_root.is_none()) { if let Some(w)=d.state.all_wakes().find(|w|!w.followup_checked) {next=Some(next.unwrap_or(i64::MAX).min(w.at+30*MINUTE));} }
    Ok(json!({"revision":r,"enabled":d.enabled,"config":d.config,"state":d.state,"lastChange":d.last_change,
        "actualState":if !d.enabled {"OFF"} else if reason.is_some()&&!root_warning {"PAUSED"} else {"ON"},
        "pauseReason":if root_warning{None}else{reason.clone()},"rootRoutingError":if root_warning{reason}else{None},"resolvedRootThreadId":root,"resolvedRootThreadIds":roots,"nextCheckAt":next,
        "undeliveredNotices":core.store.undelivered_manager_events()?,"undeliveredQuestions":undelivered,"blockers":all_blockers,"mode":if d.config.as_ref().is_some_and(|c|c.chain_root.is_some()){"CHAIN_FOCUS"}else{"IDLE_AREAS"},"legacyWakeRetained":d.config.as_ref().is_some_and(|c|c.chain_root.is_some())&&d.state.has_wake(),"wakeInstruction":if d.config.as_ref().is_some_and(|c|c.chain_root.is_some()){chain_patrol::MESSAGE}else{MESSAGE},"hourlyWakeLimit":if d.config.as_ref().is_some_and(|c|c.chain_root.is_some()){None}else{Some(2)},"perFindingOnce":false,"perFindingRoundLimit":4,"repeatIntervalMultipliers":[0,2,4,8],"followupMinutes":if d.config.as_ref().is_some_and(|c|c.chain_root.is_some()){None}else{Some(30)},"scheduler":"HOST_LOCAL_ONLY","claudeApiCalls":false,"claudeMessages":false,"recentChecks":checks,"alerts":crate::production_monitor::patrol_escalations(core)?}))
}
#[derive(Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct OwnerChange { pub request_id:String, pub revision:i64, pub enabled:bool, pub config:Option<Config> }
pub(crate) fn change(core:&RouterCore, input:OwnerChange)->Result<Value,String>{
    let _lock=gate().try_lock().map_err(|_|"PATROL_BUSY")?;
    if uuid::Uuid::parse_str(&input.request_id).is_err(){return Err("PATROL_REQUEST_INVALID".into())}
    let payload=json!({"requestId":input.request_id,"revision":input.revision,"enabled":input.enabled,"config":input.config});
    let (rev,mut d)=load(core)?;
    if let Some(old)=&d.last_change { if old["requestId"]==input.request_id { if old!=&payload{return Err("PATROL_REQUEST_CONFLICT".into())} return status(core); } }
    if rev!=input.revision{return Err("PATROL_STATE_CHANGED".into())}
    apply_config(core,&mut d,input.config,input.enabled)?;
    d.last_change=Some(payload);
    save(core,rev,&d,None)?;
    status(core)
}
fn apply_config(core:&RouterCore,d:&mut Document,config:Option<Config>,enabled:bool)->Result<(),String>{
    if let Some(c)=config {
        c.validate()?;
        let (c, _)=resolve(core,&c,&[])?;
        topology(&core.store.management_zones()?,&c)?;
        if d.config.as_ref()!=Some(&c) && d.state.has_wake()&&c.chain_root.is_none(){return Err("PATROL_EXISTING_WAKE_REQUIRES_ORIGINAL_CONFIG".into())}
        if d.config.as_ref()!=Some(&c) {d.state.idle_since=None;d.state.last_check_at=0;d.state.chain.reset_notified();}
        d.config=Some(c);
    }
    if enabled && d.config.is_none(){return Err("PATROL_CONFIG_REQUIRED".into())}
    d.enabled=enabled;
    Ok(())
}
pub(crate) fn configure(
    core: &RouterCore,
    config: Option<Config>,
    enabled: bool,
) -> Result<Value, String> {
    let _lock = gate().try_lock().map_err(|_| "PATROL_BUSY")?;
    let (rev, mut d) = load(core)?;
    apply_config(core, &mut d, config, enabled)?;
    save(core, rev, &d, None)?;
    status(core)
}
// Stable responsibility identities, never presentation titles or candidate lists.
fn topology(view: &Value, c: &Config) -> Result<Value, String> {
    let zones = view["zones"].as_array().ok_or("PATROL_ZONES_UNAVAILABLE")?;
    let mut rows = Vec::new();
    let mut root = false;
    for id in &c.zone_ids {
        let z = zones
            .iter()
            .find(|z| z["id"] == *id)
            .ok_or("PATROL_ZONE_NOT_FOUND")?;
        let manager = z
            .get("manager")
            .filter(|v| v.is_object())
            .ok_or("PATROL_MANAGER_UNAVAILABLE")?;
        if manager["threadId"] == c.root_thread_id {
            root = true;
        }
        let members = z["members"]
            .as_array()
            .filter(|v| v.len() <= 100)
            .ok_or("PATROL_MEMBERS_UNAVAILABLE")?;
        let ids:Vec<_>=std::iter::once(manager).chain(members.iter().map(|m|&m["conversation"])).map(|v|json!({"threadId":v["threadId"],"provider":v["provider"],"generation":v["generation"],"cwd":v["cwd"]})).collect();
        rows.push(json!({"id":id,"revision":z["revision"],"conversations":ids}));
    }
    if !root {
        return Err("PATROL_ROOT_NOT_ZONE_MANAGER".into());
    }
    Ok(json!(rows))
}
#[derive(Clone, Default)]
struct RootTarget {
    thread_id: String,
    turn: Option<String>,
    generation: i64,
    first_line: String,
}
#[derive(Clone, Default)]
struct Observation {
    running: Vec<String>,
    pending: bool,
    last_activity: i64,
    root_turn: Option<String>,
    root_generation: i64,
    root_first_line: String,
    roots: Vec<RootTarget>,
    summary: Value,
    shape: String,
    blockers:Vec<Blocker>,
}
fn observe(core: &RouterCore, c: &Config) -> Result<Observation, String> {
    let view = core.store.management_zones()?;
    let shape = topology(&view, c)?;
    let (_, resolved_roots) = resolve(core, c, &[])?;
    let root_set: HashSet<String> = resolved_roots.iter().cloned().collect();
    // A fresh positive busy observation is enough to do nothing. Avoid native
    // transcript/RPC reads while production lines are actively using the backend.
    let mut busy = Observation::default();
    let mut zone_states = Vec::new();
    let at = now();
    for zone in view["zones"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|z| c.zone_ids.iter().any(|id| z["id"] == *id))
    {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for row in std::iter::once(&zone["manager"]).chain(
            zone["members"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|m| &m["conversation"]),
        ) {
            *counts
                .entry(row["state"].as_str().unwrap_or("UNKNOWN").into())
                .or_default() += 1;
            if row["state"] == "RUNNING"
                && row["available"] == true
                && row["checkedAt"]
                    .as_i64()
                    .is_some_and(|t| (0..=30_000).contains(&(at - t)))
            {
                busy.running.push(
                    row["threadId"]
                        .as_str()
                        .ok_or("PATROL_MEMBER_UNAVAILABLE")?
                        .into(),
                );
                if row["threadId"] == c.root_thread_id {
                    busy.root_turn = core
                        .store
                        .registered_codex_watch(&c.root_thread_id)?
                        .snapshot
                        .turn_id;
                }
            }
        }
        zone_states.push(json!({"id":zone["id"],"states":counts}));
    }
    if !busy.running.is_empty() {
        busy.summary = json!({"zones":zone_states,"observation":"FRESH_BUSY"});
        return Ok(busy);
    }
    let mut threads = BTreeMap::new();
    for z in shape.as_array().unwrap() {
        for row in z["conversations"].as_array().unwrap() {
            let id = row["threadId"]
                .as_str()
                .ok_or("PATROL_MEMBER_UNAVAILABLE")?;
            threads.insert(id.to_owned(), row.clone());
        }
    }
    let mut o = Observation::default();
    let mut root_map: BTreeMap<String, RootTarget> = BTreeMap::new();
    let mut summary = Vec::new();
    for (id, row) in &threads {
        let cwd = row["cwd"].as_str().ok_or("PATROL_MEMBER_UNAVAILABLE")?;
        let (state, turn, activity) = if row["provider"] == "CLAUDE_CODE" {
            // Local observer/own transcript only. No Claude MCP, HTTP API or prompt.
            let sid = id
                .strip_prefix("claude_code:")
                .ok_or("PATROL_MEMBER_UNAVAILABLE")?;
            let s = crate::claude_code::observed_session(core, sid, Some(cwd))?;
            let claude_pending = s.state == "WAITING_DECISION"
                || s.turn_id
                    .as_deref()
                    .is_some_and(|turn| crate::claude_transcript::awaiting_reply(sid, turn))
                || !core
                    .store
                    .unconfirmed_claude_owner_requests(sid)?
                    .is_empty();
            if claude_pending {o.blockers.push(Blocker::new(id,id,"OWNER_REQUEST",s.turn_id.as_deref().unwrap_or("claude-pending"),"Claude 原生请求等待处理"));}
            let state = match s.state.as_str() {
                "RUNNING" => "RUNNING",
                "WAITING_DECISION"=>"ACTION_REQUIRED",
                "COMPLETE" => "RESULT_READY",
                "EMPTY" => "IDLE",
                "FAILED" => "FAILED",
                "INTERRUPTED" => "INTERRUPTED",
                _ => return Err("PATROL_CLAUDE_STATE_UNCONFIRMED".into()),
            }
            .to_string();
            let activity = s
                .latest_reply
                .as_ref()
                .map(|r| r.completed_at)
                .or(core.store.conversation_message_at(id, cwd)?)
                .unwrap_or(0);
            (state, s.turn_id, activity)
        } else if row["provider"] == "CODEX" || row["provider"] == "ANTIGRAVITY" {
            if core.session.try_lock().is_err() {
                return Err("PATROL_BACKEND_BUSY".into());
            }
            let v = if row["provider"] == "ANTIGRAVITY" {
                crate::antigravity::notice_preflight(core,id,false)?;
                crate::antigravity::state(core,id)?
            } else { crate::watch_chat::read_value(core, id)? };
            if v["watch"]["generation"] != row["generation"] || v["watch"]["cwd"] != row["cwd"] {
                return Err("PATROL_MEMBER_CHANGED".into());
            }
            let label=v["watch"]["label"].as_str().unwrap_or(id);
            o.blockers.extend(blockers::chat(id,label,&v));
            let mut state = v["watch"]["snapshot"]["state"]
                .as_str()
                .ok_or("PATROL_MEMBER_UNAVAILABLE")?
                .to_string();
            if v["externalBusy"] == true || v["ownedTurnId"].is_string() {
                state = "RUNNING".into();
            }
            let turn = v["watch"]["snapshot"]["turnId"].as_str().map(str::to_owned);
            if state == "RESULT_PENDING"
                && v["latestTurn"]["turnId"] == v["watch"]["snapshot"]["turnId"]
                && v["latestTurn"]["status"] == "completed"
                && v["latestTurn"]["willRetry"] == false
            {
                state = "RESULT_READY".into();
            }
            if root_set.contains(id) {
                let generation = v["watch"]["generation"]
                    .as_i64()
                    .ok_or("PATROL_ROOT_UNAVAILABLE")?;
                let text = v["watch"]["snapshot"]["text"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        v["publicMessages"]
                            .as_array()
                            .and_then(|ms| {
                                ms.iter().rev().find(|m| {
                                    m["role"] == "assistant"
                                        && m["turnId"] == v["watch"]["snapshot"]["turnId"]
                                })
                            })
                            .and_then(|m| m["text"].as_str())
                    })
                    .unwrap_or("");
                let first_line = text.lines().next().unwrap_or("").to_string();
                if first_line.len() > 4096 {
                    return Err("PATROL_STOP_LINE_TOO_LARGE".into());
                }
                if id == &c.root_thread_id {
                    o.root_turn = turn.clone();
                    o.root_generation = generation;
                    o.root_first_line = first_line.clone();
                }
                root_map.insert(id.clone(), RootTarget {
                    thread_id: id.clone(),
                    turn: turn.clone(),
                    generation,
                    first_line,
                });
            }
            (
                state,
                turn,
                router_core::codex::source_index::current_activity_at(id, cwd)
                    .or(core.store.conversation_message_at(id, cwd)?)
                    .unwrap_or(0),
            )
        } else {
            return Err("PATROL_PROVIDER_STATE_UNSUPPORTED".into());
        };
        if state == "RUNNING" {
            o.running.push(id.clone())
        } else if !matches!(
            state.as_str(),
            "IDLE" | "RESULT_READY" | "FAILED" | "INTERRUPTED"
        ) {
            if !o.blockers.iter().any(|b|b.thread_id==*id){o.blockers.push(Blocker::new(id,id,"STATE",turn.as_deref().unwrap_or(&state),&state));}
        }
        if activity > now() + 30_000 {
            return Err("PATROL_ACTIVITY_CLOCK_INVALID".into());
        }
        o.last_activity = o.last_activity.max(activity);
        summary.push(json!({"threadId":id,"state":state,"turnId":turn}));
    }
    if topology(&core.store.management_zones()?, c)? != shape {
        return Err("PATROL_MEMBERS_CHANGED".into());
    }
    for row in core.store.patrol_unsettled_items(&threads.keys().cloned().collect::<Vec<_>>(),"")? {
        let id=row["threadId"].as_str().unwrap_or_default();
        o.blockers.push(Blocker::new(id,id,"UNKNOWN_RECEIPT",row["id"].as_str().unwrap_or("unknown"),row["status"].as_str().unwrap_or("UNKNOWN")));
    }
    let mut blocker_keys=HashSet::new();o.blockers.retain(|b|blocker_keys.insert(b.key()));
    o.pending=!o.blockers.is_empty();
    o.roots = resolved_roots.iter().filter_map(|id| root_map.get(id).cloned()).collect();
    o.shape = fingerprint(&shape);
    o.summary = json!({"zones":shape.as_array().unwrap().iter().map(|z|{let mut counts:BTreeMap<String,usize>=BTreeMap::new();for row in z["conversations"].as_array().unwrap(){if let Some(entry)=summary.iter().find(|s|s["threadId"]==row["threadId"]){*counts.entry(entry["state"].as_str().unwrap_or("UNKNOWN").into()).or_default()+=1;}}json!({"id":z["id"],"states":counts})}).collect::<Vec<_>>(),"pending":o.pending});
    Ok(o)
}
fn fingerprint(v: &Value) -> String {
    format!("{:x}", Sha256::digest(v.to_string().as_bytes()))
}
fn stop_line(s: &str) -> bool {
    s.starts_with("【停：等用户】") || s.starts_with("【停：等决策】")
}
fn audit(
    at: i64,
    o: Option<&Observation>,
    decision: &str,
    receipt: Option<&str>,
    error: Option<&str>,
) -> Value {
    json!({"at":at,"zones":o.map(|o|o.summary.clone()),"decision":decision,"receiptId":receipt,"errorCode":error,"blockers":o.map(|o|&o.blockers).cloned().unwrap_or_default()})
}
fn alert(
    core: &RouterCore,
    c: &Config,
    at: i64,
    key: &str,
    kind: &str,
    turn: Option<&str>,
    line: &str,
    notify: &impl Fn(&str, &str, &str) -> Result<(), String>,
) -> Result<bool, String> {
    let body = format!(
        "区域：{}\n{}\nturnId：{}",
        c.zone_ids.iter().map(|id|{let view=core.store.management_zones().unwrap_or_default();let label=view["zones"].as_array().and_then(|zs|zs.iter().find(|z|z["id"]==*id)).and_then(|z|z["name"].as_str()).unwrap_or(id);format!("{label} ({id})")}).collect::<Vec<_>>().join(", "),
        line,
        turn.unwrap_or("尚未确认")
    );
    let value = json!({"at":at,"kind":kind,"zoneIds":c.zone_ids,"rootThreadId":c.root_thread_id,"turnId":turn,"line":line});
    if core.store.patrol_alert_once(key, at, &value)? {
        let result = notify("Starling 巡检提醒", &body, key);
        core.store.patrol_alert_delivery(
            key,
            if result.is_ok() {
                "ACCEPTED_BY_OS"
            } else {
                "UNAVAILABLE_SEE_PATROL_STATUS"
            },
        )?;
        return Ok(true);
    }
    Ok(false)
}
fn send(core: &RouterCore, c: &Config, o: &Observation, id: &str) -> Result<Value, String> {
    if core.store.watch_failure_breaker_tripped(&c.root_thread_id) == Ok(true) {
        return Err("PATROL_TARGET_FAILURE_BREAKER_TRIPPED".into());
    }
    let (mode, turn) = if c.root_thread_id.starts_with(crate::antigravity::PREFIX) {
        let (watch,mode,turn)=crate::antigravity::notice_preflight(core,&c.root_thread_id,true)?;
        if watch.generation!=o.root_generation{return Err("PATROL_ROOT_CHANGED_NOT_SENT".into())}
        (mode,turn)
    } else { crate::watch_chat::automatic_reply_target(core,&c.root_thread_id,o.root_generation,None)? };
    if mode != "SEND" || turn != o.root_turn {
        return Err("PATROL_ROOT_CHANGED_NOT_SENT".into());
    }
    crate::watch_chat::command(
        core,
        crate::watch_chat::ChatCommand::Send {
            thread_id: c.root_thread_id.clone(),
            id: id.into(),
            generation: o.root_generation,
            source_sequence: None,
            expected_turn_id: turn,
            mode,
            queue_requested: false,
            text: blockers::wake_message(&c.root_thread_id,&o.blockers),
            options: Default::default(),
        },
    )
}
fn evaluate(
    core: &RouterCore,
    at: i64,
    observe: &impl Fn(&Config) -> Result<Observation, String>,
    send: &impl Fn(&Config, &Observation, &str) -> Result<Value, String>,
    notify: &impl Fn(&str, &str, &str) -> Result<(), String>,
) -> Result<(), String> {
    let (mut rev, mut d) = load(core)?;
    if !d.enabled {
        return Ok(());
    }
    let original = d.config.clone().ok_or("PATROL_CONFIG_REQUIRED")?;
    let active_wakes: Vec<&Wake> = d.state.all_wakes().collect();
    let (c, resolved_roots) = match resolve(core, &original, &active_wakes) {
        Ok(v)=>v,
        Err(e)=>{ if at-d.state.last_check_at >= i64::from(original.interval_minutes)*MINUTE { d.state.last_check_at=at; save(core,rev,&d,Some(audit(at,None,"暂停",d.state.wake.as_ref().map(|w|w.id.as_str()),Some(&e))))?; } return Ok(()); }
    };
    if c != original { d.config=Some(c.clone()); d.state.idle_since=None; }

    let followup = d
        .state
        .all_wakes()
        .any(|w| !w.followup_checked && at - w.at >= 30 * MINUTE);
    let blocked_due=d.state.blocked_since.values().any(|since|{let due=*since+i64::from(c.blocked_alert_minutes)*MINUTE;at>=due&&d.state.last_check_at<due});
    if !followup && !blocked_due
        && d.state.last_check_at > 0
        && at - d.state.last_check_at < i64::from(c.interval_minutes) * MINUTE
    {
        return Ok(());
    }
    d.state.last_check_at = at;
    for w in d.state.all_wakes_mut() {
        if followup && at - w.at >= 30 * MINUTE {
            w.followup_checked = true;
        }
        if matches!(
            w.status.as_str(),
            "CLAIMED" | "SENDING" | "UNKNOWN" | "QUEUED"
        ) {
            let receipt = core.store.watch_reply(&w.id)?;
            if let Some(r) = receipt {
                w.status = r.status;
                w.native_turn = r.turn_id;
            } else if w.status == "CLAIMED" {
                w.status = "UNKNOWN".into();
            }
        }
    }
    let o = match observe(&c) {
        Ok(o) => o,
        Err(e) => {
            d.state.read_error_streak+=1;
            let episode=*d.state.error_episode.get_or_insert(at);
            if d.state.read_error_streak>=3 {alert(core,&c,at,&format!("read-failure:{episode}"),"READ_FAILURE",None,&format!("连续 {} 次读取失败：{}",d.state.read_error_streak,e),notify)?;}
            let mut row = audit(
                at,
                None,
                "读取失败",
                d.state.wake.as_ref().map(|w| w.id.as_str()),
                Some(&e),
            );
            row["zones"] = json!({"zones":c.zone_ids.iter().map(|id|json!({"id":id,"states":{"UNAVAILABLE":1}})).collect::<Vec<_>>()});
            save(core, rev, &d, Some(row))?;
            return Ok(());
        }
    };
    d.state.read_error_streak=0;d.state.error_episode=None;
    d.state.blockers=o.blockers.clone();
    let root_targets: Vec<RootTarget> = if !o.roots.is_empty() {
        o.roots.clone()
    } else {
        vec![RootTarget {
            thread_id: c.root_thread_id.clone(),
            turn: o.root_turn.clone(),
            generation: o.root_generation,
            first_line: o.root_first_line.clone(),
        }]
    };
    let root_id_set: HashSet<&str> = resolved_roots.iter().map(String::as_str).chain(std::iter::once(c.root_thread_id.as_str())).collect();
    let own_root_running = d.state.all_wakes().any(|w| {
        let tid = w.thread_id.as_deref().unwrap_or(&c.root_thread_id);
        let obs_turn = root_targets.iter().find(|r| r.thread_id == tid).map(|r| &r.turn);
        w.status != "SENT" || obs_turn.is_some_and(|t| w.native_turn == *t)
    });
    if !o.running.is_empty() {
        if (o.running.iter().any(|id| !root_id_set.contains(id.as_str())) || !own_root_running)
            && d.state.all_wakes_sent() {
            d.state.idle_since = None;
            d.state.clear_wakes();
        }
        d.state.blocked_since.clear();
        save(core, rev, &d, Some(audit(at, Some(&o), "不动", None, None)))?;
        return Ok(());
    }
    blockers::record(core,&c,&mut d,at,&o.blockers,notify)?;
    let mut stop_raised = false;
    let mut eligible_roots = Vec::new();
    let mut any_stopped = false;
    let mut any_blocked_root = false;
    for target in &root_targets {
        if stop_line(&target.first_line) {
            any_stopped = true;
            let turn = target
                .turn
                .as_deref()
                .ok_or("PATROL_ROOT_TURN_UNAVAILABLE")?;
            if alert(
                core,
                &c,
                at,
                &format!("stop:{}:{turn}", target.thread_id),
                "STOP_MARKER",
                Some(turn),
                &target.first_line,
                notify,
            )? {
                stop_raised = true;
            }
            continue;
        }
        if (o.pending && o.blockers.is_empty()) || o.blockers.iter().any(|b| b.thread_id == target.thread_id) {
            any_blocked_root = true;
            continue;
        }
        eligible_roots.push(target.clone());
    }
    if eligible_roots.is_empty() {
        let decision = if stop_raised { "提醒用户" } else { "不动" };
        let err = if any_blocked_root && !any_stopped { Some("PENDING_REQUEST_OR_RECEIPT") } else { None };
        save(core, rev, &d, Some(audit(at, Some(&o), decision, None, err)))?;
        return Ok(());
    }
    // Terminal native observations and their last activity can already prove
    // the quiet threshold. Do not impose an extra full polling interval.
    let quiet_since = if o.last_activity > 0 {
        o.last_activity.min(at)
    } else {
        at
    };
    let idle = *d.state.idle_since.get_or_insert(quiet_since);
    if at - idle < i64::from(c.quiet_minutes) * MINUTE
        || at - o.last_activity < i64::from(c.quiet_minutes) * MINUTE
    {
        save(
            core,
            rev,
            &d,
            Some(audit(at, Some(&o), "不动", None, Some("QUIET_THRESHOLD"))),
        )?;
        return Ok(());
    }
    if let Some(w) = &d.state.wake {
        let mut raised = false;
        let all_sent = d.state.all_wakes_sent();
        if at - w.at >= 30 * MINUTE {
            raised = alert(
                core,
                &c,
                at,
                &format!("stalled:{}", w.id),
                "STILL_IDLE",
                o.root_turn.as_deref(),
                if all_sent {
                    "巡检叫醒后仍空着"
                } else {
                    "巡检投递尚未确认，请核查原回执；不会自动重发"
                },
                notify,
            )?;
        }
        save(
            core,
            rev,
            &d,
            Some(audit(
                at,
                Some(&o),
                if raised { "提醒用户" } else { "不动" },
                Some(&w.id),
                Some("SAME_IDLE_EPISODE"),
            )),
        )?;
        return Ok(());
    }
    d.state.hour_wakes.retain(|t| at - *t < 60 * MINUTE);
    if d.state.hour_wakes.len() >= 2 {
        save(
            core,
            rev,
            &d,
            Some(audit(at, Some(&o), "不动", None, Some("HOURLY_LIMIT"))),
        )?;
        return Ok(());
    }
    let planned: Vec<(RootTarget, Wake)> = eligible_roots
        .into_iter()
        .map(|target| {
            let id = uuid::Uuid::new_v4().to_string();
            let wake = Wake {
                id,
                thread_id: Some(target.thread_id.clone()),
                at,
                source_turn: target.turn.clone(),
                native_turn: None,
                status: "CLAIMED".into(),
                shape: o.shape.clone(),
                followup_checked: false,
                blockers: o.blockers.clone(),
            };
            (target, wake)
        })
        .collect();
    let primary_id = planned[0].1.id.clone();
    d.state.wake = Some(planned[0].1.clone());
    d.state.extra_wakes = planned.iter().skip(1).map(|(_, w)| w.clone()).collect();
    d.state.hour_wakes.push(at);
    // Commit all wake intents before any native write. A crash/missing acknowledgement
    // is retained per recipient for user reconciliation; this worker never retries.
    rev = save(
        core,
        rev,
        &d,
        Some(audit(
            at,
            Some(&o),
            "叫醒",
            Some(&primary_id),
            Some("INTENT_COMMITTED"),
        )),
    )?;
    let mut any_error = false;
    for (idx, (target, wake)) in planned.iter().enumerate() {
        let mut target_cfg = c.clone();
        target_cfg.root_thread_id = target.thread_id.clone();
        let mut target_obs = o.clone();
        target_obs.root_turn = target.turn.clone();
        target_obs.root_generation = target.generation;
        target_obs.root_first_line = target.first_line.clone();
        let result = send(&target_cfg, &target_obs, &wake.id);
        let receipt = core.store.watch_reply(&wake.id)?;
        let w = if idx == 0 {
            d.state.wake.as_mut().unwrap()
        } else {
            &mut d.state.extra_wakes[idx - 1]
        };
        w.status = receipt
            .as_ref()
            .map(|r| r.status.clone())
            .or_else(|| {
                result
                    .as_ref()
                    .ok()
                    .and_then(|v| v["status"].as_str().map(str::to_owned))
            })
            .unwrap_or("UNKNOWN".into());
        w.native_turn = receipt.and_then(|r| r.turn_id).or_else(|| {
            result
                .as_ref()
                .ok()
                .and_then(|v| v["turnId"].as_str().map(str::to_owned))
        });
        if result.is_err() {
            any_error = true;
        }
    }
    let error = any_error.then_some("PATROL_SEND_NOT_CONFIRMED");
    save(
        core,
        rev,
        &d,
        Some(audit(at, Some(&o), "叫醒", Some(&primary_id), error)),
    )?;
    Ok(())
}
fn rearm_observed_work(core: &RouterCore, at: i64) -> Result<(), String> {
    let (rev, mut d) = load(core)?;
    if !d.enabled || (!d.state.has_wake() && d.state.idle_since.is_none()) {
        return Ok(());
    }
    if !d.state.all_wakes_sent() { return Ok(()); }
    let (c, resolved_roots) = resolve(core, d.config.as_ref().ok_or("PATROL_CONFIG_REQUIRED")?, &[])?;
    let root_id_set: HashSet<&str> = resolved_roots.iter().map(String::as_str).chain(std::iter::once(c.root_thread_id.as_str())).collect();

    let view = core.store.management_zones()?;
    topology(&view, &c)?;
    let running = view["zones"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|z| c.zone_ids.iter().any(|id| z["id"] == *id))
        .any(|z| {
            std::iter::once(&z["manager"])
                .chain(
                    z["members"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|m| &m["conversation"]),
                )
                .any(|r| {
                    r["threadId"].as_str().is_some_and(|tid| !root_id_set.contains(tid))
                        && r["state"] == "RUNNING"
                        && r["available"] == true
                        && r["checkedAt"].as_i64().is_some_and(|t| at - t <= 30_000)
                })
        });
    if running {
        d.state.idle_since = None;
        d.state.clear_wakes();
        save(core, rev, &d, None)?;
    }
    Ok(())
}
pub(crate) fn tick(core: &RouterCore) {
    let Ok(_lock) = gate().try_lock() else {
        return;
    };
    let _ = crate::claude_manager_wake::tick(core);
    let _ = blockers::notice_alerts(core,now(),&crate::watch_notifications::show_patrol_and_push);
    crate::stalled_runs::tick(core);
    if load(core).ok().is_some_and(|(_,d)|d.config.as_ref().is_some_and(|c|c.chain_root.is_some())){let _=chain_patrol::evaluate(core,now(),&chain_patrol::read,&|p|chain_patrol::send(core,p));return;}
    let _ = rearm_observed_work(core, now());
    let _ = evaluate(
        core,
        now(),
        &|c| observe(core, c),
        &|c, o, id| send(core, c, o, id),
        &crate::watch_notifications::show_patrol,
    );
}
// Inside the existing physical native write path, recheck local owner policy and
// responsibility membership. This cannot grant steering or bypass UNKNOWN.
pub(crate) fn guard(
    core: &RouterCore,
    r: &router_core::store::watch_reply::WatchReply,
    s: &crate::host_application::Session,
) -> Result<(), String> {
    chain_patrol::guard(core,r)?;
    let (_, d) = load(core)?;
    let Some(w) = d.state.all_wakes().find(|w| w.id == r.id) else {
        return Ok(());
    };
    let c = d.config.as_ref().ok_or("PATROL_CONFIG_REQUIRED")?;
    let target_thread_id = w.thread_id.as_deref().unwrap_or(&c.root_thread_id);
    if !d.enabled
        || r.thread_id != target_thread_id
        || r.text != blockers::wake_message(target_thread_id,&w.blockers)
        || r.mode != "SEND"
        || r.expected_turn_id != w.source_turn
        || w.status != "CLAIMED"
    {
        return Err("PATROL_POLICY_CHANGED_NOT_SENT".into());
    }
    let view = core.store.management_zones()?;
    let active_wakes: Vec<&Wake> = d.state.all_wakes().collect();
    let (resolved, _) = resolve(core, c, &active_wakes)?;
    let shape = topology(&view, &resolved)?;
    if fingerprint(&shape) != w.shape {
        return Err("PATROL_MEMBERS_CHANGED_NOT_SENT".into());
    }
    if core.store.patrol_has_unsettled_except(&[target_thread_id.to_string()], &r.id)?
        || s.pending_codex_requests
            .values()
            .any(|p| !p.responded && p.thread_id==target_thread_id)
    {
        return Err("PATROL_REQUEST_BECAME_PENDING_NOT_SENT".into());
    }
    let batch_targets: HashSet<&str> = d.state.all_wakes().map(|item| item.thread_id.as_deref().unwrap_or(&c.root_thread_id)).collect();
    for z in shape.as_array().unwrap() {
        for row in z["conversations"].as_array().unwrap() {
            let id = row["threadId"]
                .as_str()
                .ok_or("PATROL_MEMBER_UNAVAILABLE")?;
            if !batch_targets.contains(id) {
                if row["provider"] == "CLAUDE_CODE" {
                    let sid = id
                        .strip_prefix("claude_code:")
                        .ok_or("PATROL_MEMBER_UNAVAILABLE")?;
                    let cwd = row["cwd"].as_str().ok_or("PATROL_MEMBER_UNAVAILABLE")?;
                    let current = crate::claude_code::observed_session(core, sid, Some(cwd))?;
                    if !matches!(current.state.as_str(),"COMPLETE"|"EMPTY"|"FAILED"|"INTERRUPTED"|"WAITING_DECISION")
                    {
                        return Err("PATROL_ZONE_BECAME_BUSY_NOT_SENT".into());
                    }
                }
                if s.adapter.as_ref().is_some_and(|a| a.is_turn_active(id)) || (row["provider"]=="ANTIGRAVITY" && crate::antigravity::active_in(&s.antigravity,id)) {
                    return Err("PATROL_ZONE_BECAME_BUSY_NOT_SENT".into());
                }
                let state = view["zones"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["id"] == z["id"])
                    .and_then(|v| {
                        if v["manager"]["threadId"] == id {
                            Some(&v["manager"])
                        } else {
                            v["members"]
                                .as_array()
                                .and_then(|ms| {
                                    ms.iter().find(|m| m["conversation"]["threadId"] == id)
                                })
                                .map(|m| &m["conversation"])
                        }
                    })
                    .and_then(|v| v["state"].as_str());
                if state == Some("RUNNING") {
                    return Err("PATROL_ZONE_BECAME_BUSY_NOT_SENT".into());
                }
            }
        }
    }
    Ok(())
}
#[cfg(test)]
pub(crate) fn chain_fixture(core:&RouterCore,at:i64,value:Value)->Result<(),String>{chain_patrol::evaluate(core,at,&|_|serde_json::from_value(value.clone()).map_err(|_|"fixture invalid".into()),&|p|chain_patrol::send(core,p))}
#[cfg(test)]
mod tests;
