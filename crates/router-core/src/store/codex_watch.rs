//! Independent read-only subscriptions. They never bind an Endpoint or claim a writer.
use super::*;
use serde::Deserialize;

pub const NOTIFICATION_RETENTION_LIMIT: i64 = 20;
pub const MAX_ACTIVE_WATCHES: i64 = 128;
pub const FAILURE_BREAKER_THRESHOLD: i64 = 3;
pub const FAILURE_BREAKER_COOLDOWN_MS:i64=30*60*1000;
#[derive(Debug,Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct WatchCapacity{pub enabled:i64,pub reserved:i64,pub limit:i64}
/// One in-process creation slot. No DB lock is held across native RPC; dropping
/// an unconverted slot releases it even on error. It never identifies a thread.
#[derive(Debug)]
pub struct WatchSlot{slots:std::sync::Arc<std::sync::Mutex<i64>>,live:bool}
impl WatchSlot{pub(super) fn claimed(slots:std::sync::Arc<std::sync::Mutex<i64>>)->Self{Self{slots,live:true}}}
impl Drop for WatchSlot{fn drop(&mut self){if self.live{if let Ok(mut count)=self.slots.lock(){*count=count.saturating_sub(1);}}}}
fn breaker_tripped(count:i64,updated:i64,at:i64)->bool{
    count>=FAILURE_BREAKER_THRESHOLD && (updated>at || at.saturating_sub(updated)<FAILURE_BREAKER_COOLDOWN_MS)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WatchFailureBreaker {
    pub thread_id: String,
    pub consecutive_failures: i64,
    pub last_failed_turn_id: Option<String>,
    pub tripped: bool,
    pub tripped_at: Option<i64>,
    pub updated_at: i64,
    pub label: String,
}

fn update_failure_breaker(
    tx: &rusqlite::Transaction<'_>,
    id: &str,
    old: &CodexWatch,
    snapshot: &WatchSnapshot,
) -> Result<(), String> {
    let at = now();
    if snapshot.state == "RUNNING" {
        // Recovery requires a different native turn; merely re-observing the
        // failed turn or an idle/unknown snapshot must not open the breaker.
        tx.execute("DELETE FROM watch_failure_breakers WHERE thread_id=?1 AND consecutive_failures>=?2 AND last_failed_turn_id IS NOT NULL AND ?3 IS NOT NULL AND last_failed_turn_id<>?3",params![id,FAILURE_BREAKER_THRESHOLD,snapshot.turn_id]).map_err(db_error)?;
        return Ok(());
    }
    if snapshot.state == "RESULT_READY" {
        tx.execute("DELETE FROM watch_failure_breakers WHERE thread_id=?1", [id])
            .map_err(db_error)?;
        return Ok(());
    }
    if snapshot.state != "FAILED" {
        return Ok(());
    }
    let current: Option<(i64, Option<String>, Option<i64>)> = tx
        .query_row(
            "SELECT consecutive_failures,last_failed_turn_id,tripped_at FROM watch_failure_breakers WHERE thread_id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_error)?;
    let (count, last_turn, existing_tripped) = current.unwrap_or((0, None, None));
    let same_failed_turn = snapshot.turn_id.is_some()
        && last_turn.as_deref() == snapshot.turn_id.as_deref();
    if same_failed_turn || (snapshot.turn_id.is_none() && old.snapshot.state == "FAILED") {
        return Ok(());
    }
    let next = count + 1;
    let tripped_at = if next >= FAILURE_BREAKER_THRESHOLD {
        existing_tripped.or(Some(at))
    } else {
        None
    };
    tx.execute(
        "INSERT INTO watch_failure_breakers(thread_id,consecutive_failures,last_failed_turn_id,tripped_at,updated_at) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(thread_id) DO UPDATE SET consecutive_failures=excluded.consecutive_failures,last_failed_turn_id=excluded.last_failed_turn_id,tripped_at=excluded.tripped_at,updated_at=excluded.updated_at",
        params![id, next, snapshot.turn_id, tripped_at, at],
    )
    .map_err(db_error)?;
    Ok(())
}

pub(super) fn prune_events(tx: &rusqlite::Transaction<'_>) -> Result<usize, String> {
    let cutoff: Option<i64> = tx
        .query_row(
            "SELECT sequence FROM codex_watch_events ORDER BY sequence DESC LIMIT 1 OFFSET ?1",
            [NOTIFICATION_RETENTION_LIMIT - 1],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let Some(cutoff) = cutoff else { return Ok(0) };
    // Preserve semantic send intent even when its old original is discarded.
    // A previously claimed/in-flight send retains its own materialized event.
    tx.execute("UPDATE watch_deliveries SET status='SKIPPED',error_code='NOTIFICATION_EXPIRED',updated_at=?2 WHERE event_sequence<?1 AND status IN ('PENDING','FAILED')",params![cutoff,now()]).map_err(db_error)?;
    let removed=tx.execute("DELETE FROM codex_watch_events WHERE sequence<?1", [cutoff]).map_err(db_error)?;
    tx.execute("DELETE FROM watch_removed_items WHERE kind='EVENT' AND NOT EXISTS(SELECT 1 FROM codex_watch_events WHERE CAST(sequence AS TEXT)=watch_removed_items.id)",[]).map_err(db_error)?;
    Ok(removed)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WatchSnapshot {
    pub state: String,
    pub turn_id: Option<String>,
    pub item_id: Option<String>,
    pub text: String,
}
/// Ephemeral observed native settings; no configuration or credential writes.
fn runtime_cache()->&'static std::sync::Mutex<std::collections::HashMap<(String,String),Value>>{
 static CACHE:std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<(String,String),Value>>>=std::sync::OnceLock::new();CACHE.get_or_init(Default::default)
}
pub fn record_runtime(thread:&str,cwd:&str,value:Value){if let Ok(mut c)=runtime_cache().lock(){if c.len()>4096{c.clear();}c.insert((thread.into(),cwd.into()),value);}}
pub fn observed_runtime(thread:&str,cwd:&str)->Option<Value>{runtime_cache().lock().ok()?.get(&(thread.into(),cwd.into())).cloned()}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexWatch {
    #[serde(skip_serializing_if="Option::is_none")]
    pub runtime:Option<Value>,
    pub thread_id: String,
    pub label: String,
    pub cwd: String,
    pub enabled: bool,
    pub generation: i64,
    pub snapshot: WatchSnapshot,
    pub checked_at: i64,
    pub error_code: Option<String>,
    pub retry_after: i64,
    pub send_count: i64,
    pub shown_at: i64,
    pub changed_at: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchEvent {
    pub sequence: i64,
    pub thread_id: String,
    pub label: String,
    pub cwd: String,
    pub snapshot: WatchSnapshot,
    pub observed_at: i64,
    pub seen_at:Option<i64>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchFeed {
    pub events: Vec<WatchEvent>,
    pub next_cursor: i64,
    pub has_more: bool,
    pub hidden_sequences:Vec<i64>,
}
fn encoded(snapshot: &WatchSnapshot) -> Result<String, String> {
    if !matches!(
        snapshot.state.as_str(),
        "IDLE"
            | "RUNNING"
            | "ACTION_REQUIRED"
            | "RESULT_READY"
            | "FAILED"
            | "INTERRUPTED"
            | "INCOMPLETE"
            | "UNKNOWN"
            | "RESULT_PENDING"
    ) || snapshot.text.len() > MAX_REPLY_OBSERVATION_BYTES
        || [&snapshot.turn_id, &snapshot.item_id]
            .into_iter()
            .flatten()
            .any(|id| id.is_empty() || id.len() > 256)
    {
        return Err("WATCH_SNAPSHOT_INVALID".into());
    }
    serde_json::to_string(snapshot).map_err(|_| "WATCH_SNAPSHOT_INVALID".into())
}
fn watch_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CodexWatch> {
    let raw: String = row.get(5)?;
    let snapshot = serde_json::from_str(&raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(CodexWatch {
        runtime:observed_runtime(&row.get::<_,String>(0)?,&row.get::<_,String>(2)?),
        thread_id: row.get(0)?,
        label: row.get(1)?,
        cwd: row.get(2)?,
        enabled: row.get(3)?,
        generation: row.get(4)?,
        snapshot,
        checked_at: row.get(6)?,
        error_code: row.get(7)?,
        retry_after: row.get(8)?,
        send_count: row.get::<_,i64>("send_count").unwrap_or(0),
        shown_at: row.get::<_,Option<i64>>("shown_at").ok().flatten().unwrap_or(0),
        changed_at: row.get::<_,Option<i64>>("changed_at").ok().flatten().unwrap_or(0),
    })
}
/// A bound Bridge is already an exact conversation authority. Derive its reply
/// context without registering a separate watch or consuming the watch limit.
/// Negative generation fingerprints pin Bridge/revision/endpoint/cwd; they cannot
/// collide with standalone watch generations, which are positive. Keep the
/// fingerprint within 52 bits so desktop/PWA JSON numbers remain exact.
pub(super) fn primary_chat_context(c:&Connection,id:&str)->Result<CodexWatch,String>{
 let (provider,external)=if id.starts_with(super::claude_manual::PREFIX){("CLAUDE_CODE",super::claude_manual::native_id(id)?)}else{("CODEX",id)};
 let binding:Option<(String,String,String,String,i64)>=c.query_row("SELECT e.id,e.label,d.cwd,w.id,w.binding_revision FROM endpoints e JOIN workstreams w ON w.id=e.workstream_id JOIN endpoint_role_details d ON d.endpoint_id=e.id WHERE e.provider=?2 AND e.external_id=?1 AND e.status='ACTIVE' AND w.trashed_at IS NULL AND w.archived_at IS NULL AND d.cwd IS NOT NULL ORDER BY w.id,e.id LIMIT 1",params![external,provider],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(db_error)?;
 if let Some((endpoint,label,cwd,bridge,revision))=binding{
  if !Path::new(&cwd).is_absolute(){return Err("WATCH_PROJECT_UNAVAILABLE".into());}
  let hash=length_prefixed_hash(&[bridge.as_bytes(),revision.to_string().as_bytes(),endpoint.as_bytes(),cwd.as_bytes()]);
  let generation=-(i64::from_str_radix(&hash[..13],16).map_err(|_|"REPLY_CONTEXT_INVALID")?+1);
  return Ok(CodexWatch{runtime:observed_runtime(id,&cwd),thread_id:id.into(),label,cwd,enabled:true,generation,snapshot:WatchSnapshot{state:"UNKNOWN".into(),turn_id:None,item_id:None,text:String::new()},checked_at:0,error_code:None,retry_after:0,send_count:0,shown_at:0,changed_at:0});
 }
 let watch=c.query_row("SELECT thread_id,label,cwd,enabled,generation,snapshot_json,checked_at,error_code,retry_after,(SELECT shown_at FROM watch_visibility v WHERE v.thread_id=codex_watches.thread_id) AS shown_at,(SELECT changed_at FROM watch_visibility v WHERE v.thread_id=codex_watches.thread_id) AS changed_at FROM codex_watches WHERE thread_id=?1 AND NOT EXISTS(SELECT 1 FROM watch_removed_items WHERE kind='WATCH' AND id=codex_watches.thread_id)",[id],watch_row).optional().map_err(db_error)?;
 if let Some(w)=watch{return Ok(w)}
 if provider=="CLAUDE_CODE"{return super::management_zones::manager_chat_context(c,id)}
 Err("WATCH_NOT_FOUND".into())
}
pub(super) fn chat_context(c:&Connection,id:&str)->Result<CodexWatch,String>{match primary_chat_context(c,id){Ok(w)=>Ok(w),Err(e) if e=="WATCH_NOT_FOUND"&&id.starts_with(super::claude_manual::PREFIX)=>super::claude_child_contexts::context(c,id),Err(e)=>Err(e)}}

fn direct_identities()->&'static std::sync::Mutex<std::collections::HashMap<String,(String,i64)>>{
 static CACHE:std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String,(String,i64)>>>=std::sync::OnceLock::new();CACHE.get_or_init(Default::default)
}
/// Call only after an exact native thread/read; no subscription/database write.
pub fn remember_direct_identity(id:&str,cwd:&str)->Result<(),String>{
 if id.is_empty()||id.len()>256||id.chars().any(char::is_control)||!Path::new(cwd).is_absolute(){return Err("REPLY_CONTEXT_INVALID".into())}
 let mut cache=direct_identities().lock().map_err(|_|"REPLY_CONTEXT_UNAVAILABLE")?;
 cache.retain(|_,(_,at)|*at>now()-30_000);
 cache.insert(id.into(),(cwd.into(),now()));Ok(())
}
/// Owner/reviewed direct input is independent of notification subscriptions.
/// Only the returned value is ephemeral; no watch, route or visibility is written.
pub(super) fn send_context(c:&Connection,id:&str)->Result<CodexWatch,String>{
 match chat_context(c,id){Ok(w)=>return Ok(w),Err(e) if matches!(e.as_str(),"WATCH_NOT_FOUND"|"MANAGEMENT_CONVERSATION_UNAVAILABLE"|"REPLY_TARGET_CHANGED_REFRESH")=>{},Err(e)=>return Err(e)}
 let removed=c.query_row("SELECT thread_id,label,cwd,enabled,generation,snapshot_json,checked_at,error_code,retry_after FROM codex_watches WHERE thread_id=?1",[id],watch_row).optional().map_err(db_error)?;
 if let Some(w)=removed{return Ok(w)}
 let (cwd,label,state,turn,checked,_epoch)=if let Some(sid)=id.strip_prefix(super::claude_manual::PREFIX){
  super::claude_manual::native_id(id)?;
  let row:Option<(String,String,Option<String>,i64)>=c.query_row("SELECT cwd,state,turn_id,checked_at FROM claude_sessions WHERE session_id=?1",[sid],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(db_error)?;
  let (cwd,state,turn,at)=if let Some(row)=row{row}else{let cwd:Option<String>=c.query_row("SELECT cwd FROM management_claude_desktop WHERE session_id=?1",[sid],|r|r.get(0)).optional().map_err(db_error)?;(cwd.ok_or("CONVERSATION_NOT_FOUND")?,"UNKNOWN".into(),None,0)};
  (cwd,format!("Claude Code · {}",&sid[..8]),state,turn,at,String::new())
 }else if let Some((agent,sid))=crate::acp::split(id){
  let row:Option<(String,String)>=c.query_row("SELECT cwd,epoch FROM managed_conversations WHERE thread_id=?1 AND native_id=?2 AND provider=?3",params![id,sid,agent.id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
  let (cwd,epoch)=row.ok_or("CONVERSATION_NOT_FOUND")?;(cwd,format!("{} · {}",agent.label,sid.chars().take(8).collect::<String>()),"UNKNOWN".into(),None,0,epoch)
 }else if let Some(sid)=id.strip_prefix("pi:"){
  let row:Option<(String,String,i64,String)>=c.query_row("SELECT directory,label,generation,state FROM pi_tasks WHERE native_session_id=?1",[sid],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(db_error)?;
  let (cwd,label,generation,state)=row.ok_or("CONVERSATION_NOT_FOUND")?;
  return Ok(CodexWatch{runtime:observed_runtime(id,&cwd),thread_id:id.into(),label,cwd,enabled:false,generation,snapshot:WatchSnapshot{state,turn_id:Some(format!("pi-session:{sid}")),item_id:None,text:String::new()},checked_at:0,error_code:None,retry_after:0,send_count:0,shown_at:0,changed_at:0})
 }else{(match crate::codex::source_index::direct_cwd(id){Ok(cwd)=>cwd,Err(e) if e=="CONVERSATION_NOT_FOUND"=>direct_identities().lock().map_err(|_|"REPLY_CONTEXT_UNAVAILABLE")?.get(id).filter(|(_,at)|*at>now()-30_000).map(|(cwd,_)|cwd.clone()).ok_or(e)?,Err(e)=>return Err(e)},format!("Codex · {}",id.chars().take(8).collect::<String>()),"UNKNOWN".into(),None,0,String::new())};
 if !Path::new(&cwd).is_absolute(){return Err("REPLY_CONTEXT_PROJECT_UNAVAILABLE".into())}
 let identity_root=Path::new(&cwd).canonicalize().map(|p|p.to_string_lossy().to_string()).unwrap_or_else(|_|cwd.clone());
 let identity_root=if cfg!(windows){identity_root.replace('\\',"/").to_ascii_lowercase()}else{identity_root};
 let hash=length_prefixed_hash(&[b"native-direct-chat-v1",id.as_bytes(),identity_root.as_bytes()]);
 let generation=-(i64::from_str_radix(&hash[..13],16).map_err(|_|"REPLY_CONTEXT_INVALID")?+1);
 Ok(CodexWatch{runtime:observed_runtime(id,&cwd),thread_id:id.into(),label,cwd,enabled:false,generation,snapshot:WatchSnapshot{state,turn_id:turn,item_id:None,text:String::new()},checked_at:checked,error_code:None,retry_after:0,send_count:0,shown_at:0,changed_at:0})
}
impl RouterStore {
    pub fn codex_watch_capacity(&self)->Result<WatchCapacity,String>{let reserved=self.watch_slots.lock().map_err(|_|"WATCH_CAPACITY_UNAVAILABLE")?;self.with_connection(|c|{
        let enabled=c.query_row("SELECT COUNT(*) FROM codex_watches WHERE enabled=1",[],|r|r.get(0)).map_err(db_error)?;
        Ok(WatchCapacity{enabled,reserved:*reserved,limit:MAX_ACTIVE_WATCHES})
    })}
    pub fn require_watch_capacity(&self)->Result<(),String>{let capacity=self.codex_watch_capacity()?;if capacity.enabled+capacity.reserved>=capacity.limit{Err("WATCH_LIMIT_REACHED".into())}else{Ok(())}}
    pub fn reserve_watch_slot(&self)->Result<WatchSlot,String>{let mut reserved=self.watch_slots.lock().map_err(|_|"WATCH_CAPACITY_UNAVAILABLE")?;self.with_connection(|c|{super::watch_retirement::reclaim(c,now())?;let enabled:i64=c.query_row("SELECT COUNT(*) FROM codex_watches WHERE enabled=1",[],|r|r.get(0)).map_err(db_error)?;if enabled+*reserved>=MAX_ACTIVE_WATCHES{return Err("WATCH_LIMIT_REACHED".into())}*reserved+=1;Ok(WatchSlot::claimed(self.watch_slots.clone()))})}
    /// Reading a notification acknowledges this exact chat through the selected
    /// sequence, including older retained events not loaded on the client yet.
    /// Newer events and other chats stay unread; originals and watches remain.
    pub fn mark_codex_watch_event_seen(&self,sequence:i64)->Result<(),String>{
        if sequence<=0{return Err("WATCH_SEQUENCE_INVALID".into());}
        self.with_connection(|c|{c.execute("INSERT OR IGNORE INTO watch_seen_events(sequence,seen_at) SELECT sequence,?2 FROM codex_watch_events WHERE sequence=?1",params![sequence,now()]).map_err(db_error)?;Ok(())})
    }
    pub fn acknowledge_codex_watch_event(&self,sequence:i64)->Result<(),String>{
        if sequence<=0{return Err("WATCH_SEQUENCE_INVALID".into());}
        self.with_connection(|c|{
            let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
            tx.execute("INSERT OR IGNORE INTO watch_removed_items(kind,id,removed_at) SELECT 'EVENT',CAST(sequence AS TEXT),?2 FROM codex_watch_events WHERE sequence<=?1 AND thread_id=(SELECT thread_id FROM codex_watch_events WHERE sequence=?1)",params![sequence,now()]).map_err(db_error)?;
            tx.commit().map_err(db_error)
        })
    }
    /// Reversible local list removal; never deletes/resumes/stops a provider thread.
    pub fn is_codex_watch_removed(&self,id:&str)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT EXISTS(SELECT 1 FROM watch_removed_items WHERE kind='WATCH' AND id=?1)",[id],|r|r.get(0)).map_err(db_error))}
    pub fn set_watch_item_removed(&self,kind:&str,id:&str,removed:bool)->Result<(),String>{
        if !matches!(kind,"WATCH"|"EVENT")||id.is_empty()||id.len()>256{return Err("WATCH_REMOVAL_INVALID".into());}
        if kind=="EVENT"&&id.parse::<i64>().ok().filter(|v|*v>0).is_none(){return Err("WATCH_REMOVAL_INVALID".into());}
        let reserved=self.watch_slots.lock().map_err(|_|"WATCH_CAPACITY_UNAVAILABLE")?;
        self.with_connection(|c|{
            let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
            let exists:bool=if kind=="WATCH"{tx.query_row("SELECT EXISTS(SELECT 1 FROM codex_watches WHERE thread_id=?1)",[id],|r|r.get(0)).map_err(db_error)?}else{tx.query_row("SELECT EXISTS(SELECT 1 FROM codex_watch_events WHERE sequence=?1)",[id],|r|r.get(0)).map_err(db_error)?};
            if !exists{return Err("WATCH_ITEM_NOT_FOUND".into());}
            if kind=="WATCH"{super::watch_groups::change(&tx,id,removed,*reserved)?;}
            if removed{
                let enabled:Option<bool>=if kind=="WATCH"{Some(tx.query_row("SELECT enabled FROM codex_watches WHERE thread_id=?1",[id],|r|r.get(0)).map_err(db_error)?)}else{None};
                let changed=tx.execute("INSERT OR IGNORE INTO watch_removed_items(kind,id,was_enabled,removed_at) VALUES(?1,?2,?3,?4)",params![kind,id,enabled,now()]).map_err(db_error)?;
                if kind=="WATCH"&&changed>0{tx.execute("UPDATE codex_watches SET enabled=0,generation=generation+1 WHERE thread_id=?1",[id]).map_err(db_error)?;}
            }else{
                if kind=="WATCH"{
                    let prior:Option<bool>=tx.query_row("SELECT was_enabled FROM watch_removed_items WHERE kind='WATCH' AND id=?1",[id],|r|r.get(0)).optional().map_err(db_error)?;
                    if let Some(enabled)=prior{
                        let count:i64=tx.query_row("SELECT COUNT(*) FROM codex_watches WHERE enabled=1 AND thread_id!=?1",[id],|r|r.get(0)).map_err(db_error)?;
                        if enabled&&count+*reserved>=MAX_ACTIVE_WATCHES{return Err("WATCH_LIMIT_REACHED".into());}
                        tx.execute("UPDATE codex_watches SET enabled=?2,generation=generation+1,checked_at=0 WHERE thread_id=?1",params![id,enabled]).map_err(db_error)?;
                        if enabled{tx.execute("INSERT INTO watch_visibility(thread_id,shown_at) VALUES(?1,?2) ON CONFLICT(thread_id) DO UPDATE SET shown_at=excluded.shown_at",params![id,now()]).map_err(db_error)?;}
                    }
                }
                tx.execute("DELETE FROM watch_removed_items WHERE kind=?1 AND id=?2",params![kind,id]).map_err(db_error)?;
            }
            tx.commit().map_err(db_error)?;Ok(())
        })
    }
    pub fn prune_codex_watch_events(&self) -> Result<usize, String> {
        self.with_connection(|c| {
            let tx = c
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(db_error)?;
            let removed = prune_events(&tx)?;
            tx.commit().map_err(db_error)?;
            Ok(removed)
        })
    }
    /// The Host has verified metadata and taken the baseline before this transaction.
    pub fn enable_codex_watch(
        &self,
        id: &str,
        label: &str,
        cwd: &str,
        baseline: &WatchSnapshot,
    ) -> Result<(), String> {
        self.enable_codex_watch_inner(id,label,cwd,baseline,None)
    }
    pub fn enable_codex_watch_with_slot(&self,id:&str,label:&str,cwd:&str,baseline:&WatchSnapshot,slot:&mut WatchSlot)->Result<(),String>{self.enable_codex_watch_inner(id,label,cwd,baseline,Some(slot))}
    fn enable_codex_watch_inner(&self,id:&str,label:&str,cwd:&str,baseline:&WatchSnapshot,slot:Option<&mut WatchSlot>)->Result<(),String>{
        if id.is_empty()
            || id.len() > 256
            || label.is_empty()
            || label.len() > 500
            || !Path::new(cwd).is_absolute()
        {
            return Err("WATCH_IDENTITY_INVALID".into());
        }
        let raw = encoded(baseline)?;
        let mut reserved=self.watch_slots.lock().map_err(|_|"WATCH_CAPACITY_UNAVAILABLE")?;
        if slot.as_ref().is_some_and(|s|!s.live||!std::sync::Arc::ptr_eq(&s.slots,&self.watch_slots)){return Err("WATCH_CAPACITY_SLOT_INVALID".into())}
        let remaining=*reserved-i64::from(slot.is_some());
        let result=self.with_connection(|c| {
            let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let c=&tx;
            let bound:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM endpoints e JOIN workstreams w ON w.id=e.workstream_id WHERE e.provider='CODEX' AND e.external_id=?1 AND e.status='ACTIVE' AND w.trashed_at IS NULL AND w.archived_at IS NULL)",[id],|r|r.get(0)).map_err(db_error)?;if bound{return Err("WATCH_ALREADY_IN_BRIDGE".into());}
            let count:i64=c.query_row("SELECT COUNT(*) FROM codex_watches WHERE enabled=1 AND thread_id!=?1",[id],|r|r.get(0)).map_err(db_error)?;
            if count+remaining>=MAX_ACTIVE_WATCHES {return Err("WATCH_LIMIT_REACHED".into());}
            // Repeated enable of an active subscription does not reset its cursor.
            let renewed=c.execute("INSERT INTO codex_watches(thread_id,label,cwd,enabled,snapshot_json,checked_at) VALUES(?1,?2,?3,1,?4,?5) ON CONFLICT(thread_id) DO UPDATE SET label=excluded.label,cwd=excluded.cwd,enabled=1,generation=codex_watches.generation+1,snapshot_json=excluded.snapshot_json,checked_at=excluded.checked_at,error_code=NULL,retry_after=0 WHERE codex_watches.enabled=0", params![id,label,cwd,raw,now()]).map_err(db_error)?;
            if renewed>0{super::watch_retirement::observe(c,id,now(),false,true,true)?;}
            c.execute("INSERT INTO watch_visibility(thread_id,shown_at) VALUES(?1,?2) ON CONFLICT(thread_id) DO UPDATE SET shown_at=excluded.shown_at",params![id,now()]).map_err(db_error)?;
            c.execute("DELETE FROM watch_removed_items WHERE kind='WATCH' AND id=?1",[id]).map_err(db_error)?;
            tx.commit().map_err(db_error)?;Ok(())
        });
        if result.is_ok(){if let Some(slot)=slot{*reserved-=1;slot.live=false;}}
        result
    }
    /// Resurface a still-watched conversation, without a native read or cursor reset.
    pub fn show_codex_watch(&self,id:&str)->Result<i64,String>{
        self.with_connection(|c|{
            let at=now();
            let changed=c.execute("INSERT INTO watch_visibility(thread_id,shown_at) SELECT thread_id,?2 FROM codex_watches WHERE thread_id=?1 AND enabled=1 AND NOT EXISTS(SELECT 1 FROM watch_removed_items WHERE kind='WATCH' AND id=?1) ON CONFLICT(thread_id) DO UPDATE SET shown_at=excluded.shown_at",params![id,at]).map_err(db_error)?;
            if changed==0{return Err("WATCH_NOT_FOUND".into())}
            Ok(at)
        })
    }
    pub fn pause_codex_watch(&self, id: &str) -> Result<(), String> {
        self.with_connection(|c| {
            let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
            super::member_auto_continue::override_pending(&tx,id,None,"AUTO_CONTINUE_WATCH_PAUSED")?;
            if tx.execute(
                "UPDATE codex_watches SET enabled=0,generation=generation+1 WHERE thread_id=?1",
                [id],
            )
            .map_err(db_error)?
                == 0
            {
                return Err("WATCH_NOT_FOUND".into());
            }
            tx.commit().map_err(db_error)
        })
    }
    pub fn registered_codex_watch(&self,id:&str)->Result<CodexWatch,String>{self.with_connection(|c|c.query_row("SELECT thread_id,label,cwd,enabled,generation,snapshot_json,checked_at,error_code,retry_after,(SELECT shown_at FROM watch_visibility v WHERE v.thread_id=codex_watches.thread_id) AS shown_at,(SELECT changed_at FROM watch_visibility v WHERE v.thread_id=codex_watches.thread_id) AS changed_at FROM codex_watches WHERE thread_id=?1",[id],watch_row).optional().map_err(db_error)?.ok_or("WATCH_CONVERSATION_NOT_REGISTERED".into()))}
    pub fn removed_watch_items(&self)->Result<Vec<Value>,String>{self.with_connection(|c|{
        let mut statement=c.prepare("SELECT kind,id,removed_at,(SELECT generation FROM codex_watches WHERE thread_id=watch_removed_items.id) FROM watch_removed_items ORDER BY removed_at DESC LIMIT 100").map_err(db_error)?;
        let out=statement.query_map([],|r|Ok(serde_json::json!({"kind":r.get::<_,String>(0)?,"id":r.get::<_,String>(1)?,"removedAt":r.get::<_,i64>(2)?,"generation":r.get::<_,Option<i64>>(3)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(out)
    })}
    pub fn archived_codex_watches(&self) -> Result<Vec<Value>, String> {
        self.with_connection(|c| {
            let mut stmt = c.prepare(
                "SELECT w.thread_id, w.label, w.cwd, w.generation, w.checked_at, COALESCE(json_extract(w.snapshot_json,'$.state'),'UNKNOWN'), r.removed_at \
                 FROM watch_removed_items r \
                 JOIN codex_watches w ON w.thread_id = r.id \
                 WHERE r.kind = 'WATCH' \
                 ORDER BY r.removed_at DESC LIMIT 200",
            ).map_err(db_error)?;
            let rows = stmt.query_map([], |r| {
                let thread_id: String = r.get(0)?;
                let provider = if let Some((agent, _)) = crate::acp::split(&thread_id) {
                    agent.id
                } else if thread_id.starts_with("claude_code:") {
                    "CLAUDE_CODE"
                } else if thread_id.starts_with("pi:") {
                    "PI"
                } else {
                    "CODEX"
                };
                Ok(serde_json::json!({
                    "threadId": thread_id,
                    "label": r.get::<_, String>(1)?,
                    "cwd": r.get::<_, String>(2)?,
                    "generation": r.get::<_, i64>(3)?,
                    "checkedAt": r.get::<_, i64>(4)?,
                    "state": r.get::<_, String>(5)?,
                    "archivedAt": r.get::<_, i64>(6)?,
                    "provider": provider,
                }))
            }).map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
        })
    }
    pub fn bridge_codex_thread_ids(&self)->Result<Vec<String>,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT DISTINCT e.external_id FROM endpoints e JOIN workstreams w ON w.id=e.workstream_id WHERE e.provider='CODEX' AND e.status='ACTIVE' AND w.trashed_at IS NULL AND w.archived_at IS NULL").map_err(db_error)?;let rows=q.query_map([],|r|r.get(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)})}
    pub fn send_chat_context(&self,id:&str)->Result<CodexWatch,String>{self.with_connection(|c|send_context(c,id))}
    pub fn codex_chat_context(&self,id:&str)->Result<CodexWatch,String>{self.with_connection(|c|chat_context(c,id))}
    /// A title refresh is display metadata, not a message or a new generation.
    pub fn refresh_codex_watch_label(&self,id:&str,generation:i64,cwd:&str,label:&str)->Result<(),String>{
        let label=label.trim().chars().take(120).collect::<String>();
        if label.is_empty()||label.chars().any(char::is_control){return Ok(());}
        self.with_connection(|c|{c.execute("UPDATE codex_watches SET label=?4 WHERE thread_id=?1 AND generation=?2 AND cwd=?3 AND enabled=1 AND label!=?4",params![id,generation,cwd,label]).map_err(db_error)?;Ok(())})
    }
    pub fn codex_watches(&self) -> Result<Vec<CodexWatch>, String> {
        self.with_connection(|c| { let mut s=c.prepare("SELECT thread_id,label,cwd,enabled,generation,snapshot_json,checked_at,error_code,retry_after,(SELECT COUNT(*) FROM watch_replies r WHERE r.thread_id=codex_watches.thread_id AND r.source_sequence IS NULL AND r.generation>0 AND NOT EXISTS(SELECT 1 FROM assistant_actions a WHERE a.id=r.id)) AS send_count,(SELECT shown_at FROM watch_visibility v WHERE v.thread_id=codex_watches.thread_id) AS shown_at,(SELECT changed_at FROM watch_visibility v WHERE v.thread_id=codex_watches.thread_id) AS changed_at FROM codex_watches WHERE NOT EXISTS(SELECT 1 FROM watch_removed_items WHERE kind='WATCH' AND id=codex_watches.thread_id) AND NOT EXISTS(SELECT 1 FROM endpoints e JOIN workstreams w ON w.id=e.workstream_id WHERE ((e.provider='CODEX' AND e.external_id=codex_watches.thread_id) OR (e.provider='CLAUDE_CODE' AND 'claude_code:'||e.external_id=codex_watches.thread_id)) AND e.status='ACTIVE' AND w.trashed_at IS NULL AND w.archived_at IS NULL) ORDER BY send_count DESC,thread_id").map_err(db_error)?; let rows=s.query_map([],watch_row).map_err(db_error)?; rows.collect::<Result<Vec<_>,_>>().map_err(db_error) })
    }
    /// Generation prevents a read begun before Pause/Resume from writing a stale event.
    pub fn record_codex_watch(
        &self,
        id: &str,
        generation: i64,
        snapshot: &WatchSnapshot,
    ) -> Result<bool, String> {
        let raw = encoded(snapshot)?;
        self.with_connection(|c| {
            let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
            let old=tx.query_row("SELECT thread_id,label,cwd,enabled,generation,snapshot_json,checked_at,error_code,retry_after,(SELECT shown_at FROM watch_visibility v WHERE v.thread_id=codex_watches.thread_id) AS shown_at,(SELECT changed_at FROM watch_visibility v WHERE v.thread_id=codex_watches.thread_id) AS changed_at FROM codex_watches WHERE thread_id=?1",[id],watch_row).optional().map_err(db_error)?;
            let Some(old)=old.filter(|w|w.enabled && w.generation==generation) else {return Ok(false);};
            let previous:Option<String>=tx.query_row("SELECT json_extract(snapshot_json,'$._lastConfirmedState') FROM codex_watches WHERE thread_id=?1",[id],|r|r.get(0)).map_err(db_error)?;
            let recovered_same=old.error_code.is_some()&&previous.as_deref()==Some("RESULT_READY")&&snapshot.state=="RESULT_READY"&&old.snapshot.turn_id==snapshot.turn_id&&old.snapshot.item_id==snapshot.item_id&&old.snapshot.text==snapshot.text;
            let changed=old.snapshot!=*snapshot&&!recovered_same;
            super::watch_retirement::observe(&tx,id,now(),false,changed,true)?;
            if changed {tx.execute("INSERT INTO codex_watch_events(thread_id,label,cwd,snapshot_json,observed_at) VALUES(?1,?2,?3,?4,?5)",params![id,old.label,old.cwd,raw,now()]).map_err(db_error)?;}
            tx.execute("UPDATE codex_watches SET snapshot_json=?2,checked_at=?3,error_code=NULL,retry_after=0 WHERE thread_id=?1",params![id,raw,now()]).map_err(db_error)?;
            if changed {tx.execute("INSERT INTO watch_visibility(thread_id,changed_at) VALUES(?1,?2) ON CONFLICT(thread_id) DO UPDATE SET changed_at=excluded.changed_at",params![id,now()]).map_err(db_error)?;prune_events(&tx)?;}
            if changed {super::chain_autosync::observe(&tx,&old,snapshot)?;}
            // A legacy Host may already have stored a healthy running snapshot
            // while leaving its breaker tripped. Fresh identical observations
            // must repair that state too, without manufacturing a new event.
            if changed || snapshot.state=="RUNNING" {update_failure_breaker(&tx,id,&old,snapshot)?;}
            tx.commit().map_err(db_error)?;Ok(changed)
        })
    }
    pub fn watch_failure_breaker(&self, id: &str) -> Result<Option<WatchFailureBreaker>, String> {
        self.with_connection(|c| {
            c.query_row(
                "SELECT thread_id,consecutive_failures,last_failed_turn_id,tripped_at,updated_at FROM watch_failure_breakers WHERE thread_id=?1",
                [id],
                |r| {
                    let count: i64 = r.get(1)?;
                    let tripped = breaker_tripped(count,r.get(4)?,now());
                    Ok(WatchFailureBreaker {
                        thread_id: r.get(0)?,
                        consecutive_failures: count,
                        last_failed_turn_id: r.get(2)?,
                        tripped,
                        tripped_at: r.get(3)?,
                        updated_at: r.get(4)?,
                        label: if tripped { "额度/失败".into() } else { String::new() },
                    })
                },
            )
            .optional()
            .map_err(db_error)
        })
    }
    pub fn watch_failure_breaker_tripped(&self, id: &str) -> Result<bool, String> {
        Ok(self.watch_failure_breaker(id)?.is_some_and(|b| b.tripped))
    }
    pub fn reset_watch_failure_breaker(&self, id: &str) -> Result<(), String> {
        self.with_connection(|c| {
            c.execute("DELETE FROM watch_failure_breakers WHERE thread_id=?1", [id])
                .map_err(db_error)?;
            Ok(())
        })
    }
    pub fn codex_watch_unavailable(&self, id: &str, generation: i64) -> Result<(), String> {
        self.codex_watch_unavailable_reason(id,generation,"WATCH_READ_UNAVAILABLE")
    }
    pub fn codex_watch_unavailable_reason(&self,id:&str,generation:i64,reason:&str)->Result<(),String>{
        if !matches!(reason,"WATCH_READ_UNAVAILABLE"|"WATCH_THREAD_ARCHIVED"|"WATCH_SOURCE_FILE_MISSING"|"WATCH_PROJECT_CHANGED"|"ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED"){return Err("WATCH_ERROR_INVALID".into());}
        self.with_connection(|c|{
            let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
            // A proven native archive cannot become readable through polling.
            // Release only its active-watch slot; retain history, membership and
            // uncertain receipts. Generic failures never change the opt-in.
            let archived=reason=="WATCH_THREAD_ARCHIVED";
            let changed=tx.execute("UPDATE codex_watches SET snapshot_json=json_set(snapshot_json,'$._lastConfirmedState',CASE WHEN json_extract(snapshot_json,'$.state')!='UNKNOWN' THEN json_extract(snapshot_json,'$.state') ELSE json_extract(snapshot_json,'$._lastConfirmedState') END,'$.state','UNKNOWN'),error_code=?4,retry_after=?3,enabled=CASE WHEN ?5 THEN 0 ELSE enabled END,generation=generation+CASE WHEN ?5 THEN 1 ELSE 0 END WHERE thread_id=?1 AND generation=?2 AND enabled=1",params![id,generation,now()+30_000,reason,archived]).map_err(db_error)?;
            if changed>0{super::watch_retirement::observe(&tx,id,now(),reason=="WATCH_SOURCE_FILE_MISSING",false,reason!="WATCH_SOURCE_FILE_MISSING")?;}
            if archived&&changed>0{super::member_auto_continue::override_pending(&tx,id,None,"AUTO_CONTINUE_WATCH_PAUSED")?;}
            tx.commit().map_err(db_error)?;Ok(())
        })
    }
    /// Feed summaries are bounded. Fetch an exact sequence separately for the original text.
    pub fn codex_watch_feed(&self, after: i64) -> Result<WatchFeed, String> {
        if after < 0 {
            return Err("WATCH_CURSOR_INVALID".into());
        }
        self.with_connection(|c| {
            let mut s=c.prepare("SELECT sequence,thread_id,label,cwd,snapshot_json,observed_at,(SELECT seen_at FROM watch_seen_events WHERE watch_seen_events.sequence=codex_watch_events.sequence) FROM codex_watch_events WHERE sequence>?1 AND NOT EXISTS(SELECT 1 FROM watch_removed_items WHERE kind='EVENT' AND id=CAST(codex_watch_events.sequence AS TEXT)) ORDER BY sequence LIMIT 21").map_err(db_error)?;
            let mut events=s.query_map([after], event_row).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
            let has_more=events.len()>20;events.truncate(20);
            for e in &mut events {e.snapshot.text=e.snapshot.text.chars().take(400).collect();}
            let max:i64=c.query_row("SELECT COALESCE(MAX(sequence),0) FROM codex_watch_events",[],|r|r.get(0)).map_err(db_error)?;
            let next_cursor=if has_more{events.last().map(|e|e.sequence).unwrap_or(after)}else{after.max(max)};
            let mut hidden=c.prepare("SELECT CAST(id AS INTEGER) FROM watch_removed_items WHERE kind='EVENT' ORDER BY CAST(id AS INTEGER)").map_err(db_error)?;
            let hidden_sequences=hidden.query_map([],|r|r.get(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
            Ok(WatchFeed{events,next_cursor,has_more,hidden_sequences})
        })
    }
    pub fn codex_watch_event(&self, sequence: i64) -> Result<WatchEvent, String> {
        self.with_connection(|c| c.query_row("SELECT sequence,thread_id,label,cwd,snapshot_json,observed_at,(SELECT seen_at FROM watch_seen_events WHERE watch_seen_events.sequence=codex_watch_events.sequence) FROM codex_watch_events WHERE sequence=?1",[sequence],event_row).optional().map_err(db_error)?.ok_or("WATCH_EVENT_NOT_FOUND".into()))
    }
}
pub(super) fn event_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<WatchEvent> {
    let raw: String = row.get(4)?;
    let snapshot = serde_json::from_str(&raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(WatchEvent {
        sequence: row.get(0)?,
        thread_id: row.get(1)?,
        label: row.get(2)?,
        cwd: row.get(3)?,
        snapshot,
        observed_at: row.get(5)?,
        seen_at:row.get(6)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn consecutive_failures_trip_breaker_at_three_and_reset_on_manual_or_success(){
        let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("breaker.db")).unwrap();
        let thread=uuid::Uuid::new_v4().to_string();
        let snap=|state:&str,turn:&str|WatchSnapshot{state:state.into(),turn_id:Some(turn.into()),item_id:None,text:String::new()};
        s.enable_codex_watch(&thread,"quota-test",d.path().to_str().unwrap(),&snap("IDLE","base")).unwrap();
        assert!(!s.watch_failure_breaker_tripped(&thread).unwrap());
        for (i,t) in [(1,"t1"),(2,"t2")]{
            s.record_codex_watch(&thread,1,&snap("RUNNING",t)).unwrap();
            s.record_codex_watch(&thread,1,&snap("FAILED",t)).unwrap();
            let b=s.watch_failure_breaker(&thread).unwrap().unwrap();
            assert_eq!(b.consecutive_failures,i);
            assert!(!b.tripped);
        }
        // Same failed turn observed again must not double-count.
        s.record_codex_watch(&thread,1,&snap("FAILED","t2")).unwrap();
        assert!(!s.watch_failure_breaker_tripped(&thread).unwrap());
        // 3rd consecutive distinct turn failure trips the breaker with "额度/失败".
        s.record_codex_watch(&thread,1,&snap("RUNNING","t3")).unwrap();
        s.record_codex_watch(&thread,1,&snap("FAILED","t3")).unwrap();
        let b=s.watch_failure_breaker(&thread).unwrap().unwrap();
        assert!(b.tripped);assert_eq!(b.consecutive_failures,3);assert_eq!(b.label,"额度/失败");
        assert!(s.watch_failure_breaker_tripped(&thread).unwrap());
        // Manual reset clears the breaker.
        s.reset_watch_failure_breaker(&thread).unwrap();
        assert!(!s.watch_failure_breaker_tripped(&thread).unwrap());
        // Re-trip and verify RESULT_READY also clears it.
        for t in ["t4","t5","t6"]{
            s.record_codex_watch(&thread,1,&snap("RUNNING",t)).unwrap();
            s.record_codex_watch(&thread,1,&snap("FAILED",t)).unwrap();
        }
        assert!(s.watch_failure_breaker_tripped(&thread).unwrap());
        s.record_codex_watch(&thread,1,&snap("RESULT_READY","t7")).unwrap();
        assert!(!s.watch_failure_breaker_tripped(&thread).unwrap());
    }
    #[test]fn tripped_breaker_recovers_only_on_a_newer_native_running_turn_even_after_restart(){
        let d=tempfile::tempdir().unwrap();let db=d.path().join("recovery.db");let s=RouterStore::open_at(&db).unwrap();
        let snap=|state:&str,turn:&str|WatchSnapshot{state:state.into(),turn_id:Some(turn.into()),item_id:None,text:String::new()};
        s.enable_codex_watch("exact","fixture",d.path().to_str().unwrap(),&snap("IDLE","base")).unwrap();
        for t in ["f1","f2","f3"]{s.record_codex_watch("exact",1,&snap("FAILED",t)).unwrap();}
        assert!(s.watch_failure_breaker_tripped("exact").unwrap());
        s.record_codex_watch("exact",1,&snap("RUNNING","f3")).unwrap();
        assert!(s.watch_failure_breaker_tripped("exact").unwrap(),"same failed turn cannot prove recovery");
        s.record_codex_watch("exact",1,&snap("IDLE","new")).unwrap();
        assert!(s.watch_failure_breaker_tripped("exact").unwrap(),"idle alone is not recovery");
        // Legacy Hosts can have stored a healthy RUNNING snapshot without clearing the breaker.
        let running=snap("RUNNING","healthy");
        s.with_connection(|c|{c.execute("UPDATE codex_watches SET snapshot_json=?1 WHERE thread_id='exact'",[encoded(&running)?]).map_err(db_error)?;Ok(())}).unwrap();drop(s);
        let s=RouterStore::open_at(&db).unwrap();assert!(!s.record_codex_watch("exact",1,&running).unwrap());
        assert!(!s.watch_failure_breaker_tripped("exact").unwrap(),"fresh re-observation repairs the legacy stale breaker");
    }
    #[test]fn failure_breaker_cooldown_is_bounded_without_erasing_failure_evidence(){
        assert!(breaker_tripped(3,1000,1000+FAILURE_BREAKER_COOLDOWN_MS-1));
        assert!(!breaker_tripped(3,1000,1000+FAILURE_BREAKER_COOLDOWN_MS));
        assert!(breaker_tripped(3,2000,1000),"clock rollback fails closed");
        assert!(!breaker_tripped(2,1000,1001));
        let d=tempfile::tempdir().unwrap();let path=d.path().join("cooldown.db");let s=RouterStore::open_at(&path).unwrap();
        let failed=|turn:&str|WatchSnapshot{state:"FAILED".into(),turn_id:Some(turn.into()),item_id:None,text:String::new()};
        s.enable_codex_watch("exact","fixture",d.path().to_str().unwrap(),&failed("base")).unwrap();
        for t in ["f1","f2","f3"]{s.record_codex_watch("exact",1,&failed(t)).unwrap();}
        assert!(s.watch_failure_breaker_tripped("exact").unwrap());
        s.with_connection(|c|{c.execute("UPDATE watch_failure_breakers SET updated_at=?1 WHERE thread_id='exact'",[now()-FAILURE_BREAKER_COOLDOWN_MS-1]).map_err(db_error)?;Ok(())}).unwrap();drop(s);
        let s=RouterStore::open_at(&path).unwrap();let b=s.watch_failure_breaker("exact").unwrap().unwrap();
        assert!(!b.tripped);assert_eq!(b.consecutive_failures,3);assert_eq!(b.last_failed_turn_id.as_deref(),Some("f3"));
        s.record_codex_watch("exact",1,&failed("f4")).unwrap();assert!(s.watch_failure_breaker_tripped("exact").unwrap(),"a new genuine failure re-arms cooldown");
    }
    #[test]fn title_refresh_preserves_identity_cursor_recency_and_original_messages(){
        let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("titles.db")).unwrap();let root=d.path().to_string_lossy().to_string();let snapshot=WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("native-turn".into()),item_id:Some("native-message".into()),text:"original".into()};
        s.enable_codex_watch("source","Old title",&root,&snapshot).unwrap();let old=s.registered_codex_watch("source").unwrap();let feed=s.codex_watch_feed(0).unwrap().events.len();
        s.refresh_codex_watch_label("source",old.generation,&root,"New native title").unwrap();let new=s.registered_codex_watch("source").unwrap();assert_eq!(new.label,"New native title");assert_eq!(new.generation,old.generation);assert_eq!(new.snapshot,old.snapshot);assert_eq!(new.changed_at,old.changed_at);assert_eq!(s.codex_watch_feed(0).unwrap().events.len(),feed);
        s.refresh_codex_watch_label("source",old.generation+1,&root,"Wrong generation").unwrap();s.refresh_codex_watch_label("source",old.generation,"other-root","Wrong project").unwrap();assert_eq!(s.registered_codex_watch("source").unwrap().label,"New native title");
    }
    #[test]
    fn unavailable_source_marks_unknown_preserves_history_and_recovery_does_not_repeat_completion(){
        let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("router.db")).unwrap();let snap=WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("t".into()),item_id:Some("final".into()),text:"previous result".into()};s.enable_codex_watch("one","one",&crate::store::test_cwd(),&snap).unwrap();let generation=s.registered_codex_watch("one").unwrap().generation;let count=s.codex_watch_feed(0).unwrap().events.len();s.codex_watch_unavailable_reason("one",generation,"WATCH_READ_UNAVAILABLE").unwrap();let w=s.registered_codex_watch("one").unwrap();assert_eq!(w.snapshot.state,"UNKNOWN");assert_eq!(w.snapshot.text,snap.text);assert_eq!(w.error_code.as_deref(),Some("WATCH_READ_UNAVAILABLE"));assert!(!s.record_codex_watch("one",generation,&snap).unwrap());assert_eq!(s.codex_watch_feed(0).unwrap().events.len(),count);assert!(s.registered_codex_watch("one").unwrap().error_code.is_none());
    }
    #[test]fn a_reserved_creation_slot_cannot_be_stolen_by_enable_or_restore_and_drop_releases_it(){
        let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("slots.db")).unwrap();let cwd=d.path().to_str().unwrap();let baseline=snapshot("IDLE","t","");
        s.enable_codex_watch("parked","parked",cwd,&baseline).unwrap();s.set_watch_item_removed("WATCH","parked",true).unwrap();for i in 0..127{s.enable_codex_watch(&format!("old-{i}"),"old",cwd,&baseline).unwrap();}
        {let _slot=s.reserve_watch_slot().unwrap();assert_eq!(s.codex_watch_capacity().unwrap().reserved,1);assert_eq!(s.enable_codex_watch("steal","steal",cwd,&baseline).unwrap_err(),"WATCH_LIMIT_REACHED");assert_eq!(s.set_watch_item_removed("WATCH","parked",false).unwrap_err(),"WATCH_LIMIT_REACHED");}
        assert_eq!(s.codex_watch_capacity().unwrap().reserved,0);let mut slot=s.reserve_watch_slot().unwrap();s.enable_codex_watch_with_slot("new","new",cwd,&baseline,&mut slot).unwrap();assert_eq!(s.codex_watch_capacity().unwrap().enabled,128);assert_eq!(s.codex_watch_capacity().unwrap().reserved,0);drop(slot);assert_eq!(s.codex_watch_capacity().unwrap().reserved,0);
    }
    #[test]fn competing_creations_can_reserve_the_last_slot_only_once(){
        let d=tempfile::tempdir().unwrap();let s=std::sync::Arc::new(RouterStore::open_at(d.path().join("last.db")).unwrap());let cwd=d.path().to_str().unwrap();for i in 0..127{s.enable_codex_watch(&format!("old-{i}"),"old",cwd,&snapshot("IDLE","t","")).unwrap();}
        let jobs=(0..2).map(|_|{let s=s.clone();std::thread::spawn(move||s.reserve_watch_slot())}).collect::<Vec<_>>();let results=jobs.into_iter().map(|j|j.join().unwrap()).collect::<Vec<_>>();assert_eq!(results.iter().filter(|r|r.is_ok()).count(),1);assert_eq!(s.codex_watch_capacity().unwrap().reserved,1);drop(results);assert_eq!(s.codex_watch_capacity().unwrap().reserved,0);
    }
    #[test]fn proven_native_archive_releases_capacity_without_erasing_history_or_other_watches(){
        let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("archive-capacity.db")).unwrap();let cwd=d.path().to_str().unwrap();let baseline=snapshot("RESULT_READY","old","retained result");
        for i in 0..MAX_ACTIVE_WATCHES{s.enable_codex_watch(&format!("watch-{i}"),"fixture",cwd,&baseline).unwrap();}
        let old=s.registered_codex_watch("watch-0").unwrap();
        s.codex_watch_unavailable_reason("watch-0",old.generation,"WATCH_READ_UNAVAILABLE").unwrap();
        assert_eq!(s.enable_codex_watch("new","new",cwd,&baseline).unwrap_err(),"WATCH_LIMIT_REACHED");
        s.codex_watch_unavailable_reason("watch-0",old.generation,"WATCH_THREAD_ARCHIVED").unwrap();
        let paused=s.registered_codex_watch("watch-0").unwrap();assert!(!paused.enabled);assert_eq!(paused.generation,old.generation+1);assert_eq!(paused.snapshot.text,baseline.text);assert_eq!(paused.error_code.as_deref(),Some("WATCH_THREAD_ARCHIVED"));
        s.codex_watch_unavailable_reason("watch-0",old.generation,"WATCH_THREAD_ARCHIVED").unwrap();assert_eq!(s.registered_codex_watch("watch-0").unwrap().generation,paused.generation);
        s.enable_codex_watch("new","new",cwd,&baseline).unwrap();assert_eq!(s.codex_watches().unwrap().iter().filter(|w|w.enabled).count() as i64,MAX_ACTIVE_WATCHES);
        assert!(s.registered_codex_watch("watch-1").unwrap().enabled);
        assert!(!s.record_codex_watch("watch-0",old.generation,&baseline).unwrap());
    }
    #[test]fn twenty_existing_watches_do_not_block_an_exact_claude_watch_and_capacity_is_bounded(){
        let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("capacity.db")).unwrap();let cwd=d.path().to_str().unwrap();let baseline=snapshot("IDLE","turn","baseline");
        for i in 0..20{s.enable_codex_watch(&format!("codex-{i}"),"existing",cwd,&baseline).unwrap();}
        let claude="claude_code:10000000-0000-4000-8000-000000000021";
        s.enable_codex_watch(claude,"selected Claude",cwd,&baseline).unwrap();assert_eq!(s.codex_watches().unwrap().len(),21);
        for i in 21..MAX_ACTIVE_WATCHES{s.enable_codex_watch(&format!("extra-{i}"),"extra",cwd,&baseline).unwrap();}
        assert_eq!(s.codex_watches().unwrap().len() as i64,MAX_ACTIVE_WATCHES);
        assert_eq!(s.enable_codex_watch("overflow","extra",cwd,&baseline).unwrap_err(),"WATCH_LIMIT_REACHED");
        s.enable_codex_watch(claude,"selected Claude",cwd,&baseline).unwrap();
        assert_eq!(s.registered_codex_watch(claude).unwrap().generation,1);
        s.set_watch_item_removed("WATCH","codex-0",true).unwrap();s.enable_codex_watch("replacement","replacement",cwd,&baseline).unwrap();
        assert_eq!(s.set_watch_item_removed("WATCH","codex-0",false).unwrap_err(),"WATCH_LIMIT_REACHED");
        assert!(s.codex_watches().unwrap().iter().all(|w|w.thread_id!="codex-0"));
        s.pause_codex_watch("replacement").unwrap();s.set_watch_item_removed("WATCH","codex-0",false).unwrap();
        assert_eq!(s.codex_watches().unwrap().iter().filter(|w|w.enabled).count() as i64,MAX_ACTIVE_WATCHES);
        assert!(s.codex_watch_feed(0).unwrap().events.is_empty());
    }
    #[test]fn resurfacing_is_durable_presentation_only_and_cannot_enable_a_paused_or_removed_watch(){
        let d=tempfile::tempdir().unwrap();let path=d.path().join("visibility.db");let s=RouterStore::open_at(&path).unwrap();let cwd=d.path().to_str().unwrap();
        s.enable_codex_watch("selected","selected",cwd,&snapshot("RESULT_READY","turn","same text")).unwrap();
        let before=s.registered_codex_watch("selected").unwrap();let at=s.show_codex_watch("selected").unwrap();
        let after=s.registered_codex_watch("selected").unwrap();assert_eq!(before.generation,after.generation);assert_eq!(before.snapshot,after.snapshot);assert_eq!(before.checked_at,after.checked_at);assert!(s.codex_watch_feed(0).unwrap().events.is_empty());
        drop(s);let s=RouterStore::open_at(&path).unwrap();assert_eq!(s.codex_watches().unwrap()[0].shown_at,at);
        assert_eq!(s.show_codex_watch("missing").unwrap_err(),"WATCH_NOT_FOUND");
        s.pause_codex_watch("selected").unwrap();assert_eq!(s.show_codex_watch("selected").unwrap_err(),"WATCH_NOT_FOUND");
        s.enable_codex_watch("selected","selected",cwd,&before.snapshot).unwrap();s.set_watch_item_removed("WATCH","selected",true).unwrap();assert_eq!(s.show_codex_watch("selected").unwrap_err(),"WATCH_NOT_FOUND");
    }
    #[test]fn polling_does_not_refresh_list_freshness_but_actual_snapshot_changes_do(){
        let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("change-time.db")).unwrap();let baseline=snapshot("IDLE","old","baseline");
        s.enable_codex_watch("exact","exact",d.path().to_str().unwrap(),&baseline).unwrap();
        s.with_connection(|c|{c.execute("UPDATE watch_visibility SET shown_at=1,changed_at=2 WHERE thread_id='exact'",[]).map_err(db_error)?;Ok(())}).unwrap();
        assert!(!s.record_codex_watch("exact",1,&baseline).unwrap());assert_eq!(s.codex_watches().unwrap()[0].changed_at,2);
        assert!(s.record_codex_watch("exact",1,&snapshot("RUNNING","new","progress")).unwrap());let w=&s.codex_watches().unwrap()[0];assert!(w.changed_at>2);assert_eq!(w.shown_at,1);
    }
    #[test]fn reading_acknowledges_only_the_exact_chat_through_selected_event_and_persists(){
        let d=tempfile::tempdir().unwrap();let path=d.path().join("read.db");let s=RouterStore::open_at(&path).unwrap();let cwd=d.path().to_str().unwrap();
        for id in ["a","b"]{s.enable_codex_watch(id,id,cwd,&snapshot("IDLE","baseline","baseline")).unwrap();}
        for (id,text) in [("a","old"),("b","other chat"),("a","selected"),("a","newer")]{s.record_codex_watch(id,1,&snapshot("RESULT_READY",text,text)).unwrap();}
        let selected=s.codex_watch_feed(0).unwrap().events.into_iter().find(|e|e.snapshot.text=="selected").unwrap().sequence;
        s.acknowledge_codex_watch_event(selected).unwrap();s.acknowledge_codex_watch_event(selected).unwrap();
        drop(s);let s=RouterStore::open_at(path).unwrap();let feed=s.codex_watch_feed(0).unwrap();
        assert_eq!(feed.events.len(),2);assert!(feed.events.iter().any(|e|e.snapshot.text=="other chat"));assert!(feed.events.iter().any(|e|e.snapshot.text=="newer"));
        assert_eq!(s.codex_watch_event(selected).unwrap().snapshot.text,"selected");assert!(s.codex_watches().unwrap().iter().all(|w|w.enabled));
        s.acknowledge_codex_watch_event(99999).unwrap();assert!(s.acknowledge_codex_watch_event(0).is_err());
    }
    fn snapshot(state: &str, turn: &str, text: &str) -> WatchSnapshot {
        WatchSnapshot {
            state: state.into(),
            turn_id: Some(turn.into()),
            item_id: Some("item".into()),
            text: text.into(),
        }
    }
    #[test]
    fn baseline_restart_dedupe_pause_generation_and_original_text() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("w.db");
        let s = RouterStore::open_at(&p).unwrap();
        let cwd = d.path().to_str().unwrap();
        let old = snapshot("RESULT_READY", "old", "old result");
        s.enable_codex_watch("thread-a", "A", cwd, &old).unwrap();
        assert!(s.codex_watch_feed(0).unwrap().events.is_empty());
        let running = snapshot("RUNNING", "new", "progress");
        assert!(s.record_codex_watch("thread-a", 1, &running).unwrap());
        assert!(!s.record_codex_watch("thread-a", 1, &running).unwrap());
        s.pause_codex_watch("thread-a").unwrap();
        assert!(!s.record_codex_watch("thread-a", 1, &old).unwrap());
        s.enable_codex_watch("thread-a", "A", cwd, &running)
            .unwrap();
        assert!(!s.record_codex_watch("thread-a", 1, &old).unwrap());
        let final_reply = snapshot("RESULT_READY", "new", &"结果\n".repeat(600));
        assert!(s.record_codex_watch("thread-a", 3, &final_reply).unwrap());
        drop(s);
        let s = RouterStore::open_at(&p).unwrap();
        assert!(!s.record_codex_watch("thread-a", 3, &final_reply).unwrap());
        let f = s.codex_watch_feed(0).unwrap();
        assert_eq!(f.events.len(), 2);
        assert_eq!(f.events[1].snapshot.text.chars().count(), 400);
        assert_eq!(
            s.codex_watch_event(f.next_cursor).unwrap().snapshot.text,
            final_reply.text
        );
        assert!(s.codex_watch_feed(f.next_cursor).unwrap().events.is_empty());
        let checked_before_failure=s.codex_watches().unwrap().remove(0).checked_at;
        let unavailable_started_at=now();
        s.codex_watch_unavailable("thread-a", 3).unwrap();
        let unavailable_finished_at=now();
        let after_failure = s.codex_watches().unwrap().remove(0);
        // A failed read does not make the last successful observation fresher.
        assert_eq!(after_failure.checked_at,checked_before_failure);
        // Bound the scheduling instant by the call, not by later database reads
        // or runner scheduling. This tests the 30s policy, not an IO/CPU SLA.
        assert!(
            after_failure.retry_after >= unavailable_started_at + 30_000
                && after_failure.retry_after <= unavailable_finished_at + 30_000,
            "retry={} outside call [{},{}] +30s",after_failure.retry_after,unavailable_started_at,unavailable_finished_at
        );
        assert_eq!(s.codex_watches().unwrap()[0].snapshot.state, "UNKNOWN");
        assert_eq!(s.codex_watches().unwrap()[0].snapshot.text,final_reply.text);
        assert_eq!(
            s.codex_watches().unwrap()[0].error_code.as_deref(),
            Some("WATCH_READ_UNAVAILABLE")
        );
        assert!(!s.record_codex_watch("thread-a", 3, &final_reply).unwrap());
        assert!(s.codex_watches().unwrap()[0].error_code.is_none());
        assert!(s.snapshot().unwrap().endpoint_lineage.is_empty());
    }
    #[test]
    fn local_removal_is_reversible_and_invalidates_inflight_observations(){
        let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("w.db")).unwrap();
        s.enable_codex_watch("exact","A",d.path().to_str().unwrap(),&snapshot("IDLE","none","")).unwrap();
        s.record_codex_watch("exact",1,&snapshot("RUNNING","t","public")).unwrap();let seq=s.codex_watch_feed(0).unwrap().next_cursor;
        s.set_watch_item_removed("EVENT",&seq.to_string(),true).unwrap();let f=s.codex_watch_feed(0).unwrap();assert!(f.events.is_empty());assert_eq!(f.next_cursor,seq);assert_eq!(f.hidden_sequences,vec![seq]);
        s.set_watch_item_removed("EVENT",&seq.to_string(),false).unwrap();assert_eq!(s.codex_watch_feed(0).unwrap().events.len(),1);
        s.set_watch_item_removed("WATCH","exact",true).unwrap();s.set_watch_item_removed("WATCH","exact",true).unwrap();assert!(s.codex_watches().unwrap().is_empty());assert!(!s.record_codex_watch("exact",1,&snapshot("RESULT_READY","t","late")).unwrap());
        s.set_watch_item_removed("WATCH","exact",false).unwrap();let w=&s.codex_watches().unwrap()[0];assert!(w.enabled);assert_eq!(w.generation,3);assert_eq!(w.snapshot.text,"public");
        s.pause_codex_watch("exact").unwrap();s.set_watch_item_removed("WATCH","exact",true).unwrap();s.set_watch_item_removed("WATCH","exact",false).unwrap();assert!(!s.codex_watches().unwrap()[0].enabled);
        assert!(s.set_watch_item_removed("WATCH","other",true).is_err());assert!(s.set_watch_item_removed("EVENT","0",true).is_err());assert!(s.set_watch_item_removed("INVALID","exact",true).is_err());
    }
    #[test]
    fn retention_keeps_latest_twenty_distinct_turns_and_monotonic_cursor() {
        let d = tempfile::tempdir().unwrap();
        let s = RouterStore::open_at(d.path().join("w.db")).unwrap();
        s.enable_codex_watch(
            "a",
            "A",
            d.path().to_str().unwrap(),
            &snapshot("IDLE", "none", ""),
        )
        .unwrap();
        for n in 0..25 {
            s.record_codex_watch(
                "a",
                1,
                &snapshot("RESULT_READY", &n.to_string(), "same text"),
            )
            .unwrap();
        }
        let first = s.codex_watch_feed(0).unwrap();
        assert!(!first.has_more);
        assert_eq!(first.events.len(), 20);
        assert_eq!(first.events.first().unwrap().sequence, 6);
        assert_eq!(first.next_cursor, 25);
        assert!(s.codex_watch_event(5).is_err());
        let next = s.codex_watch_feed(first.next_cursor).unwrap();
        assert!(next.events.is_empty());
        assert!(!next.has_more);
        assert!(s.codex_watch_feed(-1).is_err());
        s.record_codex_watch("a", 1, &snapshot("RESULT_READY", "26", "next"))
            .unwrap();
        let next = s.codex_watch_feed(25).unwrap();
        assert_eq!(next.events.len(), 1);
        assert_eq!(next.next_cursor, 26);
    }
}
