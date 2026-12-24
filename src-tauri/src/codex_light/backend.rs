//! The on-demand stdio app-server. It exits when nothing needs it.
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, oneshot};

/// A held thread cannot be opened in Desktop, so a pin lasts only as long as it must.
/// An unsent new thread only exists in this backend, so it waits for its first turn.
pub(super) const NEW_THREAD_LIMIT: Duration = Duration::from_secs(15 * 60);
/// A resume is normally followed at once by the send it was made for.
pub(super) const RESUMED_LIMIT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PinKind {
    Created,
    Resumed,
}

#[derive(Clone)]
struct Pin {
    kind: PinKind,
    active: bool,
    goal_active: bool,
    had_turn: bool,
    discarding: bool,
    has_goal: bool,
    since: Instant,
}

pub(super) struct Backend {
    child: Mutex<Option<Child>>,
    stdin: Mutex<Option<ChildStdin>>,
    pending: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    next_id: AtomicU64,
    pins: Arc<Mutex<HashMap<String, Pin>>>,
    last_used: Mutex<Instant>,
    mcp_refresh: Mutex<HashMap<String,Value>>,
    mcp_refresh_gate: tokio::sync::Mutex<()>,
    empty_creation_gate: tokio::sync::Mutex<()>,
    in_flight: AtomicU64,
    dead: Arc<AtomicBool>,
    /// Tells this process's requests from those of the one it replaced; both number from zero.
    generation: u64,
    /// Program files this process still needs. Codex removes them when it updates itself.
    files: Vec<PathBuf>,
    /// Every thread it loaded. It keeps their writer locks until it exits, released or not.
    loaded: Mutex<HashSet<String>>,
}

/// The process's own request id inside the tagged one the Host is shown.
pub(super) fn native_request_id(tagged: &str) -> Option<(u64, &str)> {
    let raw = tagged.strip_prefix("backend:")?;
    let later = raw.strip_prefix('g').and_then(|rest| rest.split_once('/')).and_then(|(generation, raw)| Some((generation.parse().ok()?, raw)));
    Some(later.unwrap_or((0, raw)))
}

/// A call whose outcome is unknown because the process went away.
pub(super) struct BackendLost;

