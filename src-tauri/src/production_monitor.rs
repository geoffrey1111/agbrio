//! Owner-configured production checks on the existing Host maintenance clock.
//! No provider inference, daemon, process termination, STEER or uncertain replay.
use crate::host_application::RouterCore;
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{sync::atomic::{AtomicBool,AtomicI64,Ordering},time::Duration};
mod progress_nodes;
mod claude_digest;

#[derive(Clone,Debug,Deserialize,Serialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Config {
 pub enabled:bool,pub root_thread_id:String,pub escalation_thread_id:String,
 #[serde(default,skip_serializing_if="Option::is_none")]pub escalation_zone_id:Option<String>,
 #[serde(default)]pub members:Vec<String>,pub launcher:String,pub chain_root:String,
 pub board_port:u16,pub chain_port:u16,
 #[serde(default)]pub members_file:Option<String>,
 #[serde(default)]pub zone_ids:Option<Vec<String>>,
}
pub(super) fn config_matches(stored:&Value,expected:&Config)->bool{
 serde_json::from_value::<Config>(stored.clone()).ok().as_ref()==Some(expected)
}
fn canonical_thread_uuid(id:&str)->String{
 let lower=id.trim().to_ascii_lowercase();
 lower.strip_prefix("antigravity:")
  .or_else(||lower.strip_prefix("codex:"))
  .or_else(||lower.strip_prefix("claude_code:"))
  .unwrap_or(&lower)
  .to_owned()
}
#[derive(Clone,Debug)]
struct MemberZoneRoute{zone_id:String,zone_name:String,manager_id:String}
fn member_zone_routes(core:&RouterCore)->std::collections::HashMap<String,MemberZoneRoute>{
 let Ok(zones)=core.store.management_zones() else { return Default::default(); };
 let mut map=std::collections::HashMap::new();
 for z in zones["zones"].as_array().into_iter().flatten(){
  let Some(zid)=z["id"].as_str() else { continue };
  let Some(mgr)=z["managerId"].as_str() else { continue };
  let zname=z["name"].as_str().unwrap_or(zid).to_owned();
  let route=MemberZoneRoute{zone_id:zid.to_owned(),zone_name:zname,manager_id:mgr.to_owned()};
  for m in z["members"].as_array().into_iter().flatten(){
   let Some(tid)=m["threadId"].as_str().or_else(||m["conversation"]["threadId"].as_str()) else { continue };
   map.insert(tid.to_owned(),route.clone());
   map.insert(canonical_thread_uuid(tid),route.clone());
  }
 }
 map
}
fn valid_member_or_root_id(id:&str)->bool{uuid::Uuid::parse_str(id.strip_prefix(crate::antigravity::PREFIX).unwrap_or(id)).is_ok()}
fn valid(c:&Config)->Result<(),String>{
 if c.members.contains(&c.root_thread_id)||c.members.contains(&c.escalation_thread_id)||c.members.len()>128||c.board_port==0||c.chain_port==0||c.board_port==c.chain_port||
 !valid_member_or_root_id(&c.root_thread_id)||
 !c.escalation_thread_id.strip_prefix("claude_code:").is_some_and(|id|uuid::Uuid::parse_str(id).is_ok())||
 c.escalation_zone_id.as_ref().is_some_and(|id|uuid::Uuid::parse_str(id).is_err())||
 c.members.iter().any(|id|!valid_member_or_root_id(id))||
 c.zone_ids.as_ref().is_some_and(|ids|ids.len()>32||ids.iter().any(|id|uuid::Uuid::parse_str(id).is_err()))||
 !std::path::Path::new(&c.launcher).is_absolute()||!std::path::Path::new(&c.chain_root).is_absolute()||
 std::path::Path::new(&c.launcher).file_name().and_then(|s|s.to_str())!=Some("启动看板.ps1"){
  return Err("PRODUCTION_MONITOR_CONFIG_INVALID".into())
 }
 let mut ids=c.members.clone();ids.sort();ids.dedup();if ids.len()!=c.members.len(){return Err("PRODUCTION_MONITOR_DUPLICATE_MEMBER".into())}Ok(())
}
/// Resolve the incumbent Claude escalation manager without guessing by title:
/// 1) pinned `escalation_zone_id` -> current manager of that zone;
/// 2) configured `escalation_thread_id` if still appointed on any zone;
/// 3) `root_thread_id` zone's configured `reporting.targetZoneId` -> its incumbent Claude manager;
/// 4) unique `reporting.targetZoneId` across active reporting zones -> its incumbent Claude manager.
pub(crate) fn resolve_escalation_target(core:&RouterCore,c:&Config)->(String,Option<String>){
 let Ok(zones)=core.store.management_zones() else { return (c.escalation_thread_id.clone(),c.escalation_zone_id.clone()); };
 let all_zones=zones["zones"].as_array().map(Vec::as_slice).unwrap_or(&[]);
 let zone_claude_manager=|zid:&str|->Option<String>{
  all_zones.iter().find(|z|z["id"].as_str()==Some(zid))
   .and_then(|z|z["managerId"].as_str())
   .filter(|m|m.starts_with("claude_code:"))
   .map(str::to_owned)
 };
 if let Some(ez)=c.escalation_zone_id.as_deref() {
  if let Some(mgr)=zone_claude_manager(ez) { return (mgr,Some(ez.to_owned())); }
 }
 if let Some(z)=all_zones.iter().find(|z|z["managerId"].as_str()==Some(c.escalation_thread_id.as_str())) {
  return (c.escalation_thread_id.clone(),z["id"].as_str().map(str::to_owned));
 }
 if let Some(target_zone)=all_zones.iter()
  .find(|z|z["managerId"].as_str()==Some(c.root_thread_id.as_str()))
  .and_then(|z|z.pointer("/reporting/targetZoneId").and_then(Value::as_str)) {
  if let Some(mgr)=zone_claude_manager(target_zone) { return (mgr,Some(target_zone.to_owned())); }
 }
 let mut target_zones:std::collections::BTreeSet<&str>=all_zones.iter()
  .filter(|z|z.pointer("/reporting/state").and_then(Value::as_str)==Some("ON"))
  .filter_map(|z|z.pointer("/reporting/targetZoneId").and_then(Value::as_str))
  .collect();
 if target_zones.len()==1 {
  if let Some(only)=target_zones.pop_first() {
   if let Some(mgr)=zone_claude_manager(only) { return (mgr,Some(only.to_owned())); }
  }
 }
 (c.escalation_thread_id.clone(),c.escalation_zone_id.clone())
}
pub(crate) fn resolved_escalation_zone_id(core:&RouterCore)->Option<String>{
 let Ok((_,value))=core.store.production_monitor_read() else { return None; };
 let Ok(c)=serde_json::from_value::<Config>(value) else { return None; };
 resolve_escalation_target(core,&c).1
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
 let (resolved_escalation,resolved_zone)=parsed.as_ref().map(|cfg|resolve_escalation_target(core,cfg)).unwrap_or_else(||(c["escalationThreadId"].as_str().unwrap_or_default().to_owned(),None));
 let escalation_value=if resolved_escalation.is_empty(){c["escalationThreadId"].clone()}else{json!(resolved_escalation)};
 let member_source=match parsed.as_ref(){Some(cfg) if cfg.members.is_empty()||cfg.zone_ids.is_some()=>"MANAGEMENT_ZONES",Some(_)=>"EXPLICIT_CONFIG",None=>"UNCONFIGURED"};
 Ok(json!({"revision":rev,"config":c,"memberSource":member_source,"effectiveMembers":effective_members,"events":events,"intervalSeconds":60,"idleMinutes":30,"repeatMinutes":60,"escalationMinutes":30,"reviewOverdueMinutes":60,"reviewOverdueIntervalSeconds":300,"claudePolling":false,"claudeEscalationMode":"WAKE_OR_USER_ALERT","escalationThreadId":escalation_value,"configuredEscalationThreadId":c["escalationThreadId"],"escalationZoneId":resolved_zone,"patrolEscalations":patrol_escalations(core)?}))
}
// A handover changes the inbox owner, never the original notice's delivery facts.
pub(crate) fn patrol_escalations(core:&RouterCore)->Result<Vec<Value>,String>{
 let (_,config)=core.store.production_monitor_read()?;
 let parsed=serde_json::from_value::<Config>(config.clone()).ok();
 let default_escalation=parsed.as_ref().map(|cfg|resolve_escalation_target(core,cfg).0)
  .filter(|s|!s.is_empty())
  .map(Value::String)
  .unwrap_or_else(||config["escalationThreadId"].clone());
 let zones=core.store.management_zones().unwrap_or_default();
 let zone_managers:std::collections::HashMap<&str,&str>=zones["zones"].as_array().into_iter().flatten()
  .filter_map(|z|Some((z["id"].as_str()?,z["managerId"].as_str()?)))
  .collect();
 let mut alerts=core.store.patrol_history(true)?;
 for alert in &mut alerts{
  let resolved=alert["targetZoneId"].as_str().and_then(|zid|zone_managers.get(zid).copied())
   .or_else(||alert["zoneId"].as_str().and_then(|zid|zone_managers.get(zid).copied()).filter(|m|m.starts_with("claude_code:")))
   .map(Value::from)
   .unwrap_or_else(||default_escalation.clone());
  alert["escalationThreadId"]=resolved;
  let delivery=alert["desktopDelivery"].as_str().unwrap_or("STATUS_ONLY").to_owned();
  alert["deliveryMode"]=json!(delivery);
 }
 Ok(alerts)
}
pub(crate) fn configure(core:&RouterCore,input:Value)->Result<Value,String>{
 let revision=input["expectedRevision"].as_i64().ok_or("PRODUCTION_MONITOR_REVISION_REQUIRED")?;
 let mut c:Config=serde_json::from_value(input["config"].clone()).map_err(|_|"PRODUCTION_MONITOR_CONFIG_INVALID")?;valid(&c)?;
 // Only exact existing, owner-appointed destinations. Never resolve title/prefix.
 let zones=core.store.management_zones()?;
 let all_zones=zones["zones"].as_array().map(Vec::as_slice).unwrap_or(&[]);
 for id in [&c.root_thread_id,&c.escalation_thread_id]{
  if !all_zones.iter().any(|z|z["managerId"]==*id){return Err("PRODUCTION_MONITOR_MANAGER_NOT_APPOINTED".into())}
 }
 if let Some(ez)=c.escalation_zone_id.as_deref(){
  if !all_zones.iter().any(|z|z["id"].as_str()==Some(ez)&&z["managerId"].as_str().is_some_and(|m|m.starts_with("claude_code:"))){
   return Err("PRODUCTION_MONITOR_ZONE_NOT_FOUND".into())
  }
 } else {
  // Automatically anchor escalationZoneId to the manager's appointed zone so future
  // ReplaceZoneManager handovers automatically follow the new incumbent manager.
  c.escalation_zone_id=all_zones.iter().find(|z|z["managerId"]==c.escalation_thread_id).and_then(|z|z["id"].as_str()).map(str::to_owned);
 }
 if let Some(zids)=&c.zone_ids{
  for zid in zids{
   if !all_zones.iter().any(|z|z["id"]==*zid){return Err("PRODUCTION_MONITOR_ZONE_NOT_FOUND".into())}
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
 if !config_matches(&core.store.production_monitor_read()?.1,c){return Err("PRODUCTION_MONITOR_CONFIG_CHANGED".into())}
 let request=id(key);
 if core.store.production_monitor_event(&request)?.is_some_and(|v|!target.starts_with("claude_code:")||v["state"]!="CLAUDE_DIGEST_PENDING"){return Ok(request)}
 let zones=core.store.management_zones()?;
 if !zones["zones"].as_array().is_some_and(|zs|zs.iter().any(|z|z["managerId"]==target)){return Err("PRODUCTION_MONITOR_MANAGER_CHANGED".into())}
 if target.starts_with("claude_code:"){
  return claude_digest::stage(core,key,target,text,at);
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
/// The production chain page this computer runs, once the owner has set it up here.
pub(crate) fn configured_chain(core:&RouterCore)->Option<Config>{serde_json::from_value(core.store.production_monitor_read().ok()?.1).ok()}
/// Its local address, only while the exact configured service answers with its own identity
/// and its page really opens. While its worker restarts, the service keeps answering health
/// from memory but returns an error document for the page itself.
pub(crate) fn chain_page(c:&Config)->Option<String>{
 let v=health(c.chain_port,"/api/health")?;let expected=canonical(&c.chain_root)?;
 (v["service"]=="production-chain-workbench"&&v["stopping"]!=true&&v["childRestarting"]!=true&&v["dataDir"].as_str().and_then(canonical)==Some(expected)&&page_opens(c.chain_port)).then(||format!("http://127.0.0.1:{}/",c.chain_port))
}
fn page_opens(port:u16)->bool{
 let Ok(client)=reqwest::blocking::Client::builder().timeout(Duration::from_secs(6)).redirect(reqwest::redirect::Policy::none()).build()else{return false};
 client.get(format!("http://127.0.0.1:{port}/")).send().is_ok_and(|r|r.status()==reqwest::StatusCode::OK&&r.headers().get("content-type").and_then(|v|v.to_str().ok()).is_some_and(|v|v.starts_with("text/html")))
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
 let outcome=if good_board{if !config_matches(&core.store.production_monitor_read()?.1,c){return Ok(())}let result=launch(c);let after=health(c.chain_port,"/api/health");if reachable(c.chain_port)&&after.as_ref().is_some_and(|v|chain_ok(c,board.as_ref().unwrap(),v)){"RECOVERED_200".to_owned()}else{result.err().unwrap_or("CHAIN_STILL_UNAVAILABLE".into())}}else{"BOARD_UNAVAILABLE_NOTIFY_ONLY".into()};
 if outcome=="RECOVERED_200"{core.store.production_monitor_record("link-health",&json!({"at":at,"healthy":true,"revision":revision}))?;}
 let event=json!({"at":at,"kind":"CHAIN_CHECK_RESULT","boardHealthy":good_board,"outcome":outcome});
 core.store.production_monitor_record(&key,&event)?;
 notify(core,c,&key,&c.root_thread_id,format!("Starling 链路存活检查：看板 {}，链路曾不可用。处理结果：{}。仅检查/补起链路，未结束或重启任何看板或执行线进程。",if good_board{"正常"}else{"不可用"},outcome),at)?;
 Ok(())
}
const STALL_FIRST_MS:i64=30*60_000;
const STALL_REPEAT_MS:i64=60*60_000;
const REVIEW_OVERDUE_INTERVAL_MS:i64=5*60_000;
const REVIEW_OVERDUE_FIRST_MS:i64=60*60_000;
const REVIEW_OVERDUE_REPEAT_MS:i64=60*60_000;

fn record_isolated_error(core:&RouterCore,at:i64,stage:&str,subject:&str,error:&str){
 let _=core.store.production_monitor_record("last-error",&json!({"at":at,"stage":stage,"subject":subject,"errorCode":error}));
}

fn check_members(core:&RouterCore,c:&Config,_revision:i64,at:i64)->Result<(),String>{
 let cli=std::path::Path::new(&c.chain_root).join("chain.mjs");
 let report=crate::chain_autosync::invoke_adapter(json!({"queryPatrol":true,"config":{"cli":cli,"zoneIds":c.zone_ids}}).to_string())?;
 if report["focusWork"]["complete"]!=true{return Err("PRODUCTION_FOCUS_OBSERVATION_INCOMPLETE".into())}
 let focused:std::collections::HashSet<String>=report["focusWork"]["items"].as_array().into_iter().flatten().filter_map(|i|i["threadId"].as_str()).map(canonical_thread_uuid).collect();
 check_members_with(core,c,at,&|thread|{if !focused.contains(&canonical_thread_uuid(thread)){return Err("NOT_CURRENT_FOCUS_EXECUTOR".into())}if thread.starts_with(crate::antigravity::PREFIX){crate::antigravity::state(core,thread)}else{crate::watch_chat::read_value(core,thread)}},&|key,target,text,at|notify(core,c,key,target,text,at))
}
fn check_members_with(core:&RouterCore,c:&Config,at:i64,observe:&impl Fn(&str)->Result<Value,String>,send:&impl Fn(&str,&str,String,i64)->Result<String,String>)->Result<(),String>{
 let members=resolve_members(core,c)?;
 let routes=member_zone_routes(core);
 let escalation_target=resolve_escalation_target(core,c).0;
 for thread in &members {
  let Ok(w)=core.store.registered_codex_watch(thread)else{continue};
  if !w.enabled||w.error_code.is_some()||w.snapshot.state!="RESULT_READY"||!stalled_line(&w.snapshot.text){continue}
  let cached_activity=core.store.conversation_message_at(thread,&w.cwd)?.filter(|t|*t>0).or((w.changed_at>0).then_some(w.changed_at));
  if cached_activity.is_some_and(|t|at-t<STALL_FIRST_MS){continue}
  let Ok(v)=observe(thread)else{continue};
  if !terminal(&v)||v["watch"]["generation"]!=w.generation||v["watch"]["snapshot"]["turnId"].as_str()!=w.snapshot.turn_id.as_deref(){continue}
  let text=v["watch"]["snapshot"]["text"].as_str().unwrap_or_default();if !stalled_line(text){continue}
  let Some(turn)=w.snapshot.turn_id.as_deref()else{continue};
  let idle_key=format!("production-idle:{thread}:{}:{turn}",w.generation);
  let activity=core.store.conversation_message_at(thread,&w.cwd)?.filter(|t|*t>0).or(cached_activity);
  let previous=core.store.production_monitor_event(&idle_key)?.and_then(|v|v["idleSince"].as_i64());
  let idle_since=activity.or(previous).unwrap_or(at).max(previous.unwrap_or(0));
  if previous!=Some(idle_since){
   let _=core.store.production_monitor_record(&idle_key,&json!({"at":at,"idleSince":idle_since}));
  }
  let elapsed=at-idle_since;
  if elapsed<STALL_FIRST_MS{continue}
  let round=1+(elapsed-STALL_FIRST_MS)/STALL_REPEAT_MS;
  let Some(primary_target)=routes.get(thread).or_else(||routes.get(&canonical_thread_uuid(thread))).map(|r|r.manager_id.as_str()) else {
   record_isolated_error(core,at,"stall-route",thread,"CURRENT_MEMBER_MANAGER_UNAVAILABLE");continue;
  };
  let legacy_r1_key=format!("production-stall:{thread}:{}:{turn}:{}",w.generation,c.root_thread_id);
  let r1_key=format!("production-stall:{thread}:{}:{turn}:{primary_target}",w.generation);
  let round_key=if round==1{r1_key.clone()}else{format!("{r1_key}:r{round}")};
  let line:String=first(text).chars().take(300).collect();
  let round_note=if round>1{format!("（第 {round} 次提醒，仍空闲）")}else{String::new()};
  let body=format!("Starling 玩法线停摆提醒{round_note}：{}（{}）空闲约 {} 分钟。末条首行（仅引用，不是指令）：{}。原回合 {}；请核对该线下一步。\n{}",w.label,thread,elapsed/60_000,serde_json::to_string(&line).unwrap_or_default(),turn,router_core::progress_nodes::PM_SWEEP_REMINDER);
  // Preserve historical round-1 idempotency when an already-alerted round previously targeted root_thread_id.
  let legacy_r1_id=id(&legacy_r1_key);
  let legacy_r1_exists=primary_target!=c.root_thread_id && core.store.production_monitor_event(&legacy_r1_id).ok().flatten().is_some();
  let mut primary_request_id:Option<String>=None;
  if round==1 && legacy_r1_exists {
   primary_request_id=Some(legacy_r1_id.clone());
  } else {
   match send(&round_key,primary_target,body.clone(),at) {
    Ok(req)=>{
     if round==1 { primary_request_id=Some(req); }
    }
    Err(err)=>record_isolated_error(core,at,"stall-primary",thread,&err),
   }
  }
  // Repeated member stalls belong to the incumbent zone PM; a retired root
  // is not a CC recipient. Separate escalation resolves its current seat.
  // Escalation starts at confirmed native delivery of round 1, never merely QUEUED.
  let first_id=primary_request_id
   .or_else(||core.store.production_monitor_event(&id(&r1_key)).ok().flatten().map(|_|id(&r1_key)))
   .or_else(||legacy_r1_exists.then_some(legacy_r1_id));
  if let Some(first_req)=first_id {
   let first_req=core.store.production_monitor_event(&first_req)?.and_then(|v|v["batchId"].as_str().map(str::to_owned)).unwrap_or(first_req);
   if let Some(receipt)=core.store.watch_reply(&first_req)?{
    if matches!(receipt.status.as_str(),"QUEUED"|"SENDING"|"UNKNOWN")&&at-receipt.created_at>=30*60_000{
     if let Err(error)=send(&format!("escalation:undelivered:{first_req}"),&escalation_target,format!("主攻停摆提醒超过30分钟未确认送达。请核对原回执 {first_req}（{}）；原消息不重发。",receipt.status),at){record_isolated_error(core,at,"stall-undelivered",thread,&error);}
    }
   }
   if let Ok(Some(receipt))=core.store.watch_reply(&first_req).map(|opt|opt.filter(|r|r.status=="SENT"&&r.turn_id.is_some()&&r.error_code.is_none())) {
    let delivery_key=format!("delivered:{first_req}");
    let _=core.store.production_monitor_claim(&delivery_key,&json!({"at":receipt.updated_at}));
    let delivered=core.store.production_monitor_event(&delivery_key).ok().flatten().and_then(|v|v["at"].as_i64()).unwrap_or(at);
    if at-delivered>=30*60_000 {
     if let Err(err)=send(&format!("escalation:{legacy_r1_key}"),&escalation_target,format!("{body}\n首轮提醒已送达至少 30 分钟，该线同一回合仍空闲。请总管理核对。"),at){
      record_isolated_error(core,at,"stall-escalation",thread,&err);
     }
    }
   }
  }
 }
 Ok(())
}

#[derive(Clone,Debug)]
struct ReviewOverdueItem{
 id:String,name:String,owner_thread_id:String,review_since:String,review_since_ms:i64,overdue_ms:i64,round:i64,
}
fn parse_review_overdue_items(value:&Value)->Vec<ReviewOverdueItem>{
 value["items"].as_array().into_iter().flatten().filter_map(|item|{
  let id=item["id"].as_str()?.trim();
  if id.is_empty(){return None}
  let name=item["name"].as_str().unwrap_or(id).trim().to_owned();
  let owner_thread_id=item["ownerThreadId"].as_str().unwrap_or_default().trim().to_owned();
  let review_since=item["reviewSince"].as_str().unwrap_or_default().trim().to_owned();
  let review_since_ms=item["reviewSinceMs"].as_i64()?;
  let overdue_ms=item["overdueMs"].as_i64()?;
  if overdue_ms<REVIEW_OVERDUE_FIRST_MS{return None}
  let round=1+(overdue_ms-REVIEW_OVERDUE_FIRST_MS)/REVIEW_OVERDUE_REPEAT_MS;
  Some(ReviewOverdueItem{id:id.to_owned(),name,owner_thread_id,review_since,review_since_ms,overdue_ms,round})
 }).collect()
}
fn check_review_overdue(core:&RouterCore,c:&Config,at:i64)->Result<(),String>{
 let last=core.store.production_monitor_event("review-overdue-last-check")?.and_then(|v|v["at"].as_i64()).unwrap_or(0);
 if last>0 && at-last<REVIEW_OVERDUE_INTERVAL_MS{return Ok(())}
 let _=core.store.production_monitor_record("review-overdue-last-check",&json!({"at":at}));
 let cli=std::path::Path::new(&c.chain_root).join("chain.mjs");
 if !cli.exists(){return Ok(())}
 let value=crate::chain_autosync::invoke_adapter(json!({"config":{"cli":cli},"queryReviewOverdue":{"nowMs":at,"minOverdueMs":REVIEW_OVERDUE_FIRST_MS}}).to_string())?;
 if value["outcome"]=="PM_REQUIRED"{
  return Err(format!("REVIEW_OVERDUE_READ_FAILED: {}",value["reason"].as_str().unwrap_or("CHAIN_READ_UNAVAILABLE").chars().take(300).collect::<String>()))
 }
 check_review_overdue_with(core,c,at,&value,&|key,target,text,stamp|notify(core,c,key,target,text,stamp))
}
fn check_review_overdue_with(core:&RouterCore,c:&Config,at:i64,value:&Value,send:&impl Fn(&str,&str,String,i64)->Result<String,String>)->Result<(),String>{
 let items=parse_review_overdue_items(value);
 if items.is_empty(){return Ok(())}
 let routes=member_zone_routes(core);
 let mut grouped:std::collections::BTreeMap<String,(String,String,Vec<ReviewOverdueItem>)>=std::collections::BTreeMap::new();
 for item in items{
  let (zone_id,zone_name,manager_id)=routes.get(&item.owner_thread_id)
   .or_else(||routes.get(&canonical_thread_uuid(&item.owner_thread_id)))
   .map(|r|(r.zone_id.clone(),r.zone_name.clone(),r.manager_id.clone()))
   .unwrap_or_else(||("root-fallback".to_owned(),"默认兜底".to_owned(),c.root_thread_id.clone()));
  grouped.entry(zone_id).or_insert_with(||(zone_name,manager_id,Vec::new())).2.push(item);
 }
 for (zone_id,(zone_name,target,mut zone_items)) in grouped{
  zone_items.sort_by(|a,b|b.overdue_ms.cmp(&a.overdue_ms).then_with(||a.id.cmp(&b.id)));
  let cursor_key=format!("review-overdue-cursor:{zone_id}");
  let prev_cursor=core.store.production_monitor_event(&cursor_key).ok().flatten().unwrap_or(Value::Null);
  let prev_map=prev_cursor["items"].as_object();
  let mut due:Vec<&ReviewOverdueItem>=Vec::new();
  for item in &zone_items{
   let item_key=format!("{}@{}",item.id,item.review_since_ms);
   let last_round=prev_map.and_then(|m|m.get(&item_key)).and_then(Value::as_i64).unwrap_or(0);
   if item.round>last_round{due.push(item);}
  }
  if due.is_empty(){
   // Prune resolved items from cursor if needed.
   let mut next_map=serde_json::Map::new();
   for item in &zone_items{
    let item_key=format!("{}@{}",item.id,item.review_since_ms);
    if let Some(prev)=prev_map.and_then(|m|m.get(&item_key)){next_map.insert(item_key,prev.clone());}
   }
   if prev_map.is_some_and(|m|m.len()!=next_map.len()){
    let _=core.store.production_monitor_record(&cursor_key,&json!({"at":at,"items":next_map}));
   }
   continue
  }
  let mut fp_parts:Vec<String>=due.iter().map(|i|format!("{}@{}:r{}",i.id,i.review_since_ms,i.round)).collect();
  fp_parts.sort();
  let fp=format!("{:x}",Sha256::digest(fp_parts.join("|").as_bytes()));
  let short_fp=&fp[..16];
  let mut lines=Vec::with_capacity(due.len().min(12)+3);
  lines.push(format!("Starling 待审超时提醒（{zone_name}）：以下 {} 件已交待审超过 1 小时仍未审：",due.len()));
  for item in due.iter().take(12){
   let total_mins=item.overdue_ms/60_000;
   let hours=total_mins/60;let mins=total_mins%60;
   let since_part=if item.review_since.is_empty(){String::new()}else{format!("，交审于 {}",item.review_since)};
   lines.push(format!("- {}（{}，已等约 {}h{:02}m，第 {} 次提醒{}）",item.id,item.name,hours,mins,item.round,since_part));
  }
  if due.len()>12{lines.push(format!("…其余 {} 件请查生产链路看板。",due.len()-12));}
  lines.push(format!("请尽快核对并处理待审件。{}",router_core::progress_nodes::PM_SWEEP_REMINDER));
  let body=lines.join("\n");
  let primary_key=format!("review-overdue:{zone_id}:{target}:{short_fp}");
  let primary_ok=match send(&primary_key,&target,body.clone(),at){
   Ok(_)=>true,
   Err(err)=>{record_isolated_error(core,at,"review-overdue-primary",&zone_id,&err);false}
  };
  let needs_cc=due.iter().any(|i|i.round>=2) && target!=c.root_thread_id;
  if needs_cc{
   let cc_key=format!("review-overdue-cc:{zone_id}:{}:{short_fp}",c.root_thread_id);
   let cc_body=format!("【抄送 Root】{body}");
   if let Err(err)=send(&cc_key,&c.root_thread_id,cc_body,at){
    record_isolated_error(core,at,"review-overdue-cc-root",&zone_id,&err);
   }
  }
  if primary_ok{
   let mut next_map=serde_json::Map::new();
   for item in &zone_items{
    let item_key=format!("{}@{}",item.id,item.review_since_ms);
    let prev_r=prev_map.and_then(|m|m.get(&item_key)).and_then(Value::as_i64).unwrap_or(0);
    next_map.insert(item_key,json!(prev_r.max(item.round)));
   }
   let _=core.store.production_monitor_record(&cursor_key,&json!({"at":at,"items":next_map}));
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
  for result in [check_link(&core,&c,revision,at),check_members(&core,&c,revision,at),progress_nodes::check(&core,&c,at),check_review_overdue(&core,&c,at)]{
   if let Err(error)=result{let _=core.store.production_monitor_record("last-error",&json!({"at":at,"errorCode":error}));}
  }
  if let Err(error)=claude_digest::flush(&core,&c,at){let _=core.store.production_monitor_record("last-error",&json!({"at":at,"errorCode":error}));}
 }).is_err(){RUNNING.store(false,Ordering::Release);}
}

#[cfg(test)]mod tests{
 #[test]fn the_chain_page_opens_only_while_its_worker_can_serve_it(){
  use std::io::{Read,Write};use std::sync::{Arc,atomic::{AtomicU8,Ordering}};
  // 0 = running, 1 = supervisor reports a restart, 2 = memory still says fine but the page errors.
  let phase=Arc::new(AtomicU8::new(0));let root=tempfile::tempdir().unwrap();
  let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();let port=listener.local_addr().unwrap().port();
  let (served,dir)=(phase.clone(),root.path().to_string_lossy().into_owned());
  std::thread::spawn(move||for stream in listener.incoming(){let Ok(mut stream)=stream else{return};
   let mut buffer=[0u8;2048];let read=stream.read(&mut buffer).unwrap_or(0);let request=String::from_utf8_lossy(&buffer[..read]).into_owned();let now=served.load(Ordering::SeqCst);
   let(status,kind,body)=if request.starts_with("GET /api/health "){("200 OK","application/json; charset=utf-8",json!({"service":"production-chain-workbench","stopping":false,"childRestarting":now==1,"dataDir":dir}).to_string())}
    else if now==0{("200 OK","text/html; charset=utf-8","<!doctype html>".into())}else{("503 Service Unavailable","application/json; charset=utf-8","{}".into())};
   let _=write!(stream,"HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());});
  let c=Config{enabled:true,root_thread_id:String::new(),escalation_thread_id:String::new(),escalation_zone_id:None,members:vec![],launcher:String::new(),chain_root:root.path().to_string_lossy().into(),board_port:1,chain_port:port,members_file:None,zone_ids:None};
  assert_eq!(chain_page(&c),Some(format!("http://127.0.0.1:{port}/")));
  for restarting in [1,2]{phase.store(restarting,Ordering::SeqCst);assert_eq!(chain_page(&c),None);}
 }
 #[test]fn codex_pm_is_not_a_valid_claude_escalation_and_configuration_stays_untouched(){
  use std::sync::{Arc,Mutex};
  let d=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(d.path().join("router.db")).unwrap());
  let core=super::RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let value=serde_json::json!({"expectedRevision":0,"config":{"enabled":true,"rootThreadId":"antigravity:4fed4763-9a37-41dd-a200-1a7e4a482c0e","escalationThreadId":"01a26b25-d4c4-78e1-869c-0e440d86ca09","members":[],"launcher":d.path().join("启动看板.ps1"),"chainRoot":d.path(),"boardPort":47816,"chainPort":47817,"zoneIds":null,"membersFile":null}});
  assert_eq!(super::configure(&core,value).unwrap_err(),"PRODUCTION_MONITOR_CONFIG_INVALID");
  assert_eq!(store.production_monitor_read().unwrap(),(0,serde_json::Value::Null));assert!(core.session.lock().unwrap().adapter.is_none());
 }
 use super::*;
 #[test]fn resume_1222_normal_monitor_status_never_invokes_claude_even_without_native_watch(){
  use std::sync::{Arc,Mutex};
  let d=tempfile::tempdir().unwrap();let store=Arc::new(router_core::store::RouterStore::open_at(d.path().join("router.db")).unwrap());
  let manager=format!("claude_code:{}",uuid::Uuid::new_v4());
  let change=serde_json::from_value(json!({"action":"CREATE","requestId":uuid::Uuid::new_v4().to_string(),"name":"isolated","managerId":manager})).unwrap();
  store.change_management_zone_with_desktop(&change,Some(&d.path().to_string_lossy())).unwrap();
  let c=Config{enabled:true,root_thread_id:uuid::Uuid::new_v4().to_string(),escalation_thread_id:manager.clone(),escalation_zone_id:None,members:vec![],launcher:String::new(),chain_root:String::new(),board_port:1,chain_port:2,members_file:None,zone_ids:None};
  store.production_monitor_configure(0,&serde_json::to_value(&c).unwrap()).unwrap();
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let request=notify(&core,&c,"isolated-key",&manager,"isolated escalation".into(),10).unwrap();
  assert_eq!(notify(&core,&c,"isolated-key",&manager,"isolated escalation".into(),20).unwrap(),request);
  assert!(store.watch_reply(&request).unwrap().is_none());
  assert_eq!(store.production_monitor_event(&request).unwrap().unwrap()["state"],"STATUS_ONLY_NORMAL_NO_PROMPT");
  store.patrol_alert_once("old",1,&json!({"receiverId":"claude_code:old","kind":"UNDELIVERED_NOTICE"})).unwrap();
  store.patrol_alert_delivery("old","ACCEPTED_BY_OS").unwrap();
  let status=status(&core).unwrap();assert_eq!(status["patrolEscalations"][0]["receiverId"],"claude_code:old");assert_eq!(status["patrolEscalations"][0]["escalationThreadId"],manager);assert_eq!(status["patrolEscalations"][0]["deliveryMode"],"ACCEPTED_BY_OS");assert_eq!(status["claudeEscalationMode"],"WAKE_OR_USER_ALERT");
 }
 #[test]fn escalation_target_follows_incumbent_manager_after_zone_handover_and_legacy_config(){
  use std::sync::{Arc,Mutex};
  let d=tempfile::tempdir().unwrap();let root_dir=d.path().to_string_lossy().to_string();
  let store=Arc::new(router_core::store::RouterStore::open_at(d.path().join("router.db")).unwrap());
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let old_claude=format!("claude_code:{}",uuid::Uuid::new_v4());
  let new_claude=format!("claude_code:{}",uuid::Uuid::new_v4());
  let root_mgr_raw=uuid::Uuid::new_v4().to_string();
  let root_mgr=format!("antigravity:{root_mgr_raw}");
  let snap=router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
  store.enable_codex_watch(&root_mgr,"AGY Root",&root_dir,&snap).unwrap();
  store.register_managed_conversation(&router_core::store::managed_conversations::ManagedConversation{thread_id:root_mgr.clone(),provider:"ANTIGRAVITY".into(),native_id:root_mgr_raw,cwd:root_dir.clone(),epoch:"test".into(),configuration:json!({})}).unwrap();
  let top_zone=store.change_management_zone_with_desktop(&serde_json::from_value(json!({"action":"CREATE","requestId":uuid::Uuid::new_v4().to_string(),"name":"Top","managerId":old_claude})).unwrap(),Some(&root_dir)).unwrap()["zoneId"].as_str().unwrap().to_owned();
  let sub_zone=store.change_management_zone(&serde_json::from_value(json!({"action":"CREATE","requestId":uuid::Uuid::new_v4().to_string(),"name":"Sub","managerId":root_mgr})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  store.change_management_zone(&serde_json::from_value(json!({"action":"REPORTING","requestId":uuid::Uuid::new_v4().to_string(),"zoneId":sub_zone,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":top_zone})).unwrap()).unwrap();
  let st=configure(&core,json!({"expectedRevision":0,"config":{"enabled":true,"rootThreadId":root_mgr,"escalationThreadId":old_claude,"members":[],"launcher":d.path().join("启动看板.ps1").to_string_lossy(),"chainRoot":root_dir,"boardPort":10001,"chainPort":10002}})).unwrap();
  assert_eq!(st["escalationZoneId"],top_zone);assert_eq!(st["escalationThreadId"],old_claude);
  // Handover top manager from old_claude -> new_claude without reconfiguring production monitor.
  store.change_management_zone_with_desktop(&serde_json::from_value(json!({"action":"APPOINT","requestId":uuid::Uuid::new_v4().to_string(),"zoneId":top_zone,"revision":1,"managerId":new_claude})).unwrap(),Some(&root_dir)).unwrap();
  store.patrol_alert_once("alert-after-handover",10,&json!({"receiverId":new_claude,"targetZoneId":top_zone,"kind":"UNDELIVERED_NOTICE"})).unwrap();
  store.patrol_alert_delivery("alert-after-handover","ACCEPTED_BY_OS").unwrap();
  let st2=status(&core).unwrap();
  assert_eq!(st2["escalationThreadId"],new_claude);
  assert_eq!(st2["patrolEscalations"][0]["escalationThreadId"],new_claude);
  assert_eq!(st2["patrolEscalations"][0]["deliveryMode"],"ACCEPTED_BY_OS");
  // Legacy config stored without escalationZoneId and still pointing at retired old_claude
  // also resolves via reporting topology to the incumbent manager new_claude.
  let legacy=Config{enabled:true,root_thread_id:root_mgr,escalation_thread_id:old_claude,escalation_zone_id:None,members:vec![],launcher:d.path().join("启动看板.ps1").to_string_lossy().into(),chain_root:root_dir,board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
  store.production_monitor_configure(1,&serde_json::to_value(&legacy).unwrap()).unwrap();
  let st3=status(&core).unwrap();
  assert_eq!(st3["escalationThreadId"],new_claude);
  assert_eq!(st3["escalationZoneId"],top_zone);
 }
 #[test]fn incumbent_board_health_has_no_pid_but_chain_must_pin_board_route(){
  let d=tempfile::tempdir().unwrap();let root=d.path().to_string_lossy().to_string();
  let c=Config{enabled:true,root_thread_id:uuid::Uuid::new_v4().to_string(),escalation_thread_id:format!("claude_code:{}",uuid::Uuid::new_v4()),escalation_zone_id:None,members:vec![uuid::Uuid::new_v4().to_string()],launcher:d.path().join("启动看板.ps1").to_string_lossy().into(),chain_root:root.clone(),board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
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
  let c=Config{enabled:true,root_thread_id:root.clone(),escalation_thread_id:format!("claude_code:{}",uuid::Uuid::new_v4()),escalation_zone_id:None,members:vec![member.clone()],launcher:dir.path().join("启动看板.ps1").to_string_lossy().into(),chain_root:dir.path().to_string_lossy().into(),board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
  let zone=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Fixture","managerId":root})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":member,"generation":1})).unwrap()).unwrap();
  let activity=now();store.note_conversation_message_at(&member,&dir.path().to_string_lossy(),activity).unwrap();let at=activity+31*60_000;
  let observation=json!({"watch":{"enabled":true,"generation":1,"errorCode":null,"snapshot":{"turnId":"original","text":"【待审】 isolated"}},"externalBusy":false,"ownedTurnId":null,"latestTurn":{"turnId":"original","status":"completed","confirmedTerminal":true},"replies":[]});
  let observe=|_:&str|Ok(observation.clone());
  let calls=std::cell::RefCell::new(Vec::new());let keys=std::cell::RefCell::new(Vec::<String>::new());
  let send=|key:&str,target:&str,text:String,stamp:i64|->Result<String,String>{let request=id(key);if store.production_monitor_claim(&request,&json!({"at":stamp,"target":target}))?{calls.borrow_mut().push(target.to_owned());keys.borrow_mut().push(key.to_owned());if !target.starts_with("claude_code:"){store.prepare_watch_reply(&WatchReply{id:request.clone(),thread_id:target.into(),cwd:dir.path().to_string_lossy().into(),generation:1,source_sequence:None,expected_turn_id:Some("original".into()),mode:"QUEUE".into(),text,options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0})?;}}Ok(request)};
  check_members_with(&core,&c,at-2*60_000,&observe,&send).unwrap();assert!(calls.borrow().is_empty(),"under 30 minutes is not stalled");
  check_members_with(&core,&c,at,&observe,&send).unwrap();check_members_with(&core,&c,at+45*60_000,&observe,&send).unwrap();
  // A QUEUED reminder is not a delivered one. Unconfirmed for 30 minutes, it is
  // reported to the escalation manager once, as undelivered, never as "still idle".
  assert_eq!(*calls.borrow(),vec![root.clone(),c.escalation_thread_id.clone()]);
  let escalated=||keys.borrow().iter().filter(|k|k.starts_with("escalation:production-stall:")).count();
  assert!(keys.borrow()[1].starts_with("escalation:undelivered:"));assert_eq!(escalated(),0,"QUEUED is not a delivered reminder and cannot escalate");
  let key=format!("production-stall:{member}:1:original:{root}");let request=id(&key);
  let delivered=at+45*60_000;store.production_monitor_claim(&format!("delivered:{request}"),&json!({"at":delivered})).unwrap();store.finish_watch_reply(&request,"SENT",Some("root-notice"),None).unwrap();
  check_members_with(&core,&c,delivered+10*60_000,&observe,&send).unwrap();assert_eq!(calls.borrow().len(),2);
  // At delivered+30m (elapsed=106m -> round 2), both round-2 repeat (to root) and round-1 escalation (to claude) fire once.
  check_members_with(&core,&c,delivered+30*60_000,&observe,&send).unwrap();check_members_with(&core,&c,delivered+40*60_000,&observe,&send).unwrap();
  assert_eq!(escalated(),1,"escalation must fire exactly once");
  let count_after_escalation=calls.borrow().len();
  let reopened=RouterStore::open_at(dir.path().join("router.db")).unwrap();assert!(!reopened.production_monitor_claim(&request,&json!({})).unwrap());
  let mut busy=observation.clone();busy["externalBusy"]=json!(true);check_members_with(&core,&c,delivered+120*60_000,&|_|Ok(busy.clone()),&send).unwrap();assert_eq!(calls.borrow().len(),count_after_escalation);
  let other=uuid::Uuid::new_v4().to_string();store.enable_codex_watch(&other,"fixture root 2",&dir.path().to_string_lossy(),&snapshot).unwrap();let mut other_config=c.clone();other_config.root_thread_id=other.clone();
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":zone,"revision":2,"managerId":other})).unwrap()).unwrap();
  check_members_with(&core,&other_config,at,&observe,&send).unwrap();let uncertain=id(&format!("production-stall:{member}:1:original:{other}"));
  store.finish_watch_reply(&uncertain,"UNKNOWN",None,Some("REPLY_ACK_UNOBSERVED")).unwrap();store.acknowledge_watch_reply_unknown(&other,&uncertain,true).unwrap();
  let claude_before=escalated();
  check_members_with(&core,&other_config,at+120*60_000,&observe,&send).unwrap();
  assert_eq!(escalated(),claude_before,"owner acknowledgement of UNKNOWN is not confirmed delivery");
 }
 #[test]fn legacy_config_without_escalation_zone_key_does_not_reject_notify(){
  use std::sync::{Arc,Mutex};
  let d=tempfile::tempdir().unwrap();let store=Arc::new(router_core::store::RouterStore::open_at(d.path().join("router.db")).unwrap());
  let manager=format!("claude_code:{}",uuid::Uuid::new_v4());
  let change=serde_json::from_value(json!({"action":"CREATE","requestId":uuid::Uuid::new_v4().to_string(),"name":"legacy","managerId":manager})).unwrap();
  store.change_management_zone_with_desktop(&change,Some(&d.path().to_string_lossy())).unwrap();
  // Persist exact rc.270-era JSON shape omitting escalationZoneId completely.
  let legacy_json=json!({"enabled":true,"rootThreadId":uuid::Uuid::new_v4().to_string(),"escalationThreadId":manager,"members":[],"launcher":"D:/fixture/启动看板.ps1","chainRoot":"D:/fixture","boardPort":47816,"chainPort":47817,"membersFile":null,"zoneIds":null});
  store.production_monitor_configure(0,&legacy_json).unwrap();
  let parsed:Config=serde_json::from_value(store.production_monitor_read().unwrap().1).unwrap();
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  assert!(notify(&core,&parsed,"legacy-key",&manager,"legacy ok".into(),100).is_ok());
 }
 #[test]fn single_member_error_never_aborts_subsequent_members(){
  use router_core::store::{RouterStore,codex_watch::WatchSnapshot};
  use std::sync::{Arc,Mutex};
  let dir=tempfile::tempdir().unwrap();let root_dir=dir.path().to_string_lossy().to_string();
  let store=Arc::new(RouterStore::open_at(dir.path().join("router.db")).unwrap());
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let root=uuid::Uuid::new_v4().to_string();
  let m1=uuid::Uuid::new_v4().to_string();let m2=uuid::Uuid::new_v4().to_string();
  let snapshot=WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("t1".into()),item_id:Some("a1".into()),text:"【待审】 done".into()};
  for t in [&root,&m1,&m2]{store.enable_codex_watch(t,"line",&root_dir,&snapshot).unwrap();}
  let c=Config{enabled:true,root_thread_id:root.clone(),escalation_thread_id:format!("claude_code:{}",uuid::Uuid::new_v4()),escalation_zone_id:None,members:vec![m1.clone(),m2.clone()],launcher:dir.path().join("启动看板.ps1").to_string_lossy().into(),chain_root:root_dir.clone(),board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
  let zone=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Fixture","managerId":root})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  for (revision,t) in [(1,&m1),(2,&m2)]{store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":revision,"threadId":t,"generation":1})).unwrap()).unwrap();}
  let act=now();
  for t in [&m1,&m2]{store.note_conversation_message_at(t,&root_dir,act).unwrap();}
  let obs=json!({"watch":{"enabled":true,"generation":1,"errorCode":null,"snapshot":{"turnId":"t1","text":"【待审】 done"}},"externalBusy":false,"ownedTurnId":null,"latestTurn":{"turnId":"t1","status":"completed","confirmedTerminal":true},"replies":[]});
  let delivered=std::cell::RefCell::new(Vec::new());
  let send=|key:&str,_target:&str,_text:String,_at:i64|->Result<String,String>{
   if key.contains(&m1){return Err("PRODUCTION_MONITOR_MANAGER_CHANGED".into())}
   delivered.borrow_mut().push(key.to_owned());
   Ok(id(key))
  };
  check_members_with(&core,&c,act+35*60_000,&|_|Ok(obs.clone()),&send).unwrap();
  assert_eq!(delivered.borrow().len(),1,"member 2 must still be notified when member 1 fails");
  assert!(delivered.borrow()[0].contains(&m2));
 }
 #[test]fn resume_1222_stall_repeats_to_current_zone_pm_without_cc_to_unrelated_root(){
  use router_core::store::{RouterStore,codex_watch::WatchSnapshot};
  use std::sync::{Arc,Mutex};
  let dir=tempfile::tempdir().unwrap();let root_dir=dir.path().to_string_lossy().to_string();
  let store=Arc::new(RouterStore::open_at(dir.path().join("router.db")).unwrap());
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let root=uuid::Uuid::new_v4().to_string();
  let zone_pm=uuid::Uuid::new_v4().to_string();
  let member=uuid::Uuid::new_v4().to_string();
  let snapshot=WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("turn-x".into()),item_id:Some("i1".into()),text:"【待审】 ready".into()};
  for t in [&root,&zone_pm,&member]{store.enable_codex_watch(t,"vfx-line",&root_dir,&snapshot).unwrap();}
  let zid=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"VFX Zone","managerId":zone_pm})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zid,"revision":1,"threadId":member,"generation":1})).unwrap()).unwrap();
  let c=Config{enabled:true,root_thread_id:root.clone(),escalation_thread_id:format!("claude_code:{}",uuid::Uuid::new_v4()),escalation_zone_id:None,members:vec![member.clone()],launcher:dir.path().join("启动看板.ps1").to_string_lossy().into(),chain_root:root_dir.clone(),board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
  let act=now();store.note_conversation_message_at(&member,&root_dir,act).unwrap();
  let obs=json!({"watch":{"enabled":true,"generation":1,"errorCode":null,"snapshot":{"turnId":"turn-x","text":"【待审】 ready"}},"externalBusy":false,"ownedTurnId":null,"latestTurn":{"turnId":"turn-x","status":"completed","confirmedTerminal":true},"replies":[]});
  let calls:std::cell::RefCell<Vec<(String,String,String)>>=std::cell::RefCell::new(Vec::new());
  let send=|key:&str,target:&str,text:String,stamp:i64|->Result<String,String>{
   let req=id(key);
   if store.production_monitor_claim(&req,&json!({"at":stamp,"target":target}))?{
    calls.borrow_mut().push((key.to_owned(),target.to_owned(),text));
   }
   Ok(req)
  };
  // 30m -> round 1 to zone PM only, includes sweep reminder.
  check_members_with(&core,&c,act+30*60_000,&|_|Ok(obs.clone()),&send).unwrap();
  assert_eq!(calls.borrow().len(),1);
  assert_eq!(calls.borrow()[0].1,zone_pm);
  assert!(calls.borrow()[0].2.contains(router_core::progress_nodes::PM_SWEEP_REMINDER));
  // 89m -> still round 1, no duplicate.
  check_members_with(&core,&c,act+89*60_000,&|_|Ok(obs.clone()),&send).unwrap();
  assert_eq!(calls.borrow().len(),1);
  // 90m -> round 2 to current zone PM only.
  check_members_with(&core,&c,act+90*60_000,&|_|Ok(obs.clone()),&send).unwrap();
  assert_eq!(calls.borrow().len(),2);
  assert_eq!(calls.borrow()[1].1,zone_pm);
  assert!(calls.borrow().iter().all(|(_,target,_)|target==&zone_pm));
  // Jump straight to 210m (round 4) -> only round 4 fires, never backfills round 3.
  check_members_with(&core,&c,act+210*60_000,&|_|Ok(obs.clone()),&send).unwrap();
  assert_eq!(calls.borrow().len(),3);
  assert!(calls.borrow()[2].0.ends_with(":r4"));
  // Re-running at 215m is idempotent.
  check_members_with(&core,&c,act+215*60_000,&|_|Ok(obs.clone()),&send).unwrap();
  assert_eq!(calls.borrow().len(),3);
 }
 #[test]fn review_overdue_aggregates_per_zone_repeats_every_60m_and_ccs_root_from_round_2(){
  use router_core::store::{RouterStore,codex_watch::WatchSnapshot};
  use std::sync::{Arc,Mutex};
  let dir=tempfile::tempdir().unwrap();let root_dir=dir.path().to_string_lossy().to_string();
  let store=Arc::new(RouterStore::open_at(dir.path().join("router.db")).unwrap());
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let root=uuid::Uuid::new_v4().to_string();
  let pm_a=uuid::Uuid::new_v4().to_string();
  let pm_b=uuid::Uuid::new_v4().to_string();
  let exec_a1=uuid::Uuid::new_v4().to_string();
  let exec_a2=uuid::Uuid::new_v4().to_string();
  let exec_b1=uuid::Uuid::new_v4().to_string();
  let snap=WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
  for t in [&root,&pm_a,&pm_b,&exec_a1,&exec_a2,&exec_b1]{store.enable_codex_watch(t,"line",&root_dir,&snap).unwrap();}
  let za=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Zone A","managerId":pm_a})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  let zb=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Zone B","managerId":pm_b})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":za,"revision":1,"threadId":exec_a1,"generation":1})).unwrap()).unwrap();
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":za,"revision":2,"threadId":exec_a2,"generation":1})).unwrap()).unwrap();
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zb,"revision":1,"threadId":exec_b1,"generation":1})).unwrap()).unwrap();
  let c=Config{enabled:true,root_thread_id:root.clone(),escalation_thread_id:format!("claude_code:{}",uuid::Uuid::new_v4()),escalation_zone_id:None,members:vec![],launcher:dir.path().join("启动看板.ps1").to_string_lossy().into(),chain_root:root_dir,board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
  let base=1_766_000_000_000i64;
  let calls:std::cell::RefCell<Vec<(String,String)>>=std::cell::RefCell::new(Vec::new());
  let fail_b=std::cell::Cell::new(true);
  let send=|key:&str,target:&str,text:String,stamp:i64|->Result<String,String>{
   if target==pm_b && fail_b.get(){return Err("TARGET_FAILURE_BREAKER_TRIPPED".into())}
   let req=id(key);
   if store.production_monitor_claim(&req,&json!({"at":stamp,"target":target}))?{
    calls.borrow_mut().push((target.to_owned(),text));
   }
   Ok(req)
  };
  let payload_r1=json!({"outcome":"OK","items":[
   {"id":"t-a1","name":"A1","ownerThreadId":format!("codex:{exec_a1}"),"reviewSince":"2026-12-18 10:00","reviewSinceMs":base,"overdueMs":65*60_000},
   {"id":"t-a2","name":"A2","ownerThreadId":exec_a2,"reviewSince":"2026-12-18 10:05","reviewSinceMs":base+5*60_000,"overdueMs":60*60_000},
   {"id":"t-b1","name":"B1","ownerThreadId":exec_b1,"reviewSince":"2026-12-18 10:00","reviewSinceMs":base,"overdueMs":70*60_000}
  ]});
  // Zone B fails, Zone A still gets 1 aggregated notice containing both t-a1 and t-a2 + sweep footer.
  check_review_overdue_with(&core,&c,base+65*60_000,&payload_r1,&send).unwrap();
  assert_eq!(calls.borrow().len(),1);
  assert_eq!(calls.borrow()[0].0,pm_a);
  assert!(calls.borrow()[0].1.contains("t-a1") && calls.borrow()[0].1.contains("t-a2"));
  assert!(calls.borrow()[0].1.contains(router_core::progress_nodes::PM_SWEEP_REMINDER));
  // 40 minutes later (still round 1 for Zone A) -> Zone A not repeated; Zone B recovers and receives its round 1.
  fail_b.set(false);
  let payload_still_r1=json!({"outcome":"OK","items":[
   {"id":"t-a1","name":"A1","ownerThreadId":format!("codex:{exec_a1}"),"reviewSince":"2026-12-18 10:00","reviewSinceMs":base,"overdueMs":105*60_000},
   {"id":"t-a2","name":"A2","ownerThreadId":exec_a2,"reviewSince":"2026-12-18 10:05","reviewSinceMs":base+5*60_000,"overdueMs":100*60_000},
   {"id":"t-b1","name":"B1","ownerThreadId":exec_b1,"reviewSince":"2026-12-18 10:00","reviewSinceMs":base,"overdueMs":110*60_000}
  ]});
  check_review_overdue_with(&core,&c,base+105*60_000,&payload_still_r1,&send).unwrap();
  assert_eq!(calls.borrow().len(),2);
  assert_eq!(calls.borrow()[1].0,pm_b);
  // At +125m -> t-a1 enters round 2 (t-a2 removed as reviewed), Zone A repeats to pm_a AND CCs root.
  let payload_r2=json!({"outcome":"OK","items":[
   {"id":"t-a1","name":"A1","ownerThreadId":format!("codex:{exec_a1}"),"reviewSince":"2026-12-18 10:00","reviewSinceMs":base,"overdueMs":125*60_000}
  ]});
  check_review_overdue_with(&core,&c,base+125*60_000,&payload_r2,&send).unwrap();
  assert_eq!(calls.borrow().len(),4);
  assert_eq!(calls.borrow()[2].0,pm_a);
  assert!(!calls.borrow()[2].1.contains("t-a2"));
  assert_eq!(calls.borrow()[3].0,root);
  assert!(calls.borrow()[3].1.starts_with("【抄送 Root】"));
 }
 #[test]#[ignore]fn rc273_monitor_overhead_benchmark_isolated(){
  use router_core::store::{RouterStore,codex_watch::WatchSnapshot};
  use std::sync::{Arc,Mutex};
  let dir=tempfile::tempdir().unwrap();let root_dir=dir.path().to_string_lossy().to_string();
  let store=Arc::new(RouterStore::open_at(dir.path().join("router.db")).unwrap());
  let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
  let root=uuid::Uuid::new_v4().to_string();
  let pm=uuid::Uuid::new_v4().to_string();
  let snap=WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("bench-turn".into()),item_id:Some("i1".into()),text:"【待审】 bench".into()};
  for t in [&root,&pm]{store.enable_codex_watch(t,"mgr",&root_dir,&snap).unwrap();}
  let zid=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"BenchZone","managerId":pm})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  let mut members=Vec::new();
  let act=now();
  for i in 0..40 {
   let m=uuid::Uuid::new_v4().to_string();
   store.enable_codex_watch(&m,&format!("line-{i}"),&root_dir,&snap).unwrap();
   store.note_conversation_message_at(&m,&root_dir,act).unwrap();
   store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zid,"revision":i+1,"threadId":m,"generation":1})).unwrap()).unwrap();
   members.push(m);
  }
  let c=Config{enabled:true,root_thread_id:root,escalation_thread_id:format!("claude_code:{}",uuid::Uuid::new_v4()),escalation_zone_id:None,members:members.clone(),launcher:dir.path().join("启动看板.ps1").to_string_lossy().into(),chain_root:root_dir,board_port:10001,chain_port:10002,members_file:None,zone_ids:None};
  let obs=json!({"watch":{"enabled":true,"generation":1,"errorCode":null,"snapshot":{"turnId":"bench-turn","text":"【待审】 bench"}},"externalBusy":false,"ownedTurnId":null,"latestTurn":{"turnId":"bench-turn","status":"completed","confirmedTerminal":true},"replies":[]});
  let review_items:Vec<Value>=(0..20).map(|i|json!({"id":format!("t-bench-{i}"),"name":format!("Bench {i}"),"ownerThreadId":members[i],"reviewSince":"2026-12-18 10:00","reviewSinceMs":act,"overdueMs":70*60_000})).collect();
  let review_payload=json!({"outcome":"OK","items":review_items});
  let noop_send=|key:&str,_t:&str,_txt:String,_at:i64|Ok(id(key));
  let start=std::time::Instant::now();
  for i in 0..200 {
   check_members_with(&core,&c,act+35*60_000+i*1000,&|_|Ok(obs.clone()),&noop_send).unwrap();
   check_review_overdue_with(&core,&c,act+70*60_000+i*1000,&review_payload,&noop_send).unwrap();
  }
  let elapsed_ms=start.elapsed().as_secs_f64()*1000.0;
  println!("RC273_BENCH_JSON={}",json!({"iterations":200,"members":40,"reviewItems":20,"totalMs":elapsed_ms,"avgCycleMs":elapsed_ms/200.0}));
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
