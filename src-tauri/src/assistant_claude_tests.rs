use super::*;
use crate::host_application::Session;
use router_core::claude_code::Event;
use std::sync::{Arc,Mutex};

#[test]
fn reviewed_claude_text_roundtrip_uses_one_native_offer_and_independent_receipt(){
 reviewed_roundtrip(false,false);reviewed_roundtrip(false,true);
}
#[test]
fn reviewed_manager_text_roundtrip_needs_no_separate_watch(){
 reviewed_roundtrip(true,false);
}
fn reviewed_roundtrip(manager_only:bool,direct:bool){
 let temp=tempfile::tempdir().unwrap();let store=Arc::new(router_core::store::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Session::default()))};
 let pair=store.create_claude_connection().unwrap();let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();let turn=uuid::Uuid::new_v4().to_string();let thread=format!("claude_code:{sid}");
 let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
 let event=|kind:&str,n|Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:n,cwd:temp.path().to_string_lossy().into(),version:"2.1.295".into(),kind:kind.into(),turn_id:Some(turn.clone()),text:(kind=="COMPLETE").then(||"Fixture reply".into()),completed_at:(kind=="COMPLETE").then_some(now)};
 for (n,kind) in ["SESSION_START","RUNNING","COMPLETE"].iter().enumerate(){store.ingest_claude_event(&pair.token,&event(kind,n as i64+1)).unwrap();}
 if manager_only {
  store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Fixture management","managerId":thread})).unwrap()).unwrap();
  assert!(store.codex_watches().unwrap().is_empty());
 } else if !direct {
  store.enable_codex_watch(&thread,"Fixture",&temp.path().to_string_lossy(),&router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(turn.clone()),item_id:None,text:"Fixture reply".into()}).unwrap();
 }
 let watch=store.send_chat_context(&thread).unwrap();let watch_count=store.codex_watches().unwrap().len();
 let beat=event("HEARTBEAT",4);store.ingest_claude_event(&pair.token,&beat).unwrap();store.offer_claude_manual(&pair.token,&beat).unwrap();
 let grant=store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Fixture".into(),expires_at:now+600000}).unwrap();
 let call=|name:&str,args|crate::assistant_mcp::call(&core,&grant.id,name,args);
 let read=call("starling_read_chat",json!({"threadId":thread})).unwrap();assert_eq!(read["sendCapabilities"]["text"],true);assert_eq!(read["sendContext"]["generation"],watch.generation);assert!(read["history"]["messages"].is_array());
 for variant in [json!({"action":"READ","threadId":thread}),json!({"action":"READ","threadId":thread,"brief":true}),json!({"action":"READ","threadId":thread,"compact":true})]{let view=crate::conversation_control::command(&core,"fixture-read",variant).unwrap();assert_eq!(view["watch"]["generation"],watch.generation);}
 assert_eq!(store.codex_watches().unwrap().len(),watch_count);
 let input=json!({"threadId":thread,"generation":watch.generation,"text":"Authorized fixture message","mode":"AUTO"});
 let action=call("starling_prepare_action",json!({"requestId":"fixture-send","operation":"SEND_CHAT","input":input})).unwrap();
 assert_eq!(action["input"]["mode"],"AUTO");assert_ne!(action["input"]["queueRequested"],true);
 let review=json!({"actionId":action["id"],"expectedHash":action["payloadHash"],"ruleId":null,"useOwnerAnswer":false,"assessment":"Authorized fixture message to the exact manager"});
 assert_eq!(call("starling_execute_action",review.clone()).unwrap()["status"],"APPLIED");assert_eq!(call("starling_execute_action",review).unwrap()["status"],"APPLIED");
 let reference=json!({"actionId":action["id"],"expectedHash":action["payloadHash"]});
 assert_eq!(call("starling_action_receipt",reference.clone()).unwrap()["delivery"]["status"],"QUEUED");
 let offer=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_eq!(offer.text,"Authorized fixture message");assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
 let native=uuid::Uuid::new_v4().to_string();store.accept_claude_manual_receipt(&pair.token,&router_core::store::claude_manual::ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:offer.request_id,session_id:sid.clone(),instance_id:instance.clone(),cwd:temp.path().to_string_lossy().into(),status:"SENT".into(),message_id:Some(native.clone()),text_sha256:offer.text_sha256}).unwrap();
 let receipt=call("starling_action_receipt",reference).unwrap();assert_eq!(receipt["delivery"]["status"],"SENT");assert_eq!(receipt["nativeMessageId"],native);
 let owner=crate::conversation_control::command(&core,"fixture-receipt",json!({"action":"RECEIPT","threadId":thread,"replyId":action["id"]})).unwrap();assert_eq!(owner["status"],"SENT");
 assert_eq!(crate::claude_chat::command(&core,ChatCommand::Receipt{thread_id:thread.clone(),id:action["id"].as_str().unwrap().into()}).unwrap()["status"],"SENT");
 store.ingest_claude_event(&pair.token,&event("RUNNING",5)).unwrap();
 let options=ReplyOptions::default();assert!(validate(&core,&thread,watch.generation,"AUTO",false,Some(&turn),&options).is_ok());assert!(validate(&core,&thread,watch.generation,"STEER",false,Some(&turn),&options).is_ok());assert_eq!(store.codex_watches().unwrap().len(),watch_count);assert!(validate(&core,&thread,watch.generation,"QUEUE",true,None,&options).is_ok());
 assert!(validate(&core,&thread,watch.generation,"QUEUE",true,Some("previous-observed-turn"),&options).is_ok());
 let busy=call("starling_prepare_action",json!({"requestId":"fixture-busy-steer","operation":"SEND_CHAT","input":{"threadId":thread,"generation":watch.generation,"text":"Exact busy-turn guidance","mode":"AUTO","expectedTurnId":turn}})).unwrap();
 call("starling_execute_action",json!({"actionId":busy["id"],"expectedHash":busy["payloadHash"],"ruleId":null,"useOwnerAnswer":false,"assessment":"Approved guidance for the exact active fixture turn"})).unwrap();
 let busy_beat=event("HEARTBEAT",6);store.ingest_claude_event(&pair.token,&busy_beat).unwrap();
 let offered=store.offer_claude_manual(&pair.token,&busy_beat).unwrap().unwrap();assert_eq!(offered.mode,"STEER");assert_eq!(offered.text,"Exact busy-turn guidance");assert!(store.offer_claude_manual(&pair.token,&busy_beat).unwrap().is_none());assert_eq!(store.codex_watches().unwrap().len(),watch_count);
 store.accept_claude_manual_receipt(&pair.token,&router_core::store::claude_manual::ManualReceipt{offer_id:offered.offer_id,reason:None,native_attempted:None,request_id:offered.request_id,session_id:sid.clone(),instance_id:instance.clone(),cwd:temp.path().to_string_lossy().into(),status:"SENT".into(),message_id:Some(uuid::Uuid::new_v4().to_string()),text_sha256:offered.text_sha256}).unwrap();
 store.ingest_claude_event(&pair.token,&event("WAITING_DECISION",7)).unwrap();assert_eq!(validate(&core,&thread,watch.generation,"QUEUE",true,None,&options).unwrap_err(),"CLAUDE_NATIVE_APPROVAL_PENDING");
 for mode in ["AUTO","STEER"]{assert_eq!(validate(&core,&thread,watch.generation,mode,false,Some(&turn),&options).unwrap_err(),"CLAUDE_NATIVE_APPROVAL_PENDING");}
}

