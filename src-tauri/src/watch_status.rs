//! Small read-only projections. No provider startup, transcript reads or polling.
use crate::host_application::RouterCore;
use router_core::store::codex_watch::CodexWatch;
use serde_json::{json,Value};

pub(crate) fn page(watches:Vec<CodexWatch>,offset:usize,limit:usize)->Value{
 let total=watches.len();let mut rows=Vec::new();let mut bytes=0;
 for w in watches.into_iter().skip(offset).take(limit){
  let terminal=matches!(w.snapshot.state.as_str(),"RESULT_READY"|"FAILED"|"INTERRUPTED"|"INCOMPLETE");
  let summary=w.snapshot.text.chars().take(120).collect::<String>();
  let row=json!({"threadId":w.thread_id,"label":w.label.chars().take(80).collect::<String>(),"enabled":w.enabled,"state":w.snapshot.state,"turnId":w.snapshot.turn_id,"lastTurnResult":if terminal{Some(summary)}else{None},"checkedAt":w.checked_at});
  let size=row.to_string().len();if bytes+size>20_000&&!rows.is_empty(){break}bytes+=size;rows.push(row);
 }
 let next=offset+rows.len();json!({"view":"WATCHES","coverage":"CACHED_STATE_WITH_IN_MEMORY_AGY_ACTIVITY","watches":rows,"total":total,"nextOffset":if next<total{Some(next)}else{None},"hasMore":next<total,"notice":"state is top-level. lastTurnResult is null when no terminal result is retained. Read the exact chat before sending; this list is not write readiness."})
}

#[derive(serde::Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct PreviousTurn{thread_id:String,#[serde(default)]turn_id:Option<String>}
pub(crate) fn owner_running(core:&RouterCore,previous:&[PreviousTurn])->Result<Value,String>{
 if previous.len()>32{return Err("WATCH_STATUS_PREVIOUS_LIMIT_32".into())}
 let watches=core.store.codex_watches()?;
 let session=core.session.try_lock().map_err(|_|"WATCH_STATUS_BUSY_RETRY_READ")?;
 let turns=session.adapter.as_ref().filter(|a|!a.is_closed()).map(|a|a.active_turns_with_activity()).transpose()?.unwrap_or_default();
 let agy=session.antigravity.clone();drop(session);
 let checked_at=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
 let mut running=Vec::new();
 for w in &watches{
  if let Some((_,turn,last_ev))=turns.iter().find(|(id,_,_)|id==&w.thread_id){
   let mut row=json!({"threadId":w.thread_id,"label":w.label,"turnId":turn,"basis":"OBSERVED_NATIVE_ACTIVE_TURN"});
   let proj=crate::stalled_runs::running_projection(core,&w.thread_id,*last_ev,checked_at);
   if let (Some(dst),Some(src))=(row.as_object_mut(),proj.as_object()){for(k,v)in src{dst.insert(k.clone(),v.clone());}}
   running.push(row);
  }
  else if w.thread_id.starts_with(crate::antigravity::PREFIX)&&crate::antigravity::active_in(&agy,&w.thread_id){
   let info=crate::antigravity::active_info_in(&agy,&w.thread_id);
   let last_ev=info.as_ref().and_then(|i|i.last_native_event_at);
   let turn=info.as_ref().and_then(|i|i.control_token.clone());
   let mut row=json!({"threadId":w.thread_id,"label":w.label,"turnId":turn,"basis":"ACTIVE_ACP_PROMPT"});
   let proj=crate::stalled_runs::running_projection(core,&w.thread_id,last_ev,checked_at);
   if let (Some(dst),Some(src))=(row.as_object_mut(),proj.as_object()){for(k,v)in src{dst.insert(k.clone(),v.clone());}}
   running.push(row);
  }
 }
 let mut value=turn_outcomes(core,previous)?;
 for row in value["turnOutcomes"].as_array_mut().unwrap(){row["alreadyRunning"]=json!(running.iter().any(|r|r["threadId"]==row["threadId"]));}
 value["runningConversations"]=json!(running);value["checkedAt"]=json!(checked_at);Ok(value)
}
// Exact captured turns only. This path never acquires the provider session lock.
pub(crate) fn turn_outcomes(core:&RouterCore,previous:&[PreviousTurn])->Result<Value,String>{
 turn_outcomes_with(core,previous,router_core::codex::turn_outcome::current)
}
fn turn_outcomes_with(core:&RouterCore,previous:&[PreviousTurn],resolve:impl Fn(&str,&str,&str)->Result<Option<&'static str>,String>)->Result<Value,String>{
 if previous.len()>256{return Err("TURN_OUTCOMES_LIMIT_256".into())}
 let watches=core.store.codex_watches()?;
 let mut outcomes=Vec::new();
 for old in previous{
  let result=watches.iter().find(|w|w.thread_id==old.thread_id).and_then(|w|old.turn_id.as_ref().filter(|_|!w.thread_id.contains(':')).map(|turn|resolve(&w.thread_id,&w.cwd,turn)));
  let (state,error)=match result{Some(Ok(Some(state)))=>(state,None),Some(Err(e))=>("UNCONFIRMED",Some(e)),_=>("UNCONFIRMED",None)};
  let label=watches.iter().find(|w|w.thread_id==old.thread_id).map(|w|w.label.chars().take(80).collect::<String>());
  outcomes.push(json!({"threadId":old.thread_id,"label":label,"turnId":old.turn_id,"outcome":state,"errorCode":error}));
 }
 let interrupted:Vec<_>=outcomes.iter().filter(|r|r["outcome"]=="INTERRUPTED").cloned().collect();
 Ok(json!({"turnOutcomes":outcomes,"interruptedConversations":interrupted,"interruptionObservationAvailable":true,"basis":"EXACT_CAPTURED_NATIVE_TURN_TERMINAL_METADATA","automaticTaskReplay":false}))
}

