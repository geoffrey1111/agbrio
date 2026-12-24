//! Durable, once-only progress reminders. Transport stays in the Host adapter.
use crate::store::RouterStore;
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};

pub const PM_SWEEP_REMINDER:&str="回完本件后按 console-execution-pm 每轮收尾五件对全区做完。";

#[derive(Clone,Debug,Deserialize,Serialize)]
pub struct DueNode {
 pub id:String,pub name:String,pub seq:u32,pub at:String,pub expect:String,pub pm:String,
 #[serde(default)]pub executor:Option<String>,pub state:String,
 #[serde(default)]pub budget:Option<String>,
}
fn valid_thread(s:&str)->bool {
 if crate::acp::split(s).is_some_and(|(agent,_)|agent.id!="ANTIGRAVITY"){return true}
 let raw=s.strip_prefix("codex:").or_else(||s.strip_prefix("claude_code:")).or_else(||s.strip_prefix("antigravity:")).unwrap_or(s);
 uuid::Uuid::parse_str(raw).is_ok()
}
impl DueNode {
 pub fn due_at(&self)->Result<i64,String>{
  if self.at.len()!=16{return Err("NODE_AT_INVALID".into())}
  chrono::NaiveDateTime::parse_from_str(&self.at,"%Y-%m-%d %H:%M")
   .map(|d|d.and_utc().timestamp_millis()-8*3_600_000).map_err(|_|"NODE_AT_INVALID".into())
 }
 pub fn request_id(&self)->String{
  let bytes=Sha256::digest(serde_json::to_vec(&("NODE_REMINDER",&self.id,self.seq,&self.at)).unwrap());
  let mut raw=[0;16];raw.copy_from_slice(&bytes[..16]);raw[6]=(raw[6]&15)|64;raw[8]=(raw[8]&63)|128;uuid::Uuid::from_bytes(raw).to_string()
 }
 pub fn text(&self)->String{
  let expectation=self.expect.split_whitespace().collect::<Vec<_>>().join(" ");
  format!("【节点到点】{} 第{}个节点（{}）：预期“{}”。请看执行线 {} 最近的提交和回复对照；跟上记 node hit，落后或跑偏记 node miss 并当轮处理。{}",self.id,self.seq,self.at,expectation,self.executor.as_deref().unwrap_or("（当前无 doing，请核对挂名）"),PM_SWEEP_REMINDER)
 }
}
fn valid_node_fields(n:&DueNode)->Result<(),&'static str>{
 if n.id.is_empty()||n.id.len()>160||!n.id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')||n.seq==0||
  n.name.trim().is_empty()||n.name.len()>2048||n.expect.trim().is_empty()||n.expect.len()>8192||n.expect.contains('\0')||
  !valid_thread(&n.pm)||n.executor.as_deref().is_some_and(|s|!valid_thread(s))||
  !matches!(n.state.as_str(),"todo"|"sent"|"doing"|"queued"|"review"|"hold"|"done"|"closed")||
  n.budget.as_ref().is_some_and(|s|chrono::NaiveDate::parse_from_str(s,"%Y-%m-%d").is_err()){
  return Err("NODE_DUE_FIELDS_INVALID")
 }
 Ok(())
}
pub fn parse_due(value:Value,at:i64)->Result<Vec<DueNode>,String>{
 let nodes:Vec<DueNode>=serde_json::from_value(value).map_err(|_|"NODE_DUE_RESPONSE_INVALID")?;
 if nodes.len()>256{return Err("NODE_DUE_LIMIT".into())}
 let mut due=Vec::new();
 for n in nodes{
  valid_node_fields(&n).map_err(str::to_owned)?;
  if n.due_at()?<=at{due.push(n)}
 }
 Ok(due)
}
/// Tolerant per-item partition used by live production_monitor: skips terminal
/// (`done`/`closed`) items and isolates legacy malformed rows (such as 8-char
/// short PM prefixes) instead of dropping the entire batch on one bad row.
pub fn parse_due_partitioned(value:Value,at:i64)->Result<(Vec<DueNode>,Vec<Value>),String>{
 let rows=value.as_array().ok_or("NODE_DUE_RESPONSE_INVALID")?;
 if rows.len()>256{return Err("NODE_DUE_LIMIT".into())}
 let mut due=Vec::new();
 let mut skipped=Vec::new();
 for raw in rows{
  if matches!(raw["state"].as_str(),Some("done"|"closed")){continue}
  let n:DueNode=match serde_json::from_value(raw.clone()){
   Ok(v)=>v,
   Err(_)=>{skipped.push(json!({"id":raw["id"],"seq":raw["seq"],"pm":raw["pm"],"reason":"NODE_DUE_ROW_INVALID"}));continue}
  };
  if let Err(reason)=valid_node_fields(&n){
   skipped.push(json!({"id":n.id,"seq":n.seq,"pm":n.pm,"state":n.state,"reason":reason}));
   continue
  }
  match n.due_at(){
   Ok(due_at) if due_at<=at=>due.push(n),
   Ok(_)=>{},
   Err(reason)=>skipped.push(json!({"id":n.id,"seq":n.seq,"pm":n.pm,"at":n.at,"reason":reason})),
  }
 }
 Ok((due,skipped))
}
#[derive(Clone,Debug)]
pub enum Attempt {Queued,Sent,Cancelled,Undelivered(String),Unknown(String)}
fn receipt_attempt(store:&RouterStore,id:&str)->Result<Option<Attempt>,String>{
 Ok(store.watch_reply(id)?.map(|r|match r.status.as_str(){
  "SENT"=>Attempt::Sent,
  "QUEUED"|"SENDING"=>Attempt::Queued,
  "CANCELLED"=>Attempt::Cancelled,
  "FAILED"=>Attempt::Undelivered(r.error_code.unwrap_or_else(||"NODE_QUEUE_FAILED".into())),
  _=>Attempt::Unknown(r.error_code.unwrap_or_else(||format!("NODE_RECEIPT_{}",r.status))),
 }))
}
pub fn remind(
 store:&RouterStore,nodes:&[DueNode],at:i64,
 queue:&impl Fn(&DueNode,&str,&str)->Attempt,
 escalate:&impl Fn(&str,String)->Result<String,String>,
)->Result<(),String>{
 for node in nodes{
  if node.due_at()?>at{continue}
  let id=node.request_id();
  let initial=json!({"id":id,"kind":"NODE_REMINDER","itemId":node.id,"seq":node.seq,"nodeAt":node.at,"target":node.pm,"text":node.text(),"at":at,"state":"CLAIMED_NO_REPLAY","automaticRetry":false});
  let fresh=store.production_monitor_claim(&id,&initial)?;
  let mut event=store.production_monitor_event(&id)?.unwrap_or(initial);
  // Existing claims are reconciled, never physically offered again, even after a crash.
  let outcome=if fresh{queue(node,&id,event["text"].as_str().unwrap_or_default())}else{
   match receipt_attempt(store,&id)?{
    Some(result)=>result,
    None=>if let Some(rearmed)=store.rearm_breaker_blocked_node(&id,&node.pm,at)?{
     // This is the original intent's first possible admission, not a resend.
     // The durable claim above fences concurrent workers and crash uncertainty.
     event=rearmed;queue(node,&id,event["text"].as_str().unwrap_or_default())
    }else{match event["state"].as_str(){
     Some("SENT")=>Attempt::Sent,
     Some("CANCELLED")=>Attempt::Cancelled,
     Some("QUEUED")=>Attempt::Unknown("NODE_QUEUE_RECEIPT_MISSING_NO_REPLAY".into()),
     Some("UNDELIVERED")=>Attempt::Undelivered(event["errorCode"].as_str().unwrap_or("NODE_UNDELIVERED").into()),
     _=>Attempt::Unknown(event["errorCode"].as_str().unwrap_or("NODE_PREVIOUS_ATTEMPT_UNCONFIRMED_NO_REPLAY").into()),
    }}
   }
  };
  let (state,error)=match outcome{Attempt::Sent=>("SENT",None),Attempt::Queued=>("QUEUED",None),Attempt::Cancelled=>("CANCELLED",None),Attempt::Undelivered(e)=>("UNDELIVERED",Some(e)),Attempt::Unknown(e)=>("UNKNOWN",Some(e))};
  event["state"]=json!(state);event["errorCode"]=json!(error);event["checkedAt"]=json!(at);
  store.production_monitor_record(&id,&event)?;
  if matches!(state,"UNDELIVERED"|"UNKNOWN"){
   let marker=format!("node-escalation-claim:{id}");
   if store.production_monitor_claim(&marker,&json!({"at":at,"kind":"NODE_ESCALATION","nodeRequestId":id,"state":"CLAIMED_NO_REPLAY"}))?{
    let text=format!("Starling 节点提醒{}：{} 第{}个节点（{}），PM {}，原因 {}。未重发原节点提醒，请总管理核对目标和回执。",if state=="UNKNOWN"{"送达待确认"}else{"未送达"},node.id,node.seq,node.at,event["target"].as_str().unwrap_or(&node.pm),error.as_deref().unwrap_or("UNAVAILABLE"));
    let result=escalate(&format!("node-undelivered:{id}"),text);
    store.production_monitor_record(&marker,&json!({"at":at,"kind":"NODE_ESCALATION","nodeRequestId":id,"state":"ATTEMPTED_NO_REPLAY","result":match result{Ok(id)=>json!({"requestId":id}),Err(e)=>json!({"errorCode":e})}}))?;
   }
  }
 }
 Ok(())
}

