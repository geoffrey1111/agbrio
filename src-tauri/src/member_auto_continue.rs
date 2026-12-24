//! Bounded owner-opted-in continuation through the incumbent native writers.
use crate::host_application::RouterCore;
use router_core::store::member_auto_continue::{Member,INSTRUCTION};
use serde_json::Value;
use std::sync::atomic::{AtomicUsize,Ordering};

fn native_blocker(v:&Value)->bool{
 ["requests","asyncQuestions","ownerRequests","questions"].iter().any(|key|v[*key].as_array().is_some_and(|a|a.iter().any(|r|r["responseSent"]!=true&&r["status"]!="ANSWERED"&&r["status"]!="RESOLVED")))||
 matches!(v["goal"]["status"].as_str(),Some("paused"|"blocked"|"usageLimited"|"active"))
}
fn blocked(v:&Value)->bool{
 v["externalBusy"]==true||!v["ownedTurnId"].is_null()||native_blocker(v)||
 v["replies"].as_array().is_some_and(|rs|rs.iter().any(|r|matches!(r["status"].as_str(),Some("QUEUED"|"SENDING"|"UNKNOWN"|"READY"))))
}
fn normal(v:&Value,provider:&str)->bool{
 if v["watch"]["snapshot"]["state"]!="RESULT_READY"||!v["watch"]["errorCode"].is_null(){return false}
 match provider{
  "CODEX"=>v["latestTurn"]["confirmedTerminal"]==true&&v["latestTurn"]["status"]=="completed"&&v["latestTurn"]["errorCode"].is_null()&&v["latestTurn"]["turnId"]==v["watch"]["snapshot"]["turnId"],
  "CLAUDE_CODE"|"PI"=>v["inputReady"]==true,
  _ if router_core::acp::is_provider(provider)=>v["inputReady"]==true,
  _=>false,
 }
}
fn observe(core:&RouterCore,m:&Member)->Result<Value,String>{
 if m.provider=="CLAUDE_CODE"{crate::claude_chat::state(core,&m.thread_id)}else if router_core::acp::is_provider(&m.provider){crate::antigravity::auto_continue_state(core,&m.thread_id)}else{crate::watch_chat::read_value(core,&m.thread_id)}
}
pub(crate) type Claimable=fn(&RouterCore,&str)->Result<bool,String>;
pub(crate) fn poll(core:&RouterCore){poll_with(core,crate::chain_autosync::member_claimable)}
pub(crate) fn poll_with(core:&RouterCore,claimable:Claimable){
 let _=core.store.cleanup_member_auto_actions();
 let Ok(members)=core.store.auto_continue_members()else{return};if members.is_empty(){return}
 static NEXT:AtomicUsize=AtomicUsize::new(0);let start=NEXT.fetch_add(4,Ordering::Relaxed)%members.len();
 for m in members.iter().cycle().skip(start).take(members.len().min(4)){
  if core.store.watch_failure_breaker_tripped(&m.thread_id)==Ok(true){continue}
  if let Some(turn)=m.current_turn.as_deref(){let _=core.store.cancel_stale_member_auto_actions(&m.thread_id,turn);}
  if !matches!(m.state.as_str(),"RESULT_READY"|"COMPLETE"){let _=core.store.cancel_member_auto_pending(&m.thread_id,"AUTO_CONTINUE_NATIVE_BLOCKER");continue}
  if !m.probe{continue}
  let Ok(v)=observe(core,m)else{continue};
  if v["watch"]["enabled"]!=true||v["watch"]["generation"].as_i64()!=Some(m.generation)||v["watch"]["cwd"].as_str()!=Some(m.cwd.as_str()){continue}
  let Some(snapshot_turn)=v["watch"]["snapshot"]["turnId"].as_str()else{continue};
  let pi_task=if m.provider=="PI"{match core.store.pi_task(&m.thread_id){Ok(t)=>Some(t),Err(_)=>continue}}else{None};
  let turn=if let Some(task)=&pi_task{let Some(receipt)=task.result.as_ref().and_then(|r|r["nativeTerminalReceiptId"].as_str())else{continue};receipt.to_owned()}else{snapshot_turn.to_owned()};
  let _=core.store.cancel_stale_member_auto_actions(&m.thread_id,&turn);
  if (m.provider!="CODEX"&&v["inputReady"]!=true)||native_blocker(&v)||matches!(v["watch"]["snapshot"]["state"].as_str(),Some("FAILED"|"INTERRUPTED"|"UNKNOWN"|"INCOMPLETE"|"ACTION_REQUIRED")){
   let _=core.store.cancel_member_auto_pending(&m.thread_id,"AUTO_CONTINUE_NATIVE_BLOCKER");continue;
  }
  if blocked(&v)||!normal(&v,&m.provider){continue}
  if router_core::acp::is_provider(&m.provider)&&core.store.member_auto_terminal_normal(&m.thread_id,m.generation,&turn)!=Ok(true){continue}
  if let Some(task)=&pi_task{
   if task.result.as_ref().and_then(|r|r["lastAssistant"]["stopReason"].as_str())!=Some("stop"){continue}
  }
  let text=v["watch"]["snapshot"]["text"].as_str().unwrap_or_default();
  if router_core::store::member_auto_continue::instruction(text,m.review)!=Some(m.instruction.as_str()){continue}
  let Ok(id)=core.store.stage_member_auto_continue(m,&turn,snapshot_turn)else{continue};
  if m.instruction==INSTRUCTION&&core.store.member_claimable_ready(&id)!=Ok(true){
   static QUERIES:AtomicUsize=AtomicUsize::new(0);
   if QUERIES.fetch_update(Ordering::AcqRel,Ordering::Acquire,|n|(n<4).then_some(n+1)).is_err(){continue}
   if core.store.begin_member_claimable_query(&id)!=Ok(true){QUERIES.fetch_sub(1,Ordering::Release);continue}
   let owned=core.clone();let member=m.clone();let action=id.clone();let completed_turn=turn.clone();
   if std::thread::Builder::new().name("member-claimable".into()).spawn(move||{
    struct Reset;impl Drop for Reset{fn drop(&mut self){QUERIES.fetch_sub(1,Ordering::Release);}}
    let _reset=Reset;
    let result=claimable(&owned,&member.thread_id).ok();
    let _=owned.store.finish_member_claimable_query(&action,result);
    let kind=if member.provider=="PI"{"PI_RESULT"}else{"TURN_RESULT"};
    let state=if member.provider=="CODEX"{"completed"}else{"RESULT_READY"};
    let _=owned.store.publish_management_event(&member.thread_id,member.generation,&completed_turn,kind,state,None,crate::local_safety::now());
   }).is_err(){QUERIES.fetch_sub(1,Ordering::Release);let _=core.store.finish_member_claimable_query(&id,None);}
   continue;
  }
  let kind=if m.provider=="PI"{"PI_RESULT"}else{"TURN_RESULT"};
  let state=if m.provider=="CODEX"{"completed"}else{"RESULT_READY"};
  if m.instruction==INSTRUCTION{let _=core.store.publish_management_event(&m.thread_id,m.generation,&turn,kind,state,None,crate::local_safety::now());}
  if core.store.claim_member_auto_continue(&id)!=Ok(true){continue}
  // One call after the durable claim. On crash/uncertainty this ID is read,
  // never re-issued. Native writer claims revalidate the owner policy epoch.
  let command=crate::watch_chat::ChatCommand::Send{thread_id:m.thread_id.clone(),id:id.clone(),generation:m.generation,source_sequence:None,expected_turn_id:if m.provider=="PI"||router_core::acp::is_provider(&m.provider){None}else{Some(snapshot_turn.to_owned())},mode:"SEND".into(),queue_requested:false,text:m.instruction.clone(),options:Default::default()};
  let result=if m.provider=="CLAUDE_CODE"{crate::claude_chat::command(core,command)}else{crate::watch_chat::command(core,command)};
  let _=core.store.finish_member_auto_continue_call(&id,result.as_ref().err().map(String::as_str));
 }
}

#[cfg(test)]
#[path="member_auto_continue_tests.rs"]
mod tests;
