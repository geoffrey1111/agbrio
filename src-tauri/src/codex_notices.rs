//! Metadata-only task observation and native recipient receipts. Never resumes a task.
use crate::host_application::{RouterCore,Session};
use router_core::store::{codex_notices::{Binding,Command,Question},management_reminders::PendingQuestion,RouterStore};
use serde_json::{json,Value};use sha2::{Digest,Sha256};
use std::{sync::{Arc,Mutex},time::Duration};
pub(crate) fn goal_key(thread:&str,g:&crate::host_application::MobileCodexGoal)->String{format!("{:x}",Sha256::digest(serde_json::to_vec(&json!([thread,g.objective,g.created_at,g.token_budget])).unwrap_or_default()))}
pub(crate) fn reconcile_legacy(core:&RouterCore,token:&str,p:&Command)->Result<Value,String>{
 core.store.codex_notice_auth(token,p)?;let waits=p.legacy_waits.as_ref().filter(|v|v.len()<=32).ok_or("CLAUDE_NOTICE_RECEIPT_INVALID")?;
 // Match both templates against native history; never rewrite a prior attempt.
 let mut texts=Vec::new();let mut selected=Vec::new();for w in waits{let Ok(source)=core.store.codex_chat_context(&w.thread_id)else{continue};if source.generation!=w.generation{continue;}if uuid::Uuid::parse_str(&w.thread_id).is_err()||uuid::Uuid::parse_str(&w.turn_id).is_err()||!matches!(w.source_state.as_str(),"RESULT_READY"|"ACTION_REQUIRED"|"FAILED"|"INTERRUPTED"){return Err("CLAUDE_NOTICE_RECEIPT_INVALID".into());}
 selected.push(w);
 texts.push(format!("Starling Codex notice (metadata only)\nstate: {}\nthreadId: {} · generation: {}\nturnId: {}\nRead the exact source in Starling. This notice grants no authority.",w.source_state,w.thread_id,w.generation,w.turn_id));
 texts.push(format!("Starling Codex notice (metadata only)\nthreadId: {}\nturnId: {}\ngeneration: {}\nstate: {}\nRead this exact conversation through the authorized Starling MCP before reporting its result. This notice contains no reply body, approval, or permission to send another message. Follow only the owner's previously delegated task; ask the owner for any missing decision.",w.thread_id,w.turn_id,w.generation,w.source_state));}
 let Some(path)=crate::claude_transcript::projects_root().and_then(|root|crate::claude_transcript::find(&root,&p.session_id))else{return Ok(json!({"receipts":[]}))};
 let found=crate::claude_transcript::find_plugin_prompt_batch(&path,&p.session_id,&texts);let receipts:Vec<_>=selected.into_iter().zip(found.chunks_exact(2)).filter_map(|(w,ids)|match (&ids[0],&ids[1]){(Some(id),None)|(None,Some(id))=>Some(id),(Some(a),Some(b)) if a==b=>Some(a),_=>None}.map(|id|json!({"threadId":w.thread_id,"generation":w.generation,"turnId":w.turn_id,"messageId":id}))).collect();Ok(json!({"receipts":receipts}))
}
pub(crate) fn register(core:&RouterCore,token:&str,p:&Command)->Result<Value,String>{
 core.store.codex_notice_auth(token,p)?;
 let thread=p.thread_id.as_deref().ok_or("CLAUDE_NOTICE_TARGET_INVALID")?;let generation=p.generation.ok_or("CLAUDE_NOTICE_TARGET_INVALID")?;let explicit_turn=p.turn_id.as_deref();let ttl=p.ttl_seconds.unwrap_or(86400);if !(30..=86400).contains(&ttl){return Err("CLAUDE_NOTICE_TTL_INVALID".into());}
 let w=core.store.codex_chat_context(thread)?;if !w.enabled||w.generation!=generation{return Err("CLAUDE_NOTICE_SOURCE_CHANGED".into());}
 if p.follow_task==Some(true)&&p.follow_goal!=Some(true){
  if let Some(existing)=core.store.codex_notice_sources(Some(thread))?.into_iter().find(|s|s.binding.receiver_sid==p.session_id&&s.binding.mode=="TASK"&&s.binding.generation==generation&&s.binding.source_cwd==w.cwd){return Ok(json!({"alreadyRegistered":true,"subscription":existing,"wait":{"threadId":thread,"generation":generation,"turnId":if existing.binding.anchor_turn=="await-first-turn"{None}else{Some(&existing.binding.anchor_turn)},"status":"WAITING","followTask":true,"subscriptionId":existing.id,"expiresAt":existing.binding.expires_at}}));}
 }
 let fallback_turn=if p.follow_task==Some(true){core.store.registered_codex_watch(thread)?.snapshot.turn_id}else{None};
 let turn=explicit_turn.or(fallback_turn.as_deref()).or(if p.follow_task==Some(true){Some("await-first-turn")}else{None}).ok_or("CLAUDE_NOTICE_TARGET_INVALID")?;
 let key=if p.follow_goal==Some(true){let mut s=core.session.lock().map_err(|_|"CLAUDE_NOTICE_SOURCE_BUSY")?;let a=s.adapter.as_mut().ok_or("CLAUDE_NOTICE_SOURCE_UNAVAILABLE")?;let m=a.request_with_timeout("thread/read",json!({"threadId":thread,"includeTurns":false}),Duration::from_secs(3))?;if m.pointer("/thread/id").and_then(Value::as_str)!=Some(thread)||m.pointer("/thread/cwd").and_then(Value::as_str)!=Some(w.cwd.as_str()){return Err("CLAUDE_NOTICE_SOURCE_CHANGED".into());}let response=a.request_with_timeout("thread/goal/get",json!({"threadId":thread}),Duration::from_secs(3))?;let g=crate::host_application::codex_goal_from_response(thread,&response)?.ok_or("CLAUDE_NOTICE_GOAL_REQUIRED")?;if g.created_at.as_ref().and_then(Value::as_i64).is_none()||g.objective.trim().is_empty(){return Err("CLAUDE_NOTICE_GOAL_IDENTITY_INCOMPLETE".into());}Some(goal_key(thread,&g))}else{None};
 let b=Binding{receiver_sid:p.session_id.clone(),receiver_cwd:core.store.claude_session(&p.session_id)?.cwd,thread_id:thread.into(),generation,source_cwd:w.cwd,anchor_turn:turn.into(),mode:if key.is_some(){"GOAL"}else if p.follow_task==Some(true){"TASK"}else{"TURN"}.into(),goal_key:key,expires_at:if p.follow_task==Some(true){253402300799000}else{crate::local_safety::now()+ttl*1000}};let sub=core.store.register_codex_notice(&b)?;
 Ok(json!({"subscription":sub,"wait":{"threadId":thread,"generation":generation,"turnId":if sub.binding.anchor_turn=="await-first-turn"{None}else{Some(&sub.binding.anchor_turn)},"status":if sub.status=="ACTIVE"{"WAITING"}else{sub.status.as_str()},"followGoal":b.mode=="GOAL","subscriptionId":sub.id,"expiresAt":b.expires_at}}))
}
struct ReminderConfig {zone:String, planban_waits:std::collections::HashMap<String,i64>, waits:Vec<ReminderWait>}
#[derive(serde::Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct ReminderSettings {zone_id:String,planban_roadmap:Option<std::path::PathBuf>,#[serde(default)] waits:Vec<ReminderWait>}
#[derive(serde::Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct ReminderWait {thread_id:String,turn_id:String,wait_on:String,wait_what:String,recorded_at:String}
fn wait_time(value:&str)->Option<i64>{
 let at=time::OffsetDateTime::parse(value,&time::format_description::well_known::Rfc3339).ok()?;
 let millis=i64::try_from(at.unix_timestamp_nanos()/1_000_000).ok()?;
 (millis>0&&millis<=crate::local_safety::now()).then_some(millis)
}
impl ReminderConfig{
 fn wait_at(&self,thread:&str,turn:&str)->Option<i64>{
  self.waits.iter().filter(|w|w.thread_id==thread&&w.turn_id==turn&&matches!(w.wait_on.as_str(),"user"|"prior")&&!w.wait_what.trim().is_empty())
   .filter_map(|w|wait_time(&w.recorded_at)).chain(self.planban_waits.get(thread).copied()).max()
 }
}
fn bounded_json(path:&std::path::Path,limit:u64)->Option<Value>{
 use std::io::Read;
 let file=std::fs::File::open(path).ok()?;if !file.metadata().ok()?.is_file(){return None;}
 let mut bytes=Vec::new();file.take(limit+1).read_to_end(&mut bytes).ok()?;
 if bytes.len() as u64>limit{return None;}
 serde_json::from_slice(&bytes).ok()
}
fn reminder_config()->Option<ReminderConfig>{
 let settings_path=crate::mobile_http::mobile_runtime_config_path().ok()?.with_file_name("management-reminders.json");
 let settings:ReminderSettings=serde_json::from_value(bounded_json(&settings_path,4096)?).ok()?;
 let zone=uuid::Uuid::parse_str(&settings.zone_id).ok()?.to_string();
 let planban_waits=match settings.planban_roadmap{
  None=>Default::default(),
  Some(path)=>{
   if !path.is_absolute(){return None;}
   let data=bounded_json(&path,4_194_304)?;planban_waits(data.get("roadmapItems")?.as_array()?)
  }
 };
 Some(ReminderConfig{zone,planban_waits,waits:settings.waits})
}
fn planban_waits(items:&[Value])->std::collections::HashMap<String,i64>{
 let mut seen=std::collections::HashSet::new();let mut duplicates=std::collections::HashSet::new();let mut waits=std::collections::HashMap::new();
 for item in items.iter().filter(|item|item["isGroup"]!=true&&!matches!(item["status"].as_str(),Some("archive"|"archived"|"complete"))){
  let m=&item["metadata"];
  let Some(thread)=m["thread"].as_str().and_then(|s|{let id=s.strip_prefix("codex://threads/").unwrap_or(s);uuid::Uuid::parse_str(id).ok().map(|v|v.to_string())})else{continue;};
  if !seen.insert(thread.clone()){duplicates.insert(thread.clone());}
  if !matches!(m["waitOn"].as_str(),Some("user"|"prior"))||!m["waitWhat"].as_str().is_some_and(|s|!s.trim().is_empty()){continue;}
  // Prefer a dedicated marker timestamp. The existing Planban projection
  // falls back to its card revision timestamp when that field is absent.
  let value=m.get("waitUpdatedAt").unwrap_or(&item["updatedAt"]);
  if let Some(at)=value.as_str().and_then(wait_time){waits.insert(thread,at);}
 }
 waits.retain(|thread,_|!duplicates.contains(thread));waits
}
pub(crate) fn capture_report_terminal(store:&RouterStore,message:&Value){
 if message["method"]!="turn/completed"{return}
 let (Some(thread),Some(turn),Some(state))=(message.pointer("/params/threadId").or_else(||message.pointer("/params/turn/threadId")).and_then(Value::as_str),message.pointer("/params/turn/id").and_then(Value::as_str),message.pointer("/params/turn/status").and_then(Value::as_str))else{return};
 if !matches!(state,"completed"|"failed"|"interrupted"){return}
 // No Session lock or physical delivery on the sole native stdout reader.
 if store.record_codex_report_terminal(thread,turn,state).is_err(){eprintln!("REPORT_EVENT_CAPTURE_FAILED thread={thread} turn={turn}");}
}
fn consume_report_events(store:&RouterStore,a:&mut crate::codex::adapter::CodexAdapter,thread:&str,generation:i64)->Result<(),String>{
 for event in store.pending_codex_report_events(thread,generation)?{
  let result=(||{
   let text=if event.state=="completed"{Some(a.read_report_final(thread,&event.turn_id)?.ok_or("REPORT_FINAL_UNOBSERVED")?)}else{None};
   store.settle_codex_report_event(thread,generation,&event.turn_id,text.as_deref())
  })();
  if let Err(code)=result{store.fail_codex_report_event(thread,generation,&event.turn_id,&code)?;}
 }Ok(())
}
pub(crate) fn poll(store:&Arc<RouterStore>,session:&Arc<Mutex<Session>>,epoch:u64,cursor:&mut Option<String>){
 let _=store.observe_pi_manager_notices();
 let reminder=reminder_config();
 let Ok(sources)=store.codex_notice_sources(None)else{return};let ids=crate::observer_batch::next_ids(sources.iter().filter(|s|!s.binding.thread_id.starts_with("pi:")&&!s.binding.thread_id.starts_with("claude_code:")&&!s.binding.thread_id.starts_with(crate::antigravity::PREFIX)).map(|s|s.binding.thread_id.as_str()),cursor,crate::observer_batch::WATCH_READS_PER_PASS);
 for thread in ids{
  let Ok(w)=store.codex_chat_context(&thread)else{continue};if !w.enabled{continue;}
  let Ok(mut s)=session.try_lock()else{continue};if s.codex_observer_epoch!=epoch{return;}
  let pending:Vec<_>=s.pending_codex_requests.values().filter(|r|r.thread_id==thread&&!r.responded).map(|r|Question{request_id:r.action_id.clone(),turn_id:r.turn_id.clone(),kind:r.method.clone()}).collect();
  let Some(a)=s.adapter.as_mut().filter(|a|!a.is_closed())else{continue};
  let mut reminder_evidence=None;
  let result:Result<(),String>=(||{
   let m=a.request_with_timeout("thread/read",json!({"threadId":thread,"includeTurns":false}),Duration::from_secs(3))?;if m.pointer("/thread/id").and_then(Value::as_str)!=Some(thread.as_str())||m.pointer("/thread/cwd").and_then(Value::as_str)!=Some(w.cwd.as_str()){return Err("CLAUDE_NOTICE_SOURCE_CHANGED".into());}
   consume_report_events(store,a,&thread,w.generation)?;
   a.begin_latest_turn_observation(&thread)?;
   let page=a.request_with_timeout("thread/turns/list",json!({"threadId":thread,"cursor":null,"limit":1,"sortDirection":"desc","itemsView":"notLoaded"}),Duration::from_secs(3))?;
   let latest=page["data"].as_array().and_then(|r|r.first()).ok_or("CLAUDE_NOTICE_NO_TURN")?;let turn=latest["id"].as_str().ok_or("CLAUDE_NOTICE_NO_TURN")?;let status=latest["status"].as_str().unwrap_or("unknown");
   let cards=a.read_async_owner_questions(&thread,m.pointer("/thread/path").and_then(Value::as_str));store.reconcile_async_answer_replies(&thread,w.generation,&cards)?;
   let mut questions=pending;for q in cards.iter().filter(|q|q["responseSent"]==false){if let(Some(id),Some(turn))=(q["requestId"].as_str(),q["turnId"].as_str()){questions.push(Question{request_id:id.into(),turn_id:turn.into(),kind:"USER_INPUT".into()});}}
   // TASK/TURN question delivery must not depend on the unrelated optional Goal
   // endpoint. GOAL subscriptions retain their original exact-contract fence.
   let needs_goal=sources.iter().any(|s|s.binding.thread_id==thread&&s.binding.mode=="GOAL");
   if status=="completed"&&!store.codex_report_event_recorded(&thread,w.generation,turn)?&&store.report_needs_final_marker(&thread,w.generation,turn)? {
    if let Some(text)=a.read_report_final(&thread,turn)?{store.record_report_final(&thread,w.generation,turn,&text)?;}
   }
   store.observe_codex_notices(&thread,w.generation,&w.cwd,turn,status,None,None,&questions)?;
   for card in cards.iter().filter(|q|q["responseSent"]==true){if let Some(request)=card["requestId"].as_str(){store.reconcile_answered_notice_question(&thread,w.generation,request)?;}}
   for card in cards.iter().filter(|q|q["responseSent"]==false){if let (Some(request),Some(summary))=(card["requestId"].as_str(),card.pointer("/questions/0/title").and_then(Value::as_str).or_else(||card.pointer("/questions/0/question").and_then(Value::as_str))){store.notice_question_summary(&thread,w.generation,request,summary)?;}}
   if let Some(config)=reminder.as_ref().filter(|r|sources.iter().any(|s|s.binding.thread_id==thread&&s.management_zone_id.as_deref()==Some(r.zone.as_str()))) {
    reminder_evidence=Some((config,turn.to_owned(),status.to_owned(),cards));
   }
   if !needs_goal{return Ok(())}
   let response=a.request_with_timeout("thread/goal/get",json!({"threadId":thread}),Duration::from_secs(3))?;let goal=crate::host_application::codex_goal_from_response(&thread,&response)?;let key=goal.as_ref().map(|g|goal_key(&thread,g));
   store.observe_codex_notices(&thread,w.generation,&w.cwd,turn,status,key.as_deref(),goal.as_ref().map(|g|g.status.as_str()).or(Some("missing")),&questions)
  })();let _=result;drop(s);
  if let Some((config,turn,status,cards))=reminder_evidence {
   let pending=cards.iter().filter(|q|q["responseSent"]==false).filter_map(|q|Some(PendingQuestion{turn:q["turnId"].as_str()?,request:q["requestId"].as_str()?,observed_at:q["observedAt"].as_i64()?})).collect::<Vec<_>>();
   let _=store.observe_management_reminders(&config.zone,&thread,w.generation,&turn,&status,&pending,config.wait_at(&thread,&turn),crate::local_safety::now());
  }
 }
}
pub(crate) fn reconcile(core:&RouterCore){
 static CURSOR:std::sync::Mutex<Option<String>>=std::sync::Mutex::new(None);
 let Ok(mut cursor)=CURSOR.try_lock()else{return};
 let Ok(mut rows)=core.store.pending_codex_native_receipts_page(cursor.as_deref())else{return};
 if rows.is_empty(){*cursor=None;rows=core.store.pending_codex_native_receipts_page(None).unwrap_or_default();}
 *cursor=rows.last().map(|(n,_)|n.id.clone());drop(cursor);
 // Native append may have succeeded while a callback/HTTP acknowledgement was lost.
 for(n,s)in rows.into_iter().take(16){if s.receiver_provider!="CLAUDE_CODE"{continue;}if crate::claude_code::observed_session(core,&s.binding.receiver_sid,Some(&s.binding.receiver_cwd)).is_err(){continue;}let Some(path)=crate::claude_transcript::projects_root().and_then(|root|crate::claude_transcript::find(&root,&s.binding.receiver_sid))else{continue};let inline=core.store.codex_notice_claim_evidence(&n.id).ok().flatten().filter(|v|v.delivery_channel=="INLINE_OR_PROMPT"&&v.released_at.is_none()).and_then(|v|v.proof_nonce).and_then(|nonce|crate::claude_transcript::find_plugin_inline_notice(&path,&s.binding.receiver_sid,&n.id,&n.text,&nonce,n.created_at));
 if let Some(id)=inline.or_else(||crate::claude_transcript::find_plugin_prompt(&path,&s.binding.receiver_sid,&n.text,n.created_at)){let _=core.store.reconcile_codex_notice(&n.id,&id);}}
}
/// Compatibility for precise-turn registrations whose UI event was pruned or missed.
pub(crate) fn legacy_probe(core:&RouterCore,token:&str,p:&router_core::store::claude_codex_wait::WaitProbe,reconcile_native:bool)->Result<Value,String>{
 if !reconcile_native{return core.store.claude_codex_wait_probe(token,p);}
 match core.store.claude_codex_wait_probe(token,p){Ok(v)=>Ok(v),Err(code)if code=="CLAUDE_WAIT_TURN_CHANGED"=>{
  let w=core.store.codex_chat_context(&p.thread_id)?;if !w.enabled||w.generation!=p.generation{return Err("CLAUDE_WAIT_GENERATION_CHANGED".into());}
  let mut s=core.session.lock().map_err(|_|"CLAUDE_WAIT_SOURCE_UNAVAILABLE")?;let a=s.adapter.as_mut().ok_or("CLAUDE_WAIT_SOURCE_UNAVAILABLE")?;let status=a.read_exact_turn_status(&p.thread_id,&p.turn_id)?.ok_or("CLAUDE_WAIT_SOURCE_UNAVAILABLE")?;if matches!(status.as_str(),"completed"|"failed"|"interrupted"){return Err("CLAUDE_WAIT_BACKLOG".into());}Ok(json!({"threadId":p.thread_id,"generation":p.generation,"turnId":p.turn_id,"state":"RUNNING"}))
 },Err(code)=>Err(code)}
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn important_manager_reports_read_only_final_answers_not_commentary(){
  let d=tempfile::tempdir().unwrap();let root=d.path().to_str().unwrap().to_owned();let store=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());
  let pair=store.create_claude_connection().unwrap();let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();let thread=uuid::Uuid::new_v4().to_string();
  store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:root.clone(),version:"2.1.309".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();
  store.enable_codex_watch(&thread,"Root",&root,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
  let change=|v|store.change_management_zone(&serde_json::from_value(v).unwrap()).unwrap();
  let child=change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Child","managerId":thread}))["zoneId"].as_str().unwrap().to_owned();
  let parent=change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Parent","managerId":format!("claude_code:{sid}")}))["zoneId"].as_str().unwrap().to_owned();
  change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":parent}));
  let script=r#"const fs=require('node:fs'),root=process.argv[1];require('node:readline').createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id===undefined)return;fs.appendFileSync(root+'/rpc.log',q.method+'\n');const stage=JSON.parse(fs.readFileSync(root+'/stage.json'));let result={};if(q.method==='thread/read')result={thread:{id:q.params.threadId,cwd:root,status:{type:'idle'}}};else if(q.method==='thread/turns/list')result={data:[{id:stage.turn,status:'completed'}],nextCursor:null};else if(q.method==='thread/items/list')result={data:[{turnId:stage.turn,item:{id:'comment',type:'agentMessage',phase:'commentary',text:'【找总管理】 private commentary'}},{turnId:stage.turn,item:{id:'final',type:'agentMessage',phase:'final_answer',text:stage.text}}],nextCursor:null};else if(q.method!=='initialize')throw Error('unexpected write '+q.method);process.stdout.write(JSON.stringify({id:q.id,result})+'\n');});"#;
  std::fs::write(d.path().join("stage.json"),r#"{"turn":"ordinary","text":"normal final"}"#).unwrap();
  let mut cmd=std::process::Command::new("node");cmd.args(["-e",script,&root]);let mut adapter=crate::codex::adapter::CodexAdapter::start_shared_validation(cmd,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();
  let session=Arc::new(Mutex::new(Session{adapter:Some(adapter),..Default::default()}));let p:Command=serde_json::from_value(json!({"sessionId":sid,"instanceId":instance,"cwd":root,"action":"OFFER"})).unwrap();
  poll(&store,&session,0,&mut None);assert!(store.codex_notice_sync(&pair.token,&p).unwrap()["notice"].is_null());
  assert!(!store.report_needs_final_marker(&thread,1,"ordinary").unwrap());
  std::fs::write(d.path().join("stage.json"),serde_json::to_vec(&json!({"turn":"important","text":"【找总管理】 private final"})).unwrap()).unwrap();
  poll(&store,&session,0,&mut None);poll(&store,&session,0,&mut None);
  // A reloaded plugin proves identity, not idleness: hold until its turn state is known.
  assert!(store.codex_notice_sync(&pair.token,&p).unwrap()["notice"].is_null());
  let turn=uuid::Uuid::new_v4().to_string();
  for(sequence,kind)in [(2,"RUNNING"),(3,"COMPLETE")]{
   let done=kind=="COMPLETE";store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence,cwd:root.clone(),version:"2.1.309".into(),kind:kind.into(),turn_id:Some(turn.clone()),text:done.then(||"manager idle".into()),completed_at:done.then(crate::local_safety::now)}).unwrap();
   if !done{assert!(store.codex_notice_sync(&pair.token,&p).unwrap()["notice"].is_null(),"a running manager is not interrupted");}
  }
  let notice=store.codex_notice_sync(&pair.token,&p).unwrap()["notice"].clone();assert_eq!(notice["kind"],"TURN_RESULT");assert_eq!(notice["turnId"],"important");assert!(!notice["text"].as_str().unwrap().contains("private"));
  store.record_codex_report_terminal(&thread,"budget-exhausted","completed").unwrap();
  for _ in 0..3{store.fail_codex_report_event(&thread,1,"budget-exhausted","REPORT_FINAL_UNOBSERVED").unwrap();}
  std::fs::write(d.path().join("stage.json"),r#"{"turn":"budget-exhausted","text":"【找总管理】 must not bypass retry budget"}"#).unwrap();
  for _ in 0..5{poll(&store,&session,0,&mut None);}
  assert_eq!(store.codex_report_event_diagnostics().unwrap()["failed"],1);
  let rpc=std::fs::read_to_string(d.path().join("rpc.log")).unwrap();assert!(rpc.lines().all(|m|matches!(m,"initialize"|"thread/read"|"thread/turns/list"|"thread/items/list")));assert_eq!(rpc.lines().filter(|m|*m=="thread/items/list").count(),2);
 }
 #[test]fn completed_event_is_consumed_even_after_next_turn_starts_before_poll(){
  let d=tempfile::tempdir().unwrap();let root=d.path().to_str().unwrap().to_owned();let store=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());
  let pair=store.create_claude_connection().unwrap();let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();let thread=uuid::Uuid::new_v4().to_string();
  store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:root.clone(),version:"2.1.309".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();
  store.enable_codex_watch(&thread,"Root",&root,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
  let change=|v|store.change_management_zone(&serde_json::from_value(v).unwrap()).unwrap();
  let child=change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Child","managerId":thread}))["zoneId"].as_str().unwrap().to_owned();
  let parent=change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Parent","managerId":format!("claude_code:{sid}")}))["zoneId"].as_str().unwrap().to_owned();
  change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":parent}));
  let script=r#"const fs=require('node:fs'),root=process.argv[1];require('node:readline').createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id===undefined)return;fs.appendFileSync(root+'/rpc.log',q.method+'\n');const stage=JSON.parse(fs.readFileSync(root+'/stage.json'));let result={};if(q.method==='thread/read'){if(!global.sent){global.sent=true;process.stdout.write(JSON.stringify({method:'turn/completed',params:{threadId:q.params.threadId,turn:{id:'old-important',status:'completed',items:[]}}})+'\n');process.stdout.write(JSON.stringify({method:'turn/started',params:{threadId:q.params.threadId,turn:{id:'new-running',status:'inProgress'}}})+'\n');}result={thread:{id:q.params.threadId,cwd:root,status:{type:'active'}}};}else if(q.method==='thread/turns/list')result={data:[{id:'new-running',status:'inProgress'}],nextCursor:null};else if(q.method==='thread/items/list')result={data:[{turnId:q.params.turnId,item:{id:'comment',type:'agentMessage',phase:'commentary',text:'【找总管理】 private commentary'}},{turnId:q.params.turnId,item:{id:'final',type:'agentMessage',phase:'final_answer',text:stage.text}}],nextCursor:null};else if(q.method!=='initialize')throw Error('unexpected write '+q.method);process.stdout.write(JSON.stringify({id:q.id,result})+'\n');});"#;
  std::fs::write(d.path().join("stage.json"),r#"{"turn":"ordinary","text":"normal final"}"#).unwrap();
  let mut cmd=std::process::Command::new("node");cmd.args(["-e",script,&root]);let event_store=store.clone();let mut adapter=crate::codex::adapter::CodexAdapter::start_shared_validation(cmd,Arc::new(move|m|capture_report_terminal(&event_store,m))).unwrap();adapter.initialize().unwrap();
  let session=Arc::new(Mutex::new(Session{adapter:Some(adapter),..Default::default()}));let p:Command=serde_json::from_value(json!({"sessionId":sid,"instanceId":instance,"cwd":root,"action":"OFFER"})).unwrap();
  std::fs::write(d.path().join("stage.json"),serde_json::to_vec(&json!({"text":"【找总管理】 private final"})).unwrap()).unwrap();
  poll(&store,&session,0,&mut None);poll(&store,&session,0,&mut None);
  // A reloaded plugin proves identity, not idleness: hold until its turn state is known.
  assert!(store.codex_notice_sync(&pair.token,&p).unwrap()["notice"].is_null());
  let turn=uuid::Uuid::new_v4().to_string();
  for(sequence,kind)in [(2,"RUNNING"),(3,"COMPLETE")]{
   let done=kind=="COMPLETE";store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence,cwd:root.clone(),version:"2.1.309".into(),kind:kind.into(),turn_id:Some(turn.clone()),text:done.then(||"manager idle".into()),completed_at:done.then(crate::local_safety::now)}).unwrap();
   if !done{assert!(store.codex_notice_sync(&pair.token,&p).unwrap()["notice"].is_null(),"a running manager is not interrupted");}
  }
  let notice=store.codex_notice_sync(&pair.token,&p).unwrap()["notice"].clone();assert_eq!(notice["kind"],"TURN_RESULT");assert_eq!(notice["turnId"],"old-important");assert!(!notice["text"].as_str().unwrap().contains("private"));
  assert!(!store.report_needs_final_marker(&thread,1,"old-important").unwrap());
  assert_eq!(store.codex_report_event_diagnostics().unwrap()["pending"],0);
  let rpc=std::fs::read_to_string(d.path().join("rpc.log")).unwrap();assert!(rpc.lines().all(|m|matches!(m,"initialize"|"thread/read"|"thread/turns/list"|"thread/items/list")));assert_eq!(rpc.lines().filter(|m|*m=="thread/items/list").count(),1);
 }
 #[test]fn native_metadata_observation_follows_one_goal_without_writing_or_checkpoint_spam(){
  let d=tempfile::tempdir().unwrap();let root=d.path().to_str().unwrap().to_string();let store=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());let pair=store.create_claude_connection().unwrap();let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();
  store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:root.clone(),version:"2.1.309".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();store.enable_codex_watch("20000000-0000-4000-8000-000000000002","fixture",&root,&router_core::store::codex_watch::WatchSnapshot{state:"RUNNING".into(),turn_id:Some("current-turn".into()),item_id:None,text:String::new()}).unwrap();
  std::fs::write(d.path().join("stage.json"),r#"{"status":"active","turn":"current-turn"}"#).unwrap();
  let script=r#"const fs=require('node:fs'),rl=require('node:readline').createInterface({input:process.stdin});const root=process.argv[1];rl.on('line',l=>{const r=JSON.parse(l);if(r.id===undefined)return;fs.appendFileSync(root+'/rpc.jsonl',JSON.stringify(r)+'\n');const stage=JSON.parse(fs.readFileSync(root+'/stage.json'));let v={};if(r.method==='thread/read')v={thread:{id:r.params.threadId,cwd:root,status:{type:'idle'}}};else if(r.method==='thread/turns/list')v={data:[{id:stage.turn,status:stage.turnState??'completed'},...(r.params.limit===4?[{id:'old-anchor',status:'completed'}]:[])],nextCursor:null};else if(r.method==='thread/goal/get')v={goal:{threadId:r.params.threadId,objective:'Never relay this private objective',status:stage.status,createdAt:1,updatedAt:2,tokenBudget:null}};else if(r.method!=='initialize')throw Error('Unexpected write or body read: '+r.method);process.stdout.write(JSON.stringify({id:r.id,result:v})+'\n');});"#;
  let mut cmd=std::process::Command::new("node");cmd.args(["-e",script,&root]);let mut adapter=crate::codex::adapter::CodexAdapter::start_shared_validation(cmd,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();let raw=adapter.get_goal("20000000-0000-4000-8000-000000000002").unwrap();let goal=crate::host_application::codex_goal_from_response("20000000-0000-4000-8000-000000000002",&raw).unwrap().unwrap();
  // A resident adapter already served another watch: its one-page permit is consumed.
  adapter.begin_latest_turn_observation("another-watch").unwrap();adapter.request("thread/turns/list",json!({"threadId":"another-watch","cursor":null,"limit":1,"sortDirection":"desc","itemsView":"notLoaded"})).unwrap();
  let session=Arc::new(Mutex::new(Session{adapter:Some(adapter),..Default::default()}));let core=RouterCore{store:store.clone(),session:session.clone(),};
  let w=store.registered_codex_watch("20000000-0000-4000-8000-000000000002").unwrap();store.register_codex_notice(&Binding{receiver_sid:sid.clone(),receiver_cwd:root.clone(),thread_id:w.thread_id.clone(),generation:w.generation,source_cwd:root.clone(),anchor_turn:"old-anchor".into(),mode:"GOAL".into(),goal_key:Some(goal_key(&w.thread_id,&goal)),expires_at:crate::local_safety::now()+3600000}).unwrap();
  let p:Command=serde_json::from_value(json!({"sessionId":sid,"instanceId":instance,"cwd":root,"action":"SYNC"})).unwrap();core.store.observe_pi_manager_notices().unwrap();poll(&store,&session,0,&mut None);assert!(store.codex_notice_sync(&pair.token,&p).unwrap()["notice"].is_null());
  std::fs::write(d.path().join("stage.json"),r#"{"status":"blocked","turn":"next-turn"}"#).unwrap();poll(&store,&session,0,&mut None);let result=store.codex_notice_sync(&pair.token,&p).unwrap();assert_eq!(result["notice"]["sourceState"],"blocked");assert_eq!(result["notice"]["turnId"],"next-turn");assert!(!result["notice"]["text"].as_str().unwrap().contains("Never relay this private objective"));
  let probe=router_core::store::claude_codex_wait::WaitProbe{session_id:sid,instance_id:instance,cwd:root.clone(),thread_id:w.thread_id,generation:w.generation,turn_id:"old-anchor".into()};assert!(legacy_probe(&core,&pair.token,&probe,false).is_err());assert_eq!(legacy_probe(&core,&pair.token,&probe,true).unwrap_err(),"CLAUDE_WAIT_BACKLOG");
  // A native in-progress permission/question must notify a durable TASK even
  // while a previously selected Goal has changed. No Goal RPC is needed.
  let binding=Binding{receiver_sid:p.session_id.clone(),receiver_cwd:root.clone(),thread_id:p.thread_id.clone().unwrap_or_else(||"20000000-0000-4000-8000-000000000002".into()),generation:w.generation,source_cwd:root.clone(),anchor_turn:"old-anchor".into(),mode:"TASK".into(),goal_key:None,expires_at:253402300799000};store.register_codex_notice(&binding).unwrap();
  std::fs::write(d.path().join("stage.json"),r#"{"status":"active","turn":"future-running","turnState":"inProgress"}"#).unwrap();
  crate::host_application::capture_pending_codex_request(&session,&json!({"id":42,"method":"item/commandExecution/requestApproval","params":{"threadId":binding.thread_id,"turnId":"future-running","itemId":"permission-item","command":["fixture"],"cwd":root}}));
  let before=std::fs::read_to_string(d.path().join("rpc.jsonl")).unwrap().matches("thread/goal/get").count();poll(&store,&session,0,&mut None);
  let offered:Command=serde_json::from_value(json!({"sessionId":p.session_id,"instanceId":p.instance_id,"cwd":root,"action":"OFFER"})).unwrap();let n=store.codex_notice_sync(&pair.token,&offered).unwrap();assert_eq!(n["notice"]["kind"],"QUESTION");assert_eq!(n["notice"]["turnId"],"future-running");
  assert_eq!(std::fs::read_to_string(d.path().join("rpc.jsonl")).unwrap().matches("thread/goal/get").count(),before);
  let requests=std::fs::read_to_string(d.path().join("rpc.jsonl")).unwrap();assert!(!requests.contains("turn/start"));assert!(!requests.contains("thread/resume"));assert!(!requests.contains("thread/goal/set"));assert!(!requests.contains("thread/items/list"));
 }
 #[test]fn task_registration_without_turn_survives_store_reopen_and_offers_future_result(){
  let d=tempfile::tempdir().unwrap();let root=d.path().to_str().unwrap().to_string();let db=d.path().join("router.db");let store=Arc::new(RouterStore::open_at(&db).unwrap());let pair=store.create_claude_connection().unwrap();let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();let thread="20000000-0000-4000-8000-000000000002";
  store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:root.clone(),version:"2.1.309".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();
  store.enable_codex_watch(thread,"fixture",&root,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
  let mut p:Command=serde_json::from_value(json!({"sessionId":sid,"instanceId":instance,"cwd":root,"action":"REGISTER","threadId":thread,"generation":1,"followTask":true})).unwrap();
  p.cwd=tempfile::tempdir().unwrap().path().to_string_lossy().into();
  let core=RouterCore{store:store.clone(),session:Default::default(),};let registered=register(&core,&pair.token,&p).unwrap();assert!(registered["wait"]["turnId"].is_null());let id=registered["subscription"]["id"].clone();let duplicate=register(&core,&pair.token,&p).unwrap();assert_eq!(duplicate["alreadyRegistered"],true);assert_eq!(duplicate["subscription"]["id"],id);drop(core);drop(store);
  let reopened=RouterStore::open_at(&db).unwrap();p.action="STATUS".into();let status=reopened.codex_notice_sync(&pair.token,&p).unwrap();assert_eq!(status["subscriptions"][0]["id"],id);assert!(status["subscriptions"][0]["expiresAt"].as_i64().unwrap()>crate::local_safety::now()+86_400_000);
  reopened.observe_codex_notices(thread,1,&root,"future-turn","completed",None,None,&[]).unwrap();p.action="OFFER".into();let offered=reopened.codex_notice_sync(&pair.token,&p).unwrap();assert_eq!(offered["notice"]["turnId"],"future-turn");assert_eq!(offered["notice"]["kind"],"TURN_RESULT");
 }

}
