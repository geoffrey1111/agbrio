use super::*;
use serde_json::json;
#[test]fn review_is_separate_default_off_and_fixed_receipt_policy(){
 let(d,s,z,t)=fixture();
 s.record_codex_watch(&t,1,&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("turn-1".into()),item_id:Some("final".into()),text:"【待审】 isolated".into()}).unwrap();
 config(&s,&z,&t,2,true);
 assert!(!s.auto_continue_members().unwrap()[0].probe);
 let change=|revision,enabled|serde_json::from_value(json!({"requestId":Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":z,"revision":revision,"threadId":t,"generation":1,"autoContinueReview":enabled})).unwrap();
 s.change_management_zone(&change(3,true)).unwrap();
 let m=s.auto_continue_members().unwrap().remove(0);assert!(m.probe);assert_eq!(m.instruction,REVIEW_INSTRUCTION);
 let id=s.stage_member_auto_continue(&m,"turn-1","turn-1").unwrap();assert!(s.claim_member_auto_continue(&id).unwrap());
 let mut reply=intent(&m,&id);assert!(s.prepare_watch_reply(&reply).is_err(),"old instruction cannot replace review intent");
 reply.text=REVIEW_INSTRUCTION.into();s.prepare_watch_reply(&reply).unwrap();
 s.change_management_zone(&change(4,true)).unwrap();assert_eq!(s.watch_reply(&id).unwrap().unwrap().status,"QUEUED","same-value policy does not cancel a pending action");
 s.change_management_zone(&change(5,false)).unwrap();assert_eq!(s.watch_reply(&id).unwrap().unwrap().status,"CANCELLED");
 s.change_management_zone(&change(6,true)).unwrap();assert!(!s.auto_continue_members().unwrap()[0].probe,"same turn cannot be replayed after policy toggle");
 drop(s);let reopened=RouterStore::open_at(d.path().join("router.db")).unwrap();assert!(!reopened.auto_continue_members().unwrap()[0].probe);
 for text in ["【待审】【卡住】 x","【待审】【停】 x","normal\n【待审】 x","【阻塞】 x"]{assert_eq!(instruction(text,true),None)}
}
fn fixture()->(tempfile::TempDir,RouterStore,String,String){
 let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("router.db")).unwrap();let manager=Uuid::new_v4().to_string();let member=Uuid::new_v4().to_string();
 for id in [&manager,&member]{s.enable_codex_watch(id,"isolated",&d.path().to_string_lossy(),&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("turn-1".into()),item_id:Some("final".into()),text:"【交付】 isolated".into()}).unwrap();}
 let zone=s.change_management_zone(&serde_json::from_value(json!({"requestId":Uuid::new_v4().to_string(),"action":"CREATE","name":"auto test","managerId":manager})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
 s.change_management_zone(&serde_json::from_value(json!({"requestId":Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":member,"generation":1})).unwrap()).unwrap();(d,s,zone,member)
}
fn config(s:&RouterStore,zone:&str,member:&str,revision:i64,enabled:bool){s.change_management_zone(&serde_json::from_value(json!({"requestId":Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":zone,"revision":revision,"threadId":member,"generation":1,"autoContinue":enabled})).unwrap()).unwrap();}
fn intent(m:&Member,id:&str)->watch_reply::WatchReply{watch_reply::WatchReply{id:id.into(),thread_id:m.thread_id.clone(),cwd:m.cwd.clone(),generation:m.generation,source_sequence:None,expected_turn_id:Some("turn-1".into()),mode:"SEND".into(),text:INSTRUCTION.into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0}}
#[test]fn default_off_same_cas_and_only_first_nonempty_delivery_line(){
 let(_d,s,z,t)=fixture();assert!(s.auto_continue_members().unwrap().is_empty());assert_eq!(s.management_zones().unwrap()["zones"][0]["members"][0]["autoContinue"],false);
 config(&s,&z,&t,2,true);assert_eq!(s.auto_continue_members().unwrap().len(),1);assert!(s.change_management_zone(&serde_json::from_value(json!({"requestId":Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":z,"revision":2,"threadId":t,"generation":1,"autoContinue":false})).unwrap()).is_err());
 assert!(delivered("\n \n【交付】 done"));for text in ["【待审】 x","【卡住】 x","【阻塞】 x","【找总管理】 x","【停：等用户】","normal\n【交付】 x","【交付】【停】"]{assert!(!delivered(text));}
 config(&s,&z,&t,3,false);assert!(s.auto_continue_members().unwrap().is_empty());
}
#[test]fn once_per_exact_turn_claim_and_restart_never_resend(){
 let(d,s,z,t)=fixture();config(&s,&z,&t,2,true);let m=s.auto_continue_members().unwrap().remove(0);let id=s.stage_member_auto_continue(&m,"turn-1","turn-1").unwrap();assert_eq!(id,s.stage_member_auto_continue(&m,"turn-1","turn-1").unwrap());assert!(s.claim_member_auto_continue(&id).unwrap());assert!(!s.claim_member_auto_continue(&id).unwrap());
 s.prepare_watch_reply(&intent(&m,&id)).unwrap();s.claim_watch_reply(&id).unwrap();s.finish_watch_reply(&id,"SENT",Some("next-native-turn"),None).unwrap();let r=s.member_auto_continue_receipt(&id,None).unwrap().unwrap();assert_eq!(r["delivery"]["status"],"SENT");assert_eq!(r["origin"],"OWNER_MEMBER_POLICY");assert!(s.member_auto_continue_receipt(&id,Some("wrong")).is_err());drop(s);
 let s=RouterStore::open_at(d.path().join("router.db")).unwrap();assert!(!s.claim_member_auto_continue(&id).unwrap());assert_eq!(s.member_auto_continue_history(&z).unwrap()[0]["id"],id);
}
#[test]fn manager_override_cancels_unwritten_and_does_not_block_explicit_input(){
 let(_d,s,z,t)=fixture();config(&s,&z,&t,2,true);let m=s.auto_continue_members().unwrap().remove(0);let id=s.stage_member_auto_continue(&m,"turn-1","turn-1").unwrap();s.claim_member_auto_continue(&id).unwrap();s.prepare_watch_reply(&intent(&m,&id)).unwrap();
 let mut manual=intent(&m,&Uuid::new_v4().to_string());manual.text="manager correction".into();s.prepare_watch_reply(&manual).unwrap();assert_eq!(s.watch_reply(&id).unwrap().unwrap().status,"CANCELLED");s.claim_watch_reply(&manual.id).unwrap();assert!(!s.claim_member_auto_continue(&id).unwrap());
}
#[test]fn stop_before_observer_and_disable_after_staging_are_durable_cancellations(){
 let(_d,s,z,t)=fixture();config(&s,&z,&t,2,true);s.override_member_auto_continue(&t,Some("turn-1")).unwrap();let m=s.auto_continue_members().unwrap().remove(0);let id=s.stage_member_auto_continue(&m,"turn-1","turn-1").unwrap();assert!(!s.claim_member_auto_continue(&id).unwrap());
 let next=s.stage_member_auto_continue(&m,"turn-2","turn-2").unwrap();config(&s,&z,&t,3,false);assert!(!s.claim_member_auto_continue(&next).unwrap());assert_eq!(s.member_auto_continue_receipt(&next,None).unwrap().unwrap()["status"],"CANCELLED");
}
#[test]fn native_claim_wins_stop_race_unknown_is_retained_and_never_replayed(){
 let(_d,s,z,t)=fixture();config(&s,&z,&t,2,true);let m=s.auto_continue_members().unwrap().remove(0);let id=s.stage_member_auto_continue(&m,"turn-1","turn-1").unwrap();s.claim_member_auto_continue(&id).unwrap();s.prepare_watch_reply(&intent(&m,&id)).unwrap();s.claim_watch_reply(&id).unwrap();s.finish_watch_reply(&id,"UNKNOWN",None,None).unwrap();s.override_member_auto_continue(&t,Some("turn-1")).unwrap();assert_eq!(s.watch_reply(&id).unwrap().unwrap().status,"UNKNOWN");assert!(!s.claim_member_auto_continue(&id).unwrap());
}

#[test]fn pi_policy_uses_native_terminal_identity_and_cancels_ready_but_preserves_unknown(){
 for admitted in [false,true]{
  let(d,s,z,_)=fixture();let root=d.path().to_string_lossy().to_string();let scope=s.pi_authorize_directory(&root,false,false).unwrap();let selected=super::super::pi::Selection{provider:"openai".into(),model:"fixture".into(),thinking:"high".into()};
  let task=s.pi_begin_create("isolated-create","isolated-grant",&scope.id,scope.generation,&root,"fixture",super::super::pi::Parent{provider:"CODEX".into(),external_id:"fixture-parent".into(),cwd:root.clone()},Some(&selected)).unwrap();
  let sid=Uuid::new_v4().to_string();let thread=format!("pi:{sid}");s.pi_checkpoint_session(&task.id,&sid,"fixture.jsonl",false,&selected,"DEFAULT","fixture-epoch").unwrap();s.pi_set_state(&task.id,"RESULT_READY",Some(&json!({"nativeTerminalReceiptId":"terminal-proof-1","lastAssistant":{"stopReason":"stop"}})),None).unwrap();
  s.enable_codex_watch(&thread,"fixture",&root,&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(sid.clone()),item_id:None,text:"【交付】 isolated Pi".into()}).unwrap();
  s.change_management_zone(&serde_json::from_value(json!({"requestId":Uuid::new_v4().to_string(),"action":"ADD","zoneId":z,"revision":2,"threadId":thread,"generation":1})).unwrap()).unwrap();config(&s,&z,&thread,3,true);
  let m=s.auto_continue_members().unwrap().into_iter().find(|m|m.thread_id==thread).unwrap();assert_eq!(m.current_turn.as_deref(),Some("terminal-proof-1"));let id=s.stage_member_auto_continue(&m,"terminal-proof-1",&sid).unwrap();assert!(s.claim_member_auto_continue(&id).unwrap());
  assert!(s.pi_claim_command(&task.id,&id,1,"AUTO",&json!({"text":INSTRUCTION})).is_err());let (receipt,created)=s.pi_claim_command(&task.id,&id,1,"SEND",&json!({"text":INSTRUCTION})).unwrap();assert!(created);
  if admitted{assert!(s.pi_begin_native_command(&task.id,&id,&receipt.payload_hash,1,"SEND").unwrap());s.pi_finish_command(&task.id,&id,&receipt.payload_hash,"UNKNOWN",None,Some("fixture-unconfirmed")).unwrap();}
  s.override_member_auto_continue(&thread,None).unwrap();let r=s.member_auto_continue_receipt(&id,None).unwrap().unwrap();assert_eq!(r["status"],if admitted{"UNKNOWN"}else{"CANCELLED"});assert!(!s.claim_member_auto_continue(&id).unwrap());
 }
}