#[cfg(test)]mod tests{
 use super::*;
 fn watch(i:usize)->CodexWatch{CodexWatch{runtime:None,thread_id:format!("exact-{i}"),label:"字".repeat(500),cwd:"fixture".into(),enabled:true,generation:1,snapshot:router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("t".into()),item_id:None,text:"文".repeat(10000)},checked_at:1,error_code:None,retry_after:0,send_count:0,shown_at:0,changed_at:0}}
 #[test]fn compact_pages_bound_bytes_preserve_all_ids_without_history(){let mut offset=0;let mut count=0;loop{let v=page((0..128).map(watch).collect(),offset,32);assert!(v.to_string().len()<21_000);for row in v["watches"].as_array().unwrap(){assert_eq!(row["state"],"RESULT_READY");assert_eq!(row["lastTurnResult"].as_str().unwrap().chars().count(),120);assert!(row.get("runtime").is_none());}count+=v["watches"].as_array().unwrap().len();if let Some(n)=v["nextOffset"].as_u64(){assert!(n as usize>offset);offset=n as usize;}else{break}}assert_eq!(count,128);}
 #[test]fn active_summary_is_not_mislabeled_as_last_terminal_result(){let mut w=watch(0);w.snapshot.state="RUNNING".into();assert!(page(vec![w],0,32)["watches"][0]["lastTurnResult"].is_null());}
 #[test]fn agy_watch_read_never_starts_client_or_preserves_stale_running(){let d=tempfile::tempdir().unwrap();let store=std::sync::Arc::new(router_core::store::RouterStore::open_at(d.path().join("db")).unwrap());let core=RouterCore{store,session:std::sync::Arc::new(std::sync::Mutex::new(crate::host_application::Session::default()))};let mut w=watch(0);w.thread_id="antigravity:fixture".into();w.snapshot.state="RUNNING".into();crate::antigravity::observe_watch(&core,&mut w);assert_eq!(w.snapshot.state,"UNKNOWN");assert_eq!(crate::antigravity::auto_continue_state(&core,&w.thread_id).unwrap_err(),"AUTO_CONTINUE_ADAPTER_NOT_LOADED");assert!(owner_running(&core,&[]).unwrap()["runningConversations"].as_array().unwrap().is_empty());}
 #[test]fn captured_aborted_turn_is_reported_while_session_stays_locked() {
  let d=tempfile::tempdir().unwrap();let home=d.path().join("native");std::fs::create_dir_all(home.join("sessions")).unwrap();let cwd=d.path().to_string_lossy();
  let store=std::sync::Arc::new(router_core::store::RouterStore::open_at(d.path().join("router.db")).unwrap());
  let core=RouterCore{store,session:std::sync::Arc::new(std::sync::Mutex::new(Default::default()))};
  let thread=uuid::Uuid::new_v4().to_string();let old=uuid::Uuid::new_v4().to_string();let new=uuid::Uuid::new_v4().to_string();let missing=uuid::Uuid::new_v4().to_string();
  let file=home.join("sessions/fixture.jsonl");let meta=json!({"type":"session_meta","payload":{"id":thread,"cwd":cwd}});let aborted=json!({"type":"event_msg","payload":{"type":"turn_aborted","turn_id":old}});let started=json!({"type":"event_msg","payload":{"type":"task_started","turn_id":new}});
  std::fs::write(&file,format!("{meta}\n{aborted}\n{started}\n")).unwrap();
  let db=rusqlite::Connection::open(home.join("state_5.sqlite")).unwrap();db.execute_batch("CREATE TABLE threads(id TEXT,cwd TEXT,rollout_path TEXT)").unwrap();db.execute("INSERT INTO threads VALUES(?1,?2,?3)",rusqlite::params![thread,cwd,file.to_string_lossy()]).unwrap();
  core.store.enable_codex_watch(&thread,"isolated",&cwd,&router_core::store::codex_watch::WatchSnapshot{state:"RUNNING".into(),turn_id:Some(new.clone()),item_id:None,text:String::new()}).unwrap();
  let captured=vec![PreviousTurn{thread_id:thread.clone(),turn_id:Some(old.clone())},PreviousTurn{thread_id:thread.clone(),turn_id:Some(new)},PreviousTurn{thread_id:thread.clone(),turn_id:Some(missing)}];
  let held=core.session.lock().unwrap();assert_eq!(owner_running(&core,&[]).unwrap_err(),"WATCH_STATUS_BUSY_RETRY_READ");
  assert_eq!(crate::conversation_control::command(&core,"read-only",json!({"action":"TURN_OUTCOMES","previousTurns":[]})).unwrap()["interruptedConversations"],json!([]));
  let result=turn_outcomes_with(&core,&captured,|t,c,r|router_core::codex::turn_outcome::fixture_at(&home,t,c,r)).unwrap();
  assert_eq!(result["interruptedConversations"].as_array().unwrap().len(),1);assert_eq!(result["interruptedConversations"][0]["threadId"],thread);assert_eq!(result["interruptedConversations"][0]["turnId"],old);assert_eq!(result["turnOutcomes"][1]["outcome"],"RUNNING");assert_eq!(result["turnOutcomes"][2]["outcome"],"UNCONFIRMED");assert!(core.session.try_lock().is_err());drop(held);
 }

}
