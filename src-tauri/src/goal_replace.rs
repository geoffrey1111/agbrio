//! Explicit owner replacement, never a chat continuation or a false completion.
use super::*;
#[path="goal_replace_load.rs"]mod loading;
#[derive(Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct ReplaceInput{pub target:GoalTarget,pub expected_goal_fingerprint:Option<String>,pub objective:String}
fn same(g:&Option<MobileCodexGoal>,fp:Option<&str>)->bool{g.as_ref().map(|g|g.fingerprint.as_str())==fp}
fn metadata_idle(core:&RouterCore,s:&mut Session,input:&ReplaceInput)->Result<(),String>{
 require_target(core,&input.target)?;let w=core.store.codex_chat_context(&input.target.thread_id)?;if !w.enabled{return Err("GOAL_WATCH_PAUSED".into())}
 if s.pending_codex_requests.values().any(|r|r.thread_id==input.target.thread_id&&!r.responded){return Err("GOAL_PENDING_DECISION".into())}
 let a=s.adapter.as_mut().ok_or("GOAL_BACKEND_UNAVAILABLE")?;let m=crate::watch_chat::write_metadata(a,&w)?;
 if m.pointer("/thread/status/type").and_then(Value::as_str)==Some("active")||a.active_turn_id(&input.target.thread_id).is_some(){return Err("GOAL_TURN_ALREADY_RUNNING".into())}Ok(())
}
fn current(s:&mut Session,thread:&str)->Result<Option<MobileCodexGoal>,String>{read_codex_goal_from_session(s,thread)}
fn no_send(code:&str)->String{format!("GOAL_REPLACE_NOT_SENT_{code}")}
fn definitive(code:&str)->bool{
 code.starts_with("GOAL_REPLACE_NOT_SENT_")||code.strip_prefix("Codex JSON-RPC error: ").and_then(|v|serde_json::from_str::<Value>(v).ok()).and_then(|v|v["message"].as_str().map(|s|s.starts_with("GOAL_REPLACE_NOT_SENT_"))).unwrap_or(false)
}
fn step(core:&RouterCore,s:&mut Session,id:&str,input:&ReplaceInput,kind:&str,expected:Option<&str>)->Result<Value,String>{
 metadata_idle(core,s,input).map_err(|e|no_send(&e))?;
 let goal=current(s,&input.target.thread_id).map_err(|_|no_send("READ_UNAVAILABLE"))?;
 if !same(&goal,expected){return Err(no_send("GOAL_CHANGED"))}
 let a=s.adapter.as_mut().ok_or_else(||no_send("BACKEND_UNAVAILABLE"))?;
 if crate::codex_light::enabled(){return a.request("agbrio/goal/replace-step",json!({"requestId":id,"threadId":input.target.thread_id,"step":kind,"expectedGoalFingerprint":expected,"objective":if kind=="CREATE"{Some(input.objective.as_str())}else{None}}))}
 let params=match kind{
  "PAUSE"=>json!({"threadId":input.target.thread_id,"status":"paused","origin":"user"}),
  "CLEAR"=>json!({"threadId":input.target.thread_id,"origin":"user"}),
  "CREATE"=>json!({"threadId":input.target.thread_id,"objective":input.objective,"status":"paused","tokenBudget":null,"origin":"user"}),
  _=>return Err(no_send("STEP_INVALID")),
 };a.request(if kind=="CLEAR"{"thread/goal/clear"}else{"thread/goal/set"},params)
}
fn parsed(thread:&str,v:&Value)->Result<MobileCodexGoal,String>{crate::host_application::codex_goal_from_response(thread,v)?.ok_or("GOAL_REPLACEMENT_UNCONFIRMED".into())}
pub(crate) fn replace(core:&RouterCore,id:&str,mut input:ReplaceInput)->Result<GoalControlReceipt,String>{
 input.objective=input.objective.trim().to_string();
 if input.objective.is_empty()||input.objective.len()>16_000||input.objective.contains('\0')||input.target.thread_id.contains(':')||input.expected_goal_fingerprint.as_ref().is_some_and(|v|v.len()!=64){return Err("GOAL_REPLACE_INPUT_INVALID".into())}
 let thread=input.target.thread_id.clone();let hash=format!("{:x}",Sha256::digest(serde_json::to_vec(&json!(["REPLACE_GOAL",input])).unwrap()));
 let initial=json!({"operation":"REPLACE_GOAL","intent":input,"phase":"PREPARED","beforeGoal":null,"oldDisposition":null,"nativeWritePerformed":false,"newGoalStarted":false});
 let old=core.store.prepare_goal_replacement(&thread,id,&hash,&initial)?;if old.status!="READY"{return Ok(old)}
 let mut s=core.session.lock().map_err(|_|"GOAL_SESSION_UNAVAILABLE")?;
 let existing=core.store.goal_control_receipt(&thread,id)?.ok_or("GOAL_CONTROL_RECEIPT_UNAVAILABLE")?;if existing.status!="READY"{return Ok(existing)}
 let mut progress=initial;let prepared:Result<Option<MobileCodexGoal>,String>=(||{
  core.store.require_goal_control_clear(&thread)?;metadata_idle(core,&mut s,&input)?;
  if crate::codex_light::enabled(){s.adapter.as_mut().unwrap().request("agbrio/goal/availability",json!({"threadId":thread}))?;}
  let before=current(&mut s,&thread)?;if !same(&before,input.expected_goal_fingerprint.as_deref()){return Err("GOAL_CHANGED_REFRESH".into())}
  if let Some(g)=&before{if g.objective.trim()==input.objective{return Err("GOAL_REPLACEMENT_OBJECTIVE_UNCHANGED".into())}if g.objective.trim().is_empty()||!matches!(g.status.as_str(),"active"|"paused"|"blocked"|"usageLimited"|"budgetLimited"|"complete")||g.created_at.as_ref().and_then(Value::as_i64).is_none()||g.updated_at.as_ref().and_then(Value::as_i64).is_none(){return Err("GOAL_IDENTITY_INCOMPLETE".into())}}
  if crate::codex_light::enabled(){
   let availability=s.adapter.as_mut().unwrap().request("agbrio/goal/availability",json!({"threadId":thread}))?;
   if availability["canReplace"]!=true{return Err(availability["replaceReason"].as_str().unwrap_or("GOAL_REPLACE_ROUTE_UNAVAILABLE").into())}
   if availability["route"]=="FREE"&&before.as_ref().is_some_and(|g|g.status=="active"){return Err("GOAL_REPLACE_ACTIVE_UNLOADED_PAUSE_ON_OWNER_FIRST".into())}
   if availability["route"]=="FREE"{
    let w=core.store.codex_chat_context(&thread)?;let resumed=loading::load(|timeout|s.adapter.as_mut().unwrap().request_with_timeout("thread/resume",json!({"threadId":thread,"excludeTurns":true}),timeout))?;
    if !router_core::codex::identity::matches_thread(&resumed["thread"],&thread,&w.cwd){return Err("GOAL_TARGET_CHANGED".into())}
   }
   metadata_idle(core,&mut s,&input)?;if !same(&current(&mut s,&thread)?,input.expected_goal_fingerprint.as_deref()){return Err("GOAL_CHANGED_REFRESH".into())}
  }
  Ok(before)
 })();
 let before=match prepared{Ok(g)=>g,Err(code)=>{progress["errorCode"]=json!(code);core.store.record_goal_replacement(&thread,id,"REJECTED",&progress,Some(&code))?;return core.store.goal_control_receipt(&thread,id)?.ok_or("GOAL_CONTROL_RECEIPT_UNAVAILABLE".into())}};
 progress["beforeGoal"]=json!(before);progress["phase"]=json!("ARCHIVED");core.store.record_goal_replacement(&thread,id,"READY",&progress,None)?;
 if let Err(code)=core.store.claim_goal_control(&thread,id){core.store.record_goal_replacement(&thread,id,"REJECTED",&progress,Some(&code))?;return core.store.goal_control_receipt(&thread,id)?.ok_or("GOAL_CONTROL_RECEIPT_UNAVAILABLE".into())}
 let mut expected=input.expected_goal_fingerprint.clone();
 let kinds:Vec<_>=if before.as_ref().is_some_and(|g|g.status=="active"){vec!["PAUSE","CLEAR","CREATE"]}else if before.is_some(){vec!["CLEAR","CREATE"]}else{vec!["CREATE"]};
 for kind in kinds{
  progress["pendingStep"]=json!(kind);progress["nativeMutationRequested"]=json!(true);core.store.record_goal_replacement(&thread,id,"SENDING",&progress,None)?;
  let attempt=step(core,&mut s,id,&input,kind,expected.as_deref());
  let result:Result<(),String>=(||{
   let response=attempt?;progress["nativeWritePerformed"]=json!(true);
   match kind{
    "PAUSE"=>{let g=parsed(&thread,&response)?;let b=before.as_ref().unwrap();if g.status!="paused"||g.objective!=b.objective||g.created_at!=b.created_at||g.token_budget!=b.token_budget||g.tokens_used.zip(b.tokens_used).is_some_and(|(a,b)|a<b)||g.time_used_seconds.zip(b.time_used_seconds).is_some_and(|(a,b)|a<b){return Err("GOAL_REPLACEMENT_UNCONFIRMED".into())}expected=Some(g.fingerprint.clone());progress["lastOldGoal"]=json!(g);progress["phase"]=json!("OLD_PAUSED");},
    "CLEAR"=>{if response["cleared"]!=true{return Err("GOAL_REPLACEMENT_CLEAR_UNCONFIRMED".into())}expected=None;progress["phase"]=json!("OLD_CLEARED");progress["oldDisposition"]=json!("SUPERSEDED");},
    "CREATE"=>{let g=parsed(&thread,&response)?;if g.objective!=input.objective||g.status!="paused"||g.token_budget.is_some()||g.tokens_used!=Some(0)||g.time_used_seconds!=Some(0){return Err("GOAL_REPLACEMENT_UNCONFIRMED".into())}let read=current(&mut s,&thread)?.ok_or("GOAL_REPLACEMENT_UNCONFIRMED")?;if read.fingerprint!=g.fingerprint{return Err("GOAL_REPLACEMENT_UNCONFIRMED".into())}progress["goal"]=json!(read);progress["phase"]=json!("REPLACED");},_=>unreachable!()
   }progress["pendingStep"]=Value::Null;Ok(())
  })();
  if let Err(code)=result{
   let state=if definitive(&code){"REJECTED"}else{"UNKNOWN"};progress["errorCode"]=json!(code);progress["automaticRetry"]=json!(false);progress["outcomeKnown"]=json!(state=="REJECTED");if state=="UNKNOWN"&&progress["nativeWritePerformed"]==false{progress["nativeWritePerformed"]=Value::Null;}
   core.store.record_goal_replacement(&thread,id,state,&progress,Some(&code))?;return core.store.goal_control_receipt(&thread,id)?.ok_or("GOAL_CONTROL_RECEIPT_UNAVAILABLE".into())
  }
  core.store.record_goal_replacement(&thread,id,"SENDING",&progress,None)?;
 }
 core.store.record_goal_replacement(&thread,id,"APPLIED",&progress,None)?;core.store.goal_control_receipt(&thread,id)?.ok_or("GOAL_CONTROL_RECEIPT_UNAVAILABLE".into())
}
