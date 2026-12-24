//! Only fresh abnormal monitor metadata. Durable hourly claim, no uncertain replay.
use super::*;
static SERIAL:std::sync::Mutex<()>=std::sync::Mutex::new(());
pub(super) fn stage(core:&RouterCore,key:&str,target:&str,text:String,at:i64)->Result<String,String>{
 let _lock=SERIAL.lock().map_err(|_|"CLAUDE_DIGEST_BUSY")?;
 let request=id(key);if core.store.production_monitor_event(&request)?.is_some_and(|v|v["state"]!="CLAUDE_DIGEST_PENDING"){return Ok(request)}
 if !(key.starts_with("production-stall:")||key.starts_with("escalation:")||key.starts_with("focus-undelivered-v2:")){
  core.store.production_monitor_claim(&request,&json!({"id":request,"key":key,"target":target,"at":at,"state":"STATUS_ONLY_NORMAL_NO_PROMPT"}))?;return Ok(request)
 }
 let pending_key=format!("claude-monitor-pending:{target}");
 let mut pending=core.store.production_monitor_event(&pending_key)?.unwrap_or(json!({"target":target,"items":{}}));
 let items=pending["items"].as_object_mut().ok_or("CLAUDE_DIGEST_INVALID")?;
 items.retain(|_,v|v["at"].as_i64().is_some_and(|t|t<=at&&at-t<=120_000));
 if items.len()>=64{return Err("CLAUDE_DIGEST_FULL".into())}
 let source=key.strip_prefix("production-stall:").and_then(|tail|member_zone_routes(core).into_iter().filter(|(thread,route)|tail.starts_with(&format!("{thread}:"))&&route.manager_id==target).max_by_key(|(thread,_)|thread.len()).map(|(thread,_)|thread));
 if key.starts_with("production-stall:")&&source.is_none(){return Err("CURRENT_MEMBER_MANAGER_UNAVAILABLE".into())}
 items.insert(request.clone(),json!({"at":at,"text":text,"sourceRequest":request,"sourceThread":source,"escalation":!key.starts_with("production-stall:")}));
 core.store.production_monitor_record(&pending_key,&pending)?;
 core.store.production_monitor_claim(&request,&json!({"id":request,"key":key,"target":target,"at":at,"state":"CLAUDE_DIGEST_PENDING"}))?;
 Ok(request)
}
pub(super) fn flush(core:&RouterCore,c:&Config,at:i64)->Result<(),String>{
 flush_with(core,c,at,&|target,generation|crate::assistant_claude::validate(core,target,generation,"QUEUE",true,None,&Default::default()),&|command|crate::claude_chat::command(core,command))
}
fn flush_with(core:&RouterCore,c:&Config,at:i64,ready:&impl Fn(&str,i64)->Result<(),String>,send:&impl Fn(crate::watch_chat::ChatCommand)->Result<Value,String>)->Result<(),String>{
 let _lock=SERIAL.lock().map_err(|_|"CLAUDE_DIGEST_BUSY")?;
 let zones=core.store.management_zones()?;
 for target in zones["zones"].as_array().into_iter().flatten().filter_map(|z|z["managerId"].as_str()).filter(|t|t.starts_with("claude_code:")){
  let pending_key=format!("claude-monitor-pending:{target}");let Some(pending)=core.store.production_monitor_event(&pending_key)?else{continue};
  let routes=member_zone_routes(core);
  let rows:Vec<_>=pending["items"].as_object().into_iter().flat_map(|m|m.values()).filter(|v|v["at"].as_i64().is_some_and(|t|t<=at&&at-t<=120_000)).filter(|v|{
   if let Some(source)=v["sourceThread"].as_str(){routes.get(source).is_some_and(|r|r.manager_id==target)}else{resolve_escalation_target(core,c).0==target}
  }).collect();if rows.is_empty(){continue}
  let last_key=format!("claude-monitor-last:{target}");
  if core.store.production_monitor_event(&last_key)?.and_then(|v|v["at"].as_i64()).is_some_and(|last|at-last<3_600_000){continue}
  if !config_matches(&core.store.production_monitor_read()?.1,c){return Err("PRODUCTION_MONITOR_CONFIG_CHANGED".into())}
  let watch=core.store.codex_chat_context(target)?;
  if !watch.enabled||core.store.watch_failure_breaker_tripped(target)?{continue}
  if let Err(error)=ready(target,watch.generation){core.store.production_monitor_record(&format!("claude-monitor-offline:{target}"),&json!({"at":at,"errorCode":error,"state":"NOT_ADMITTED"}))?;continue}
  let request=id(&format!("claude-monitor-hour:{target}:{}",at/3_600_000));
  let text=format!("Starling 停摆异常合并提醒（仅状态，请核对当前链路）：\n{}",rows.iter().filter_map(|v|v["text"].as_str()).collect::<Vec<_>>().join("\n\n"));
  let event=json!({"id":request,"kind":"CLAUDE_STALL_DIGEST","target":target,"at":at,"state":"CLAIMED_NO_REPLAY","text":text});
  if !core.store.production_monitor_claim(&request,&event)?{continue}
  core.store.production_monitor_record(&last_key,&json!({"at":at,"requestId":request}))?;
  for row in &rows{if let Some(source)=row["sourceRequest"].as_str(){if let Some(mut original)=core.store.production_monitor_event(source)?{original["state"]=json!("DIGEST_CLAIMED_NO_REPLAY");original["batchId"]=json!(request);core.store.production_monitor_record(source,&original)?;}}}
  // The independent reply journal, never this queue call alone, proves delivery.
  let result=send(crate::watch_chat::ChatCommand::Send{thread_id:target.into(),id:request.clone(),generation:watch.generation,source_sequence:None,expected_turn_id:watch.snapshot.turn_id,mode:"QUEUE".into(),queue_requested:true,text,options:Default::default()});
  let receipt=core.store.watch_reply(&request)?;let mut event=event;
  event["state"]=json!(receipt.as_ref().map(|r|r.status.as_str()).unwrap_or("UNCONFIRMED"));event["errorCode"]=json!(result.err());
  core.store.production_monitor_record(&request,&event)?;
  core.store.production_monitor_record(&pending_key,&json!({"target":target,"items":{}}))?;
 }
 Ok(())
}
#[cfg(test)]mod tests{
 use super::*;use std::sync::{Arc,Mutex};
 #[test]fn resume_1222_abnormal_claude_summaries_merge_and_offer_at_most_once_per_rolling_hour(){
  let dir=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(dir.path().join("router.db")).unwrap());
  let target=format!("claude_code:{}",uuid::Uuid::new_v4());
  store.change_management_zone_with_desktop(&serde_json::from_value(json!({"action":"CREATE","requestId":uuid::Uuid::new_v4(),"name":"digest fixture","managerId":target})).unwrap(),Some(&dir.path().to_string_lossy())).unwrap();
  let c=Config{enabled:true,root_thread_id:uuid::Uuid::new_v4().to_string(),escalation_thread_id:target.clone(),escalation_zone_id:None,members:vec![],launcher:String::new(),chain_root:String::new(),board_port:1,chain_port:2,members_file:None,zone_ids:None};store.production_monitor_configure(0,&serde_json::to_value(&c).unwrap()).unwrap();
  let core=RouterCore{store,session:Arc::new(Mutex::new(Default::default()))};let calls=std::cell::RefCell::new(Vec::new());
  let send=|cmd:crate::watch_chat::ChatCommand|{if let crate::watch_chat::ChatCommand::Send{text,..}=cmd{calls.borrow_mut().push(text);}Ok(json!({"status":"QUEUED"}))};
  stage(&core,"escalation:a",&target,"A stopped".into(),1000).unwrap();stage(&core,"escalation:b",&target,"B stopped".into(),1000).unwrap();
  flush_with(&core,&c,1000,&|_,_|Err("CLAUDE_SESSION_UNAVAILABLE".into()),&send).unwrap();assert!(calls.borrow().is_empty());
  crate::production_monitor::notify(&core,&c,"escalation:a",&target,"A stopped".into(),180001).unwrap();crate::production_monitor::notify(&core,&c,"escalation:b",&target,"B stopped".into(),180001).unwrap();
  flush_with(&core,&c,180002,&|_,_|Ok(()),&send).unwrap();assert_eq!(calls.borrow().len(),1);assert!(calls.borrow()[0].contains("A stopped")&&calls.borrow()[0].contains("B stopped"));
  stage(&core,"escalation:c",&target,"C stopped".into(),3_600_000).unwrap();flush_with(&core,&c,3_600_000,&|_,_|Ok(()),&send).unwrap();assert_eq!(calls.borrow().len(),1);
  crate::production_monitor::notify(&core,&c,"escalation:c",&target,"C stopped".into(),3_780_002).unwrap();flush_with(&core,&c,3_780_003,&|_,_|Ok(()),&send).unwrap();assert_eq!(calls.borrow().len(),2);
 }
}