#[cfg(test)]mod tests{
 use super::*;use std::cell::{Cell,RefCell};
 fn node()->DueNode{DueNode{id:"t-fixture".into(),name:"fixture".into(),seq:1,at:"2026-12-15 12:00".into(),expect:"可验证进度".into(),pm:uuid::Uuid::new_v4().to_string(),executor:Some(uuid::Uuid::new_v4().to_string()),state:"doing".into(),budget:Some("2026-12-16".into())}}
 #[test]fn contract_time_and_identity(){
  let n=node();let at=n.due_at().unwrap();assert!(parse_due(json!([n]),at-1).unwrap().is_empty());
  assert_eq!(parse_due(json!([n]),at).unwrap().len(),1);assert!(n.text().starts_with("【节点到点】"));
  let mut changed=n.clone();changed.at="2026-12-15 12:01".into();assert_ne!(n.request_id(),changed.request_id());
  changed=n.clone();changed.pm=uuid::Uuid::new_v4().to_string();assert_eq!(n.request_id(),changed.request_id(),"identity is item/seq/at, not recipient");
  assert!(parse_due(json!({"nodes":[]}),at).is_err());changed.pm="arbitrary title".into();assert!(parse_due(json!([changed]),at).is_err());
 }
 #[test]fn queued_once_survives_restart_and_only_targets_pm(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");let store=RouterStore::open_at(&path).unwrap();let n=node();let at=n.due_at().unwrap();let calls=RefCell::new(Vec::new());
  let send=|v:&DueNode,id:&str,text:&str|{calls.borrow_mut().push((v.pm.clone(),id.to_owned(),text.to_owned()));Attempt::Queued};
  let escalation=|_:&str,_:String|panic!("no escalation");
  remind(&store,&[n.clone()],at,&send,&escalation).unwrap();
  // Supply the authoritative queue receipt on subsequent checks.
  let snap=crate::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
  store.enable_codex_watch(&n.pm,"PM",d.path().to_str().unwrap(),&snap).unwrap();
  store.prepare_watch_reply(&crate::store::watch_reply::WatchReply{id:n.request_id(),thread_id:n.pm.clone(),cwd:d.path().to_string_lossy().into(),generation:1,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),text:n.text(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0}).unwrap();
  remind(&store,&[n.clone()],at+60000,&send,&escalation).unwrap();drop(store);
  let store=RouterStore::open_at(&path).unwrap();remind(&store,&[n.clone()],at+120000,&send,&escalation).unwrap();
  assert_eq!(calls.borrow().len(),1);assert_eq!(calls.borrow()[0].0,n.pm);assert_ne!(calls.borrow()[0].0,n.executor.unwrap());
  remind(&store,&[],at+180000,&send,&escalation).unwrap();assert_eq!(calls.borrow().len(),1);
 }
 #[test]fn unavailable_unknown_and_crash_claim_escalate_once_never_resend(){
  for outcome in [Attempt::Undelivered("TARGET_ARCHIVED".into()),Attempt::Unknown("ACK_UNKNOWN".into())]{
   let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");let n=node();let sends=Cell::new(0);let escalations=Cell::new(0);
   let send=|_:&DueNode,_:&str,_:&str|{sends.set(sends.get()+1);outcome.clone()};let escalate=|_:&str,_:String|{escalations.set(escalations.get()+1);Ok("fixture-escalation".into())};
   let store=RouterStore::open_at(&path).unwrap();remind(&store,&[n.clone()],n.due_at().unwrap(),&send,&escalate).unwrap();drop(store);
   let store=RouterStore::open_at(&path).unwrap();remind(&store,&[n.clone()],n.due_at().unwrap(),&send,&escalate).unwrap();assert_eq!(sends.get(),1);assert_eq!(escalations.get(),1);
  }
 }
 #[test]fn crash_before_receipt_never_reoffers(){
  let d=tempfile::tempdir().unwrap();let store=RouterStore::open_at(d.path().join("router.db")).unwrap();let n=node();
  store.production_monitor_claim(&n.request_id(),&json!({"state":"CLAIMED_NO_REPLAY"})).unwrap();
  let escalations=Cell::new(0);remind(&store,&[n.clone()],n.due_at().unwrap(),&|_,_,_|panic!("must not resend"),&|_,_|{escalations.set(escalations.get()+1);Ok("escalation".into())}).unwrap();
  assert_eq!(store.production_monitor_event(&n.request_id()).unwrap().unwrap()["state"],"UNKNOWN");assert_eq!(escalations.get(),1);
 }
 #[test]fn a_breaker_preflight_refusal_can_recover_under_the_same_id_before_any_delivery(){
  let d=tempfile::tempdir().unwrap();let store=RouterStore::open_at(d.path().join("router.db")).unwrap();let n=node();let at=n.due_at().unwrap();let id=n.request_id();
  store.production_monitor_claim(&id,&json!({"id":id,"kind":"NODE_REMINDER","target":n.pm,"text":n.text(),"at":at,"state":"UNDELIVERED","errorCode":"TARGET_FAILURE_BREAKER_TRIPPED"})).unwrap();
  let calls=Cell::new(0);
  let send=|_:&DueNode,actual:&str,text:&str|{
   calls.set(calls.get()+1);assert_eq!(actual,id);assert_eq!(text,n.text());
   store.enable_codex_watch(&n.pm,"fixture",d.path().to_str().unwrap(),&crate::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
   store.prepare_watch_reply(&crate::store::watch_reply::WatchReply{id:id.clone(),thread_id:n.pm.clone(),cwd:d.path().to_string_lossy().into(),generation:1,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),text:text.into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,created_at:0,updated_at:0,error_code:None}).unwrap();
   Attempt::Queued
  };
  remind(&store,&[n.clone()],at+60000,&send,&|_,_|panic!("recovered reminder must not escalate")).unwrap();
  remind(&store,&[n.clone()],at+120000,&send,&|_,_|panic!("queued reminder must not escalate")).unwrap();
  assert_eq!(calls.get(),1,"only a never-admitted preflight refusal may reach queue once");
 }
 #[test]fn partitioned_parse_isolates_short_pm_and_skips_terminal_nodes_while_delivering_valid_ones(){
  let valid=node();
  let at=valid.due_at().unwrap();
  let mut short_pm=node();short_pm.id="t-legacy-short".into();short_pm.pm="01a26b25".into();short_pm.state="sent".into();
  let mut done_short=node();done_short.id="t-done-short".into();done_short.pm="01a26b25".into();done_short.state="done".into();
  let (due,skipped)=parse_due_partitioned(json!([done_short,short_pm,valid]),at).unwrap();
  assert_eq!(due.len(),1);
  assert_eq!(due[0].id,"t-fixture");
  assert!(due[0].text().ends_with(PM_SWEEP_REMINDER));
  assert_eq!(skipped.len(),1);
  assert_eq!(skipped[0]["id"],"t-legacy-short");
  assert_eq!(skipped[0]["reason"],"NODE_DUE_FIELDS_INVALID");
 }
 #[test]#[ignore]fn chain_cli_acceptance_fixture(){
  use crate::store::{codex_watch::WatchSnapshot,watch_reply::WatchReply};
  let input:Value=serde_json::from_slice(&std::fs::read(std::env::var("AGBRIO_NODE_ACCEPTANCE_INPUT").expect("isolated input path")).unwrap()).unwrap();
  let db=input["dbPath"].as_str().unwrap();assert!(db.replace('\\',"/").starts_with("D:/desktop/临时处理/c-agbrio-node-reminder_"));
  let pm=input["pm"].as_str().unwrap();let executor=input["executor"].as_str().unwrap();assert_ne!(pm,executor);
  let store=RouterStore::open_at(db).unwrap();let cwd=std::path::Path::new(db).parent().unwrap().to_string_lossy();
  for thread in [pm,executor]{if store.registered_codex_watch(thread).is_err(){store.enable_codex_watch(thread,"isolated fixture",&cwd,&WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();}}
  if store.management_zones().unwrap()["zones"].as_array().unwrap().is_empty(){
   store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"isolated node PM","managerId":pm})).unwrap()).unwrap();
  }
  let at=input["at"].as_i64().unwrap();let nodes=parse_due(input["nodes"].clone(),at).unwrap();
  let queue=|n:&DueNode,id:&str,text:&str|{
   assert_eq!(n.pm,pm);assert!(text.starts_with("【节点到点】"));
   let r=store.prepare_watch_reply(&WatchReply{id:id.into(),thread_id:pm.into(),cwd:cwd.to_string(),generation:1,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),text:text.into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0}).unwrap();assert_eq!(r.status,"QUEUED");Attempt::Queued
  };
  remind(&store,&nodes,at,&queue,&|_,_|panic!("healthy fixture must not escalate")).unwrap();
  // Isolated native receiver consumes the same durable QUEUE, without model calls.
  for r in store.queued_watch_replies().unwrap(){assert_eq!(r.thread_id,pm);store.claim_watch_reply(&r.id).unwrap();store.finish_watch_reply(&r.id,"SENT",Some("isolated-pm-received"),None).unwrap();}
  let messages=store.watch_replies(pm).unwrap();assert_eq!(messages.len(),input["expectedPmCount"].as_u64().unwrap() as usize);assert!(messages.iter().all(|r|r.status=="SENT"&&r.mode=="QUEUE"));
  assert!(store.watch_replies(executor).unwrap().is_empty());
  println!("NODE_ACCEPTANCE {}",json!({"pmMessages":messages.len(),"executorMessages":0,"dueNodes":nodes.len(),"ids":messages.iter().map(|r|&r.id).collect::<Vec<_>>()}));
 }
}
