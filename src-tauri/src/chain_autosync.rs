//! Drain native state-transition outbox using the original, locked chain CLI.
use crate::host_application::RouterCore;
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::{io::{Read,Write},sync::atomic::{AtomicBool,AtomicI64,Ordering},time::{Duration,Instant}};
static RUNNING:AtomicBool=AtomicBool::new(false);
pub(crate) fn active()->bool{RUNNING.load(Ordering::Acquire)}

fn default_idle_claimable_minutes()->u64{5}
#[derive(Clone,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Config{
 pub enabled:bool,
 pub cli:String,
 #[serde(default)]pub members:Option<Vec<String>>,
 #[serde(default)]pub notify_idle_claimable:bool,
 #[serde(default="default_idle_claimable_minutes")]pub idle_claimable_minutes:u64,
}
impl Default for Config{fn default()->Self{Self{enabled:false,cli:"D:/desktop/游戏开发诊断/开发诊断/生产链路/chain.mjs".into(),members:None,notify_idle_claimable:false,idle_claimable_minutes:default_idle_claimable_minutes()}}}
fn config(core:&RouterCore)->Result<Config,String>{let(_,v)=core.store.chain_autosync_config()?;if v.is_null(){Ok(Config::default())}else{serde_json::from_value(v).map_err(|_|"CHAIN_CONFIG_INVALID".into())}}
pub(crate) fn status(core:&RouterCore)->Result<Value,String>{let(revision,_)=core.store.chain_autosync_config()?;Ok(json!({"revision":revision,"config":config(core)?,"events":core.store.chain_autosync_history()?,"providerPolling":false,"replayUncertainWrites":false}))}
fn strip_provider_prefix(id:&str)->String{
 let lower=id.trim().to_ascii_lowercase();
 lower.strip_prefix("antigravity:").or_else(||lower.strip_prefix("codex:")).unwrap_or(&lower).to_owned()
}
fn valid_member_id(id:&str)->bool{
 let stripped=strip_provider_prefix(id);
 uuid::Uuid::parse_str(&stripped).is_ok()
}
pub(crate) fn configure(core:&RouterCore,v:Value)->Result<Value,String>{
 let _admission=core.session.try_lock().map_err(|_|"CHAIN_CONFIG_WRITER_BUSY")?;if active(){return Err("CHAIN_CONFIG_WRITER_BUSY".into())}
 let expected=v["expectedRevision"].as_i64().ok_or("CHAIN_CONFIG_REVISION_REQUIRED")?;
 let c:Config=serde_json::from_value(v["config"].clone()).map_err(|_|"CHAIN_CONFIG_INVALID")?;
 if !std::path::Path::new(&c.cli).is_absolute()||std::path::Path::new(&c.cli).file_name().and_then(|s|s.to_str())!=Some("chain.mjs")||!(1..=1440).contains(&c.idle_claimable_minutes)||c.members.as_ref().is_some_and(|ids|ids.len()>128||ids.iter().any(|id|!valid_member_id(id))){return Err("CHAIN_CONFIG_INVALID".into())}
 core.store.chain_autosync_configure(expected,&serde_json::to_value(c).map_err(|_|"CHAIN_CONFIG_INVALID")?)?;status(core)
}
pub(crate) fn invoke_adapter(input:String)->Result<Value,String>{
 let exe=std::env::current_exe().map_err(|_|"CHAIN_RUNTIME_UNAVAILABLE")?;
 let root=exe.parent().ok_or("CHAIN_RUNTIME_UNAVAILABLE")?;
 let node=root.join("browser-executor-node.exe");let script=root.join("app-control/chain-autosync.mjs");
 let mut command=std::process::Command::new(node);command.arg(script).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
 #[cfg(windows)]{use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
 let mut child=command.spawn().map_err(|_|"CHAIN_ADAPTER_START_FAILED")?;
 if let Some(mut stdin)=child.stdin.take(){stdin.write_all(input.as_bytes()).map_err(|_|"CHAIN_INPUT_FAILED")?;}
 let stdout=child.stdout.take().ok_or("CHAIN_OUTPUT_UNAVAILABLE")?;
 let reader=std::thread::spawn(move||{let mut bytes=Vec::new();stdout.take(65537).read_to_end(&mut bytes).map(|_|bytes)});
 let until=Instant::now()+Duration::from_secs(45);
 loop{match child.try_wait(){Ok(Some(exit))=>{if !exit.success(){return Err("CHAIN_ADAPTER_FAILED_NO_REPLAY".into())}break},Ok(None) if Instant::now()<until=>std::thread::sleep(Duration::from_millis(50)),_=>{let _=child.kill();let _=child.wait();return Err("CHAIN_ADAPTER_UNCONFIRMED_NO_REPLAY".into())}}}
 let bytes=reader.join().map_err(|_|"CHAIN_OUTPUT_UNAVAILABLE")?.map_err(|_|"CHAIN_OUTPUT_UNAVAILABLE")?;
 if bytes.len()>65536{return Err("CHAIN_OUTPUT_LIMIT".into())}serde_json::from_slice(&bytes).map_err(|_|"CHAIN_OUTPUT_INVALID".into())
}
fn run(c:&Config,event:&Value)->Result<Value,String>{
 invoke_adapter(json!({"config":{"cli":c.cli},"event":event}).to_string())
}
fn query_claimable(c:&Config,thread_id:&str)->Result<Vec<String>,String>{
 let v=invoke_adapter(json!({"config":{"cli":c.cli},"queryClaimable":{"threadId":thread_id}}).to_string())?;
 if v.get("outcome").is_some() {return Err("CHAIN_CLAIMABLE_QUERY_FAILED".into())}
 let ids=v["claimableIds"].as_array().ok_or("CHAIN_CLAIMABLE_OUTPUT_INVALID")?;
 ids.iter().map(|x|x.as_str().map(str::to_owned).ok_or_else(||"CHAIN_CLAIMABLE_OUTPUT_INVALID".into())).collect()
}
pub(crate) fn member_claimable(core:&RouterCore,thread:&str)->Result<bool,String>{Ok(!query_claimable(&config(core)?,thread)?.is_empty())}
pub(crate) fn record_stall_log(core:&RouterCore,thread_id:&str,text:&str)->Result<Value,String>{
 let c=config(core).unwrap_or_default();
 if c.cli.is_empty() || !std::path::Path::new(&c.cli).exists() {
  return Ok(json!({"outcome":"SKIPPED","reason":"CHAIN_CLI_MISSING"}));
 }
 invoke_adapter(json!({"config":{"cli":c.cli},"stallLog":{"threadId":thread_id,"text":text}}).to_string())
}
fn stable_notice_id(key:&str)->String{
 use sha2::{Digest,Sha256};
 let bytes=Sha256::digest(key.as_bytes());let mut raw=[0u8;16];raw.copy_from_slice(&bytes[..16]);
 raw[6]=(raw[6]&15)|64;raw[8]=(raw[8]&63)|128;uuid::Uuid::from_bytes(raw).to_string()
}
fn send_idle_claimable_notice(core:&RouterCore,key:&str,manager_id:&str,text:String,at:i64)->Result<String,String>{
 let request=stable_notice_id(key);
 if core.store.production_monitor_event(&request)?.is_some(){return Ok(request)}
 if manager_id.starts_with("claude_code:"){
  let event=json!({"id":request,"key":key,"target":manager_id,"text":text,"at":at,"kind":"CHAIN_IDLE_CLAIMABLE","state":"RECORDED_STATUS_ONLY","delivery":{"status":"NOT_QUEUED","reason":"CLAUDE_ESCALATION_STATUS_ONLY"}});
  core.store.production_monitor_claim(&request,&event)?;
  return Ok(request)
 }
 if core.store.watch_failure_breaker_tripped(manager_id)==Ok(true){return Err("TARGET_FAILURE_BREAKER_TRIPPED".into())}
 let watch=core.store.codex_chat_context(manager_id)?;
 if !watch.enabled{return Err("CHAIN_IDLE_NOTICE_MANAGER_PAUSED".into())}
 let event=json!({"id":request,"key":key,"target":manager_id,"text":text,"at":at,"kind":"CHAIN_IDLE_CLAIMABLE","state":"CLAIMED_NO_REPLAY"});
 if !core.store.production_monitor_claim(&request,&event)?{return Ok(request)}
 let expected_turn_id=if manager_id.starts_with(crate::antigravity::PREFIX){None}else{watch.snapshot.turn_id};
 let command=crate::watch_chat::ChatCommand::Send{thread_id:manager_id.into(),id:request.clone(),generation:watch.generation,source_sequence:None,expected_turn_id,mode:"QUEUE".into(),queue_requested:true,text,options:Default::default()};
 let result=crate::watch_chat::command(core,command);
 let mut event=event;event["result"]=match result{Ok(v)=>v,Err(e)=>json!({"errorCode":e,"automaticRetry":false})};
 core.store.production_monitor_record(&request,&event)?;
 Ok(request)
}
fn check_idle_claimable(core:&RouterCore)->Result<(),String>{
 check_idle_claimable_with(core,crate::local_safety::now(),&query_claimable,&|key,manager,text,at|send_idle_claimable_notice(core,key,manager,text,at))
}
fn check_idle_claimable_with(
 core:&RouterCore,
 at:i64,
 query:&impl Fn(&Config,&str)->Result<Vec<String>,String>,
 send:&impl Fn(&str,&str,String,i64)->Result<String,String>,
)->Result<(),String>{
 let c=config(core)?;
 if !c.enabled||!c.notify_idle_claimable{return Ok(())}
 let min_idle_ms=(c.idle_claimable_minutes as i64).saturating_mul(60_000);
 let zones=core.store.management_zones()?;
 let all_zones=zones["zones"].as_array().map(Vec::as_slice).unwrap_or(&[]);
 let managers:Vec<String>=all_zones.iter().filter_map(|z|z["managerId"].as_str()).map(strip_provider_prefix).collect();
 for z in all_zones{
  let Some(zone_id)=z["id"].as_str()else{continue};
  let Some(manager_id)=z["managerId"].as_str().filter(|s|!s.is_empty())else{continue};
  if core.store.watch_failure_breaker_tripped(manager_id)==Ok(true){continue}
  for m in z["members"].as_array().into_iter().flatten(){
   let Some(thread)=m["threadId"].as_str().or_else(||m["conversation"]["threadId"].as_str())else{continue};
   let normalized=strip_provider_prefix(thread);
   if managers.iter().any(|mg|mg==&normalized)||!valid_member_id(thread){continue}
   if c.members.as_ref().is_some_and(|ids|!ids.iter().any(|id|strip_provider_prefix(id)==normalized)){continue}
   let Ok(w)=core.store.registered_codex_watch(thread)else{continue};
   if !w.enabled||w.error_code.is_some()||core.store.watch_failure_breaker_tripped(thread)==Ok(true){continue}
   if !matches!(w.snapshot.state.as_str(),"IDLE"|"RESULT_READY"){continue}
   let idle_at=if w.changed_at>0{w.changed_at}else{w.checked_at};
   if idle_at<=0||at-idle_at<min_idle_ms{continue}
   let Ok(mut ids)=query(&c,thread)else{continue};
   if ids.is_empty(){continue}
   ids.sort();ids.dedup();
   let turn_token=w.snapshot.turn_id.as_deref().unwrap_or("idle");
   let key=format!("chain-idle-claimable:{zone_id}:{thread}:{}:{turn_token}:{}",w.generation,ids.join(","));
   let text=format!("Starling 链路空闲可领件提醒（仅元数据）：执行线 {}（{}）已空闲约 {} 分钟，链路上有可领件（state=sent、无 wait、上游已完成）：{}。本提醒未直接给执行线开工，请区管理者核对后决定是否派发。{}",w.label,thread,(at-idle_at)/60_000,ids.join("、"),router_core::progress_nodes::PM_SWEEP_REMINDER);
   let _=send(&key,manager_id,text,at);
  }
 }
 Ok(())
}
fn pass(core:&RouterCore)->Result<(),String>{
 pass_with(core,&run)
}
fn pass_with(core:&RouterCore,runner:&impl Fn(&Config,&Value)->Result<Value,String>)->Result<(),String>{
 pass_with_notice(core,runner,&|c,key,target,text|crate::production_monitor::notify(core,c,key,target,text,crate::local_safety::now()))
}
fn pass_with_notice(core:&RouterCore,runner:&impl Fn(&Config,&Value)->Result<Value,String>,_send:&impl Fn(&crate::production_monitor::Config,&str,&str,String)->Result<String,String>)->Result<(),String>{
 let c=config(core)?;let zones=core.store.management_zones()?;
 let managers:Vec<String>=zones["zones"].as_array().into_iter().flatten().filter_map(|z|z["managerId"].as_str()).map(strip_provider_prefix).collect();
 let mut events:Vec<_>=core.store.chain_autosync_unconfirmed()?.into_iter().map(|(id,v)|(id,v,true)).collect();
 events.extend(core.store.chain_autosync_pending()?.into_iter().map(|(id,v)|(id,v,false)));
 for(sequence,mut event,uncertain)in events{
  let Some(thread)=event["threadId"].as_str()else{continue};
  let normalized=strip_provider_prefix(thread);
  let valid=core.store.registered_codex_watch(thread).ok().filter(|w|w.enabled&&w.generation==event["generation"].as_i64().unwrap_or(-1));
  let selected=c.enabled&&!managers.iter().any(|m|m==&normalized)&&c.members.as_ref().is_none_or(|ids|ids.iter().any(|id|strip_provider_prefix(id)==normalized));
  if !uncertain&&!core.store.chain_autosync_claim(sequence)?{continue}
  let result=if event["state"]=="INTERRUPTED"{json!({"outcome":"SKIPPED","reason":"INTERRUPTED_NO_ACTION","writes":[]})}else if uncertain{json!({"outcome":"PM_REQUIRED","reason":"PREVIOUS_ATTEMPT_UNCONFIRMED_NO_REPLAY","writes":[]})}else if !selected||valid.is_none(){json!({"outcome":"SKIPPED","reason":"POLICY_OR_GENERATION_CHANGED"})}else if valid.as_ref().is_some_and(|w|w.error_code.is_none()&&w.snapshot.turn_id.as_deref()==event["turnId"].as_str()&&event["state"]=="RUNNING"&&w.snapshot.state!="RUNNING"){
   json!({"outcome":"SKIPPED","reason":"START_ALREADY_FINISHED","writes":[]})
  }else if valid.as_ref().is_some_and(|w|w.error_code.is_some()||w.snapshot.turn_id.as_deref()!=event["turnId"].as_str()||w.snapshot.state!=event["state"].as_str().unwrap_or_default()||crate::local_safety::now()-w.checked_at>120_000){
   json!({"outcome":"PM_REQUIRED","reason":"SUPERSEDED_NATIVE_TRANSITION","writes":[]})
  }else{
   if let (Some(thread),Some(generation),Some(turn))=(event["threadId"].as_str(),event["generation"].as_i64(),event["turnId"].as_str()){
    if let Some(at)=core.store.chain_autosync_started_at(thread,generation,turn)?{event["startedAt"]=json!(at);}
   }
   runner(&c,&event).unwrap_or_else(|error|json!({"outcome":"PM_REQUIRED","reason":error,"writes":[]}))};
  if let Err(error)=core.store.chain_autosync_finish(sequence,&result){eprintln!("chain-autosync audit {sequence}: {error}");}

 }
 Ok(())
}
#[cfg(test)]mod tests{
 use super::*;use router_core::store::{RouterStore,codex_watch::WatchSnapshot};use std::sync::{Arc,Mutex};
 #[test]fn native_transition_worker_filters_and_never_replays_attempted_writes(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");
  let store=Arc::new(RouterStore::open_at(&path).unwrap());let thread=uuid::Uuid::new_v4().to_string();let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let snap=|state:&str,turn:&str|WatchSnapshot{state:state.into(),turn_id:Some(turn.into()),item_id:None,text:"【交付】 fixture".into()};
  store.enable_codex_watch(&thread,"fixture",d.path().to_str().unwrap(),&snap("IDLE","baseline")).unwrap();
  assert!(!config(&core).unwrap().enabled);
  store.chain_autosync_configure(0,&json!({"enabled":true,"cli":"D:/fixture/chain.mjs","members":null})).unwrap();
  store.record_codex_watch(&thread,1,&snap("RUNNING","one")).unwrap();
  let calls=std::cell::Cell::new(0);let runner=|_:&Config,e:&Value|{calls.set(calls.get()+1);assert_eq!(e["threadId"],thread);Ok(json!({"outcome":"APPLIED","writes":[{"itemId":"fixture","oldState":"sent","newState":"doing"}]}))};
  pass_with(&core,&runner).unwrap();pass_with(&core,&runner).unwrap();assert_eq!(calls.get(),1);
  store.record_codex_watch(&thread,1,&snap("RESULT_READY","one")).unwrap();let id=store.chain_autosync_pending().unwrap()[0].0;assert!(store.chain_autosync_claim(id).unwrap());
  let reopened=RouterCore{store:Arc::new(RouterStore::open_at(&path).unwrap()),session:Arc::new(Mutex::new(Default::default()))};pass_with(&reopened,&runner).unwrap();assert_eq!(calls.get(),1);assert!(reopened.store.chain_autosync_history().unwrap().iter().any(|v|v["result"]["reason"]=="PREVIOUS_ATTEMPT_UNCONFIRMED_NO_REPLAY"));
  store.record_codex_watch(&thread,1,&snap("RUNNING","two")).unwrap();store.record_codex_watch(&thread,1,&snap("RESULT_READY","two")).unwrap();pass_with(&core,&runner).unwrap();assert_eq!(calls.get(),2,"superseded start must not regress a completed turn to doing");
  configure(&core,json!({"expectedRevision":1,"config":{"enabled":true,"cli":"D:/fixture/chain.mjs","members":[]}})).unwrap();store.record_codex_watch(&thread,1,&snap("RUNNING","three")).unwrap();pass_with(&core,&runner).unwrap();assert_eq!(calls.get(),2,"roster opt-out must not write");
  configure(&core,json!({"expectedRevision":2,"config":{"enabled":false,"cli":"D:/fixture/chain.mjs","members":null}})).unwrap();store.record_codex_watch(&thread,1,&snap("RESULT_READY","three")).unwrap();pass_with(&core,&runner).unwrap();assert_eq!(calls.get(),2);
  assert!(configure(&core,json!({"expectedRevision":3,"config":{"enabled":true,"cli":"relative/chain.mjs","members":null}})).is_err());
  configure(&core,json!({"expectedRevision":3,"config":{"enabled":true,"cli":"D:/fixture/chain.mjs","members":null}})).unwrap();
  let change=serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"isolated manager","managerId":thread})).unwrap();store.change_management_zone(&change).unwrap();
  store.record_codex_watch(&thread,1,&snap("RUNNING","manager-turn")).unwrap();pass_with(&core,&runner).unwrap();assert_eq!(calls.get(),2,"zone managers are not execution lines");
  let other=uuid::Uuid::new_v4().to_string();store.enable_codex_watch(&other,"second fixture",d.path().to_str().unwrap(),&snap("IDLE","baseline")).unwrap();store.record_codex_watch(&other,1,&snap("RUNNING","failed-cli")).unwrap();
  let failures=std::cell::Cell::new(0);let failure=|_:&Config,_:&Value|{failures.set(failures.get()+1);Err("CLI_ACK_UNKNOWN".into())};
  pass_with(&core,&failure).unwrap();pass_with(&core,&failure).unwrap();assert_eq!(failures.get(),1,"failed/uncertain CLI attempts never retry");assert!(store.chain_autosync_history().unwrap().iter().any(|v|v["result"]["reason"]=="CLI_ACK_UNKNOWN"));
  let root=uuid::Uuid::new_v4().to_string();let pm=format!("claude_code:{}",uuid::Uuid::new_v4());
  store.production_monitor_configure(0,&json!({"enabled":true,"rootThreadId":root,"escalationThreadId":pm,"members":[other],"launcher":"D:/fixture/启动看板.ps1","chainRoot":"D:/fixture","boardPort":10001,"chainPort":10002})).unwrap();
  let destinations=std::cell::RefCell::new(Vec::new());let sender=|_:&crate::production_monitor::Config,key:&str,target:&str,_:String|{if store.production_monitor_claim(key,&json!({"target":target}))?{destinations.borrow_mut().push(target.to_owned());}Ok(key.to_owned())};
  store.record_codex_watch(&other,1,&snap("RESULT_READY","failed-cli")).unwrap();pass_with_notice(&core,&failure,&sender).unwrap();assert!(destinations.borrow().is_empty());
  store.record_codex_watch(&other,1,&snap("RUNNING","root-alert")).unwrap();let neutral=|_:&Config,_:&Value|Ok(json!({"outcome":"APPLIED","writes":[]}));pass_with_notice(&core,&neutral,&sender).unwrap();
  store.record_codex_watch(&other,1,&snap("INTERRUPTED","root-alert")).unwrap();let root_runner=|_:&Config,_:&Value|Ok(json!({"outcome":"ROOT_REQUIRED","reason":"INTERRUPTED","writes":[]}));
  pass_with_notice(&core,&root_runner,&sender).unwrap();pass_with_notice(&core,&root_runner,&sender).unwrap();assert!(destinations.borrow().is_empty());
 }
 #[test]fn antigravity_events_run_same_worker_and_compare_ids_without_prefix(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");
  let store=Arc::new(RouterStore::open_at(&path).unwrap());
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let raw_exec=uuid::Uuid::new_v4().to_string();
  let agy_exec=format!("antigravity:{raw_exec}");
  let raw_mgr=uuid::Uuid::new_v4().to_string();
  let agy_mgr=format!("antigravity:{raw_mgr}");
  let snap=|state:&str,turn:&str,text:&str|WatchSnapshot{state:state.into(),turn_id:Some(turn.into()),item_id:None,text:text.into()};
  store.enable_codex_watch(&agy_exec,"AGY Exec",d.path().to_str().unwrap(),&snap("IDLE","base","")).unwrap();
  store.enable_codex_watch(&agy_mgr,"AGY Manager",d.path().to_str().unwrap(),&snap("IDLE","base","")).unwrap();
  for (key,native) in [(&agy_exec,&raw_exec),(&agy_mgr,&raw_mgr)]{
   store.register_managed_conversation(&router_core::store::managed_conversations::ManagedConversation{thread_id:key.clone(),provider:"ANTIGRAVITY".into(),native_id:native.clone(),cwd:d.path().to_str().unwrap().into(),epoch:"test".into(),configuration:json!({})}).unwrap();
  }
  let change=serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"AGY Zone","managerId":agy_mgr})).unwrap();
  store.change_management_zone(&change).unwrap();
  // Configure members using bare UUID (without prefix) to verify prefix-insensitive matching.
  configure(&core,json!({"expectedRevision":0,"config":{"enabled":true,"cli":"D:/fixture/chain.mjs","members":[raw_exec,raw_mgr]}})).unwrap();
  store.record_codex_watch(&agy_exec,1,&snap("RUNNING","managed:acp-agent:1","")).unwrap();
  store.record_codex_watch(&agy_mgr,1,&snap("RUNNING","managed:acp-agent:mgr","")).unwrap();
  let seen=std::cell::RefCell::new(Vec::new());
  let runner=|_:&Config,e:&Value|{seen.borrow_mut().push((e["threadId"].as_str().unwrap().to_owned(),e["state"].as_str().unwrap().to_owned()));Ok(json!({"outcome":"APPLIED","writes":[]}))};
  pass_with(&core,&runner).unwrap();
  assert_eq!(*seen.borrow(),vec![(agy_exec.clone(),"RUNNING".into())],"manager must be excluded even across prefix forms");
  store.record_codex_watch(&agy_exec,1,&snap("RESULT_READY","managed:acp-agent:1","【交付】 agy-test")).unwrap();
  pass_with(&core,&runner).unwrap();
  assert_eq!(seen.borrow().len(),2);
  assert_eq!(seen.borrow()[1],(agy_exec,"RESULT_READY".into()));
 }
 #[test]fn idle_claimable_notifies_zone_manager_once_with_metadata_only(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");
  let store=Arc::new(RouterStore::open_at(&path).unwrap());
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let raw_exec=uuid::Uuid::new_v4().to_string();
  let agy_exec=format!("antigravity:{raw_exec}");
  let raw_mgr=uuid::Uuid::new_v4().to_string();
  let agy_mgr=format!("antigravity:{raw_mgr}");
  let snap=WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("managed:acp-agent:done".into()),item_id:None,text:"【交付】 prev".into()};
  store.enable_codex_watch(&agy_exec,"AGY Exec",d.path().to_str().unwrap(),&snap).unwrap();
  store.enable_codex_watch(&agy_mgr,"AGY PM",d.path().to_str().unwrap(),&snap).unwrap();
  for (key,native) in [(&agy_exec,&raw_exec),(&agy_mgr,&raw_mgr)]{
   store.register_managed_conversation(&router_core::store::managed_conversations::ManagedConversation{thread_id:key.clone(),provider:"ANTIGRAVITY".into(),native_id:native.clone(),cwd:d.path().to_str().unwrap().into(),epoch:"test".into(),configuration:json!({})}).unwrap();
  }
  let z=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"AGY Zone","managerId":agy_mgr})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":z,"revision":1,"threadId":agy_exec,"generation":1})).unwrap()).unwrap();
  // Default notifyIdleClaimable is false -> sends nothing.
  configure(&core,json!({"expectedRevision":0,"config":{"enabled":true,"cli":"D:/fixture/chain.mjs","members":null}})).unwrap();
  let sent=std::cell::RefCell::new(Vec::new());
  let query=|_:&Config,_:&str|Ok(vec!["item-a".into(),"item-b".into()]);
  let sender=|key:&str,target:&str,text:String,_:i64|{let req=stable_notice_id(key);if store.production_monitor_claim(&req,&json!({"target":target}))?{sent.borrow_mut().push((target.to_owned(),text));}Ok(req)};
  let future=crate::local_safety::now()+10*60_000;
  check_idle_claimable_with(&core,future,&query,&sender).unwrap();
  assert!(sent.borrow().is_empty(),"default disabled must not notify");
  // Enable notifyIdleClaimable -> notifies zone manager once with metadata only, never executor.
  configure(&core,json!({"expectedRevision":1,"config":{"enabled":true,"cli":"D:/fixture/chain.mjs","members":null,"notifyIdleClaimable":true,"idleClaimableMinutes":5}})).unwrap();
  check_idle_claimable_with(&core,future,&query,&sender).unwrap();
  check_idle_claimable_with(&core,future+60_000,&query,&sender).unwrap();
  assert_eq!(sent.borrow().len(),1);
  assert_eq!(sent.borrow()[0].0,agy_mgr);
  assert!(sent.borrow()[0].1.contains("仅元数据"));
  assert!(sent.borrow()[0].1.contains("item-a"));
  assert!(sent.borrow()[0].1.contains("未直接给执行线开工"));
 }
}
pub(crate) fn maintain(core:&RouterCore){
 // Fixture suites use pass_with + isolated original CLI; never drain against
 // the production path merely because another unit test starts maintenance.
 if cfg!(test){return}
 static LAST:AtomicI64=AtomicI64::new(0);
 static LAST_IDLE_CHECK:AtomicI64=AtomicI64::new(0);
 let at=crate::local_safety::now();if at-LAST.load(Ordering::Relaxed)<2000||RUNNING.load(Ordering::Relaxed){return}LAST.store(at,Ordering::Relaxed);
 let has_events=!core.store.chain_autosync_pending().map(|r|r.is_empty()).unwrap_or(true)||!core.store.chain_autosync_unconfirmed().map(|r|r.is_empty()).unwrap_or(true);
 let idle_due=at-LAST_IDLE_CHECK.load(Ordering::Relaxed)>=60_000&&config(core).is_ok_and(|c|c.enabled&&c.notify_idle_claimable);
 if !has_events&&!idle_due{return}
 // Same admission mutex as updater seal: neither can start behind the other.
 let Ok(session)=core.session.try_lock()else{return};if session.update_shutdown||RUNNING.compare_exchange(false,true,Ordering::AcqRel,Ordering::Relaxed).is_err(){return}drop(session);
 if idle_due{LAST_IDLE_CHECK.store(at,Ordering::Relaxed);}
 let core=core.clone();struct Reset;impl Drop for Reset{fn drop(&mut self){RUNNING.store(false,Ordering::Release)}}
 if std::thread::Builder::new().name("chain-autosync".into()).spawn(move||{
  let _reset=Reset;
  if has_events{if let Err(error)=pass(&core){eprintln!("chain-autosync: {error}");}}
  if idle_due{if let Err(error)=check_idle_claimable(&core){eprintln!("chain-autosync idle-claimable: {error}");}}
 }).is_err(){RUNNING.store(false,Ordering::Release)}
}
