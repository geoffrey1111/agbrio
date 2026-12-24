//! Fixed progress metadata to the checkpoint's exact appointed PM, always QUEUE.
use super::*;
use router_core::progress_nodes::{self,Attempt,DueNode};

fn queue(core:&RouterCore,c:&Config,node:&DueNode,request:&str,text:&str)->Attempt{
 let preflight=(||{
  if !super::config_matches(&core.store.production_monitor_read()?.1,c){return Err("PRODUCTION_MONITOR_CONFIG_CHANGED".into())}
  let zones=core.store.management_zones()?;
  if !zones["zones"].as_array().is_some_and(|zs|zs.iter().any(|z|z["managerId"]==node.pm)){return Err("NODE_PM_NOT_APPOINTED_OR_MISSING".into())}
  if core.store.archived_codex_watches()?.iter().any(|w|w["threadId"]==node.pm){return Err("NODE_PM_ARCHIVED".into())}
  let watch=core.store.codex_chat_context(&node.pm)?;
  if !watch.enabled{return Err("NODE_PM_PAUSED".into())}
  if core.store.watch_failure_breaker_tripped(&node.pm)?{return Err("TARGET_FAILURE_BREAKER_TRIPPED".into())}
  Ok(watch)
 })();
 let watch=match preflight{Ok(w)=>w,Err(e)=>return Attempt::Undelivered(e)};
 let command=crate::watch_chat::ChatCommand::Send{thread_id:node.pm.clone(),id:request.into(),generation:watch.generation,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),queue_requested:true,text:text.into(),options:Default::default()};
 let result=if node.pm.starts_with("claude_code:"){crate::claude_chat::command(core,command)}else{crate::watch_chat::command(core,command)};
 // Use the original durable receipt after any command error; never manufacture a retry.
 let receipt=core.store.watch_reply(request);
 match receipt{
  Ok(Some(r)) if r.thread_id==node.pm=>match r.status.as_str(){
   "SENT"=>Attempt::Sent,
   "QUEUED"|"SENDING"=>Attempt::Queued,
   "CANCELLED"=>Attempt::Cancelled,
   "FAILED"=>Attempt::Undelivered(r.error_code.unwrap_or_else(||"NODE_QUEUE_FAILED".into())),
   _=>Attempt::Unknown(r.error_code.unwrap_or_else(||format!("NODE_RECEIPT_{}",r.status))),
  },
  _=>Attempt::Unknown(result.err().unwrap_or_else(||"NODE_QUEUE_RECEIPT_UNCONFIRMED".into())),
 }
}
pub(super) fn check(core:&RouterCore,c:&Config,at:i64)->Result<(),String>{
 let cli=std::path::Path::new(&c.chain_root).join("chain.mjs");
 let value=crate::chain_autosync::invoke_adapter(json!({"config":{"cli":cli},"queryNodesDue":true}).to_string())?;
 if value["outcome"]=="PM_REQUIRED"{return Err(format!("NODE_DUE_READ_FAILED: {}",value["reason"].as_str().unwrap_or("CHAIN_READ_UNAVAILABLE").chars().take(300).collect::<String>()))}
 let (nodes,skipped)=progress_nodes::parse_due_partitioned(value,at)?;
 if !skipped.is_empty(){
  let fp=format!("{:x}",sha2::Sha256::digest(serde_json::to_vec(&skipped).unwrap_or_default()));
  let prev=core.store.production_monitor_event("node-due-skipped")?.and_then(|v|v["fingerprint"].as_str().map(str::to_owned));
  if prev.as_deref()!=Some(fp.as_str()){
   let _=core.store.production_monitor_record("node-due-skipped",&json!({"at":at,"fingerprint":fp,"count":skipped.len(),"skipped":skipped}));
  }
 }
 progress_nodes::remind(&core.store,&nodes,at,&|node,id,text|queue(core,c,node,id,text),&|key,text|{let escalation_target=super::resolve_escalation_target(core,c).0;super::notify(core,c,key,&escalation_target,text,at)})
}

#[cfg(test)]mod tests{
 use super::*;use std::sync::{Arc,Mutex};
 #[test]fn missing_or_unappointed_pm_is_undelivered_without_native_writes(){
  let d=tempfile::tempdir().unwrap();let store=Arc::new(router_core::store::RouterStore::open_at(d.path().join("router.db")).unwrap());
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let c=Config{enabled:true,root_thread_id:uuid::Uuid::new_v4().to_string(),escalation_thread_id:format!("claude_code:{}",uuid::Uuid::new_v4()),escalation_zone_id:None,members:vec![],launcher:"D:/fixture/启动看板.ps1".into(),chain_root:"D:/fixture".into(),board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
  store.production_monitor_configure(0,&serde_json::to_value(&c).unwrap()).unwrap();
  let node=DueNode{id:"t-fixture".into(),name:"fixture".into(),seq:1,at:"2026-12-15 12:00".into(),expect:"proof".into(),pm:uuid::Uuid::new_v4().to_string(),executor:Some(uuid::Uuid::new_v4().to_string()),state:"doing".into(),budget:None};
  assert!(matches!(queue(&core,&c,&node,&node.request_id(),&node.text()),Attempt::Undelivered(_)));
  assert!(store.watch_reply(&node.request_id()).unwrap().is_none());
 }
}
