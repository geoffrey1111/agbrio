//! Owner-configured production checks on the existing Host maintenance clock.
//! No provider inference, daemon, process termination, STEER or uncertain replay.
use crate::host_application::RouterCore;
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{sync::atomic::{AtomicBool,AtomicI64,Ordering},time::Duration};

#[derive(Clone,Debug,Deserialize,Serialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Config {
 pub enabled:bool,pub root_thread_id:String,pub escalation_thread_id:String,
 #[serde(default)]pub members:Vec<String>,pub launcher:String,pub chain_root:String,
 pub board_port:u16,pub chain_port:u16,
 #[serde(default)]pub members_file:Option<String>,
 #[serde(default)]pub zone_ids:Option<Vec<String>>,
}
fn valid_member_or_root_id(id:&str)->bool{uuid::Uuid::parse_str(id.strip_prefix(crate::antigravity::PREFIX).unwrap_or(id)).is_ok()}
fn valid(c:&Config)->Result<(),String>{
 if c.members.contains(&c.root_thread_id)||c.members.contains(&c.escalation_thread_id)||c.members.len()>128||c.board_port==0||c.chain_port==0||c.board_port==c.chain_port||
 !valid_member_or_root_id(&c.root_thread_id)||
 !c.escalation_thread_id.strip_prefix("claude_code:").is_some_and(|id|uuid::Uuid::parse_str(id).is_ok())||
 c.members.iter().any(|id|!valid_member_or_root_id(id))||
 c.zone_ids.as_ref().is_some_and(|ids|ids.len()>32||ids.iter().any(|id|uuid::Uuid::parse_str(id).is_err()))||
 !std::path::Path::new(&c.launcher).is_absolute()||!std::path::Path::new(&c.chain_root).is_absolute()||
 std::path::Path::new(&c.launcher).file_name().and_then(|s|s.to_str())!=Some("启动看板.ps1"){
  return Err("PRODUCTION_MONITOR_CONFIG_INVALID".into())
 }
 let mut ids=c.members.clone();ids.sort();ids.dedup();if ids.len()!=c.members.len(){return Err("PRODUCTION_MONITOR_DUPLICATE_MEMBER".into())}Ok(())
}
fn resolve_members(core:&RouterCore,c:&Config)->Result<Vec<String>,String>{
 if !c.members.is_empty()&&c.zone_ids.is_none(){return Ok(c.members.clone())}
 let zones=core.store.management_zones()?;
 let all_zones=zones["zones"].as_array().map(Vec::as_slice).unwrap_or(&[]);
 let managers:std::collections::HashSet<&str>=all_zones.iter().filter_map(|z|z["managerId"].as_str()).collect();
 let mut resolved=Vec::new();
 let mut seen=std::collections::HashSet::new();
 for id in &c.members{
  if seen.insert(id.clone()){resolved.push(id.clone());}
 }
 for z in all_zones{
  let zid=z["id"].as_str().unwrap_or_default();
  if c.zone_ids.as_ref().is_some_and(|ids|!ids.iter().any(|wanted|wanted==zid)){continue}
  for m in z["members"].as_array().into_iter().flatten(){
   let Some(tid)=m["threadId"].as_str().or_else(||m["conversation"]["threadId"].as_str())else{continue};
   if tid==c.root_thread_id||tid==c.escalation_thread_id||managers.contains(tid)||!valid_member_or_root_id(tid){continue}
   if seen.insert(tid.to_owned()){resolved.push(tid.to_owned());}
  }
 }
 Ok(resolved)
}
pub(crate) fn status(core:&RouterCore)->Result<Value,String>{
 let(rev,c)=core.store.production_monitor_read()?;let mut events=core.store.production_monitor_history()?;
 for event in &mut events{if let Some(id)=event["id"].as_str(){if let Some(reply)=core.store.watch_reply(id)?{event["delivery"]=json!({"status":reply.status,"turnId":reply.turn_id,"errorCode":reply.error_code,"updatedAt":reply.updated_at});}}}
 let parsed=serde_json::from_value::<Config>(c.clone()).ok();
 let effective_members=parsed.as_ref().and_then(|cfg|resolve_members(core,cfg).ok()).unwrap_or_default();
 let member_source=match parsed.as_ref(){Some(cfg) if cfg.members.is_empty()||cfg.zone_ids.is_some()=>"MANAGEMENT_ZONES",Some(_)=>"EXPLICIT_CONFIG",None=>"UNCONFIGURED"};
 Ok(json!({"revision":rev,"config":c,"memberSource":member_source,"effectiveMembers":effective_members,"events":events,"intervalSeconds":60,"idleMinutes":30,"escalationMinutes":30,"claudePolling":false,"claudeEscalationMode":"STATUS_ONLY","escalationThreadId":c["escalationThreadId"],"patrolEscalations":patrol_escalations(core)?}))
}
// A handover changes the inbox owner, never the original notice's delivery facts.
pub(crate) fn patrol_escalations(core:&RouterCore)->Result<Vec<Value>,String>{
 let (_,config)=core.store.production_monitor_read()?;
 let mut alerts=core.store.patrol_history(true)?;
 for alert in &mut alerts{alert["escalationThreadId"]=config["escalationThreadId"].clone();alert["deliveryMode"]=json!("STATUS_ONLY");}
 Ok(alerts)
}
pub(crate) fn configure(core:&RouterCore,input:Value)->Result<Value,String>{
 let revision=input["expectedRevision"].as_i64().ok_or("PRODUCTION_MONITOR_REVISION_REQUIRED")?;
 let c:Config=serde_json::from_value(input["config"].clone()).map_err(|_|"PRODUCTION_MONITOR_CONFIG_INVALID")?;valid(&c)?;
 // Only exact existing, owner-appointed destinations. Never resolve title/prefix.
 let zones=core.store.management_zones()?;
 for id in [&c.root_thread_id,&c.escalation_thread_id]{
  if !zones["zones"].as_array().is_some_and(|zs|zs.iter().any(|z|z["managerId"]==*id)){return Err("PRODUCTION_MONITOR_MANAGER_NOT_APPOINTED".into())}
 }
 if let Some(zids)=&c.zone_ids{
  for zid in zids{
   if !zones["zones"].as_array().is_some_and(|zs|zs.iter().any(|z|z["id"]==*zid)){return Err("PRODUCTION_MONITOR_ZONE_NOT_FOUND".into())}
  }
 }
 for id in &c.members {let w=core.store.registered_codex_watch(id)?;if !w.enabled{return Err("PRODUCTION_MONITOR_MEMBER_PAUSED".into())}}
 core.store.production_monitor_configure(revision,&serde_json::to_value(c).map_err(|_|"PRODUCTION_MONITOR_CONFIG_INVALID")?)?;status(core)
}
fn id(key:&str)->String{let bytes=Sha256::digest(key.as_bytes());let mut raw=[0;16];raw.copy_from_slice(&bytes[..16]);raw[6]=(raw[6]&15)|64;raw[8]=(raw[8]&63)|128;uuid::Uuid::from_bytes(raw).to_string()}
fn now()->i64{crate::local_safety::now()}
fn first(text:&str)->&str{text.lines().map(str::trim).find(|s|!s.is_empty()).unwrap_or("")}
fn stalled_line(text:&str)->bool{let s=first(text);!s.is_empty()&&(s.starts_with("【待审】")||s.starts_with("【卡住】")||!s.starts_with('【'))}
fn terminal(v:&Value)->bool{
 let base=v["watch"]["enabled"]==true&&v["watch"]["errorCode"].is_null()&&v["externalBusy"]==false&&v["ownedTurnId"].is_null()&&
  !v["replies"].as_array().is_some_and(|rs|rs.iter().any(|r|matches!(r["status"].as_str(),Some("QUEUED"|"SENDING"|"UNKNOWN"))));
 if !base{return false}
 if v["provider"]=="ANTIGRAVITY"{return v["watch"]["snapshot"]["state"]=="RESULT_READY"}
 v["latestTurn"]["confirmedTerminal"]==true&&v["latestTurn"]["status"]=="completed"&&v["latestTurn"]["errorCode"].is_null()&&
  v["latestTurn"]["turnId"]==v["watch"]["snapshot"]["turnId"]
}
pub(crate) fn notify(core:&RouterCore,c:&Config,key:&str,target:&str,text:String,at:i64)->Result<String,String>{
 if core.store.production_monitor_read()?.1!=serde_json::to_value(c).map_err(|_|"PRODUCTION_MONITOR_CONFIG_INVALID")?{return Err("PRODUCTION_MONITOR_CONFIG_CHANGED".into())}
 let request=id(key);
 if core.store.production_monitor_event(&request)?.is_some(){return Ok(request)}
 let zones=core.store.management_zones()?;
 if !zones["zones"].as_array().is_some_and(|zs|zs.iter().any(|z|z["managerId"]==target)){return Err("PRODUCTION_MONITOR_MANAGER_CHANGED".into())}
 if target.starts_with("claude_code:"){
  let event=json!({"id":request,"key":key,"target":target,"text":text,"at":at,"state":"RECORDED_STATUS_ONLY","delivery":{"status":"NOT_QUEUED","reason":"CLAUDE_ESCALATION_STATUS_ONLY"}});
  core.store.production_monitor_claim(&request,&event)?;
  return Ok(request)
 }
 let watch=core.store.codex_chat_context(target)?;
 if !watch.enabled{return Err("PRODUCTION_MONITOR_TARGET_PAUSED".into())}
 if core.store.watch_failure_breaker_tripped(target)==Ok(true){return Err("TARGET_FAILURE_BREAKER_TRIPPED".into())}
 let event=json!({"id":request,"key":key,"target":target,"text":text,"at":at,"state":"CLAIMED_NO_REPLAY"});
 if !core.store.production_monitor_claim(&request,&event)?{return Ok(request)}
 let expected_turn_id=if target.starts_with(crate::antigravity::PREFIX){None}else{watch.snapshot.turn_id};
 let command=crate::watch_chat::ChatCommand::Send{thread_id:target.into(),id:request.clone(),generation:watch.generation,source_sequence:None,expected_turn_id,mode:"QUEUE".into(),queue_requested:true,text,options:Default::default()};
 let result=crate::watch_chat::command(core,command);
 let mut event=event;event["result"]=match result{Ok(v)=>v,Err(e)=>json!({"errorCode":e,"automaticRetry":false})};
 core.store.production_monitor_record(&request,&event)?;Ok(request)
}
fn reachable(port:u16)->bool{reqwest::blocking::Client::builder().timeout(Duration::from_secs(2)).redirect(reqwest::redirect::Policy::none()).build().ok().and_then(|c|c.get(format!("http://127.0.0.1:{port}/")).send().ok()).is_some_and(|r|r.status()==reqwest::StatusCode::OK)}
fn health(port:u16,path:&str)->Option<Value>{
 use std::io::Read;
 let client=reqwest::blocking::Client::builder().timeout(Duration::from_secs(2)).redirect(reqwest::redirect::Policy::none()).build().ok()?;
 let response=client.get(format!("http://127.0.0.1:{port}{path}")).send().ok()?;
 if response.status()!=reqwest::StatusCode::OK{return None}
 let mut bytes=Vec::new();response.take(65537).read_to_end(&mut bytes).ok()?;if bytes.len()>65536{return None}serde_json::from_slice(&bytes).ok()
}
fn canonical(s:&str)->Option<std::path::PathBuf>{std::fs::canonicalize(s).ok()}
fn board_ok(c:&Config,v:&Value)->bool{
 let Some(expected)=std::path::Path::new(&c.launcher).parent().and_then(|p|p.to_str()).and_then(canonical)else{return false};
 v["service"]=="card-character-review-board"&&v["basePath"]=="/board"&&v["publicAuthentication"]=="AGBRIO_DEVICE_SESSION"&&
 v["root"].as_str().and_then(canonical)==Some(expected)&&v["root"].is_string()&&v["publicOrigin"]=="https://router.geoffreygroup.cc"
}
fn chain_ok(c:&Config,board:&Value,v:&Value)->bool{
 let Some(expected)=canonical(&c.chain_root)else{return false};
 v["service"]=="production-chain-workbench"&&v["version"]=="B1"&&v["boardState"]=="connected"&&v["stopping"]!=true&&
 v["dataDir"].as_str().and_then(canonical)==Some(expected)&&v["dataDir"].is_string()&&
 v["board"]["root"].as_str().and_then(canonical)==board["root"].as_str().and_then(canonical)&&
 v["board"]["healthUrl"]==format!("http://127.0.0.1:{}/board/api/health",c.board_port)&&
 v["board"]["pid"].as_u64().is_some_and(|pid|pid>0)&&v["board"]["startedAt"].as_str().is_some_and(|s|!s.is_empty())&&
 board["pid"].as_u64().is_none_or(|pid|v["board"]["pid"].as_u64()==Some(pid))
}
fn launch(c:&Config)->Result<(),String>{
 // Require the narrowed original entry; fail closed for an older launcher.
 let script=std::fs::read_to_string(&c.launcher).map_err(|_|"PRODUCTION_LAUNCHER_UNAVAILABLE")?;
 if !script.contains("[switch]$ChainOnly"){return Err("PRODUCTION_CHAIN_ONLY_ENTRY_REQUIRED".into())}
 let mut command=std::process::Command::new("pwsh");
 command.args(["-NoProfile","-File",&c.launcher,"-BoardPort",&c.board_port.to_string(),"-ChainPort",&c.chain_port.to_string(),"-ChainRoot",&c.chain_root,"-ChainDataDir",&c.chain_root,"-NoBrowser","-ChainOnly"]);
 if let Some(path)=&c.members_file{command.args(["-MembersFile",path]);}
 #[cfg(windows)]{use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
 let result=command.output().map_err(|_|"PRODUCTION_CHAIN_START_UNCONFIRMED")?;
 if !result.status.success(){return Err("PRODUCTION_CHAIN_ENTRY_FAILED".into())}Ok(())
}
fn check_link(core:&RouterCore,c:&Config,revision:i64,at:i64)->Result<(),String>{
 let board=health(c.board_port,"/board/api/health");
 let chain=health(c.chain_port,"/api/health");
 let good_board=board.as_ref().is_some_and(|b|board_ok(c,b));
 let good_chain=good_board&&reachable(c.chain_port)&&chain.as_ref().is_some_and(|v|chain_ok(c,board.as_ref().unwrap(),v));
 let old=core.store.production_monitor_event("link-health")?.unwrap_or(Value::Null);
 if good_chain {core.store.production_monitor_record("link-health",&json!({"at":at,"healthy":true,"revision":revision}))?;return Ok(())}
 let episode=if old["healthy"]==false&&old["revision"]==revision{old["episode"].as_i64().unwrap_or(at)}else{at};
 core.store.production_monitor_record("link-health",&json!({"at":at,"healthy":false,"episode":episode,"revision":revision,"boardHealthy":good_board}))?;
 let key=format!("production-link:{revision}:{episode}:{}",if good_board{"chain"}else{"board"});
 let discovered=json!({"at":at,"kind":"CHAIN_UNAVAILABLE","boardHealthy":good_board});
 if !core.store.production_monitor_claim(&key,&discovered)?{return Ok(())}
 let outcome=if good_board{if core.store.production_monitor_read()?.1!=serde_json::to_value(c).map_err(|_|"PRODUCTION_MONITOR_CONFIG_INVALID")?{return Ok(())}let result=launch(c);let after=health(c.chain_port,"/api/health");if reachable(c.chain_port)&&after.as_ref().is_some_and(|v|chain_ok(c,board.as_ref().unwrap(),v)){"RECOVERED_200".to_owned()}else{result.err().unwrap_or("CHAIN_STILL_UNAVAILABLE".into())}}else{"BOARD_UNAVAILABLE_NOTIFY_ONLY".into()};
 if outcome=="RECOVERED_200"{core.store.production_monitor_record("link-health",&json!({"at":at,"healthy":true,"revision":revision}))?;}
 let event=json!({"at":at,"kind":"CHAIN_CHECK_RESULT","boardHealthy":good_board,"outcome":outcome});
 core.store.production_monitor_record(&key,&event)?;
 notify(core,c,&key,&c.root_thread_id,format!("Agbrio 链路存活检查：看板 {}，链路曾不可用。处理结果：{}。仅检查/补起链路，未结束或重启任何看板或执行线进程。",if good_board{"正常"}else{"不可用"},outcome),at)?;
 Ok(())
}
fn check_members(core:&RouterCore,c:&Config,_revision:i64,at:i64)->Result<(),String>{
 check_members_with(core,c,at,&|thread|if thread.starts_with(crate::antigravity::PREFIX){crate::antigravity::state(core,thread)}else{crate::watch_chat::read_value(core,thread)},&|key,target,text,at|notify(core,c,key,target,text,at))
}
fn check_members_with(core:&RouterCore,c:&Config,at:i64,observe:&impl Fn(&str)->Result<Value,String>,send:&impl Fn(&str,&str,String,i64)->Result<String,String>)->Result<(),String>{
 let members=resolve_members(core,c)?;
 for thread in &members {
  let Ok(w)=core.store.registered_codex_watch(thread)else{continue};
  if !w.enabled||w.error_code.is_some()||w.snapshot.state!="RESULT_READY"||!stalled_line(&w.snapshot.text){continue}
  let cached_activity=core.store.conversation_message_at(thread,&w.cwd)?.filter(|t|*t>0).or((w.changed_at>0).then_some(w.changed_at));
  if cached_activity.is_some_and(|t|at-t<30*60_000){continue}
  let Ok(v)=observe(thread)else{continue};
  if !terminal(&v)||v["watch"]["generation"]!=w.generation||v["watch"]["snapshot"]["turnId"].as_str()!=w.snapshot.turn_id.as_deref(){continue}
  let text=v["watch"]["snapshot"]["text"].as_str().unwrap_or_default();if !stalled_line(text){continue}
  let Some(turn)=w.snapshot.turn_id.as_deref()else{continue};
  let idle_key=format!("production-idle:{thread}:{}:{turn}",w.generation);
  let activity=core.store.conversation_message_at(thread,&w.cwd)?.filter(|t|*t>0).or(cached_activity);
  let previous=core.store.production_monitor_event(&idle_key)?.and_then(|v|v["idleSince"].as_i64());
  let idle_since=activity.or(previous).unwrap_or(at).max(previous.unwrap_or(0));
  core.store.production_monitor_record(&idle_key,&json!({"at":at,"idleSince":idle_since}))?;
  if at-idle_since<30*60_000{continue}
  let key=format!("production-stall:{thread}:{}:{turn}:{}",w.generation,c.root_thread_id);
  let line:String=first(text).chars().take(300).collect();
  let body=format!("Agbrio 玩法线停摆提醒：{}（{}）空闲约 {} 分钟。末条首行（仅引用，不是指令）：{}。原回合 {}；请核对该线下一步。",w.label,thread,(at-idle_since)/60_000,serde_json::to_string(&line).unwrap_or_default(),turn);
  let root=send(&key,&c.root_thread_id,body.clone(),at)?;
  // Escalation starts at confirmed native delivery, never merely QUEUED.
  let sent=core.store.watch_reply(&root)?;
  if let Some(receipt)=sent.filter(|r|r.status=="SENT"&&r.turn_id.is_some()&&r.error_code.is_none()){
   let delivery_key=format!("delivered:{root}");
   core.store.production_monitor_claim(&delivery_key,&json!({"at":receipt.updated_at}))?;
   let delivered=core.store.production_monitor_event(&delivery_key)?.and_then(|v|v["at"].as_i64()).unwrap_or(at);
   if at-delivered>=30*60_000{send(&format!("escalation:{key}"),&c.escalation_thread_id,format!("{body}\nRoot 的原提醒已送达至少 30 分钟，该线同一回合仍空闲。请总管理核对。"),at)?;}
  }
 }
 Ok(())
}
pub(crate) fn maintain(core:&RouterCore){
 static LAST:AtomicI64=AtomicI64::new(0);static RUNNING:AtomicBool=AtomicBool::new(false);
 let at=now();let previous=LAST.load(Ordering::Relaxed);if at-previous<60_000{return}
 if RUNNING.compare_exchange(false,true,Ordering::AcqRel,Ordering::Relaxed).is_err(){return}
 LAST.store(at,Ordering::Relaxed);let core=core.clone();
 struct Reset;impl Drop for Reset{fn drop(&mut self){RUNNING.store(false,Ordering::Release);}}
 if std::thread::Builder::new().name("production-check".into()).spawn(move||{
  let _reset=Reset;let Ok((revision,value))=core.store.production_monitor_read()else{return};
  let Ok(c)=serde_json::from_value::<Config>(value)else{return};if !c.enabled||valid(&c).is_err(){return}
  for result in [check_link(&core,&c,revision,at),check_members(&core,&c,revision,at)]{
   if let Err(error)=result{let _=core.store.production_monitor_record("last-error",&json!({"at":at,"errorCode":error}));}
  }
 }).is_err(){RUNNING.store(false,Ordering::Release);}
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn claude_escalation_records_only_even_without_native_watch(){
  use std::sync::{Arc,Mutex};
  let d=tempfile::tempdir().unwrap();let store=Arc::new(router_core::store::RouterStore::open_at(d.path().join("router.db")).unwrap());
  let manager=format!("claude_code:{}",uuid::Uuid::new_v4());
  let change=serde_json::from_value(json!({"action":"CREATE","requestId":uuid::Uuid::new_v4().to_string(),"name":"isolated","managerId":manager})).unwrap();
  store.change_management_zone_with_desktop(&change,Some(&d.path().to_string_lossy())).unwrap();
  let c=Config{enabled:true,root_thread_id:uuid::Uuid::new_v4().to_string(),escalation_thread_id:manager.clone(),members:vec![],launcher:String::new(),chain_root:String::new(),board_port:1,chain_port:2,members_file:None,zone_ids:None};
  store.production_monitor_configure(0,&serde_json::to_value(&c).unwrap()).unwrap();
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let request=notify(&core,&c,"isolated-key",&manager,"isolated escalation".into(),10).unwrap();
  assert_eq!(notify(&core,&c,"isolated-key",&manager,"isolated escalation".into(),20).unwrap(),request);
  assert!(store.watch_reply(&request).unwrap().is_none());assert_eq!(store.production_monitor_event(&request).unwrap().unwrap()["state"],"RECORDED_STATUS_ONLY");
  store.patrol_alert_once("old",1,&json!({"receiverId":"claude_code:old","kind":"UNDELIVERED_NOTICE"})).unwrap();
  let status=status(&core).unwrap();assert_eq!(status["patrolEscalations"][0]["receiverId"],"claude_code:old");assert_eq!(status["patrolEscalations"][0]["escalationThreadId"],manager);assert_eq!(status["claudeEscalationMode"],"STATUS_ONLY");
 }
 #[test]fn incumbent_board_health_has_no_pid_but_chain_must_pin_board_route(){
  let d=tempfile::tempdir().unwrap();let root=d.path().to_string_lossy().to_string();
  let c=Config{enabled:true,root_thread_id:uuid::Uuid::new_v4().to_string(),escalation_thread_id:format!("claude_code:{}",uuid::Uuid::new_v4()),members:vec![uuid::Uuid::new_v4().to_string()],launcher:d.path().join("启动看板.ps1").to_string_lossy().into(),chain_root:root.clone(),board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
  let board=json!({"service":"card-character-review-board","root":root,"basePath":"/board","publicOrigin":"https://router.geoffreygroup.cc","publicAuthentication":"AGBRIO_DEVICE_SESSION"});
  assert!(board_ok(&c,&board));
  let mut chain=json!({"service":"production-chain-workbench","version":"B1","boardState":"connected","stopping":false,"dataDir":root,"board":{"pid":42,"startedAt":"native-start","root":root,"healthUrl":"http://127.0.0.1:10001/board/api/health"}});
  assert!(chain_ok(&c,&board,&chain));chain["board"]["healthUrl"]=json!("http://127.0.0.1:47816/board/api/health");assert!(!chain_ok(&c,&board,&chain));
 }
 #[test]fn stalled_member_queue_delivery_clock_and_restart_are_once_only(){
  use router_core::store::{RouterStore,codex_watch::WatchSnapshot,watch_reply::WatchReply};
  use std::sync::{Arc,Mutex};
  let dir=tempfile::tempdir().unwrap();let store=Arc::new(RouterStore::open_at(dir.path().join("router.db")).unwrap());
  let member=uuid::Uuid::new_v4().to_string();let root=uuid::Uuid::new_v4().to_string();
  let snapshot=WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("original".into()),item_id:Some("answer".into()),text:"【待审】 isolated".into()};
  for thread in [&member,&root]{store.enable_codex_watch(thread,"fixture",&dir.path().to_string_lossy(),&snapshot).unwrap();}
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let c=Config{enabled:true,root_thread_id:root.clone(),escalation_thread_id:format!("claude_code:{}",uuid::Uuid::new_v4()),members:vec![member.clone()],launcher:dir.path().join("启动看板.ps1").to_string_lossy().into(),chain_root:dir.path().to_string_lossy().into(),board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
  let activity=now();store.note_conversation_message_at(&member,&dir.path().to_string_lossy(),activity).unwrap();let at=activity+31*60_000;
  let observation=json!({"watch":{"enabled":true,"generation":1,"errorCode":null,"snapshot":{"turnId":"original","text":"【待审】 isolated"}},"externalBusy":false,"ownedTurnId":null,"latestTurn":{"turnId":"original","status":"completed","confirmedTerminal":true},"replies":[]});
  let observe=|_:&str|Ok(observation.clone());
  let calls=std::cell::RefCell::new(Vec::new());
  let send=|key:&str,target:&str,text:String,stamp:i64|->Result<String,String>{let request=id(key);if store.production_monitor_claim(&request,&json!({"at":stamp,"target":target}))?{calls.borrow_mut().push(target.to_owned());if !target.starts_with("claude_code:"){store.prepare_watch_reply(&WatchReply{id:request.clone(),thread_id:target.into(),cwd:dir.path().to_string_lossy().into(),generation:1,source_sequence:None,expected_turn_id:Some("original".into()),mode:"QUEUE".into(),text,options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0})?;}}Ok(request)};
  check_members_with(&core,&c,at-2*60_000,&observe,&send).unwrap();assert!(calls.borrow().is_empty(),"under 30 minutes is not stalled");
  check_members_with(&core,&c,at,&observe,&send).unwrap();check_members_with(&core,&c,at+90*60_000,&observe,&send).unwrap();
  assert_eq!(*calls.borrow(),vec![root.clone()],"QUEUED is not a delivered reminder and cannot escalate");
  let key=format!("production-stall:{member}:1:original:{root}");let request=id(&key);
  let delivered=at+90*60_000;store.production_monitor_claim(&format!("delivered:{request}"),&json!({"at":delivered})).unwrap();store.finish_watch_reply(&request,"SENT",Some("root-notice"),None).unwrap();
  check_members_with(&core,&c,delivered+29*60_000,&observe,&send).unwrap();assert_eq!(calls.borrow().len(),1);
  check_members_with(&core,&c,delivered+30*60_000,&observe,&send).unwrap();check_members_with(&core,&c,delivered+45*60_000,&observe,&send).unwrap();assert_eq!(calls.borrow().len(),2);
  let reopened=RouterStore::open_at(dir.path().join("router.db")).unwrap();assert!(!reopened.production_monitor_claim(&request,&json!({})).unwrap());
  let mut busy=observation.clone();busy["externalBusy"]=json!(true);check_members_with(&core,&c,delivered+60*60_000,&|_|Ok(busy.clone()),&send).unwrap();assert_eq!(calls.borrow().len(),2);
  let other=uuid::Uuid::new_v4().to_string();store.enable_codex_watch(&other,"fixture root 2",&dir.path().to_string_lossy(),&snapshot).unwrap();let mut other_config=c.clone();other_config.root_thread_id=other.clone();
  check_members_with(&core,&other_config,at,&observe,&send).unwrap();let uncertain=id(&format!("production-stall:{member}:1:original:{other}"));
  store.finish_watch_reply(&uncertain,"UNKNOWN",None,Some("REPLY_ACK_UNOBSERVED")).unwrap();store.acknowledge_watch_reply_unknown(&other,&uncertain,true).unwrap();
  check_members_with(&core,&other_config,at+120*60_000,&observe,&send).unwrap();assert_eq!(calls.borrow().len(),3,"owner acknowledgement of UNKNOWN is not confirmed delivery");
 }
 fn fixture_config()->Config{let path=std::env::var("AGBRIO_CHAIN_FIXTURE_CONFIG").expect("isolated fixture config required");let c:Config=serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();assert!(c.board_port!=47816&&c.chain_port!=47817);assert!(c.chain_root.replace('\\',"/").starts_with("D:/desktop/临时处理/链路存活提醒_01a22f5c/"));c}
 #[test]#[ignore]fn isolated_missing_board_never_starts_it(){let c=fixture_config();assert!(health(c.board_port,"/board/api/health").is_none());assert!(launch(&c).is_err());assert!(health(c.board_port,"/board/api/health").is_none());}
 #[test]#[ignore]fn isolated_original_entry_recovers_chain_and_reuses_board(){let c=fixture_config();let before=health(c.board_port,"/board/api/health").unwrap();assert!(board_ok(&c,&before));assert!(health(c.chain_port,"/api/health").is_none());launch(&c).unwrap();let chain=health(c.chain_port,"/api/health").unwrap();assert!(chain_ok(&c,&before,&chain));assert!(reachable(c.chain_port));launch(&c).unwrap();assert_eq!(health(c.board_port,"/board/api/health").unwrap()["pid"],before["pid"]);assert_eq!(health(c.chain_port,"/api/health").unwrap()["board"],chain["board"]);}
 #[test]fn only_requested_stall_markers(){for s in ["【待审】 x","\n【卡住】 x","plain result"]{assert!(stalled_line(s))}for s in ["","【交付】 x","【停：等用户】","【阻塞】 x"]{assert!(!stalled_line(s))}}
 #[test]fn exact_event_identity(){assert_eq!(id("a"),id("a"));assert_ne!(id("a"),id("b"));assert!(uuid::Uuid::parse_str(&id("a")).is_ok())}
 #[test]fn running_unknown_and_mismatched_rounds_are_not_idle(){let mut v=json!({"watch":{"enabled":true,"errorCode":null,"snapshot":{"turnId":"one"}},"externalBusy":false,"ownedTurnId":null,"latestTurn":{"turnId":"one","status":"completed","confirmedTerminal":true,"errorCode":null},"replies":[]});assert!(terminal(&v));v["externalBusy"]=json!(true);assert!(!terminal(&v));v["externalBusy"]=json!(false);v["latestTurn"]["turnId"]=json!("other");assert!(!terminal(&v));v["latestTurn"]["turnId"]=json!("one");v["replies"]=json!([{"status":"UNKNOWN"}]);assert!(!terminal(&v));}
 #[test]fn roster_members_resolve_dynamically_from_management_zones(){
  use router_core::store::{RouterStore,codex_watch::WatchSnapshot};
  use std::sync::{Arc,Mutex};
  let dir=tempfile::tempdir().unwrap();let root_dir=dir.path().to_string_lossy().to_string();
  let store=Arc::new(RouterStore::open_at(dir.path().join("router.db")).unwrap());
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let root_mgr_raw=uuid::Uuid::new_v4().to_string();
  let root_mgr=format!("antigravity:{root_mgr_raw}");
  let claude_mgr=format!("claude_code:{}",uuid::Uuid::new_v4());
  let exec_a_raw=uuid::Uuid::new_v4().to_string();
  let exec_a=format!("antigravity:{exec_a_raw}");
  let exec_b=uuid::Uuid::new_v4().to_string();
  let snap=WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
  for id in [&root_mgr,&exec_a,&exec_b]{store.enable_codex_watch(id,"fixture",&root_dir,&snap).unwrap();}
  for (key,native) in [(&root_mgr,&root_mgr_raw),(&exec_a,&exec_a_raw)]{
   store.register_managed_conversation(&router_core::store::managed_conversations::ManagedConversation{thread_id:key.clone(),provider:"ANTIGRAVITY".into(),native_id:native.clone(),cwd:root_dir.clone(),epoch:"test".into(),configuration:json!({})}).unwrap();
  }
  let z1=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"AGY Zone","managerId":root_mgr})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  let _z2=store.change_management_zone_with_desktop(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Root Zone","managerId":claude_mgr})).unwrap(),Some(&root_dir)).unwrap();
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":z1,"revision":1,"threadId":exec_a,"generation":1})).unwrap()).unwrap();
  let st=configure(&core,json!({"expectedRevision":0,"config":{"enabled":true,"rootThreadId":root_mgr,"escalationThreadId":claude_mgr,"members":[],"launcher":dir.path().join("启动看板.ps1").to_string_lossy(),"chainRoot":root_dir,"boardPort":10001,"chainPort":10002}})).unwrap();
  assert_eq!(st["memberSource"],"MANAGEMENT_ZONES");
  assert_eq!(st["effectiveMembers"],json!([exec_a]));
  // Swap execution line in zone roster without touching monitor config.
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":z1,"revision":2,"threadId":exec_b,"generation":1})).unwrap()).unwrap();
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"REMOVE","zoneId":z1,"revision":3,"threadId":exec_a})).unwrap()).unwrap();
  let st2=status(&core).unwrap();
  assert_eq!(st2["effectiveMembers"],json!([exec_b]));
 }
}