impl Backend {
    pub fn start(mut command: Command, files: Vec<PathBuf>, generation: u64, out: mpsc::UnboundedSender<Value>) -> Result<Arc<Self>, String> {
        command.args(["app-server", "--stdio"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = command.spawn().map_err(|_| "CODEX_LIGHT_BACKEND_START_FAILED")?;
        let stdin = child.stdin.take().ok_or("CODEX_LIGHT_BACKEND_START_FAILED")?;
        let stdout = child.stdout.take().ok_or("CODEX_LIGHT_BACKEND_START_FAILED")?;
        let backend = Arc::new(Self {
            child: Mutex::new(Some(child)),
            stdin: Mutex::new(Some(stdin)),
            pending: Arc::default(),
            next_id: AtomicU64::new(1),
            pins: Arc::default(),
            last_used: Mutex::new(Instant::now()),
            mcp_refresh: Mutex::default(),
            mcp_refresh_gate: tokio::sync::Mutex::new(()),
            empty_creation_gate: tokio::sync::Mutex::new(()),
            in_flight: AtomicU64::new(0),
            dead: Arc::default(),
            generation,
            files,
            loaded: Mutex::default(),
        });
        let reader = backend.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
                reader.dispatch(message, &out);
            }
            reader.dead.store(true, Ordering::SeqCst);
            reader.pending.lock().unwrap().clear();
            // Running turns died with the process. Report that, as the Host cannot see it.
            let pins = std::mem::take(&mut *reader.pins.lock().unwrap());
            for (thread, pin) in pins {
                if pin.active || pin.goal_active {
                    let _ = out.send(json!({"method":"thread/status/changed","params":{"threadId":thread,"status":{"type":"notLoaded"}}}));
                }
            }
        });
        Ok(backend)
    }

    fn tagged(&self, id: &Value) -> String {
        if self.generation == 0 { format!("backend:{id}") } else { format!("backend:g{}/{id}", self.generation) }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// True once an update removed files this process still needs: what runs keeps running,
    /// but a new turn can no longer start its helper.
    pub fn outdated(&self) -> bool {
        self.files.iter().any(|file| matches!(std::fs::metadata(file), Err(error) if error.kind() == std::io::ErrorKind::NotFound))
    }

    /// Threads with work only this process can finish.
    pub fn working_threads(&self) -> Vec<String> {
        self.pins.lock().unwrap().iter()
            .filter(|(_, pin)| pin.active || pin.goal_active || pin.discarding)
            .map(|(thread, _)| thread.clone()).collect()
    }

    pub fn finished_everything(&self) -> bool {
        self.in_flight.load(Ordering::SeqCst) == 0 && self.working_threads().is_empty()
    }

    pub fn loaded_threads(&self) -> Vec<String> {
        self.loaded.lock().unwrap().iter().cloned().collect()
    }

    pub fn loaded_here(&self, thread: &str) -> bool {
        self.loaded.lock().unwrap().contains(thread)
    }

    fn dispatch(&self, message: Value, out: &mpsc::UnboundedSender<Value>) {
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str).map(str::to_owned);
        match (id, method) {
            (Some(id), None) => {
                let sender = id.as_u64().and_then(|id| self.pending.lock().unwrap().remove(&id));
                if let Some(sender) = sender {
                    let _ = sender.send(message);
                }
            }
            (Some(id), Some(_)) => {
                // A server request. Tag its id so the Host's answer finds its way back here.
                let mut forwarded = message;
                forwarded["id"] = json!(self.tagged(&id));
                let _ = out.send(forwarded);
            }
            (None, Some(method)) => {
                self.track(&method, &message);
                let mut message = message;
                // The Host knows this request by the tagged id it was shown.
                if method == "serverRequest/resolved" {
                    if let Some(raw) = message.pointer("/params/requestId").cloned() {
                        message["params"]["requestId"] = json!(self.tagged(&raw));
                    }
                }
                let _ = out.send(message);
            }
            _ => {}
        }
    }

    fn track(&self, method: &str, message: &Value) {
        let thread = message.pointer("/params/threadId").or_else(|| message.pointer("/params/thread/id")).and_then(Value::as_str);
        let Some(thread) = thread else { return };
        let mut pins = self.pins.lock().unwrap();
        match method {
            "thread/goal/updated" => {
                if let Some(pin)=pins.get_mut(thread){pin.has_goal=true;}
                self.set_goal_active_locked(&mut pins,thread,message.pointer("/params/goal/status").and_then(Value::as_str)==Some("active"));
            }
            "thread/goal/cleared" => {if let Some(pin)=pins.get_mut(thread){pin.has_goal=false;}self.set_goal_active_locked(&mut pins,thread,false)},
            "turn/started" => {
                if let Some(pin) = pins.get_mut(thread) {
                    pin.active = true;
                    pin.had_turn = true;
                    pin.since = Instant::now();
                }
            }
            "turn/completed" => {
                if let Some(pin) = pins.get_mut(thread) {
                    pin.active = false;
                    pin.since = Instant::now();
                }
            }
            "thread/closed" => {
                pins.remove(thread);
                self.mcp_refresh.lock().unwrap().remove(thread);
                self.loaded.lock().unwrap().remove(thread);
            }
            _ => {}
        }
    }

    pub async fn initialize(&self) -> Result<(), String> {
        let reply = self
            .call("initialize", json!({"clientInfo":{"name":"agbrio_light","title":"Starling","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true,"requestAttestation":false}}), Duration::from_secs(30))
            .await
            .map_err(|_| "CODEX_LIGHT_BACKEND_START_FAILED")?;
        if reply.get("error").is_some() {
            return Err("CODEX_LIGHT_BACKEND_START_FAILED".into());
        }
        self.write(&json!({"method":"initialized"}));
        Ok(())
    }

    fn write(&self, message: &Value) -> bool {
        let mut stdin = self.stdin.lock().unwrap();
        let Some(stdin) = stdin.as_mut() else { return false };
        writeln!(stdin, "{message}").is_ok() && stdin.flush().is_ok()
    }

    pub fn queue_mcp_refresh(&self,thread:&str)->Value{
        let status=json!({"state":"QUEUED_NEXT_TURN","threadId":thread,"originalBackend":true,"nativeSendPerformed":false,"descriptionVerified":false});
        self.mcp_refresh.lock().unwrap().insert(thread.into(),status.clone());status
    }
    pub fn mcp_refresh_status(&self,thread:&str)->Value{self.mcp_refresh.lock().unwrap().get(thread).cloned().unwrap_or_else(||json!({"state":"NEXT_LOCAL_TURN","threadId":thread,"originalBackend":true,"descriptionVerified":false,"nativeSendPerformed":false}))}
    pub async fn call(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, BackendLost> {
        let thread=params["threadId"].as_str().unwrap_or_default();
        // Empty-creation rollback and the first native turn share the same gate.
        // A turn already offered/announced, a resumed thread or active Goal can
        // never be discarded. An ambiguous discard stays fenced, never retried.
        let created=self.pins.lock().unwrap().get(thread).is_some_and(|pin|pin.kind==PinKind::Created);
        let _write_gate=if method=="agbrio/creation/discard-empty"||created&&matches!(method,"turn/start"|"thread/goal/set"|"thread/goal/clear"){Some(self.empty_creation_gate.lock().await)}else{None};
        if method=="agbrio/creation/discard-empty"{
            let empty=|pin:&Pin|pin.kind==PinKind::Created&&!pin.active&&!pin.had_turn&&!pin.has_goal&&!pin.goal_active&&!pin.discarding;
            if !self.pins.lock().unwrap().get(thread).is_some_and(empty){return Ok(json!({"error":{"code":-32600,"message":"CODEX_CREATION_ROLLBACK_NOT_PROVEN_EMPTY"}}))}
            let goal=self.call_raw("thread/goal/get",json!({"threadId":thread}),timeout).await?;
            if goal.pointer("/result/goal")!=Some(&Value::Null){return Ok(json!({"error":{"code":-32600,"message":"CODEX_CREATION_ROLLBACK_NOT_PROVEN_EMPTY"}}))}
            let allowed={let mut pins=self.pins.lock().unwrap();if let Some(pin)=pins.get_mut(thread){if empty(pin){pin.discarding=true;true}else{false}}else{false}};
            if !allowed{return Ok(json!({"error":{"code":-32600,"message":"CODEX_CREATION_ROLLBACK_NOT_PROVEN_EMPTY"}}))}
            return self.call_raw("thread/unsubscribe",json!({"threadId":thread}),timeout).await;
        }
        if matches!(method,"thread/goal/set"|"thread/goal/clear"){
            let mut pins=self.pins.lock().unwrap();
            let Some(pin)=pins.get_mut(thread)else{return Ok(json!({"error":{"code":-32600,"message":"CODEX_CREATION_DISCARDED_NOT_SENT"}}))};
            if pin.discarding{return Ok(json!({"error":{"code":-32600,"message":"CODEX_CREATION_DISCARDED_NOT_SENT"}}))}if method=="thread/goal/set"{pin.has_goal=true;}
        }
        if method=="turn/start"&&!thread.is_empty(){
            if self.pins.lock().unwrap().get(thread).is_none_or(|pin|pin.discarding){return Ok(json!({"error":{"code":-32600,"message":"CODEX_CREATION_DISCARDED_NOT_SENT"}}))}
            // No active-turn injection or auxiliary app-server: this is the exact
            // existing connection, immediately before its already-authorized turn.
            let _gate=self.mcp_refresh_gate.lock().await;
            let needed=self.mcp_refresh.lock().unwrap().get(thread).is_none_or(|s|s["state"]=="QUEUED_NEXT_TURN");
            if needed{
                let reload=self.call_raw("app/installed",json!({"threadId":thread,"forceRefresh":true}),Duration::from_secs(10)).await;
                let state=match reload{Ok(ref v)if v.get("error").is_none()=>"RELOAD_ACCEPTED",_=>"REFRESH_UNCONFIRMED"};
                self.mcp_refresh.lock().unwrap().insert(thread.into(),json!({"state":state,"threadId":thread,"originalBackend":true,"descriptionVerified":false,"nativeSendPerformed":false}));
            }
        }
        let reply=self.call_raw(method,params.clone(),timeout).await;
        if method=="turn/start"&&!thread.is_empty()&&reply.as_ref().is_ok_and(|v|v.get("error").is_none()){
            let accepted=self.mcp_refresh.lock().unwrap().get(thread).is_some_and(|s|s["state"]=="RELOAD_ACCEPTED");
            if accepted{
                let catalog=self.call_raw("mcpServerStatus/list",json!({"threadId":thread,"detail":"toolsAndAuthOnly","limit":100}),Duration::from_secs(5)).await;
                let verified=catalog.as_ref().is_ok_and(|v|v.get("error").is_none()&&super::mcp_refresh::fallback_description_present(v));
                let state=if verified{"DESCRIPTION_VERIFIED"}else{"RELOADED_DESCRIPTION_NOT_CONFIRMED"};
                let mut statuses=self.mcp_refresh.lock().unwrap();
                // A request made after turn/start belongs to the next boundary.
                if statuses.get(thread).is_some_and(|s|s["state"]=="RELOAD_ACCEPTED"){
                    statuses.insert(thread.into(),json!({"state":state,"threadId":thread,"originalBackend":true,"descriptionVerified":verified,"nativeSendPerformed":false}));
                }
            }
        }
        reply
    }
    async fn call_raw(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, BackendLost> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, sender);
        self.in_flight.fetch_add(1, Ordering::SeqCst);
        *self.last_used.lock().unwrap() = Instant::now();
        let reply = if self.write(&json!({"id":id,"method":method,"params":params})) {
            tokio::time::timeout(timeout, receiver).await.ok().and_then(Result::ok)
        } else {
            None
        };
        self.pending.lock().unwrap().remove(&id);
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
        *self.last_used.lock().unwrap() = Instant::now();
        reply.ok_or(BackendLost)
    }

    pub fn answer_server_request(&self, raw_id: &str, result: &Value) -> bool {
        let id: Value = serde_json::from_str(raw_id).unwrap_or_else(|_| json!(raw_id));
        self.write(&json!({"id":id,"result":result}))
    }

    pub fn is_dead(&self) -> bool {
        self.dead.load(Ordering::SeqCst)
    }

    pub fn pin(&self, thread: &str, kind: PinKind) {
        // The Host resumes a thread it sees running, so an existing pin keeps what it knows:
        // overwriting it would forget the running turn and could release the thread mid-task.
        self.loaded.lock().unwrap().insert(thread.to_owned());
        self.pins.lock().unwrap().entry(thread.to_owned()).or_insert(Pin { kind, active: false, goal_active:false, had_turn: false, discarding:false, has_goal:false, since: Instant::now() });
    }

    fn set_goal_active_locked(&self,pins:&mut HashMap<String,Pin>,thread:&str,active:bool){
        if let Some(pin)=pins.get_mut(thread){pin.goal_active=active;pin.since=Instant::now();}
    }
    pub fn set_goal_active(&self,thread:&str,active:bool){self.set_goal_active_locked(&mut self.pins.lock().unwrap(),thread,active);}

    pub fn mark_active(&self, thread: &str) {
        if let Some(pin) = self.pins.lock().unwrap().get_mut(thread) {
            pin.active = true;
            pin.had_turn = true;
            pin.since = Instant::now();
        }
    }

    pub fn mark_idle(&self, thread: &str) {
        if let Some(pin) = self.pins.lock().unwrap().get_mut(thread) {
            pin.active = false;
            pin.since = Instant::now();
        }
    }

    pub fn unpin(&self, thread: &str) {
        self.pins.lock().unwrap().remove(thread);
        self.mcp_refresh.lock().unwrap().remove(thread);
    }

    pub fn is_pinned(&self, thread: &str) -> bool {
        self.pins.lock().unwrap().contains_key(thread)
    }
    #[cfg(test)]
    pub(super) fn age_pin_for_test(&self,thread:&str){if let Some(pin)=self.pins.lock().unwrap().get_mut(thread){pin.since=Instant::now()-Duration::from_secs(3600);}}

    /// Drops every pin nothing needs any more and returns those threads.
    pub fn release_finished(&self, after_turn: Duration) -> Vec<String> {
        let mut pins = self.pins.lock().unwrap();
        let finished: Vec<String> = pins
            .iter()
            .filter(|(_, pin)| {
                let limit = match (pin.had_turn, pin.kind) {
                    (true, _) => after_turn,
                    (false, PinKind::Resumed) => RESUMED_LIMIT,
                    (false, PinKind::Created) => NEW_THREAD_LIMIT,
                };
                !pin.active && !pin.goal_active && !pin.discarding && pin.since.elapsed() >= limit
            })
            .map(|(thread, _)| thread.clone())
            .collect();
        for thread in &finished {
            pins.remove(thread);
            self.mcp_refresh.lock().unwrap().remove(thread);
        }
        finished
    }

    pub fn has_pins(&self) -> bool {
        !self.pins.lock().unwrap().is_empty()
    }

    /// True once nothing needs this process.
    pub fn reapable(&self, idle_grace: Duration) -> bool {
        self.in_flight.load(Ordering::SeqCst) == 0 && !self.has_pins() && self.last_used.lock().unwrap().elapsed() >= idle_grace
    }

    /// Closing stdin is how app-server exits cleanly; killing is the fallback.
    pub fn shut_down(&self) {
        self.stdin.lock().unwrap().take();
        let child = self.child.lock().unwrap().take();
        if let Some(mut child) = child {
            std::thread::spawn(move || {
                for _ in 0..50 {
                    if matches!(child.try_wait(), Ok(Some(_))) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.shut_down();
    }
}
