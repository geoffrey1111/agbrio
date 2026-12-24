use super::*;
use crate::host_application::Session;
use router_core::store::{RouterStore,codex_watch::WatchSnapshot};
use serde_json::json;
#[test]fn review_opt_in_uses_one_fixed_native_send(){
 let f=fixture();enable(&f);
 f.core.store.record_codex_watch(&f.source,1,&WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("original-turn".into()),item_id:Some("final".into()),text:"【待审】 fictional".into()}).unwrap();
 f.core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":f.zone,"revision":3,"threadId":f.source,"generation":1,"autoContinueReview":true,"reportMode":"IMPORTANT"})).unwrap()).unwrap();
 std::fs::write(&f.stage,json!({"state":"completed","text":"【待审】 fictional"}).to_string()).unwrap();
 poll(&f.core);for _ in 0..80{let rows=f.core.store.member_auto_continue_history(&f.zone).unwrap();if rows.first().is_some_and(|r|r["delivery"]["status"]=="SENT"){break}std::thread::sleep(std::time::Duration::from_millis(20));}
 poll(&f.core);let rows=f.core.store.member_auto_continue_history(&f.zone).unwrap();assert_eq!(rows.len(),1);assert_eq!(rows[0]["delivery"]["status"],"SENT");
 let reply=f.core.store.watch_reply(rows[0]["id"].as_str().unwrap()).unwrap().unwrap();assert_eq!(reply.text,router_core::store::member_auto_continue::REVIEW_INSTRUCTION);assert_eq!(reply.mode,"SEND");
 crate::management_zones::poll(&f.core.store,&f.core.session);
 let writes:Vec<Value>=std::fs::read_to_string(&f.log).unwrap().lines().map(|line|serde_json::from_str(line).unwrap()).collect();
 assert!(!writes.iter().any(|w|w["threadId"]==f.manager),"review continuation must not force a delivery notification to the manager");
}
use std::sync::{Arc,Mutex};
struct Fixture{d:tempfile::TempDir,core:RouterCore,zone:String,source:String,manager:String,stage:std::path::PathBuf,log:std::path::PathBuf}
impl Drop for Fixture{fn drop(&mut self){self.core.shutdown_owned_adapter();}}
fn fixture()->Fixture{
 let d=tempfile::tempdir().unwrap();let root=d.path().to_string_lossy().to_string();let store=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());let manager=uuid::Uuid::new_v4().to_string();let source=uuid::Uuid::new_v4().to_string();
 for id in [&manager,&source]{store.enable_codex_watch(id,"fixture",&root,&WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("original-turn".into()),item_id:Some("final".into()),text:"【交付】 fictional".into()}).unwrap();}
 let zone=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"auto fixture","managerId":manager})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":source,"generation":1})).unwrap()).unwrap();
 let stage=d.path().join("stage.json");let log=d.path().join("writes.jsonl");std::fs::write(&stage,json!({"state":"completed","text":"\n【交付】 fictional"}).to_string()).unwrap();
 let script=r#"const fs=require('node:fs');const [cwd,source,stage,log]=process.argv.slice(1);let active={};require('node:readline').createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id===undefined)return;const s=JSON.parse(fs.readFileSync(stage));const id=q.params?.threadId;const busy=active[id]||s.state==='inProgress';let result={};if(q.method==='thread/read'||q.method==='thread/resume')result={thread:{id,cwd,status:{type:busy?'active':'idle'}}};else if(q.method==='thread/turns/list')result={data:[{id:active[id]||'original-turn',status:busy?'inProgress':s.state,itemsView:'notLoaded'}],nextCursor:null};else if(q.method==='thread/items/list')result={data:[{turnId:active[id]||'original-turn',item:{id:'final',type:'agentMessage',phase:'final_answer',text:s.text}}],nextCursor:null};else if(q.method==='thread/goal/get')result={goal:null};else if(q.method==='turn/start'){fs.appendFileSync(log,JSON.stringify(q.params)+'\n');active[id]='accepted-'+id;result={turn:{id:active[id]}};}else if(q.method!=='initialize')throw Error('unexpected '+q.method);process.stdout.write(JSON.stringify({id:q.id,result})+'\n');});"#;
 let mut cmd=std::process::Command::new("node");cmd.args(["-e",script,&root,&source,stage.to_str().unwrap(),log.to_str().unwrap()]);#[cfg(windows)]{use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}let mut a=crate::codex::adapter::CodexAdapter::start_shared_validation(cmd,Arc::new(|_|{})).unwrap();a.initialize().unwrap();let core=RouterCore{store,session:Arc::new(Mutex::new(Session{adapter:Some(a),..Default::default()}))};Fixture{d,core,zone,source,manager,stage,log}
}
/// Poll as Host does until the background checklist query settles.
fn drive(core:&RouterCore,claimable:Claimable,done:impl Fn()->bool){let until=std::time::Instant::now()+std::time::Duration::from_secs(8);loop{poll_with(core,claimable);if done(){return}assert!(std::time::Instant::now()<until,"auto-continue did not settle");std::thread::sleep(std::time::Duration::from_millis(20));}}
fn writes(f:&Fixture,thread:&str)->Vec<String>{std::fs::read_to_string(&f.log).unwrap_or_default().lines().map(|line|serde_json::from_str::<Value>(line).unwrap()).filter(|r|r["threadId"]==thread).map(|r|r["input"][0]["text"].as_str().unwrap().to_owned()).collect()}
#[test]fn no_claimable_item_or_failed_checklist_read_never_continues_and_tells_the_manager(){
 for (claimable,reason,hint) in [((|_,_|Ok(false)) as Claimable,"AUTO_CONTINUE_NO_CLAIMABLE","本线没有可领的件"),(|_,_|Err("CHECKLIST_UNAVAILABLE".into()),"AUTO_CONTINUE_CLAIMABLE_UNKNOWN","本线可领件查询未确认")]{
  let f=fixture();enable(&f);let old=crate::local_safety::now()-6*60_000;
  f.core.store.record_report_final(&f.source,1,"original-turn","\n【交付】 fictional").unwrap();f.core.store.publish_management_event(&f.source,1,"original-turn","TURN_RESULT","completed",None,old).unwrap();
  let settled=||f.core.store.member_auto_continue_history(&f.zone).unwrap().first().is_some_and(|r|r["delivery"]["status"]=="CANCELLED"&&r["delivery"]["errorCode"]==reason);
  drive(&f.core,claimable,settled);for _ in 0..3{poll_with(&f.core,claimable)}
  crate::management_zones::poll(&f.core.store,&f.core.session);
  assert!(writes(&f,&f.source).is_empty(),"{reason}");let told=writes(&f,&f.manager);assert_eq!(told.len(),1,"{reason}");assert!(told[0].contains(hint),"{}",told[0]);
 }
}
fn enable(f:&Fixture){f.core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":f.zone,"revision":2,"threadId":f.source,"generation":1,"reportMode":"IMPORTANT","autoContinue":true})).unwrap()).unwrap();}
#[test]fn isolated_delivery_notifies_manager_and_sends_one_fixed_continue_with_action_receipt(){
 let f=fixture();for _ in 0..3{poll_with(&f.core,|_,_|Ok(true));}assert!(!f.log.exists(),"default off must send nothing");enable(&f);
 f.core.store.record_report_final(&f.source,1,"original-turn","\n【交付】 fictional").unwrap();f.core.store.publish_management_event(&f.source,1,"original-turn","TURN_RESULT","completed",None,crate::local_safety::now()).unwrap();
 drive(&f.core,|_,_|Ok(true),||f.core.store.member_auto_continue_history(&f.zone).unwrap().first().is_some_and(|r|r["delivery"]["status"]=="SENT"));
 for _ in 0..2{crate::management_zones::poll(&f.core.store,&f.core.session);}
 assert_eq!(writes(&f,&f.source),vec![INSTRUCTION.to_owned()]);assert!(writes(&f,&f.manager).is_empty(),"an ordinary completion waits up to five minutes for an idle manager");
 // Once the oldest completion is five minutes old, one merged notice covers both.
 f.core.store.record_report_final(&f.source,1,"earlier-turn","【交付】 earlier").unwrap();f.core.store.publish_management_event(&f.source,1,"earlier-turn","TURN_RESULT","completed",None,crate::local_safety::now()-6*60_000).unwrap();
 for _ in 0..3{crate::management_zones::poll(&f.core.store,&f.core.session);}
 let told=writes(&f,&f.manager);assert_eq!(told.len(),1);assert!(told[0].contains("metadata only")&&told[0].contains(&f.source));assert_eq!(writes(&f,&f.source).len(),1);
 let actions=f.core.store.member_auto_continue_history(&f.zone).unwrap();assert_eq!(actions.len(),1);assert_eq!(actions[0]["delivery"]["status"],"SENT");
 let g=f.core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"isolated receipt reader".into(),expires_at:crate::local_safety::now()+600000}).unwrap();let read=crate::assistant_mcp::call(&f.core,&g.id,"starling_action_receipt",json!({"actionId":actions[0]["id"],"expectedHash":actions[0]["payloadHash"]})).unwrap();assert_eq!(read["operation"],"AUTO_CONTINUE");assert_eq!(read["delivery"]["status"],"SENT");assert!(f.d.path().is_dir());
}
#[test]fn non_delivery_failure_interruption_busy_and_manager_stop_never_continue(){
 for (state,text,stop) in [("completed","【待审】 fixture",false),("completed","【卡住】 fixture",false),("completed","no tag",false),("failed","【交付】 fixture",false),("interrupted","【交付】 fixture",false),("inProgress","【交付】 fixture",false),("completed","【交付】 fixture",true)]{
  let f=fixture();enable(&f);std::fs::write(&f.stage,json!({"state":state,"text":text}).to_string()).unwrap();if stop{f.core.store.override_member_auto_continue(&f.source,Some("original-turn")).unwrap();}for _ in 0..3{poll_with(&f.core,|_,_|Ok(true));std::thread::sleep(std::time::Duration::from_millis(50));}assert!(!f.log.exists(),"{state} / {text} / stop={stop}");
 }
}
#[test]fn permission_unknown_receipt_and_goal_blockers_are_not_idle(){
 for extra in [json!({"requests":[{"responseSent":false}]}),json!({"asyncQuestions":[{}]}),json!({"goal":{"status":"paused"}}),json!({"goal":{"status":"usageLimited"}}),json!({"replies":[{"status":"UNKNOWN"}]}),json!({"externalBusy":true})]{let mut v=json!({"ownedTurnId":null});v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());assert!(blocked(&v));}
}
#[test]fn claude_auto_continue_uses_idle_send_and_manager_stop_cancels_before_native_offer(){
 for stop in [false,true]{
  let d=tempfile::tempdir().unwrap();let store=Arc::new(RouterStore::open_at(d.path().join("claude.db")).unwrap());let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Session::default()))};let pair=store.create_claude_connection().unwrap();let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();let turn=uuid::Uuid::new_v4().to_string();let thread=format!("claude_code:{sid}");let now=crate::local_safety::now();
  let event=|kind:&str,sequence|router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence,cwd:d.path().to_string_lossy().into(),version:"2.1.295".into(),kind:kind.into(),turn_id:Some(turn.clone()),text:(kind=="COMPLETE").then(||"【交付】 isolated Claude result".into()),completed_at:(kind=="COMPLETE").then_some(now)};
  for(n,kind)in ["SESSION_START","RUNNING","COMPLETE"].iter().enumerate(){store.ingest_claude_event(&pair.token,&event(kind,n as i64+1)).unwrap();}
  for id in [&thread,&uuid::Uuid::new_v4().to_string()]{store.enable_codex_watch(id,"fixture",&d.path().to_string_lossy(),&WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(turn.clone()),item_id:None,text:"【交付】 isolated".into()}).unwrap();}
  let manager=store.codex_watches().unwrap().into_iter().find(|w|w.thread_id!=thread).unwrap().thread_id;let zone=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Claude auto fixture","managerId":manager})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":thread,"generation":1})).unwrap()).unwrap();store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":zone,"revision":2,"threadId":thread,"generation":1,"autoContinue":true})).unwrap()).unwrap();
  let beat=event("HEARTBEAT",4);store.ingest_claude_event(&pair.token,&beat).unwrap();assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());drive(&core,|_,_|Ok(true),||store.member_auto_continue_history(&zone).unwrap().first().is_some_and(|r|store.watch_reply(r["id"].as_str().unwrap()).unwrap().is_some()));let rows=store.member_auto_continue_history(&zone).unwrap();assert_eq!(rows.len(),1);let id=rows[0]["id"].as_str().unwrap();let pending=store.watch_reply(id).unwrap().unwrap();assert_eq!(pending.mode,"SEND");assert_eq!(pending.status,"QUEUED");
  if stop{store.override_member_auto_continue(&thread,Some(&turn)).unwrap();assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());assert_eq!(store.watch_reply(id).unwrap().unwrap().status,"CANCELLED");}
  else{let offered=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_eq!(offered.text,INSTRUCTION);assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());let native=uuid::Uuid::new_v4().to_string();store.accept_claude_manual_receipt(&pair.token,&router_core::store::claude_manual::ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:offered.request_id,session_id:sid.clone(),instance_id:instance.clone(),cwd:d.path().to_string_lossy().into(),status:"SENT".into(),message_id:Some(native.clone()),text_sha256:offered.text_sha256}).unwrap();assert_eq!(store.member_auto_continue_receipt(id,None).unwrap().unwrap()["nativeMessageId"],native);}
  core.shutdown_owned_adapter();
 }
}