#[test]
fn claude_queue_survives_busy_turn_changes_and_prior_late_receipt_without_not_sent(){
 let temp=tempfile::tempdir().unwrap();let store=Arc::new(router_core::store::RouterStore::open_at(temp.path().join("router.db")).unwrap());let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Session::default()))};
 let pair=store.create_claude_connection().unwrap();let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();let thread=format!("claude_code:{sid}");let root=temp.path().to_string_lossy().to_string();let old=uuid::Uuid::new_v4().to_string();let next=uuid::Uuid::new_v4().to_string();let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
 let event=|kind:&str,n,turn:&str|Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:n,cwd:root.clone(),version:"2.1.295".into(),kind:kind.into(),turn_id:Some(turn.into()),text:(kind=="COMPLETE").then(||"Fixture completed".into()),completed_at:(kind=="COMPLETE").then_some(now)};
 for (n,kind) in ["SESSION_START","RUNNING"].iter().enumerate(){store.ingest_claude_event(&pair.token,&event(kind,n as i64+1,&old)).unwrap();}
 store.enable_codex_watch(&thread,"Fixture",&root,&router_core::store::codex_watch::WatchSnapshot{state:"RUNNING".into(),turn_id:Some(old.clone()),item_id:None,text:String::new()}).unwrap();let generation=store.codex_chat_context(&thread).unwrap().generation;
 let grant=store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Fixture".into(),expires_at:now+600000}).unwrap();let call=|name:&str,args|crate::assistant_mcp::call(&core,&grant.id,name,args);
 let prepare=|name:&str,text:&str|call("starling_prepare_action",json!({"requestId":name,"operation":"SEND_CHAT","input":{"threadId":thread,"generation":generation,"text":text,"mode":"QUEUE","queueRequested":true,"expectedTurnId":old}})).unwrap();
 let execute=|a:&serde_json::Value|call("starling_execute_action",json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":null,"useOwnerAnswer":false,"assessment":"Owner-authorized isolated queue fixture"})).unwrap();
 let first=prepare("first","first queued fixture");assert_eq!(execute(&first)["status"],"APPLIED");let beat=event("HEARTBEAT",3,&old);store.ingest_claude_event(&pair.token,&beat).unwrap();assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
 store.ingest_claude_event(&pair.token,&event("COMPLETE",4,&old)).unwrap();let offered=store.offer_claude_manual(&pair.token,&event("HEARTBEAT",5,&old)).unwrap().unwrap();store.finish_watch_reply(&offered.request_id,"UNKNOWN",None,Some("fixture late receipt")).unwrap();
 store.ingest_claude_event(&pair.token,&event("RUNNING",6,&next)).unwrap();let second=prepare("second","second queued fixture");assert_eq!(execute(&second)["status"],"APPLIED");assert_eq!(store.watch_reply(second["id"].as_str().unwrap()).unwrap().unwrap().status,"QUEUED");assert!(store.offer_claude_manual(&pair.token,&event("HEARTBEAT",7,&next)).unwrap().is_none());
 store.accept_claude_manual_receipt(&pair.token,&router_core::store::claude_manual::ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:offered.request_id,session_id:sid.clone(),instance_id:instance.clone(),cwd:root.clone(),status:"SENT".into(),message_id:Some(uuid::Uuid::new_v4().to_string()),text_sha256:offered.text_sha256}).unwrap();assert!(store.offer_claude_manual(&pair.token,&event("HEARTBEAT",8,&next)).unwrap().is_none());
 store.ingest_claude_event(&pair.token,&event("COMPLETE",9,&next)).unwrap();let delivered=store.offer_claude_manual(&pair.token,&event("HEARTBEAT",10,&next)).unwrap().unwrap();assert_eq!(delivered.text,"second queued fixture");assert!(store.offer_claude_manual(&pair.token,&event("HEARTBEAT",11,&next)).unwrap().is_none());let native=uuid::Uuid::new_v4().to_string();
 store.accept_claude_manual_receipt(&pair.token,&router_core::store::claude_manual::ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:delivered.request_id,session_id:sid,instance_id:instance,cwd:root,status:"SENT".into(),message_id:Some(native.clone()),text_sha256:delivered.text_sha256}).unwrap();let receipt=call("starling_action_receipt",json!({"actionId":second["id"],"expectedHash":second["payloadHash"]})).unwrap();assert_eq!(receipt["delivery"]["status"],"SENT");assert_eq!(receipt["nativeMessageId"],native);
}
