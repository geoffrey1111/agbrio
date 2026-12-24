use super::*;
use crate::host_application::{RouterCore,Session};
use router_core::store::{RouterStore,assistant::{GrantInput,BriefRule},role_bridge::RoleBindingInput};
use serde_json::{json,Value};
use std::time::Instant;
// Exact published INSTANCE surface; legacy BRIDGE remains the separate eight-tool allowlist.
const INSTANCE_MCP_TOOLS:&[&str]=&[
 "starling_list_chat_files","starling_read_chat_file","starling_capabilities","starling_diagnostics",
 "starling_list_boards","starling_read_board","starling_read_bridge","starling_read_source",
 "starling_prepare_handoff","starling_edit_handoff","starling_request_decision","starling_record_answer",
 "starling_confirm_and_send","starling_read_app","starling_read_report","starling_list_conversations",
 "starling_list_pi_models","starling_list_codex_models","starling_list_agent_models","starling_read_chat",
 "starling_prepare_action","starling_ask_action_decision","starling_answer_action","starling_execute_action",
 "starling_withdraw_queued_chat","starling_action_receipt","starling_receipt",
];
fn assert_instance_mcp_tools(tools:&Value){
 let mut actual:Vec<_>=tools.as_array().unwrap().iter().map(|t|t["name"].as_str().unwrap()).collect();actual.sort_unstable();
 let mut expected=INSTANCE_MCP_TOOLS.to_vec();expected.retain(|name|!cfg!(target_os="macos")||*name!="starling_list_pi_models");expected.sort_unstable();assert_eq!(actual,expected);
}
#[test]
fn mcp_new_chat_first_message_needs_no_notification_and_has_exactly_one_native_send(){
 let(dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();
 let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"First task fixture".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 let call=|name:&str,input:Value|crate::assistant_mcp::call(&core,&g.id,name,input);
 let created=call("starling_prepare_action",json!({"requestId":"create-for-first-send","operation":"CREATE_CHAT","input":{"directory":dir.path()}})).unwrap();
 let approved=|a:&Value|json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Owner-delegated offline fixture"});
 let receipt=call("starling_execute_action",approved(&created)).unwrap();assert_eq!(receipt["status"],"APPLIED");
 assert!(core.store.codex_watch_feed(0).unwrap().events.is_empty());assert!(!dir.path().join("native-writes.jsonl").exists());
 let mut input=receipt["result"]["nextActionInput"].clone();assert_eq!(receipt["result"]["nextActionRequiredFields"],json!(["text"]));assert!(input["sourceSequence"].is_null());input["text"]=json!("Fictional first task, no real provider.");
 let id=input["threadId"].as_str().unwrap().to_string();let chat=call("starling_read_chat",json!({"threadId":id})).unwrap();assert_eq!(chat["sendContext"],receipt["result"]["nextActionInput"]);
 for sequence in [-1,0,9000000]{let mut bad=input.clone();bad["sourceSequence"]=json!(sequence);let error=call("starling_prepare_action",json!({"requestId":format!("invalid-sequence-{sequence}"),"operation":"SEND_CHAT","input":bad})).unwrap_err();assert!(error.contains("SEND_CHAT.sourceSequence"));assert!(error.contains("null"));}
 assert!(!dir.path().join("native-writes.jsonl").exists());
 // The first message is independent of retained notifications, including when
 // optional fields are omitted rather than supplied as null.
 input.as_object_mut().unwrap().remove("sourceSequence");input.as_object_mut().unwrap().remove("expectedTurnId");
 let action=call("starling_prepare_action",json!({"requestId":"exact-first-task","operation":"SEND_CHAT","input":input})).unwrap();let approval=approved(&action);
 let sent=call("starling_execute_action",approval.clone()).unwrap();assert_eq!(sent["status"],"APPLIED");assert_eq!(sent["result"]["status"],"SENT");assert_eq!(call("starling_execute_action",approval).unwrap(),sent);
 let writes=std::fs::read_to_string(dir.path().join("native-writes.jsonl")).unwrap();assert_eq!(writes.lines().count(),1);assert!(writes.contains("turn/start"));assert!(writes.contains("Fictional first task"));
 assert_eq!(core.store.watch_replies(&id).unwrap().len(),1);core.shutdown_owned_adapter();
}

#[test]
fn mcp_send_notification_anchor_rejects_another_thread_before_preparing(){
 let(_dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Anchor fixture".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 let idle=router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
 for id in ["anchor-first","anchor-other"]{core.store.enable_codex_watch(id,id,_dir.path().to_str().unwrap(),&idle).unwrap();let w=core.store.codex_chat_context(id).unwrap();core.store.record_codex_watch(id,w.generation,&router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("fixture-turn".into()),item_id:Some("item".into()),text:"fixture result".into()}).unwrap();}
 let events=core.store.codex_watch_feed(0).unwrap().events;let target=core.store.codex_chat_context("anchor-first").unwrap();
 for e in events{let result=crate::assistant_mcp::call(&core,&g.id,"starling_prepare_action",json!({"requestId":format!("event-{}",e.sequence),"operation":"SEND_CHAT","input":{"threadId":target.thread_id,"generation":target.generation,"sourceSequence":e.sequence,"text":"fixture"}}));if e.thread_id==target.thread_id{assert!(result.is_ok());}else{assert!(result.unwrap_err().contains("SEND_CHAT.sourceSequence"));}}
 assert!(core.store.watch_replies(&target.thread_id).unwrap().is_empty());core.shutdown_owned_adapter();
}
#[cfg(windows)]
#[path="assistant_events_http_tests.rs"]
mod events_contract;
fn now_ms()->i64{clock() as i64*1000}
#[test]fn mcp_sender_can_withdraw_only_its_own_unattempted_queue_without_native_write(){
 let(dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();
 let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Queue sender".into(),rules:old.rules.clone(),expires_at:now_ms()+600000}).unwrap();
 let other=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Other sender".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 std::fs::write(dir.path().join("native-active"),b"active").unwrap();crate::codex_watch::enable(&core,"qa-watch-original").unwrap();let w=core.store.codex_chat_context("qa-watch-original").unwrap();
 let call=|name:&str,input:Value|crate::assistant_mcp::call(&core,&g.id,name,input);
 let p=call("starling_prepare_action",json!({"requestId":"original-queue-for-withdrawal","operation":"SEND_CHAT","input":{"threadId":w.thread_id,"generation":w.generation,"mode":"QUEUE","queueRequested":true,"text":"fictional queue to withdraw"}})).unwrap();
 let approval=json!({"actionId":p["id"],"expectedHash":p["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Isolated pending queue"});assert_eq!(call("starling_execute_action",approval).unwrap()["status"],"APPLIED");
 let pending=call("starling_read_chat",json!({"threadId":w.thread_id})).unwrap();assert_eq!(pending["state"]["queueStatus"]["oldestReplyId"],p["id"]);assert_eq!(pending["state"]["queueStatus"]["reason"],"NATIVE_TURN_RUNNING");
 let reference=json!({"actionId":p["id"],"expectedHash":p["payloadHash"]});assert!(crate::assistant_mcp::call(&core,&other.id,"starling_withdraw_queued_chat",reference.clone()).is_err());
 let withdrawn=call("starling_withdraw_queued_chat",reference.clone()).unwrap();assert_eq!(withdrawn["withdrawn"],true);assert_eq!(withdrawn["delivery"],"NOT_SENT");assert_eq!(withdrawn["reason"],"SENDER_WITHDREW_NOT_SENT");assert_eq!(call("starling_withdraw_queued_chat",reference.clone()).unwrap(),withdrawn);
 let receipt=call("starling_action_receipt",reference).unwrap();assert_eq!(receipt["delivery"]["status"],"CANCELLED");assert_eq!(receipt["delivery"]["errorCode"],"SENDER_WITHDREW_NOT_SENT");assert!(!dir.path().join("native-writes.jsonl").exists());
 assert!(crate::assistant_mcp::tools()["tools"].as_array().unwrap().iter().any(|t|t["name"]=="starling_withdraw_queued_chat"));core.shutdown_owned_adapter();
}
#[test]#[ignore="explicit existing shared backend, creates one disposable empty Codex thread; no model prompt or owner-session mutation"]
fn real_mcp_create_empty_codex_and_read_without_any_model_turn(){
 let root=std::path::PathBuf::from(std::env::var("AGBRIO_CREATE_QA_ROOT").unwrap());assert!(root.is_absolute()&&root.is_dir());
 let store=Arc::new(RouterStore::open_at(root.join("isolated-create.db")).unwrap());
 let core=RouterCore{store,session:Arc::new(Mutex::new(Session::default())),};
 let mut command=std::process::Command::new("node");command.arg(std::env::var("AGBRIO_READONLY_TRANSPORT").unwrap()).arg(std::env::var("AGBRIO_READONLY_SHARED_URL").unwrap());
 #[cfg(windows)]{use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
 let mut adapter=crate::codex::adapter::CodexAdapter::start_shared_validation(command,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();core.session.lock().unwrap().adapter=Some(adapter);
 let g=core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Disposable create-only QA".into(),expires_at:now_ms()+600000}).unwrap();
 let call=|name:&str,input:Value|crate::assistant_mcp::call(&core,&g.id,name,input).unwrap();
 let a=call("starling_prepare_action",json!({"requestId":"real-empty-create-once","operation":"CREATE_CHAT","input":{"provider":"CODEX","directory":root,"label":"Starling create-only validation"}}));
 let approval=json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":null,"useOwnerAnswer":false,"assessment":"Owner-approved feature engineering, disposable empty thread only; no model task"});
 let r=call("starling_execute_action",approval.clone());assert_eq!(r["status"],"APPLIED","{r}");assert_eq!(r["result"]["firstMessageSent"],false);assert_eq!(call("starling_execute_action",approval),r);
 let id=r["result"]["threadId"].as_str().unwrap();let chat=call("starling_read_chat",json!({"threadId":id}));assert_eq!(chat["state"]["watch"]["threadId"],id);assert!(chat["history"]["messages"].as_array().unwrap().is_empty());
 assert!(core.store.watch_replies(id).unwrap().is_empty());let mut s=core.session.lock().unwrap();let a=s.adapter.as_mut().unwrap();assert!(!a.has_owned_turns());
 let cleanup=a.request("thread/archive",json!({"threadId":id}));
 std::fs::write(root.join("real-create-proof.json"),serde_json::to_vec_pretty(&json!({"threadId":id,"createAction":r["id"],"createOnce":true,"registeredWatch":true,"emptyHistoryReadable":true,"modelPrompts":0,"ownerThreadsMutated":false,"archiveCleanup":cleanup.is_ok(),"archiveError":cleanup.err()})).unwrap()).unwrap();drop(s);core.shutdown_owned_adapter();
}
#[test]fn mcp_created_codex_conversation_is_registered_readable_and_created_once_without_a_model_prompt(){
 let(dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();
 let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"New executor QA".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 let call=|name:&str,input:Value|crate::assistant_mcp::call(&core,&g.id,name,input).unwrap();
 assert!(crate::assistant_mcp::call(&core,&legacy,"starling_prepare_action",json!({"requestId":"legacy-no-create","operation":"CREATE_CHAT","input":{"directory":dir.path()}})).is_err());
 let create_dir=dir.path().join("different-native-directory");std::fs::create_dir(&create_dir).unwrap();
 let a=call("starling_prepare_action",json!({"requestId":"create-codex-once","operation":"CREATE_CHAT","input":{"provider":"CODEX","directory":create_dir,"label":"QA new executor"}}));
 let approve=json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Owner delegated one disposable executor"});
 let r=call("starling_execute_action",approve.clone());assert_eq!(r["status"],"APPLIED");assert_eq!(r["result"]["firstMessageSent"],false);
 let id=r["result"]["threadId"].as_str().unwrap();assert_eq!(id,"10000000-0000-4000-8000-000000000071");assert_eq!(call("starling_execute_action",approve),r);
 assert_eq!(std::fs::read_to_string(dir.path().join("native-creates.jsonl")).unwrap().lines().count(),1);assert!(!dir.path().join("native-writes.jsonl").exists());
 let chat=call("starling_read_chat",json!({"threadId":id}));assert_eq!(chat["state"]["watch"]["threadId"],id);assert!(chat["history"]["messages"].as_array().unwrap().is_empty());
 for input in [json!({"provider":"CLAUDE_CODE","directory":dir.path()}),json!({"directory":"relative/path"}),json!({"directory":dir.path(),"permissionMode":"bypassPermissions"})]{assert!(crate::assistant_mcp::call(&core,&g.id,"starling_prepare_action",json!({"requestId":"refused-create","operation":"CREATE_CHAT","input":input})).is_err());}
}
#[test]fn mcp_create_chat_settings_are_reviewed_validated_and_reported_without_a_prompt(){
 for tier in ["priority","default"]{
 let(dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Settings QA".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 let call=|name:&str,input:Value|crate::assistant_mcp::call(&core,&g.id,name,input).unwrap();let catalog=call("starling_list_codex_models",json!({}));assert_eq!(catalog["models"][0]["serviceTiers"][0]["id"],"priority");assert!(crate::assistant_mcp::call(&core,&legacy,"starling_list_codex_models",json!({})).is_err());
 for bad in [json!({"model":"missing"}),json!({"model":"fixture","effort":"ultra"}),json!({"model":"fixture","serviceTier":"fast"}),json!({"effort":"high"}),json!({"model":"fixture","config":{"sandbox":"danger-full-access"}})]{let mut input=json!({"directory":dir.path()});input.as_object_mut().unwrap().extend(bad.as_object().unwrap().clone());assert!(crate::assistant_mcp::call(&core,&g.id,"starling_prepare_action",json!({"requestId":"bad-settings","operation":"CREATE_CHAT","input":input})).is_err());}
 assert!(!dir.path().join("native-creates.jsonl").exists());let a=call("starling_prepare_action",json!({"requestId":"chosen-settings","operation":"CREATE_CHAT","input":{"directory":dir.path(),"model":"fixture","effort":"high","serviceTier":tier}}));assert_eq!(a["input"]["serviceTier"],tier);
 let approval=json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Exact chosen model, strength and speed"});let r=call("starling_execute_action",approval.clone());assert_eq!(r["status"],"APPLIED","{r}");assert_eq!(r["result"]["settings"]["model"],"fixture");assert_eq!(r["result"]["settings"]["effort"],"high");assert_eq!(r["result"]["settings"]["serviceTier"],if tier=="default"{Value::Null}else{json!(tier)});assert_eq!(call("starling_execute_action",approval),r);let lines=std::fs::read_to_string(dir.path().join("native-creates.jsonl")).unwrap();assert_eq!(lines.lines().count(),1);let params:Value=serde_json::from_str(lines.lines().next().unwrap()).unwrap();assert_eq!(params["config"],json!({"model_reasoning_effort":"high"}));assert!(params.get("sandbox").is_none()&&params.get("approvalPolicy").is_none());assert!(!dir.path().join("native-writes.jsonl").exists());
 }
}
#[test]fn create_settings_mismatch_keeps_created_identity_and_never_creates_again(){
 let(dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Mismatch QA".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();let call=|name:&str,input:Value|crate::assistant_mcp::call(&core,&g.id,name,input).unwrap();let a=call("starling_prepare_action",json!({"requestId":"one-created-identity","operation":"CREATE_CHAT","input":{"directory":dir.path(),"model":"fixture","effort":"high","serviceTier":"priority"}}));std::fs::write(dir.path().join("native-settings-mismatch"),b"fixture").unwrap();let approval=json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Do not silently replace settings"});let r=call("starling_execute_action",approval.clone());assert_eq!(r["status"],"UNKNOWN");assert_eq!(r["result"]["threadId"],"10000000-0000-4000-8000-000000000071");assert_eq!(r["result"]["settings"]["model"],"coerced");assert_eq!(r["result"]["requestedSettings"]["model"],"fixture");assert_eq!(call("starling_execute_action",approval),r);assert_eq!(std::fs::read_to_string(dir.path().join("native-creates.jsonl")).unwrap().lines().count(),1);assert!(!dir.path().join("native-writes.jsonl").exists());
}
#[test]fn mcp_normalizes_implicit_queue_before_review_and_returns_not_sent_for_a_prewrite_conflict(){
 let(_dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Follow-up QA".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 crate::codex_watch::enable(&core,"qa-watch-original").unwrap();let w=core.store.codex_chat_context("qa-watch-original").unwrap();
 let first=router_core::store::watch_reply::WatchReply{id:uuid::Uuid::new_v4().to_string(),thread_id:w.thread_id.clone(),cwd:w.cwd.clone(),generation:w.generation,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),text:"Earlier explicit queued input".into(),options:json!({"model":null,"effort":null,"attachments":[]}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};core.store.prepare_watch_reply(&first).unwrap();
 let a=crate::assistant_mcp::call(&core,&g.id,"starling_prepare_action",json!({"requestId":"not-an-implicit-queue","operation":"SEND_CHAT","input":{"threadId":w.thread_id,"generation":w.generation,"mode":"QUEUE","text":"New owner-approved follow-up"}})).unwrap();assert_eq!(a["input"]["mode"],"AUTO");
 let approval=json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Covered follow-up; preserve previous pending receipt"});
 let r=crate::assistant_mcp::call(&core,&g.id,"starling_execute_action",approval.clone()).unwrap();assert_eq!(r["status"],"FAILED");assert_eq!(r["result"]["delivery"],"NOT_SENT");assert_eq!(r["errorCode"],"REPLY_PREVIOUS_PENDING_CHECK_FIRST");assert_eq!(crate::assistant_mcp::call(&core,&g.id,"starling_execute_action",approval).unwrap(),r);
 assert!(core.store.watch_reply(a["id"].as_str().unwrap()).unwrap().is_none());assert_eq!(core.store.watch_reply(&first.id).unwrap().unwrap().status,"QUEUED");
}
#[test]fn mcp_busy_codex_followups_default_to_native_steer_instead_of_a_queue_or_second_turn(){
 let(dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Guide running executor".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 std::fs::write(dir.path().join("native-active"),b"active").unwrap();crate::codex_watch::enable(&core,"qa-watch-original").unwrap();let w=core.store.codex_chat_context("qa-watch-original").unwrap();
 let p=core.store.create_project("Bridge writer fixture".into(),None).unwrap();let bridge=core.store.create_workstream(&p.id,"Known running executor".into()).unwrap();let endpoint=core.store.bind_endpoint(&bridge.id,router_core::store::Provider::Codex,w.thread_id.clone(),"Executor".into(),false).unwrap();let run=core.store.create_provider_run(&bridge.id,&endpoint.id,"CODEX",None,Some("fixture-active-turn"),"RUNNING").unwrap();
 let call=|name:&str,input:Value|crate::assistant_mcp::call(&core,&g.id,name,input).unwrap();
 let a=call("starling_prepare_action",json!({"requestId":"guide-default","operation":"SEND_CHAT","input":{"threadId":w.thread_id,"generation":w.generation,"mode":"QUEUE","text":"Adjust the current fictional task."}}));assert_eq!(a["input"]["mode"],"AUTO");
 let approve=json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Owner requested guidance, not queued follow-up"});
 let r=call("starling_execute_action",approve.clone());assert_eq!(r["status"],"APPLIED","{r}");assert_eq!(r["result"]["mode"],"STEER");assert_eq!(r["result"]["status"],"SENT");assert_eq!(r["result"]["turnId"],"fixture-active-turn");assert_eq!(call("starling_execute_action",approve),r);
 let writes=std::fs::read_to_string(dir.path().join("native-writes.jsonl")).unwrap();assert_eq!(writes.lines().count(),1);assert!(writes.contains("turn/steer"));assert!(!writes.contains("turn/start"));assert!(core.store.queued_watch_replies().unwrap().is_empty());
 assert_eq!(core.store.provider_runs_for_workstream(&bridge.id).unwrap()[0].id,run.id);assert_eq!(core.store.provider_runs_for_workstream(&bridge.id).unwrap()[0].status,"RUNNING");
 let explicit=call("starling_prepare_action",json!({"requestId":"explicit-wait","operation":"SEND_CHAT","input":{"threadId":w.thread_id,"generation":w.generation,"mode":"QUEUE","queueRequested":true,"expectedTurnId":"fixture-active-turn","text":"User explicitly asked to wait."}}));assert_eq!(explicit["input"]["mode"],"QUEUE");
 let queued=call("starling_execute_action",json!({"actionId":explicit["id"],"expectedHash":explicit["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Owner explicitly requested waiting for the current turn"}));assert_eq!(queued["result"]["status"],"QUEUED");assert_eq!(std::fs::read_to_string(dir.path().join("native-writes.jsonl")).unwrap().lines().count(),1);
}
#[test]fn instance_operations_manage_seen_inbox_restore_watches_and_send_original_chat_once(){
 let(_dir,core,old_gid,_)=fixture();let old=core.store.assistant_grant(&old_gid).unwrap();let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"App manager QA".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 let mut index=0;let mut apply=|operation:&str,input:Value|{index+=1;let a=crate::assistant_mcp::call(&core,&g.id,"starling_prepare_action",json!({"requestId":format!("op-{index}"),"operation":operation,"input":input})).unwrap();let args=json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Covered disposable operation"});let result=crate::assistant_mcp::call(&core,&g.id,"starling_execute_action",args.clone()).unwrap();assert_eq!(result["status"],"APPLIED");assert_eq!(crate::assistant_mcp::call(&core,&g.id,"starling_execute_action",args).unwrap(),result);result};
 apply("ENABLE_WATCH",json!({"threadId":"qa-watch-original"}));let watch=core.store.codex_watches().unwrap().remove(0);
 for turn in ["demo-one","demo-two"]{core.store.record_codex_watch(&watch.thread_id,watch.generation,&router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(turn.into()),item_id:Some("item".into()),text:turn.into()}).unwrap();}
 let first=core.store.codex_watch_feed(0).unwrap().events[0].sequence;apply("MARK_NOTIFICATION_READ",json!({"sequence":first}));let feed=core.store.codex_watch_feed(0).unwrap();assert_eq!(feed.events.len(),2);assert_eq!(feed.events.iter().filter(|e|e.seen_at.is_some()).count(),1);
 apply("REMOVE_WATCH_ITEM",json!({"kind":"WATCH","id":watch.thread_id,"generation":watch.generation,"removed":true}));assert!(core.store.codex_watches().unwrap().is_empty());let removed=core.store.removed_watch_items().unwrap();let generation=removed[0]["generation"].as_i64().unwrap();
 apply("REMOVE_WATCH_ITEM",json!({"kind":"WATCH","id":watch.thread_id,"generation":generation,"removed":false}));let active=core.store.codex_watches().unwrap().remove(0);assert!(active.enabled);
 let read=crate::assistant_mcp::call(&core,&g.id,"starling_read_chat",json!({"threadId":watch.thread_id})).unwrap();assert!(read["history"]["messages"].as_array().unwrap().is_empty());
 let result=apply("SEND_CHAT",json!({"threadId":watch.thread_id,"generation":active.generation,"sourceSequence":null,"expectedTurnId":null,"mode":"SEND","text":"Demo follow-up in the original conversation","options":{"model":null,"effort":null,"attachments":[]}}));assert_eq!(result["result"]["status"],"SENT");assert_eq!(core.store.watch_replies(&watch.thread_id).unwrap().len(),1);
}
#[test]fn instance_mcp_routes_multiple_and_future_bridges_and_applies_a_global_operation_once(){
 let(_dir,core,old_gid,first_obs)=fixture();let old=core.store.assistant_grant(&old_gid).unwrap();
 let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"QA global".into(),rules:old.rules.clone(),expires_at:now_ms()+600000}).unwrap();
 assert!(crate::assistant_mcp::call(&core,&old_gid,"starling_read_app",json!({})).is_err());
 let list=|gid:&str|crate::assistant_mcp::rpc(&core,gid,json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}));
 assert_eq!(list(&old_gid)["result"]["tools"].as_array().unwrap().len(),8);assert_eq!(list(&g.id)["result"]["tools"].as_array().unwrap().len(),INSTANCE_MCP_TOOLS.len());
 let call=|name:&str,args:Value|crate::assistant_mcp::call(&core,&g.id,name,args).unwrap();
 let created=call("starling_prepare_action",json!({"requestId":"create-demo-b","operation":"CREATE_BRIDGE","input":{"name":"Demo B"}}));
 let execute=json!({"actionId":created["id"],"expectedHash":created["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Routine setup under owner brief"});
 let applied=call("starling_execute_action",execute.clone());assert_eq!(applied["status"],"APPLIED");let second=applied["result"]["workstreamId"].as_str().unwrap();
 assert_eq!(call("starling_execute_action",execute),applied);assert_eq!(core.store.snapshot().unwrap().workstreams.len(),2);
 let bind=call("starling_prepare_action",json!({"requestId":"bind-demo-b","operation":"BIND_BRIDGE","input":{"workstreamId":second,"bindingRevision":0,"decision":{"provider":"CODEX","externalId":"qa-b-source","label":"B source","cwd":null},"execution":{"provider":"CODEX","externalId":"qa-b-target","label":"B target","cwd":null}}}));
 assert_eq!(call("starling_execute_action",json!({"actionId":bind["id"],"expectedHash":bind["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Exact B identities selected by owner brief"}))["status"],"APPLIED");
 let b=core.store.role_bridge(second).unwrap();let source=b.decision.unwrap().endpoint;core.store.record_reply_observation(second,&source.id,Some("codex:second:item"),"Demo B exact result",None).unwrap();let second_obs=core.store.reply_observations_for_workstream(second).unwrap().remove(0);
 assert!(crate::assistant_mcp::call(&core,&g.id,"starling_prepare_handoff",json!({"workstreamId":second,"bindingRevision":1,"requestId":"wrong-source","observationId":first_obs,"role":"DECISION","text":"Wrong Bridge","attachmentIds":[]})).is_err());
 for (index,wid,obs) in [(0,old.workstream_id.as_str(),first_obs.as_str()),(1,second,second_obs.id.as_str())]{
  let ready=call("starling_prepare_handoff",json!({"workstreamId":wid,"bindingRevision":1,"requestId":format!("send-{index}"),"observationId":obs,"role":"DECISION","text":format!("Demo handoff {index}"),"attachmentIds":[]}));
  let result=call("starling_confirm_and_send",json!({"handoffId":ready["id"],"expectedHash":ready["payloadHash"],"ruleId":"continue","decisionId":null,"assessment":"Routine exact handoff under the owner brief"}));assert_eq!(result["status"],"SENT");
  assert!(crate::assistant_mcp::call(&core,&g.id,"starling_confirm_and_send",json!({"handoffId":ready["id"],"expectedHash":ready["payloadHash"],"ruleId":"continue","decisionId":null,"assessment":"Repeat"})).is_err());
 }
 assert_eq!(call("starling_read_app",json!({}))["bridges"].as_array().unwrap().len(),2);
 core.store.revoke_assistant_grant(&g.id).unwrap();assert!(crate::assistant_mcp::call(&core,&g.id,"starling_read_app",json!({})).is_err());
}
fn fixture()->(tempfile::TempDir,RouterCore,String,String){
 let dir=tempfile::tempdir().unwrap();let store=Arc::new(RouterStore::open_at(dir.path().join("router.db")).unwrap());
 let p=store.create_project("MCP QA".into(),None).unwrap();let w=store.create_workstream(&p.id,"Delegation QA".into()).unwrap();
 let side=|id:&str|RoleBindingInput{provider:"CODEX".into(),external_id:id.into(),label:id.into(),cwd:Some(dir.path().to_string_lossy().into())};
 let bindings=store.bind_role_bridge(&w.id,w.binding_revision,side("qa-source-thread"),side("qa-target-thread")).unwrap();
 let src=bindings.decision.unwrap().endpoint;store.record_reply_observation(&w.id,&src.id,Some("codex:qa-turn:qa-item"),"Owner-approved plan: continue. No change of scope.",None).unwrap();
 let observation=store.reply_observations_for_workstream(&w.id).unwrap()[0].id.clone();
 let g=store.create_assistant_grant(GrantInput{workstream_id:w.id,source_role:"DECISION".into(),binding_revision:bindings.binding_revision,label:"QA assistant".into(),rules:vec![BriefRule{id:"continue".into(),text:"Forward the approved plan; ask me about any change.".into()}],expires_at:now_ms()+86400000}).unwrap();
 let core=RouterCore{store,session:Arc::new(Mutex::new(Session::default())),};
 let path=dir.path().join("fixture-native.mjs");std::fs::write(&path,r#"
import readline from 'node:readline';
import fs from 'node:fs';
const cwd=process.argv[2];
readline.createInterface({input:process.stdin}).on('line',line=>{
 const q=JSON.parse(line);if(q.id===undefined)return;
 if(q.method==='thread/start'){fs.appendFileSync(cwd+'/native-creates.jsonl',JSON.stringify(q.params)+'\n');fs.writeFileSync(cwd+'/native-created-cwd',q.params.cwd);}
 if(q.method==='turn/start'||q.method==='turn/steer')fs.appendFileSync(cwd+'/native-writes.jsonl',JSON.stringify({method:q.method,threadId:q.params.threadId,input:q.params.input})+'\n');
 const busy=fs.existsSync(cwd+'/native-active');
 const rollout=fs.existsSync(cwd+'/native-rollout-path')?fs.readFileSync(cwd+'/native-rollout-path','utf8'):null;
 const threadCwd=(q.method==='thread/start'||q.params?.threadId==='10000000-0000-4000-8000-000000000071')&&fs.existsSync(cwd+'/native-created-cwd')?fs.readFileSync(cwd+'/native-created-cwd','utf8'):cwd;
 const thread={path:rollout,id:q.method==='thread/start'?'10000000-0000-4000-8000-000000000071':q.params?.threadId,cwd:threadCwd,status:{type:busy?'active':'idle'},turns:[]};
 const result=q.method==='initialize'?{userAgent:'Starling offline fixture'}:q.method==='thread/start'||q.method==='thread/read'||q.method==='thread/resume'?{thread,model:fs.existsSync(cwd+'/native-settings-mismatch')?'coerced':q.params?.model??'fixture',reasoningEffort:q.params?.config?.model_reasoning_effort??'low',serviceTier:q.params?.serviceTier??null}:q.method==='model/list'?{data:[{id:'fixture',model:'fixture',displayName:'Fixture',isDefault:true,defaultReasoningEffort:'low',supportedReasoningEfforts:[{reasoningEffort:'low'},{reasoningEffort:'high'}],serviceTiers:[{id:'priority',name:'Fast',description:'Increased usage'}],defaultServiceTier:null}],nextCursor:null}:q.method==='thread/turns/list'?{data:busy?[{id:'fixture-active-turn',status:'inProgress',itemsView:'notLoaded'}]:[],nextCursor:null}:q.method==='thread/items/list'?{data:[],nextCursor:null}:q.method==='turn/steer'?{turnId:'fixture-active-turn'}:q.method==='thread/goal/get'?{goal:fs.existsSync(cwd+'/native-goal')?{...JSON.parse(fs.readFileSync(cwd+'/native-goal','utf8')),threadId:q.params.threadId}:null}:q.method==='turn/start'?{turn:{id:'fixture-turn-'+q.params.threadId,status:'inProgress'}}:{};
 process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:q.id,result})+'\n');
 if(q.method==='thread/resume'&&busy)process.stdout.write(JSON.stringify({method:'turn/started',params:{threadId:q.params.threadId,turn:{id:'fixture-active-turn'}}})+'\n');
});
"#).unwrap();
 let mut command=std::process::Command::new("node");command.arg(path).arg(dir.path());
 #[cfg(windows)]{use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
 let mut adapter=crate::codex::adapter::CodexAdapter::start_shared_validation(command,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();core.session.lock().unwrap().adapter=Some(adapter);
 (dir,core,g.id,observation)
}

#[test]fn report_tool_is_readonly_scoped_and_does_not_observe_or_schedule(){
 let(_d,core,legacy,_)=fixture();let w=core.store.assistant_grant(&legacy).unwrap().workstream_id;let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Report fixture".into(),rules:vec![BriefRule{id:"read".into(),text:"Read fixture only".into()}],expires_at:now_ms()+86400000}).unwrap();
 let listed=crate::assistant_mcp::tools();let tool=listed["tools"].as_array().unwrap().iter().find(|t|t["name"]=="starling_read_report").unwrap();assert_eq!(tool["annotations"]["readOnlyHint"],true);
 let before=serde_json::to_value(core.store.snapshot().unwrap()).unwrap();let events=core.store.event_status_for_grant(&g.id).unwrap();
 let args=json!({"workstreamIds":[w],"windowStart":1,"windowEnd":2,"limit":1});let result=crate::assistant_mcp::call(&core,&g.id,"starling_read_report",args.clone()).unwrap();assert_eq!(result["coverage"],"AGBRIO_STORED_RECEIPTS_ONLY");assert_eq!(result["totalRecords"],0);assert_eq!(serde_json::to_value(core.store.snapshot().unwrap()).unwrap(),before);assert_eq!(serde_json::to_value(core.store.event_status_for_grant(&g.id).unwrap()).unwrap(),serde_json::to_value(events).unwrap());
 assert!(crate::assistant_mcp::call(&core,&legacy,"starling_read_report",args).is_err());assert!(crate::assistant_mcp::call(&core,&g.id,"starling_read_report",json!({"workstreamIds":[],"windowStart":1,"windowEnd":2})).is_err());
}
fn config(dir:&std::path::Path)->MobileHttpConfig{MobileHttpConfig{port:0,allowed_host:"assistant.fixture.invalid".into(),allowed_origin:"https://assistant.fixture.invalid".into(),access_issuer:String::new(),access_audience:String::new(),access_jwks_url:String::new(),static_dir:dir.into()}}
#[test]
fn discovery_diagnostics_distinguish_real_protocol_requests_and_preserve_oauth_scope(){
 let(d,core,legacy,_)=fixture();let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();
 let g=core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Discovery QA".into(),expires_at:now_ms()+86400000}).unwrap();
 let resource="https://assistant.fixture.invalid/mcp";
 let token=core.store.issue_assistant_access(&g.id,resource,g.expires_at).unwrap();
 let legacy_grant=core.store.assistant_grant(&legacy).unwrap();let legacy_token=core.store.issue_assistant_access(&legacy,resource,legacy_grant.expires_at).unwrap();
 runtime.block_on(async{
  let handle=start_with_web_auth(core.clone(),config(d.path()),host.clone(),Arc::new(crate::web_auth::WebAuth::open(None).unwrap())).await.unwrap();
  let base=format!("http://{}/mcp",handle.address);let c=client();
  let request=|method:&str,params:Value|c.post(&base).header("host","assistant.fixture.invalid").header("accept","application/json, text/event-stream").json(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}));
  assert_eq!(request("server/discover",json!({})).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
  let discovery:Value=request("server/discover",json!({})).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
  assert!(discovery.pointer("/result/capabilities/events").is_some());assert_eq!(discovery["result"]["serverInfo"]["version"],crate::assistant_mcp::SERVER_VERSION);
  assert_eq!(request("events/list",json!({"private":"never-log-this-body"})).bearer_auth(&token).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
  let events:Value=request("events/list",json!({})).header("mcp-protocol-version","2026-07-28").bearer_auth(&token).send().await.unwrap().json().await.unwrap();
  assert_eq!(events["result"]["events"].as_array().unwrap().len(),2);
  let with_meta:Value=request("events/list",json!({"cursor":null,"_meta":{"progressToken":"never-log-private-token","protocolVersion":"2026-07-28","capabilities":{},"sourceRole":"UNTRUSTED_OVERRIDE"}})).header("mcp-protocol-version","2026-07-28").bearer_auth(&token).send().await.unwrap().json().await.unwrap();
  assert_eq!(with_meta["result"]["events"].as_array().unwrap().len(),2);
  assert_eq!(with_meta["result"]["events"][0]["inputSchema"]["properties"]["sourceRole"]["enum"],json!(["DECISION","EXECUTION"]));
  for bad in [json!({"_meta":"invalid"}),json!({"_meta":{},"extra":true}),json!({"_meta":{},"cursor":"unsupported-page"})]{let v:Value=request("events/list",bad).header("mcp-protocol-version","2026-07-28").bearer_auth(&token).send().await.unwrap().json().await.unwrap();assert_eq!(v["error"]["code"],-32602);}
  let old:Value=request("initialize",json!({"protocolVersion":"2025-11-25"})).bearer_auth(&token).send().await.unwrap().json().await.unwrap();assert!(old.pointer("/result/capabilities/events").is_none());
  let callback_failure:Value=request("events/subscribe",json!({"name":"agbrio.bridge.reply_ready","arguments":{"workstreamId":"fixture","bindingRevision":1,"sourceRole":"DECISION"},"delivery":{"mode":"webhook","url":"http://private-callback.invalid/do-not-log","secret":"whsec_do-not-log"},"_meta":{}})).header("mcp-protocol-version","2026-07-28").bearer_auth(&token).send().await.unwrap().json().await.unwrap();
  assert_eq!(callback_failure["error"]["code"],-32015);assert_eq!(callback_failure["error"]["message"],"MCP_EVENT_CALLBACK_INVALID");
  let literal_failure:Value=request("events/subscribe",json!({"name":"agbrio.bridge.reply_ready","arguments":{"workstreamId":"fixture","bindingRevision":1,"sourceRole":"DECISION"},"delivery":{"mode":"webhook","url":"https://10.0.0.1/private?token=must-not-log","secret":"whsec_do-not-log"},"_meta":{}})).header("mcp-protocol-version","2026-07-28").bearer_auth(&token).send().await.unwrap().json().await.unwrap();
  assert_eq!(literal_failure["error"]["code"],-32015);assert_eq!(literal_failure["error"]["message"],"MCP_EVENT_CALLBACK_LITERAL_NONPUBLIC_IP");
  let read=|access:&str|request("tools/call",json!({"name":"starling_read_app","arguments":{}})).bearer_auth(access);
  let app:Value=read(&token).send().await.unwrap().json().await.unwrap();let trace=&app["result"]["structuredContent"]["mcpDiscovery"];let rows=trace["recentRequests"].as_array().unwrap();
  assert_eq!(rows.len(),11);assert_eq!(rows[0]["httpStatus"],401);assert_eq!(rows[0]["authenticated"],false);
  assert_eq!(rows[1]["advertisedEvents"],true);assert_eq!(rows[2]["httpStatus"],400);assert_eq!(rows[2]["headerVersion"],"MISSING");
  assert_eq!(rows[3]["eventCount"],2);assert_eq!(rows[3]["headerVersion"],"2026-07-28");assert_eq!(rows[4]["requestMetaKind"],"OBJECT");assert_eq!(rows[4]["eventCount"],2);assert_eq!(rows[8]["advertisedEvents"],false);
  assert!(rows.iter().all(|r|r["finishedAt"].is_number()));assert!(!trace.to_string().contains(&token));assert!(!trace.to_string().contains("never-log-this-body"));
  assert!(!trace.to_string().contains("never-log-private-token"));assert!(!trace.to_string().contains("UNTRUSTED_OVERRIDE"));
  assert_eq!(rows[9]["method"],"events/subscribe");assert_eq!(rows[9]["callbackError"],"MCP_EVENT_CALLBACK_INVALID");assert_eq!(rows[9]["callbackFailurePhase"],"URL_VALIDATION");
  assert!(!trace.to_string().contains("private-callback.invalid"));assert!(!trace.to_string().contains("whsec_do-not-log"));
  assert_eq!(rows[10]["callbackError"],"MCP_EVENT_CALLBACK_LITERAL_NONPUBLIC_IP");assert_eq!(rows[10]["callbackFailurePhase"],"LITERAL_ADDRESS_VALIDATION");assert_eq!(rows[10]["callbackResolverPath"],"URL_IP_LITERAL");assert_eq!(rows[10]["callbackAddressClass"],"NONPUBLIC");
  assert!(!trace.to_string().contains("10.0.0.1"));assert!(!trace.to_string().contains("must-not-log"));
  let content:Value=serde_json::from_str(app["result"]["content"][0]["text"].as_str().unwrap()).unwrap();assert_eq!(content["mcpDiscovery"],*trace);
  let denied:Value=read(&legacy_token).send().await.unwrap().json().await.unwrap();assert_eq!(denied["result"]["isError"],true);assert!(denied.pointer("/result/structuredContent/mcpDiscovery").is_none());
  core.store.revoke_assistant_grant(&g.id).unwrap();assert_eq!(read(&token).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
  handle.shutdown.send(()).unwrap();handle.task.await.unwrap();
 });
}
fn client()->reqwest::Client{reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).build().unwrap()}
#[test]fn two_paired_clients_share_atomic_read_ack_and_watch_removal(){
 let(d,core,_,_)=fixture();let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();
 let snap=|text:&str|router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(text.into()),item_id:Some("item".into()),text:text.into()};
 for thread in ["qa-a","qa-b"]{core.store.enable_codex_watch(thread,thread,d.path().to_str().unwrap(),&snap("baseline")).unwrap();}
 for (thread,text) in [("qa-a","old a"),("qa-b","other b"),("qa-a","selected a"),("qa-a","newer a")]{core.store.record_codex_watch(thread,1,&snap(text)).unwrap();}
 let selected=core.store.codex_watch_feed(0).unwrap().events.into_iter().find(|e|e.snapshot.text=="selected a").unwrap().sequence;
 runtime.block_on(async{
  let web=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());let code=web.issue().unwrap();let a=web.exchange(&code.code,"QA phone",false).unwrap();let code=web.issue().unwrap();let b=web.exchange(&code.code,"QA desktop",false).unwrap();
  let handle=start_with_web_auth(core.clone(),config(d.path()),host.clone(),web).await.unwrap();let base=format!("http://{}/v1/mobile/codex-watches",handle.address);let c=client();
  let post=|token:&str,origin:&str|c.post(&base).header("host","assistant.fixture.invalid").header("origin",origin).header("cookie",format!("{}={token}",crate::web_auth::COOKIE));
  let oldest=core.store.codex_watch_feed(0).unwrap().events[0].sequence;
  assert_eq!(post(&a,"https://assistant.fixture.invalid").json(&json!({"action":"MARK_SEEN","sequence":oldest})).send().await.unwrap().status(),StatusCode::OK);
  let seen:Value=c.get(format!("{base}/events?after=0")).header("host","assistant.fixture.invalid").header("cookie",format!("{}={b}",crate::web_auth::COOKIE)).send().await.unwrap().json().await.unwrap();
  assert_eq!(seen["events"].as_array().unwrap().len(),4);assert!(seen["events"].as_array().unwrap().iter().find(|e|e["sequence"]==oldest).unwrap()["seenAt"].is_number());
  assert_eq!(seen["events"].as_array().unwrap().iter().filter(|e|e["seenAt"].is_number()).count(),1);
  assert_eq!(post(&a,"https://wrong.invalid").json(&json!({"action":"MARK_READ","sequence":selected})).send().await.unwrap().status(),StatusCode::FORBIDDEN);
  assert_eq!(post(&a,"https://assistant.fixture.invalid").json(&json!({"action":"MARK_READ","sequence":selected})).send().await.unwrap().status(),StatusCode::OK);
  let get=|suffix:&str|c.get(format!("{base}{suffix}")).header("host","assistant.fixture.invalid").header("cookie",format!("{}={b}",crate::web_auth::COOKIE));
  let feed:Value=get("/events?after=0").send().await.unwrap().json().await.unwrap();let events=feed["events"].as_array().unwrap();assert_eq!(events.len(),2);assert!(events.iter().any(|e|e["snapshot"]["text"]=="other b"));assert!(events.iter().any(|e|e["snapshot"]["text"]=="newer a"));
  assert_eq!(get(&format!("/events/{selected}")).send().await.unwrap().json::<Value>().await.unwrap()["snapshot"]["text"],"selected a");
  assert_eq!(post(&a,"https://assistant.fixture.invalid").json(&json!({"action":"REMOVE","kind":"WATCH","id":"qa-a","removed":true})).send().await.unwrap().status(),StatusCode::OK);
  let watches:Value=get("").send().await.unwrap().json().await.unwrap();assert_eq!(watches.as_array().unwrap().len(),1);assert_eq!(watches[0]["threadId"],"qa-b");
  let _=handle.shutdown.send(());handle.task.await.unwrap();
 });
}
async fn rpc(client:&reqwest::Client,base:&str,token:&str,name:&str,args:Value)->Value{
 let r=client.post(format!("{base}/mcp")).header("host","assistant.fixture.invalid").header("accept","application/json, text/event-stream").bearer_auth(token)
 .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}})).send().await.unwrap();assert_eq!(r.status(),StatusCode::OK);r.json().await.unwrap()
}
#[test]
fn the_local_entrance_serves_only_mcp_with_the_same_grant(){
 let(d,core,gid,_)=fixture();let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();runtime.block_on(async {let token=core.store.issue_assistant_access(&gid,"https://assistant.fixture.invalid/mcp",now_ms()+600000).unwrap();
 let handle=start(core.clone(),config(d.path()),host.clone()).await.unwrap();let base=format!("http://{}",handle.address);let c=client();let local="127.0.0.1:0";
 let list=json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});
 let post=|name:&str|c.post(format!("{base}/mcp")).header("host",name).header("accept","application/json, text/event-stream");
 let unauth=post(local).json(&list).send().await.unwrap();assert_eq!(unauth.status(),StatusCode::UNAUTHORIZED);assert!(unauth.headers()["www-authenticate"].to_str().unwrap().contains("http://127.0.0.1:0/.well-known/oauth-protected-resource/mcp"));
 let meta:Value=c.get(format!("{base}/.well-known/oauth-protected-resource/mcp")).header("host",local).send().await.unwrap().json().await.unwrap();assert_eq!(meta["resource"],"http://127.0.0.1:0/mcp");assert_eq!(meta["authorization_servers"][0],"http://127.0.0.1:0");
 let public:Value=c.get(format!("{base}/.well-known/oauth-protected-resource/mcp")).header("host","assistant.fixture.invalid").send().await.unwrap().json().await.unwrap();assert_eq!(public["resource"],"https://assistant.fixture.invalid/mcp");
 assert_eq!(post(local).bearer_auth(&token).json(&list).send().await.unwrap().status(),StatusCode::OK);
 assert_eq!(post("assistant.fixture.invalid").bearer_auth(&token).json(&list).send().await.unwrap().status(),StatusCode::OK);
 for origin in ["http://127.0.0.1:0","https://evil.invalid","null"]{assert_eq!(post(local).header("origin",origin).bearer_auth(&token).json(&list).send().await.unwrap().status(),StatusCode::FORBIDDEN);}
 for name in ["localhost:0","127.0.0.1:1","127.0.0.1","evil.invalid"]{assert_eq!(post(name).bearer_auth(&token).json(&list).send().await.unwrap().status(),StatusCode::FORBIDDEN);}
 assert_eq!(c.post(format!("{base}/oauth/register")).header("host",local).header("origin","https://evil.invalid").json(&json!({"redirect_uris":["http://127.0.0.1:1/cb"]})).send().await.unwrap().status(),StatusCode::FORBIDDEN);
 assert_eq!(c.post(format!("{base}/oauth/token")).header("host",local).form(&[("grant_type","refresh_token"),("client_id","x"),("refresh_token","y")]).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 let auth_meta:Value=c.get(format!("{base}/.well-known/oauth-authorization-server")).header("host",local).send().await.unwrap().json().await.unwrap();assert_eq!(auth_meta["issuer"],"http://127.0.0.1:0");assert_eq!(auth_meta["token_endpoint"],"http://127.0.0.1:0/oauth/token");assert_eq!(auth_meta["authorization_endpoint"],"http://127.0.0.1:0/oauth/authorize");
 assert_eq!(c.get(format!("{base}/v1/mobile/assistant/settings")).header("host",local).send().await.unwrap().status(),StatusCode::FORBIDDEN);
 core.store.revoke_assistant_grant(&gid).unwrap();assert_eq!(post(local).bearer_auth(&token).json(&list).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);assert_eq!(post("assistant.fixture.invalid").bearer_auth(&token).json(&list).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
 let _=handle.shutdown.send(());handle.task.await.unwrap();
 });
}
#[test]
fn the_owners_one_click_sign_in_accepts_only_the_local_request_it_started(){
 let(d,core,_,_)=fixture();let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();runtime.block_on(async {
 let handle=start(core.clone(),config(d.path()),host.clone()).await.unwrap();let base=format!("http://{}",handle.address);let c=client();let(public,local)=("assistant.fixture.invalid","127.0.0.1:0");let callback="http://localhost:34567/callback";
 let verifier="a".repeat(64);let challenge=Base64UrlUnpadded::encode_string(&Sha256::digest(verifier.as_bytes()));
 let ask=|register:&'static str,authorize:&'static str,redirect:&'static str|{let(c,base,challenge)=(c.clone(),base.clone(),challenge.clone());async move{
  let meta:Value=c.post(format!("{base}/oauth/register")).header("host",register).json(&json!({"client_name":"QA","redirect_uris":[redirect],"token_endpoint_auth_method":"none","grant_types":["authorization_code","refresh_token"],"response_types":["code"]})).send().await.unwrap().json().await.unwrap();let cid=meta["client_id"].as_str().unwrap().to_owned();
  let mut url=url::Url::parse(&format!("{base}/oauth/authorize")).unwrap();url.query_pairs_mut().extend_pairs([("client_id",cid.as_str()),("redirect_uri",redirect),("response_type","code"),("code_challenge",&challenge),("code_challenge_method","S256"),("state","s"),("resource","http://127.0.0.1:0/mcp"),("scope","agbrio:instance")]);
  let reply=c.get(url).header("host",authorize).send().await.unwrap();assert_eq!(reply.status(),StatusCode::SEE_OTHER);(cid,reply.headers()["location"].to_str().unwrap().to_owned())}};
 let began=clock();
 for(register,authorize,redirect)in[(public,public,callback),(public,local,callback),(local,public,callback),(local,local,"https://remote.invalid/callback")]{ask(register,authorize,redirect).await;assert!(handle.sign_in.finish(&core,began).unwrap().is_none());}
 let(cid,location)=ask(local,local,callback).await;assert!(location.starts_with("https://assistant.fixture.invalid/assistant/connect?request="));
 assert!(handle.sign_in.finish(&core,clock()+60).unwrap().is_none(),"a request from before the click is not accepted");
 assert_eq!(handle.sign_in.finish(&core,began).unwrap_err(),"CLAUDE_AUTH_GRANT_MISSING");
 core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Claude Code".into(),expires_at:now_ms()+600000}).unwrap();
 let redirect=handle.sign_in.finish(&core,began).unwrap().unwrap();assert!(redirect.as_str().starts_with(callback));assert!(handle.sign_in.finish(&core,began).unwrap().is_none(),"one request, one code");
 let code=redirect.query_pairs().find(|(k,_)|k=="code").unwrap().1.to_string();
 let pair:Value=c.post(format!("{base}/oauth/token")).header("host",local).form(&[("grant_type","authorization_code"),("client_id",cid.as_str()),("redirect_uri",callback),("code",code.as_str()),("code_verifier",verifier.as_str()),("resource","http://127.0.0.1:0/mcp")]).send().await.unwrap().json().await.unwrap();assert_eq!(pair["scope"],"agbrio:instance");
 ask(local,local,callback).await;ask(local,local,callback).await;assert_eq!(handle.sign_in.finish(&core,began).unwrap_err(),"CLAUDE_AUTH_REQUEST_AMBIGUOUS");
 let _=handle.shutdown.send(());handle.task.await.unwrap();
 });
}
#[test]
fn a_sign_in_from_before_the_public_address_keeps_working_on_this_computer_only(){
 let(d,core,gid,_)=fixture();let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();runtime.block_on(async {
 let earlier=core.store.issue_assistant_oauth_tokens(&gid,"QA","http://127.0.0.1:0/mcp").unwrap();
 let handle=start(core.clone(),config(d.path()),host.clone()).await.unwrap();let base=format!("http://{}",handle.address);let c=client();let(public,local)=("assistant.fixture.invalid","127.0.0.1:0");
 let call=|name:&'static str,token:String|{let(c,base)=(c.clone(),base.clone());async move{c.post(format!("{base}/mcp")).header("host",name).header("accept","application/json, text/event-stream").bearer_auth(token).json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})).send().await.unwrap().status()}};
 assert_eq!(call(local,earlier.access_token.clone()).await,StatusCode::OK);assert_eq!(call(public,earlier.access_token.clone()).await,StatusCode::UNAUTHORIZED);
 let refresh=|name:&'static str|c.post(format!("{base}/oauth/token")).header("host",name).form(&[("grant_type","refresh_token"),("client_id","QA"),("refresh_token",earlier.refresh_token.as_str())]);
 assert_eq!(refresh(public).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 let next:Value=refresh(local).send().await.unwrap().json().await.unwrap();assert_eq!(call(local,next["access_token"].as_str().unwrap().to_owned()).await,StatusCode::OK);
 let _=handle.shutdown.send(());handle.task.await.unwrap();
 });
}
#[test]
fn signing_in_for_the_local_entrance_issues_the_same_audience(){
 let(d,core,gid,_)=fixture();let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();runtime.block_on(async { let web=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());
 let code=web.issue().unwrap();let owner=web.exchange(&code.code,"QA owner",false).unwrap();let cookie=format!("{}={owner}",crate::web_auth::COOKIE);
 let handle=start_with_web_auth(core.clone(),config(d.path()),host.clone(),web).await.unwrap();let base=format!("http://{}",handle.address);let c=client();let public="assistant.fixture.invalid";let callback="http://127.0.0.1:34567/oauth/callback";let local="http://127.0.0.1:0/mcp";
 let request=|path:&str|c.post(format!("{base}{path}")).header("host",public);
 let meta:Value=request("/oauth/register").json(&json!({"client_name":"QA local","redirect_uris":[callback],"token_endpoint_auth_method":"none","grant_types":["authorization_code","refresh_token"],"response_types":["code"]})).send().await.unwrap().json().await.unwrap();let cid=meta["client_id"].as_str().unwrap();
 let verifier="a".repeat(64);let challenge=Base64UrlUnpadded::encode_string(&Sha256::digest(verifier.as_bytes()));
 let mut url=url::Url::parse(&format!("{base}/oauth/authorize")).unwrap();url.query_pairs_mut().extend_pairs([("client_id",cid),("redirect_uri",callback),("response_type","code"),("code_challenge",&challenge),("code_challenge_method","S256"),("state","s"),("resource",local),("scope",SCOPE)]);
 let auth=c.get(url).header("host",public).send().await.unwrap();assert_eq!(auth.status(),StatusCode::SEE_OTHER);
 let next=auth.headers()["location"].to_str().unwrap();let intent=url::Url::parse(&format!("{base}{next}")).unwrap().query_pairs().find(|(k,_)|k=="request").unwrap().1.to_string();
 let pending=crate::owner_authorization::list("https://assistant.fixture.invalid/mcp");assert!(pending.iter().any(|row|row.request_id==intent),"the owner's card binds the one real resource");
 let approve:Value=request("/v1/mobile/assistant/consent").header("cookie",&cookie).header("origin","https://assistant.fixture.invalid").json(&json!({"request":intent,"grantId":gid,"allow":true})).send().await.unwrap().json().await.unwrap();
 let code=url::Url::parse(approve["redirect"].as_str().unwrap()).unwrap().query_pairs().find(|(k,_)|k=="code").unwrap().1.to_string();
 assert_eq!(request("/oauth/token").form(&[("grant_type","authorization_code"),("client_id",cid),("redirect_uri",callback),("code",code.as_str()),("code_verifier",verifier.as_str()),("resource","http://127.0.0.1:1/mcp")]).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 let pair:Value=request("/oauth/token").form(&[("grant_type","authorization_code"),("client_id",cid),("redirect_uri",callback),("code",code.as_str()),("code_verifier",verifier.as_str()),("resource",local)]).send().await.unwrap().json().await.unwrap();
 let list=json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});let call=|name:&str,token:String|{let name=name.to_owned();let list=list.clone();let c=c.clone();let base=base.clone();async move{c.post(format!("{base}/mcp")).header("host",name).header("accept","application/json, text/event-stream").bearer_auth(token).json(&list).send().await.unwrap().status()}};
 let access=pair["access_token"].as_str().unwrap().to_owned();
 assert_eq!(call("127.0.0.1:0",access.clone()).await,StatusCode::OK);assert_eq!(call(public,access).await,StatusCode::OK);
 let refreshed:Value=request("/oauth/token").form(&[("grant_type","refresh_token"),("client_id",cid),("refresh_token",pair["refresh_token"].as_str().unwrap()),("resource",local)]).send().await.unwrap().json().await.unwrap();
 assert_eq!(call("127.0.0.1:0",refreshed["access_token"].as_str().unwrap().to_owned()).await,StatusCode::OK);
 let _=handle.shutdown.send(());handle.task.await.unwrap();
 });
}
#[test]
fn oauth_pkce_owner_consent_resource_binding_and_revocation_over_real_http(){
 for (callback,refresh) in [("https://client.fixture.invalid/callback",false),("https://client.fixture.invalid/callback",true),("workbuddy://workbuddy/mcp/connector%3Aagbrio/oauth/callback",true),("http://127.0.0.1:34567/oauth/callback",true)]{oauth_pkce_callback_flow(callback,refresh);}
}
fn oauth_pkce_callback_flow(callback:&str,with_refresh:bool){
 let(d,core,gid,_)=fixture();let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();runtime.block_on(async { let web=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());
 let code=web.issue().unwrap();let owner=web.exchange(&code.code,"QA owner",false).unwrap();let cookie=format!("{}={owner}",crate::web_auth::COOKIE);
 let handle=start_with_web_auth(core.clone(),config(d.path()),host.clone(),web).await.unwrap();let base=format!("http://{}",handle.address);let c=client();
 let request=|path:&str|c.post(format!("{base}{path}")).header("host","assistant.fixture.invalid");
 let init=json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"QA","version":"1"}}});
 let unauth=request("/mcp").json(&init).send().await.unwrap();assert_eq!(unauth.status(),StatusCode::UNAUTHORIZED);assert!(unauth.headers()["www-authenticate"].to_str().unwrap().contains("oauth-protected-resource/mcp"));
 assert_eq!(request("/mcp").header("cookie",&cookie).json(&init).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
 let client_meta:Value=request("/oauth/register").json(&json!({"client_name":"QA Dot","redirect_uris":[callback],"token_endpoint_auth_method":"none","grant_types":if with_refresh{vec!["authorization_code","refresh_token"]}else{vec!["authorization_code"]},"response_types":["code"]})).send().await.unwrap().json().await.unwrap();let cid=client_meta["client_id"].as_str().unwrap();
 let verifier="a".repeat(64);let challenge=Base64UrlUnpadded::encode_string(&Sha256::digest(verifier.as_bytes()));let res="https://assistant.fixture.invalid/mcp";
 let mut auth_url=url::Url::parse(&format!("{base}/oauth/authorize")).unwrap();auth_url.query_pairs_mut().extend_pairs([("client_id",cid),("redirect_uri",callback),("response_type","code"),("code_challenge",&challenge),("code_challenge_method","S256"),("state","exact-state"),("resource",res),("scope",SCOPE)]);
 let auth=c.get(auth_url.clone()).header("host","assistant.fixture.invalid").send().await.unwrap();assert_eq!(auth.status(),StatusCode::SEE_OTHER);
 let next=auth.headers()["location"].to_str().unwrap();let page=c.get(format!("{base}{next}")).header("host","assistant.fixture.invalid").send().await.unwrap();assert!(page.headers().contains_key("content-security-policy"));
 let intent=url::Url::parse(&format!("{base}{next}")).unwrap().query_pairs().find(|(k,_)|k=="request").unwrap().1.to_string();
 assert_eq!(request("/v1/mobile/assistant/consent").header("origin",res.trim_end_matches("/mcp")).json(&json!({"request":intent,"grantId":gid,"allow":true})).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
 let approve:Value=request("/v1/mobile/assistant/consent").header("cookie",&cookie).header("origin","https://assistant.fixture.invalid").json(&json!({"request":intent,"grantId":gid,"allow":true})).send().await.unwrap().json().await.unwrap();
 let redirect=url::Url::parse(approve["redirect"].as_str().unwrap()).unwrap();assert_eq!(redirect.query_pairs().find(|(k,_)|k=="state").unwrap().1,"exact-state");
 let code=redirect.query_pairs().find(|(k,_)|k=="code").unwrap().1.to_string();
 let exchange=|verifier:&str,resource:&str|request("/oauth/token").form(&[("grant_type","authorization_code"),("client_id",cid),("redirect_uri",callback),("code",code.as_str()),("code_verifier",verifier),("resource",resource)]);
 assert_eq!(request("/oauth/token").form(&[("grant_type","authorization_code"),("client_id",cid),("redirect_uri","https://wrong.fixture.invalid/callback"),("code",code.as_str()),("code_verifier",verifier.as_str()),("resource",res)]).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 assert_eq!(exchange(&"b".repeat(64),res).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 assert_eq!(exchange(&verifier,"https://different.invalid/mcp").send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 let credentials:Value=exchange(&verifier,res).send().await.unwrap().json().await.unwrap();let token=credentials["access_token"].as_str().unwrap();
 assert_eq!(exchange(&verifier,res).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 let initialized:Value=request("/mcp").bearer_auth(token).header("accept","application/json, text/event-stream").json(&init).send().await.unwrap().json().await.unwrap();assert_eq!(initialized["result"]["serverInfo"]["name"],"Starling");
 let listed:Value=request("/mcp").bearer_auth(token).header("accept","application/json, text/event-stream").json(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).send().await.unwrap().json().await.unwrap();assert_eq!(listed["result"]["tools"].as_array().unwrap().len(),8);
 assert_eq!(request("/v1/mobile/assistant/grants").bearer_auth(token).send().await.unwrap().status(),StatusCode::METHOD_NOT_ALLOWED);
 assert_eq!(c.get(format!("{base}/v1/mobile/assistant/grants")).header("host","assistant.fixture.invalid").bearer_auth(token).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
 assert_eq!(request("/mcp").bearer_auth(token).header("origin","https://evil.invalid").json(&init).send().await.unwrap().status(),StatusCode::FORBIDDEN);
 if with_refresh{
 let refresh=credentials["refresh_token"].as_str().unwrap();
 let renew=|client_id:&str,refresh_token:&str|request("/oauth/token").form(&[("grant_type","refresh_token"),("client_id",client_id),("refresh_token",refresh_token)]);
 assert_eq!(renew("other-client",refresh).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 let renewed=renew(cid,refresh).send().await.unwrap();assert_eq!(renewed.status(),StatusCode::OK);assert_eq!(renewed.headers()["cache-control"],"no-store");let renewed:Value=renewed.json().await.unwrap();
 assert!(core.store.authenticate_assistant(renewed["access_token"].as_str().unwrap(),res).is_ok());
 assert_eq!(renew(cid,refresh).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 assert!(core.store.authenticate_assistant(renewed["access_token"].as_str().unwrap(),res).is_err());
 }else{assert!(credentials.get("refresh_token").is_none());}
 core.store.revoke_assistant_grant(&gid).unwrap();assert_eq!(request("/mcp").bearer_auth(token).json(&init).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
 handle.shutdown.send(()).unwrap();handle.task.await.unwrap();});
}
#[test]
fn decision_gap_answer_and_send_error_retain_exact_receipt_no_false_delivery(){
 let(d,core,gid,observation)=fixture();let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();runtime.block_on(async {let token=core.store.issue_assistant_access(&gid,"https://assistant.fixture.invalid/mcp",now_ms()+60000).unwrap();
 let handle=start(core.clone(),config(d.path()),host.clone()).await.unwrap();let base=format!("http://{}",handle.address);let c=client();
 let source=rpc(&c,&base,&token,"starling_read_source",json!({"observationId":observation})).await;assert_eq!(source["result"]["isError"],false,"{source}");
 let args=json!({"requestId":"request-1","observationId":observation,"text":"exact instruction\n","attachmentIds":[]});
 let prepared=rpc(&c,&base,&token,"starling_prepare_handoff",args.clone()).await;assert_eq!(prepared["result"]["isError"],false);let h=&prepared["result"]["structuredContent"];let hid=h["id"].as_str().unwrap();let hash=h["payloadHash"].as_str().unwrap();
 let again=rpc(&c,&base,&token,"starling_prepare_handoff",args).await;assert_eq!(again["result"]["structuredContent"]["id"],hid);
 let asked=rpc(&c,&base,&token,"starling_request_decision",json!({"handoffId":hid,"expectedHash":hash,"question":"Choose A or B"})).await;let did=asked["result"]["structuredContent"]["id"].as_str().unwrap();
 let blocked=rpc(&c,&base,&token,"starling_confirm_and_send",json!({"handoffId":hid,"expectedHash":hash,"ruleId":"continue","decisionId":null,"assessment":"try rule"})).await;assert_eq!(blocked["result"]["isError"],true);assert_eq!(core.store.role_handoff(hid).unwrap().status,"READY");
 let answered=rpc(&c,&base,&token,"starling_record_answer",json!({"decisionId":did,"expectedHash":hash,"answer":"Choose A","answerReference":"dot-chat/user-reply-12"})).await;assert_eq!(answered["result"]["isError"],false);
 core.session.lock().unwrap().adapter.take().unwrap().shutdown();
 let send=rpc(&c,&base,&token,"starling_confirm_and_send",json!({"handoffId":hid,"expectedHash":hash,"ruleId":null,"decisionId":did,"assessment":"Follow the actual owner's choice A"})).await;assert_eq!(send["result"]["isError"],true);
 let receipt=rpc(&c,&base,&token,"starling_receipt",json!({"handoffId":hid,"expectedHash":hash})).await;assert_eq!(receipt["result"]["structuredContent"]["handoff"]["status"],"APPROVED");
 assert_eq!(core.store.assistant_grant(&gid).unwrap().rules[0].id,"continue");
 handle.shutdown.send(()).unwrap();handle.task.await.unwrap();});
}
#[test]fn redirect_registration_rejects_active_schemes_and_ambiguous_uris(){
 for uri in ["javascript:alert(1)","file:///x","https://user:pass@example.test/callback","https://example.test/#fragment","http://remote.test/callback"]{assert!(!redirect_allowed(uri));}
 assert!(redirect_allowed("https://example.test/callback"));assert!(redirect_allowed("http://127.0.0.1:3456/callback"));
}
#[test]fn workbuddy_native_callback_is_narrow_and_cannot_be_a_webhook_bypass(){
 for uri in ["workbuddy://workbuddy/mcp/connector%3Aagbrio/oauth/callback","workbuddy://workbuddy/mcp/connector%3aagbrio-2/oauth/callback"]{assert!(redirect_allowed(uri));}
 for uri in ["workbuddy://evil/mcp/connector%3Aagbrio/oauth/callback","workbuddy://workbuddy:123/mcp/connector%3Aagbrio/oauth/callback","workbuddy://user@workbuddy/mcp/connector%3Aagbrio/oauth/callback","workbuddy://workbuddy/mcp/connector%3Aagbrio/oauth/callback?next=https://evil.invalid","workbuddy://workbuddy/mcp/connector%3Aagbrio/oauth/callback#fragment","workbuddy://workbuddy/mcp/connector%3A/oauth/callback","workbuddy://workbuddy/mcp/connector%3Aagbrio/../agbrio/oauth/callback","workbuddy://workbuddy/mcp/connector%3Aagbrio%2Ffoo/oauth/callback","workbuddy://workbuddy/mcp/connector%3Aagbrio/oauth/callback/","file://workbuddy/mcp/connector%3Aagbrio/oauth/callback"]{assert!(!redirect_allowed(uri),"Unexpected allowed native callback");}
}
#[test]fn legacy_client_registry_remains_code_only_without_reauthorization(){
 let d=tempfile::tempdir().unwrap();let path=d.path().join("clients.json");
 std::fs::write(&path,serde_json::to_vec(&json!({"old-dot":{"name":"Dot","redirects":["https://client.invalid/callback"],"expires":clock()+600}})).unwrap()).unwrap();
 let auth=AssistantOAuth::open(path);assert!(!auth.fault);assert!(!auth.clients["old-dot"].refresh);
}
#[test]fn standard_optional_client_name_has_a_display_fallback_without_changing_redirect_identity(){
 let input:Registration=serde_json::from_value(json!({"redirect_uris":["https://client.fixture.invalid/callback"]})).unwrap();
 assert_eq!(input.client_name,"MCP client");assert_eq!(input.redirect_uris,vec!["https://client.fixture.invalid/callback"]);
}
#[test]fn registration_negotiates_refresh_only_when_requested(){
 let(d,core,_,_)=fixture();let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();runtime.block_on(async{
  let web=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());let handle=start_with_web_auth(core.clone(),config(d.path()),host.clone(),web).await.unwrap();let base=format!("http://{}",handle.address);let c=client();
  for grants in [json!(["authorization_code","refresh_token"]),json!(["refresh_token","authorization_code"]),json!(["authorization_code"])]{
   let r=c.post(format!("{base}/oauth/register")).header("host","assistant.fixture.invalid").json(&json!({"client_name":"Codex fixture","redirect_uris":["http://127.0.0.1:4567/callback"],"grant_types":grants,"response_types":["code"],"token_endpoint_auth_method":"none","scope":"agbrio:instance","application_type":"native"})).send().await.unwrap();assert_eq!(r.status(),StatusCode::CREATED);let v:Value=r.json().await.unwrap();assert!(v["client_id"].is_string());assert_eq!(v["grant_types"],if grants.as_array().unwrap().iter().any(|v|v=="refresh_token"){json!(["authorization_code","refresh_token"])}else{json!(["authorization_code"])});assert_eq!(v["token_endpoint_auth_method"],"none");assert!(v.get("client_secret").is_none());
  }
  let metadata:Value=c.get(format!("{base}/.well-known/oauth-authorization-server")).header("host","assistant.fixture.invalid").send().await.unwrap().json().await.unwrap();assert_eq!(metadata["grant_types_supported"],json!(["authorization_code","refresh_token"]));
  for grants in [json!([]),json!(["refresh_token"]),json!(["authorization_code","client_credentials"]),json!(["authorization_code","implicit"]),json!(["authorization_code","authorization_code"])]{
   let r=c.post(format!("{base}/oauth/register")).header("host","assistant.fixture.invalid").json(&json!({"client_name":"Invalid grants fixture","redirect_uris":["https://client.fixture.invalid/callback"],"grant_types":grants,"token_endpoint_auth_method":"none"})).send().await.unwrap();assert_eq!(r.status(),StatusCode::BAD_REQUEST);
  }
  let r=c.post(format!("{base}/oauth/token")).header("host","assistant.fixture.invalid").form(&[("grant_type","refresh_token"),("client_id","fixture-client"),("redirect_uri","https://client.fixture.invalid/callback"),("code","not-a-code"),("code_verifier","not-a-verifier"),("resource","https://assistant.fixture.invalid/mcp")]).send().await.unwrap();assert_eq!(r.status(),StatusCode::BAD_REQUEST);
  handle.shutdown.send(()).unwrap();handle.task.await.unwrap();
 });
}
#[test]fn registered_client_survives_restart_and_corrupt_optional_registry_fails_closed(){
 let d=tempfile::tempdir().unwrap();let path=d.path().join("clients.json");let mut auth=AssistantOAuth::open(path.clone());auth.clients.insert("exact-client".into(),Client{name:"QA".into(),redirects:vec!["https://client.invalid/callback".into()],expires:clock()+3600,refresh:false,local:false});auth.save().unwrap();
 assert!(AssistantOAuth::open(path.clone()).clients.contains_key("exact-client"));std::fs::write(&path,b"broken").unwrap();assert!(AssistantOAuth::open(path).fault);
}

#[test]fn codex_combined_scopes_preserve_the_owner_selected_grant_over_real_http(){
 let(d,core,bridge_gid,_)=fixture();
 let instance_gid=core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Whole app scope QA".into(),expires_at:now_ms()+600000}).unwrap().id;
 let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();
 runtime.block_on(async{
  let web=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());let pairing=web.issue().unwrap();let owner=web.exchange(&pairing.code,"Scope QA owner",false).unwrap();let cookie=format!("{}={owner}",crate::web_auth::COOKIE);
  let handle=start_with_web_auth(core.clone(),config(d.path()),host.clone(),web).await.unwrap();let base=format!("http://{}",handle.address);let c=client();
  let request=|path:&str|c.post(format!("{base}{path}")).header("host","assistant.fixture.invalid");
  let registration=request("/oauth/register").json(&json!({"client_name":"Codex scope QA","redirect_uris":["http://127.0.0.1:4567/callback/fixture"],"token_endpoint_auth_method":"none","grant_types":["authorization_code","refresh_token"],"response_types":["code"]})).send().await.unwrap();assert_eq!(registration.status(),StatusCode::CREATED);
  let registered:Value=registration.json().await.unwrap();let cid=registered["client_id"].as_str().unwrap();let verifier="a".repeat(64);let challenge=Base64UrlUnpadded::encode_string(&Sha256::digest(verifier.as_bytes()));let res="https://assistant.fixture.invalid/mcp";
  let auth_url=|scope:&str|{let mut u=url::Url::parse(&format!("{base}/oauth/authorize")).unwrap();u.query_pairs_mut().extend_pairs([("client_id",cid),("redirect_uri","http://127.0.0.1:4567/callback/fixture"),("response_type","code"),("code_challenge",&challenge),("code_challenge_method","S256"),("state","scope-fixture-state"),("resource",res),("scope",scope)]);u};
  for scope in ["agbrio:handoff agbrio:instance","agbrio:instance agbrio:handoff"]{
   for (gid,expected_scope,expected_tools) in [(&bridge_gid,SCOPE,8),(&instance_gid,INSTANCE_SCOPE,INSTANCE_MCP_TOOLS.len())]{
    let authorization=c.get(auth_url(scope)).header("host","assistant.fixture.invalid").send().await.unwrap();assert_eq!(authorization.status(),StatusCode::SEE_OTHER,"Combined advertised scopes must reach owner consent");
    let next=authorization.headers()["location"].to_str().unwrap();let intent=url::Url::parse(&format!("{base}{next}")).unwrap().query_pairs().find(|(k,_)|k=="request").unwrap().1.to_string();
    let info=c.get(format!("{base}/v1/mobile/assistant/consent")).header("host","assistant.fixture.invalid").header("cookie",&cookie).query(&[("request",&intent)]).send().await.unwrap();assert_eq!(info.status(),StatusCode::OK);let info:Value=info.json().await.unwrap();assert_eq!(info["grants"].as_array().unwrap().len(),2);
    assert_eq!(request("/v1/mobile/assistant/consent").header("origin","https://assistant.fixture.invalid").json(&json!({"request":intent,"grantId":gid,"allow":true})).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
    let approved=request("/v1/mobile/assistant/consent").header("cookie",&cookie).header("origin","https://assistant.fixture.invalid").json(&json!({"request":intent,"grantId":gid,"allow":true})).send().await.unwrap();assert_eq!(approved.status(),StatusCode::OK);let approved:Value=approved.json().await.unwrap();let callback=url::Url::parse(approved["redirect"].as_str().unwrap()).unwrap();let code=callback.query_pairs().find(|(k,_)|k=="code").unwrap().1.to_string();assert_eq!(callback.query_pairs().find(|(k,_)|k=="state").unwrap().1,"scope-fixture-state");
    let exchange=|resource:&str,proof:&str|request("/oauth/token").form(&[("grant_type","authorization_code"),("client_id",cid),("redirect_uri","http://127.0.0.1:4567/callback/fixture"),("code",code.as_str()),("code_verifier",proof),("resource",resource)]);
    assert_eq!(exchange("https://other-tenant.fixture.invalid/mcp",&verifier).send().await.unwrap().status(),StatusCode::BAD_REQUEST);assert_eq!(exchange(res,&"b".repeat(64)).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
    let issued=exchange(res,&verifier).send().await.unwrap();assert_eq!(issued.status(),StatusCode::OK);let issued:Value=issued.json().await.unwrap();assert_eq!(issued["scope"],expected_scope);assert!(issued["refresh_token"].is_string());let token=issued["access_token"].as_str().unwrap();assert_eq!(exchange(res,&verifier).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
    let listed=request("/mcp").bearer_auth(token).header("accept","application/json, text/event-stream").json(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).send().await.unwrap();assert_eq!(listed.status(),StatusCode::OK);let listed:Value=listed.json().await.unwrap();assert_eq!(listed["result"]["tools"].as_array().unwrap().len(),expected_tools);
    if expected_scope==SCOPE{assert_eq!(rpc(&c,&base,token,"starling_read_app",json!({})).await["result"]["isError"],true);}
    assert_eq!(c.get(format!("{base}/v1/mobile/assistant/grants")).header("host","assistant.fixture.invalid").bearer_auth(token).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
   }
  }
  for scope in ["agbrio:instance unknown:scope","agbrio:handoff openid","","agbrio:instance\tagbrio:handoff"]{assert_eq!(c.get(auth_url(scope)).header("host","assistant.fixture.invalid").send().await.unwrap().status(),StatusCode::BAD_REQUEST);}
  handle.shutdown.send(()).unwrap();handle.task.await.unwrap();
 });
}

#[test]
#[ignore="bounded local-only disposable MCP/browser fixture; no provider account"]
fn assistant_fixture_for_sdk_and_browser(){
 let(d,core,gid,observation)=fixture();let host=crate::HostRuntime::default();let rt=tokio::runtime::Runtime::new().unwrap();
 let socket=std::net::TcpListener::bind("127.0.0.1:0").unwrap();let port=socket.local_addr().unwrap().port();drop(socket);
 let base=format!("http://127.0.0.1:{port}");let mut cfg=config(d.path());cfg.port=port;cfg.allowed_host=format!("127.0.0.1:{port}");cfg.allowed_origin=base.clone();
 let web=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());let pairing=web.issue().unwrap();
 let token=core.store.issue_assistant_access(&gid,&format!("{base}/mcp"),now_ms()+600000).unwrap();
 let handle=rt.block_on(start_with_web_auth(core.clone(),cfg,host.clone(),web)).unwrap();
 let folder=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("runtime/assistant-mcp-validation");std::fs::create_dir_all(&folder).unwrap();
 let info=json!({"base":base,"token":token,"pairingCode":pairing.code,"grantId":gid,"observationId":observation,"fixtureOnly":true});
 std::fs::write(folder.join("fixture.json"),serde_json::to_vec(&info).unwrap()).unwrap();
 println!("ASSISTANT_LOCAL_FIXTURE_READY");
 let until=Instant::now()+Duration::from_secs(600);while Instant::now()<until&&!folder.join("stop-fixture").exists(){std::thread::sleep(Duration::from_millis(250));}
 rt.block_on(async{let _=handle.shutdown.send(());handle.task.await.unwrap();});
 core.store.revoke_assistant_grant(&gid).unwrap();std::fs::remove_file(folder.join("fixture.json")).unwrap();
}

#[test]
fn instance_oauth_cannot_downgrade_or_elevate_an_old_bridge_token(){
 let(d,core,old_gid,observation)=fixture();let old=core.store.assistant_grant(&old_gid).unwrap();let gid=core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Whole app QA".into(),expires_at:now_ms()+600000}).unwrap().id;let host=crate::HostRuntime::default();let runtime=tokio::runtime::Runtime::new().unwrap();runtime.block_on(async { let web=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());
 let code=web.issue().unwrap();let owner=web.exchange(&code.code,"QA owner",false).unwrap();let cookie=format!("{}={owner}",crate::web_auth::COOKIE);
 let handle=start_with_web_auth(core.clone(),config(d.path()),host.clone(),web).await.unwrap();let base=format!("http://{}",handle.address);let c=client();
 let request=|path:&str|c.post(format!("{base}{path}")).header("host","assistant.fixture.invalid");
 let init=json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"QA","version":"1"}}});
 let unauth=request("/mcp").json(&init).send().await.unwrap();assert_eq!(unauth.status(),StatusCode::UNAUTHORIZED);assert!(unauth.headers()["www-authenticate"].to_str().unwrap().contains("oauth-protected-resource/mcp"));
 assert_eq!(request("/mcp").header("cookie",&cookie).json(&init).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
 let client_meta:Value=request("/oauth/register").json(&json!({"client_name":"QA Dot","redirect_uris":["https://client.fixture.invalid/callback"],"token_endpoint_auth_method":"none","grant_types":["authorization_code","refresh_token"],"response_types":["code"]})).send().await.unwrap().json().await.unwrap();let cid=client_meta["client_id"].as_str().unwrap();
 let verifier="a".repeat(64);let challenge=Base64UrlUnpadded::encode_string(&Sha256::digest(verifier.as_bytes()));let res="https://assistant.fixture.invalid/mcp";
 let mut auth_url=url::Url::parse(&format!("{base}/oauth/authorize")).unwrap();auth_url.query_pairs_mut().extend_pairs([("client_id",cid),("redirect_uri","https://client.fixture.invalid/callback"),("response_type","code"),("code_challenge",&challenge),("code_challenge_method","S256"),("state","exact-state"),("resource",res),("scope",INSTANCE_SCOPE)]);
 let auth=c.get(auth_url.clone()).header("host","assistant.fixture.invalid").send().await.unwrap();assert_eq!(auth.status(),StatusCode::SEE_OTHER);
 let next=auth.headers()["location"].to_str().unwrap();let page=c.get(format!("{base}{next}")).header("host","assistant.fixture.invalid").send().await.unwrap();assert!(page.headers().contains_key("content-security-policy"));
 let intent=url::Url::parse(&format!("{base}{next}")).unwrap().query_pairs().find(|(k,_)|k=="request").unwrap().1.to_string();
 assert_eq!(request("/v1/mobile/assistant/consent").header("origin",res.trim_end_matches("/mcp")).json(&json!({"request":intent,"grantId":gid,"allow":true})).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
 assert_eq!(request("/v1/mobile/assistant/consent").header("cookie",&cookie).header("origin","https://assistant.fixture.invalid").json(&json!({"request":intent,"grantId":old_gid,"allow":true})).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 let approve:Value=request("/v1/mobile/assistant/consent").header("cookie",&cookie).header("origin","https://assistant.fixture.invalid").json(&json!({"request":intent,"grantId":gid,"allow":true})).send().await.unwrap().json().await.unwrap();
 let redirect=url::Url::parse(approve["redirect"].as_str().unwrap()).unwrap();assert_eq!(redirect.query_pairs().find(|(k,_)|k=="state").unwrap().1,"exact-state");
 let code=redirect.query_pairs().find(|(k,_)|k=="code").unwrap().1.to_string();
 let exchange=|verifier:&str,resource:&str|request("/oauth/token").form(&[("grant_type","authorization_code"),("client_id",cid),("redirect_uri","https://client.fixture.invalid/callback"),("code",code.as_str()),("code_verifier",verifier),("resource",resource)]);
 assert_eq!(exchange(&"b".repeat(64),res).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 assert_eq!(exchange(&verifier,"https://different.invalid/mcp").send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 let credentials:Value=exchange(&verifier,res).send().await.unwrap().json().await.unwrap();assert_eq!(credentials["scope"],INSTANCE_SCOPE);let token=credentials["access_token"].as_str().unwrap();
 assert_eq!(exchange(&verifier,res).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
 let initialized:Value=request("/mcp").bearer_auth(token).header("accept","application/json, text/event-stream").json(&init).send().await.unwrap().json().await.unwrap();assert_eq!(initialized["result"]["serverInfo"]["name"],"Starling");
 let listed:Value=request("/mcp").bearer_auth(token).header("accept","application/json, text/event-stream").json(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).send().await.unwrap().json().await.unwrap();assert_eq!(listed["result"]["tools"].as_array().unwrap().len(),INSTANCE_MCP_TOOLS.len());
 assert_eq!(request("/v1/mobile/assistant/grants").bearer_auth(token).send().await.unwrap().status(),StatusCode::METHOD_NOT_ALLOWED);
 assert_eq!(c.get(format!("{base}/v1/mobile/assistant/grants")).header("host","assistant.fixture.invalid").bearer_auth(token).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
 assert_eq!(request("/mcp").bearer_auth(token).header("origin","https://evil.invalid").json(&init).send().await.unwrap().status(),StatusCode::FORBIDDEN);
 // Exercise review-mode handoff and a whole-app action through actual HTTP,
 // OAuth/PKCE and the isolated provider adapter, never the owner's conversations.
 let app=rpc(&c,&base,token,"starling_read_app",json!({})).await;assert_eq!(app["result"]["structuredContent"]["grant"]["approvalMode"],"CONVERSATION_REVIEW");
 let draft=rpc(&c,&base,token,"starling_prepare_handoff",json!({"requestId":"conversation-send","workstreamId":old.workstream_id,"bindingRevision":1,"observationId":observation,"role":"DECISION","text":"Continue the reviewed reward display","attachmentIds":[]})).await;
 assert_eq!(draft["result"]["isError"],false,"{draft}");let h=&draft["result"]["structuredContent"];
 let send=json!({"handoffId":h["id"],"expectedHash":h["payloadHash"],"ruleId":null,"decisionId":null,"assessment":"Owner conversation permits forwarding this reviewed continuation"});
 let sent=rpc(&c,&base,token,"starling_confirm_and_send",send.clone()).await;assert_eq!(sent["result"]["structuredContent"]["status"],"SENT","{sent}");assert_eq!(rpc(&c,&base,token,"starling_confirm_and_send",send).await["result"]["isError"],true);
 let receipt=rpc(&c,&base,token,"starling_receipt",json!({"handoffId":h["id"],"expectedHash":h["payloadHash"]})).await;assert_eq!(receipt["result"]["structuredContent"]["approval"]["basis"],"ASSISTANT_REVIEW");
 let action=rpc(&c,&base,token,"starling_prepare_action",json!({"requestId":"conversation-create","operation":"CREATE_BRIDGE","input":{"name":"Demo conversation review"}})).await;let a=&action["result"]["structuredContent"];
 let execute=json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":null,"useOwnerAnswer":false,"assessment":"The owner requested this Bridge in the Dot conversation"});
 let applied=rpc(&c,&base,token,"starling_execute_action",execute.clone()).await;assert_eq!(applied["result"]["structuredContent"]["status"],"APPLIED");assert_eq!(rpc(&c,&base,token,"starling_execute_action",execute).await,applied);assert_eq!(core.store.snapshot().unwrap().workstreams.len(),2);
 core.store.revoke_assistant_grant(&gid).unwrap();assert_eq!(request("/mcp").bearer_auth(token).json(&init).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
 handle.shutdown.send(()).unwrap();handle.task.await.unwrap();});
}

#[test]
#[ignore="bounded whole-app MCP/SDK/browser fixture; fake provider only"]
fn instance_fixture_for_sdk_and_browser(){
 let(d,core,old_gid,observation)=fixture();let old=core.store.assistant_grant(&old_gid).unwrap();
 let gid=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Demo whole app".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap().id;
 let baseline=router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("baseline".into()),item_id:Some("item".into()),text:"Demo baseline".into()};
 core.store.enable_codex_watch("demo-notification-thread","Demo notifications",d.path().to_str().unwrap(),&baseline).unwrap();
 for i in 1..=6{core.store.record_codex_watch("demo-notification-thread",1,&router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(format!("demo-turn-{i}")),item_id:Some("item".into()),text:format!("Demo notification {i}")}).unwrap();}
 let rt=tokio::runtime::Runtime::new().unwrap();let host=crate::HostRuntime::default();let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();let folder=root.join("runtime/instance-mcp");std::fs::create_dir_all(&folder).unwrap();
 let socket=std::net::TcpListener::bind("127.0.0.1:0").unwrap();let port=socket.local_addr().unwrap().port();drop(socket);let base=format!("http://127.0.0.1:{port}");
 let mut cfg=config(&root.join("dist"));cfg.port=port;cfg.allowed_host=format!("127.0.0.1:{port}");cfg.allowed_origin=base.clone();
 let web=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());let pair=web.issue().unwrap();let owner=web.exchange(&pair.code,"Disposable browser QA",false).unwrap();
 let token=core.store.issue_assistant_access(&gid,&format!("{base}/mcp"),now_ms()+600000).unwrap();
 let handle=rt.block_on(start_with_web_auth(core.clone(),cfg,host.clone(),web)).unwrap();
 let info=json!({"base":base,"token":token,"ownerCookie":owner,"grantId":gid,"legacyGrantId":old_gid,"workstreamId":old.workstream_id,"observationId":observation,"fixtureOnly":true});std::fs::write(folder.join("fixture.json"),info.to_string()).unwrap();println!("INSTANCE_DISPOSABLE_FIXTURE_READY");
 let until=Instant::now()+Duration::from_secs(600);while Instant::now()<until&&!folder.join("stop-fixture").exists(){std::thread::sleep(Duration::from_millis(250));}
 rt.block_on(async{let _=handle.shutdown.send(());handle.task.await.unwrap();});core.store.revoke_assistant_grant(&gid).unwrap();std::fs::remove_file(folder.join("fixture.json")).unwrap();drop(d);
}

#[test]fn bridge_original_conversation_reply_and_status_do_not_register_an_independent_watch(){
 let(_d,core,gid,_)=fixture();let g=core.store.assistant_grant(&gid).unwrap();let rows=crate::role_bridge::directory_activity(&core,&[g.workstream_id.clone()]).unwrap();assert_eq!(rows.len(),1);assert_eq!(rows[0].unread_count,1);assert_eq!(rows[0].sides.len(),2);assert!(core.store.codex_watches().unwrap().is_empty());
 let view=crate::watch_chat::state(&core,"qa-source-thread").unwrap();assert!(view.watch.generation<0);let args=json!({"action":"SEND","threadId":"qa-source-thread","id":uuid::Uuid::new_v4().to_string(),"generation":view.watch.generation,"sourceSequence":null,"expectedTurnId":null,"mode":"SEND","text":"Demo additional review note","options":{"attachments":[]}});
 let sent=crate::watch_chat::command(&core,serde_json::from_value(args.clone()).unwrap()).unwrap();assert_eq!(sent["status"],"SENT");assert_eq!(crate::watch_chat::command(&core,serde_json::from_value(args).unwrap()).unwrap(),sent);assert!(core.store.codex_watches().unwrap().is_empty());
 assert!(crate::role_bridge::directory_activity(&core,&vec![g.workstream_id;21]).is_err());
}

#[test]fn app_capability_discovery_preserves_legacy_scope_and_diagnostics_are_read_only(){
 let(_dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();let grant=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"app-control-test".into(),rules:old.rules,expires_at:now_ms()+60000}).unwrap();
 let caps=crate::assistant_mcp::call(&core,&grant.id,"starling_capabilities",json!({})).unwrap();assert_instance_mcp_tools(&caps["tools"]);assert_eq!(caps["tools"].as_array().unwrap().len(),INSTANCE_MCP_TOOLS.len());assert!(caps["tools"].as_array().unwrap().iter().any(|t|t["name"]=="starling_list_pi_models"));assert_eq!(caps["boards"]["readTool"],"starling_read_board");assert_eq!(caps["boards"]["mcpWrite"],false);assert_eq!(caps["providers"]["CLAUDE_CODE"]["mcpWrite"],true);assert_eq!(caps["providers"]["CLAUDE_CODE"]["assistantSend"]["textOnly"],true);assert_eq!(caps["providers"]["CLAUDE_CODE"]["assistantSend"]["steer"],true);assert_eq!(caps["providers"]["CLAUDE_CODE"]["assistantSend"]["defaultMode"],"AUTO");assert_eq!(caps["providers"]["CLAUDE_CODE"]["assistantSend"]["busyRequiresExplicitQueue"],false);assert_eq!(caps["localMaintenance"]["remoteShutdown"],false);
 assert_eq!(crate::assistant_mcp::call(&core,&legacy,"starling_capabilities",json!({})).unwrap_err(),"ASSISTANT_INSTANCE_AUTHORITY_REQUIRED");
 assert!(crate::assistant_mcp::call(&core,&grant.id,"starling_diagnostics",json!({"path":"private"})).is_err());
 let before=core.store.snapshot().unwrap().workstreams.len();let read=crate::assistant_mcp::call(&core,&grant.id,"starling_diagnostics",json!({})).unwrap();assert_eq!(read["providerProbePerformed"],false);assert_eq!(read["host"],Value::Null);assert_eq!(before,core.store.snapshot().unwrap().workstreams.len());
 core.store.revoke_assistant_grant(&grant.id).unwrap();assert!(crate::assistant_mcp::call(&core,&grant.id,"starling_capabilities",json!({})).is_err());
}

#[test]fn app_reads_share_service_and_keep_owner_and_mcp_auth_separate(){
 let(d,core,legacy,_)=fixture();let host=crate::HostRuntime::default();let rt=tokio::runtime::Runtime::new().unwrap();let had_adapter=core.session.lock().unwrap().adapter.is_some();
 rt.block_on(async{
  let mut cfg=config(d.path());cfg.port=0;let web=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());let code=web.issue().unwrap();
  let handle=start_with_web_auth(core.clone(),cfg,host.clone(),web).await.unwrap();let base=format!("http://{}",handle.address);let c=client();
  let pair=c.post(format!("{base}/v1/mobile/auth/pair")).header("host","assistant.fixture.invalid").header("origin","https://assistant.fixture.invalid").json(&json!({"code":code.code})).send().await.unwrap();assert_eq!(pair.status(),StatusCode::OK);let raw=pair.headers()["set-cookie"].to_str().unwrap();let cookie=raw.split(';').next().unwrap();
  for route in ["capabilities","diagnostics"]{
   let url=format!("{base}/v1/mobile/app/{route}");assert_eq!(c.get(&url).header("host","assistant.fixture.invalid").send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
   let response=c.get(&url).header("host","assistant.fixture.invalid").header("cookie",cookie).send().await.unwrap();assert_eq!(response.status(),StatusCode::OK);assert!(response.headers()["cache-control"].to_str().unwrap().contains("no-store"));let value:Value=response.json().await.unwrap();assert_eq!(value["apiVersion"],1);if route=="capabilities"{assert_eq!(value["applicationReads"],true);}
   assert_eq!(c.get(&url).header("host","assistant.fixture.invalid").header("cookie",cookie).header("origin","https://evil.invalid").send().await.unwrap().status(),StatusCode::FORBIDDEN);
  }
  let expires=now_ms()+60000;let old=core.store.assistant_grant(&legacy).unwrap();let grant=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"HTTP read-only app test".into(),rules:old.rules,expires_at:expires}).unwrap();let token=core.store.issue_assistant_access(&grant.id,"https://assistant.fixture.invalid/mcp",expires).unwrap();
  assert_eq!(c.get(format!("{base}/v1/mobile/app/diagnostics")).header("host","assistant.fixture.invalid").bearer_auth(&token).send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
  let rpc=|name:&str|c.post(format!("{base}/mcp")).header("host","assistant.fixture.invalid").header("accept","application/json, text/event-stream").bearer_auth(&token).json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":{}}}));
  let diagnostic:Value=rpc("starling_diagnostics").send().await.unwrap().json().await.unwrap();assert_eq!(diagnostic["result"]["isError"],false);assert_eq!(diagnostic["result"]["structuredContent"]["host"]["instanceId"],host.instance_id());assert_eq!(diagnostic["result"]["structuredContent"]["providerProbePerformed"],false);
  let capabilities:Value=rpc("starling_capabilities").send().await.unwrap().json().await.unwrap();assert_eq!(capabilities["result"]["structuredContent"]["grant"]["scope"],"INSTANCE");
  assert_ne!(c.post(format!("{base}/v1/mobile/app/shutdown")).header("host","assistant.fixture.invalid").header("cookie",cookie).header("origin","https://assistant.fixture.invalid").json(&json!({})).send().await.unwrap().status(),StatusCode::OK);
  core.store.revoke_assistant_grant(&grant.id).unwrap();assert_eq!(rpc("starling_diagnostics").send().await.unwrap().status(),StatusCode::UNAUTHORIZED);
  assert_eq!(core.session.lock().unwrap().adapter.is_some(),had_adapter);handle.shutdown().await;
 });
}

#[test]#[ignore="explicit isolated CODEX_HOME fixture, native protocol stub only; never touches owner chats"]
fn mcp_async_question_response_uses_exact_card_and_one_durable_answer(){
 let root=std::path::PathBuf::from(std::env::var("AGBRIO_MCP_ASYNC_QA_ROOT").unwrap());assert_eq!(std::env::var_os("CODEX_HOME").unwrap(),root.as_os_str());assert!(root.is_absolute()&&root.is_dir());
 let sessions=root.join("sessions");std::fs::create_dir_all(&sessions).unwrap();let rollout=sessions.join(format!("fixture-{}.jsonl",uuid::Uuid::new_v4()));
 let(dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Question QA".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 let rows=vec![json!({"type":"session_meta","payload":{"id":"qa-source-thread"}}),json!({"type":"response_item","payload":{"type":"function_call","name":"request_user_input_async","call_id":"fixture-question","arguments":json!({"questions":[{"title":"Which?","options":["A","B"]}]}).to_string()}})];
 std::fs::write(&rollout,rows.iter().map(Value::to_string).collect::<Vec<_>>().join("\n")+"\n").unwrap();std::fs::write(dir.path().join("native-rollout-path"),rollout.to_string_lossy().as_bytes()).unwrap();
 let busy=std::env::var("AGBRIO_ASYNC_BUSY").as_deref()==Ok("1");if busy{std::fs::write(dir.path().join("native-active"),b"active").unwrap();core.session.lock().unwrap().adapter.as_mut().unwrap().request("thread/resume",json!({"threadId":"qa-source-thread"})).unwrap();}
 let call=|name:&str,input:Value|crate::assistant_mcp::call(&core,&g.id,name,input);
 let chat=call("starling_read_chat",json!({"threadId":"qa-source-thread"})).unwrap();let card=&chat["state"]["asyncQuestions"][0];assert_eq!(card["requestId"],"fixture-question");let key=card["questions"][0]["id"].as_str().unwrap();
 let input=json!({"threadId":"qa-source-thread","requestId":card["requestId"],"input":{"revision":card["revision"],"answers":{key:"A"}}});
 let action=call("starling_prepare_action",json!({"requestId":"async-answer-one","operation":"RESPOND_CHAT","input":input})).unwrap();let approve=json!({"actionId":action["id"],"expectedHash":action["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Delegated fictional choice"});
 let result=call("starling_execute_action",approve.clone()).unwrap();assert_eq!(result["status"],"APPLIED","{result}");assert_eq!(result["result"]["status"],"UNKNOWN");assert_eq!(result["result"]["errorCode"],"REPLY_ASYNC_ACCEPTED_UNCONFIRMED");assert_eq!(call("starling_execute_action",approve).unwrap(),result);
 let writes=std::fs::read_to_string(dir.path().join("native-writes.jsonl")).unwrap();assert_eq!(writes.lines().count(),1);assert!(writes.contains(if busy{"turn/steer"}else{"turn/start"}));assert!(writes.contains("send_user_message_question_reply"));assert!(writes.contains("fixture-question"));
 let mut changed=input.clone();changed["input"]["answers"][key]=json!("B");assert!(call("starling_prepare_action",json!({"requestId":"different-answer","operation":"RESPOND_CHAT","input":changed})).unwrap_err().contains("DIFFERENT_CONTENT"));
 let answered=json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"text":format!("<send_user_message_question_reply>[{{\"questionItemId\":{},\"answer\":\"A\"}}]</send_user_message_question_reply>",json!(key))}]}});
 use std::io::Write;writeln!(std::fs::OpenOptions::new().append(true).open(&rollout).unwrap(),"{}",answered).unwrap();
 let reread=call("starling_read_chat",json!({"threadId":"qa-source-thread"})).unwrap();assert_eq!(reread["state"]["replies"][0]["status"],"SENT");
 assert!(call("starling_prepare_action",json!({"requestId":"answered-card","operation":"RESPOND_CHAT","input":input})).unwrap_err().contains("EXPIRED"));assert_eq!(std::fs::read_to_string(dir.path().join("native-writes.jsonl")).unwrap().lines().count(),1);
 std::fs::remove_file(rollout).unwrap();core.shutdown_owned_adapter();
}

#[test]fn mcp_response_argument_errors_expose_field_and_no_receipt_or_private_answer(){
 let(_d,core,_,_)=fixture();let g=core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Argument diagnostics".into(),expires_at:now_ms()+600000}).unwrap();
 let result=crate::assistant_mcp::rpc(&core,&g.id,json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"starling_prepare_action","arguments":{"requestId":"bad-response","operation":"RESPOND_CHAT","input":{"threadId":"qa-source-thread","requestId":"question","input":{"answers":{"q":"private-answer-sentinel"}}}}}}));
 assert_eq!(result["result"]["isError"],true);assert_eq!(result["result"]["structuredContent"]["error_code"],"ASSISTANT_ARGUMENTS_INVALID");assert_eq!(result["result"]["structuredContent"]["receiptRequired"],false);assert!(result.to_string().contains("input.revision"));assert!(!result.to_string().contains("private-answer-sentinel"));
}

#[test]fn legacy_bridge_grant_cannot_discover_or_read_instance_published_boards(){let(_d,core,legacy,_)=fixture();for name in ["starling_list_boards","starling_read_board"]{let result=crate::assistant_mcp::call(&core,&legacy,name,json!({"boardId":"a".repeat(32)}));assert_eq!(result.unwrap_err(),"ASSISTANT_INSTANCE_AUTHORITY_REQUIRED");}let tools=crate::assistant_mcp::tools_for_scope("BRIDGE");assert!(!tools.to_string().contains("starling_read_board"));}

#[test]
fn agent_model_discovery_matches_capabilities_and_keeps_legacy_scope_closed() {
 let _turn=crate::added_agents::test_turn();
 let(_dir,core,old_gid,_)=fixture();let old=core.store.assistant_grant(&old_gid).unwrap();
 let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Discovery fixture".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 let listed=crate::assistant_mcp::rpc(&core,&g.id,json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}));
 let caps=crate::assistant_mcp::call(&core,&g.id,"starling_capabilities",json!({})).unwrap();
 assert_eq!(listed["result"]["tools"],caps["tools"]);
 let rows=listed["result"]["tools"].as_array().unwrap();
 let models=rows.iter().filter(|v|v["name"]=="starling_list_agent_models").collect::<Vec<_>>();assert_eq!(models.len(),1);
 assert_eq!(models[0]["inputSchema"]["properties"]["provider"]["enum"],json!(std::iter::once("CLAUDE_CODE").chain(router_core::acp::AGENTS.iter().map(|agent|agent.id)).collect::<Vec<_>>()));
 let legacy=crate::assistant_mcp::rpc(&core,&old_gid,json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}));
 assert!(!legacy["result"]["tools"].as_array().unwrap().iter().any(|v|v["name"]=="starling_list_agent_models"));
}

#[test]
fn reviewed_created_chat_can_join_exact_zone_without_grant_or_native_task_changes() {
 let(_dir,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();
 let g=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Zone fixture".into(),rules:old.rules,expires_at:now_ms()+600000}).unwrap();
 let call=|name:&str,input:Value|crate::assistant_mcp::call(&core,&g.id,name,input);
 let prepared=call("starling_prepare_action",json!({"requestId":"new-executor","operation":"CREATE_CHAT","input":{"directory":_dir.path()}})).unwrap();
 let approve=|a:&Value|json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":"continue","useOwnerAnswer":false,"assessment":"Owner delegated exact zone and created executor"});
 let made=call("starling_execute_action",approve(&prepared)).unwrap();let thread=made["result"]["threadId"].as_str().unwrap();
 let manager=uuid::Uuid::new_v4().to_string();core.store.enable_codex_watch(&manager,"Manager",_dir.path().to_str().unwrap(),&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
 let zone=core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Fixture zone","managerId":manager})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
 let input=json!({"threadId":thread,"management":{"zoneId":zone,"revision":1,"managerId":manager,"generation":1}});
 let join=call("starling_prepare_action",json!({"requestId":"join-created","operation":"ENABLE_WATCH","input":input})).unwrap();
 let joined=call("starling_execute_action",approve(&join)).unwrap();assert_eq!(joined["status"],"APPLIED");assert_eq!(joined["result"]["addedThreadIds"],json!([thread]));
 assert_eq!(call("starling_execute_action",approve(&join)).unwrap(),joined);
 assert!(core.store.watch_replies(thread).unwrap().is_empty());
 let other=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"Other grant".into(),rules:g.rules.clone(),expires_at:now_ms()+600000}).unwrap();
 let denied=crate::assistant_mcp::call(&core,&other.id,"starling_prepare_action",json!({"requestId":"cross-grant","operation":"ENABLE_WATCH","input":{"threadId":thread,"management":{"zoneId":zone,"revision":2,"managerId":manager,"generation":1}}})).unwrap();
 let rejected=crate::assistant_mcp::call(&core,&other.id,"starling_execute_action",approve(&denied)).unwrap();assert_eq!(rejected["status"],"FAILED");assert_eq!(rejected["errorCode"],"MANAGEMENT_SAME_GRANT_CREATION_REQUIRED");
}

#[test]fn loopback_oauth_refresh_survives_store_restart_with_original_grant_and_browser_boundaries(){
 let(d,core,gid,_)=fixture();let resource="https://assistant.fixture.invalid/mcp";
 let pair=core.store.issue_assistant_oauth_tokens(&gid,"native-agy-existing",resource).unwrap();
 // Reopen the same store just as an update does. Tokens and grants are durable,
 // while metadata/native client registration stays on the exact local entrance.
 let reopened=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());
 let core=RouterCore{store:reopened,session:Arc::new(Mutex::new(Default::default()))};
 let host=crate::HostRuntime::default();let rt=tokio::runtime::Runtime::new().unwrap();rt.block_on(async{
  let handle=start(core.clone(),config(d.path()),host.clone()).await.unwrap();let base=format!("http://{}",handle.address);let c=client();let local="127.0.0.1:0";
  let exchange=|origin:Option<&str>|{let mut request=c.post(format!("{base}/oauth/token")).header("host",local);if let Some(origin)=origin{request=request.header("origin",origin)}request.form(&[("grant_type","refresh_token"),("client_id","native-agy-existing"),("refresh_token",pair.refresh_token.as_str()),("resource","http://127.0.0.1:0/mcp")])};
  assert_eq!(exchange(Some("https://evil.invalid")).send().await.unwrap().status(),StatusCode::FORBIDDEN);
  let response=exchange(None).send().await.unwrap();assert_eq!(response.status(),StatusCode::OK);let renewed:Value=response.json().await.unwrap();
  let grant=core.store.authenticate_assistant(renewed["access_token"].as_str().unwrap(),resource).unwrap();assert_eq!(grant.id,gid);
  assert_eq!(c.post(format!("{base}/mcp")).header("host",local).header("accept","application/json, text/event-stream").bearer_auth(renewed["access_token"].as_str().unwrap()).json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})).send().await.unwrap().status(),StatusCode::OK);
  assert_eq!(c.get(format!("{base}/v1/mobile/assistant/settings")).header("host",local).send().await.unwrap().status(),StatusCode::FORBIDDEN);
  core.store.revoke_assistant_grant(&gid).unwrap();assert!(core.store.authenticate_assistant(renewed["access_token"].as_str().unwrap(),resource).is_err());
  handle.shutdown.send(()).unwrap();handle.task.await.unwrap();
 });
}

#[test]fn oauth_transient_store_failure_never_requests_reauthentication(){
 let response=oauth_refresh_error("Router persistence error: database is locked");
 assert_eq!(response.status(),StatusCode::SERVICE_UNAVAILABLE);
 assert_eq!(response.headers()["retry-after"],"1");
 assert!(!response.headers().contains_key("www-authenticate"));
 for code in ["ASSISTANT_OAUTH_INVALID_GRANT","ASSISTANT_OAUTH_REFRESH_REPLAY","ASSISTANT_GRANT_REVOKED_OR_EXPIRED"]{
  assert_eq!(oauth_refresh_error(code).status(),StatusCode::BAD_REQUEST);
 }
}

#[test]fn refresh_waiting_for_database_never_blocks_listener_or_discovery(){
 let(d,core,gid,_)=fixture();let audience="https://assistant.fixture.invalid/mcp";
 let pair=core.store.issue_assistant_oauth_tokens(&gid,"lock-fixture",audience).unwrap();
 let host=crate::HostRuntime::default();
 let rt=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
 rt.block_on(async{
  let handle=start(core.clone(),config(d.path()),host.clone()).await.unwrap();
  let base=format!("http://{}",handle.address);let client=client();
  let(path, (ready_tx,ready_rx),(release_tx,release_rx))=(d.path().join("router.db"),std::sync::mpsc::channel(),std::sync::mpsc::channel());
  let lock=std::thread::spawn(move||{
   let db=rusqlite::Connection::open(path).unwrap();db.execute_batch("BEGIN IMMEDIATE").unwrap();
   ready_tx.send(()).unwrap();let _=release_rx.recv_timeout(std::time::Duration::from_secs(3));
   db.execute_batch("ROLLBACK").unwrap();
  });
  ready_rx.recv().unwrap();let started=Instant::now();let refresh_client=client.clone();let refresh_base=base.clone();
  let refresh=tokio::spawn(async move{
   refresh_client.post(format!("{refresh_base}/oauth/token")).header("host","127.0.0.1:0")
    .form(&[("grant_type","refresh_token"),("client_id","lock-fixture"),("refresh_token",pair.refresh_token.as_str()),("resource","http://127.0.0.1:0/mcp")]).send().await.unwrap()
  });
  tokio::time::sleep(std::time::Duration::from_millis(50)).await;
  let metadata=client.get(format!("{base}/.well-known/oauth-authorization-server")).header("host","127.0.0.1:0").send().await.unwrap();
  let elapsed=started.elapsed();let _=release_tx.send(());lock.join().unwrap();
  assert_eq!(metadata.status(),StatusCode::OK);
  assert!(elapsed<std::time::Duration::from_secs(1),"listener stalled behind refresh DB lock: {elapsed:?}");
  let response=refresh.await.unwrap();assert_eq!(response.status(),StatusCode::OK);
  let renewed:Value=response.json().await.unwrap();assert_eq!(core.store.authenticate_assistant(renewed["access_token"].as_str().unwrap(),audience).unwrap().id,gid);
  handle.shutdown.send(()).unwrap();handle.task.await.unwrap();
 });
}

#[test]
fn six_mcp_image_reads_cross_real_http_without_losing_typed_blocks(){
 let(d,core,legacy,_)=fixture();let old=core.store.assistant_grant(&legacy).unwrap();let expires=now_ms()+60000;
 let grant=core.store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"isolated image HTTP proof".into(),rules:old.rules,expires_at:expires}).unwrap();
 image::RgbImage::from_pixel(3,2,image::Rgb([19,83,217])).save(d.path().join("image.png")).unwrap();
 let original=std::fs::read(d.path().join("image.png")).unwrap();
 core.store.enable_codex_watch("http-file-fixture","fixture",d.path().to_str().unwrap(),&router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("fixture-turn".into()),item_id:Some("fixture-item".into()),text:"[image](image.png)".into()}).unwrap();
 let token=core.store.issue_assistant_access(&grant.id,"https://assistant.fixture.invalid/mcp",expires).unwrap();
 let rt=tokio::runtime::Runtime::new().unwrap();rt.block_on(async{
  let mut cfg=config(d.path());cfg.port=0;let h=start_with_web_auth(core.clone(),cfg,crate::HostRuntime::default(),Arc::new(crate::web_auth::WebAuth::open(None).unwrap())).await.unwrap();
  let url=format!("http://{}/mcp",h.address);let c=client();let mut jobs=tokio::task::JoinSet::new();
  for id in 0..6 {let c=c.clone();let url=url.clone();let token=token.clone();jobs.spawn(async move{
    let response=c.post(url).header("host","assistant.fixture.invalid").header("accept","application/json, text/event-stream").bearer_auth(token).json(&json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"starling_read_chat_file","arguments":{"scope":{"kind":"WATCH","threadId":"http-file-fixture"},"source":"image.png","format":"IMAGE"}}})).send().await.unwrap();
    assert_eq!(response.status(),StatusCode::OK);response.json::<Value>().await.unwrap()
  });}
  use base64ct::Encoding;let mut count=0;
  while let Some(result)=jobs.join_next().await {let value=result.unwrap();assert_eq!(value["result"]["isError"],false,"{value}");let image=&value["result"]["content"][1];assert_eq!(image["type"],"image");assert_eq!(image["mimeType"],"image/png");assert_eq!(base64ct::Base64::decode_vec(image["data"].as_str().unwrap()).unwrap(),original);count+=1;}
  assert_eq!(count,6);h.shutdown().await;
 });core.shutdown_owned_adapter();
}

#[test]
fn exact_codex_read_send_and_receipts_do_not_require_or_restore_a_watch(){
 for watched in [false,true]{
  let(dir,core,_,_)=fixture();let thread=uuid::Uuid::new_v4().to_string();
  if watched{crate::codex_watch::enable(&core,&thread).unwrap();}
  std::fs::write(dir.path().join("native-goal"),r#"{"objective":"Isolated read-only fixture","status":"active","tokenBudget":null,"createdAt":1,"updatedAt":2}"#).unwrap();
  let before=serde_json::to_value(core.store.codex_watches().unwrap()).unwrap();
  let grant=core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Read fixture".into(),expires_at:now_ms()+600000}).unwrap();
  let call=|name:&str,args|crate::assistant_mcp::call(&core,&grant.id,name,args);
  let read=call("starling_read_chat",json!({"threadId":thread})).unwrap();assert!(read["history"]["messages"].is_array());
  assert_eq!(read["state"]["goal"]["objective"],"Isolated read-only fixture");
  let goal=crate::conversation_control::command(&core,"goal-read-fixture",json!({"action":"READ_GOAL","threadId":thread})).unwrap();assert_eq!(goal["goal"]["objective"],"Isolated read-only fixture");assert_eq!(goal["nativeWritePerformed"],false);
  for extra in [json!({}),json!({"brief":true}),json!({"compact":true})]{let mut input=json!({"action":"READ","threadId":thread});input.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());let owner=crate::conversation_control::command(&core,"read-fixture",input).unwrap();assert_eq!(owner["watch"]["generation"],read["sendContext"]["generation"]);}
  assert_eq!(serde_json::to_value(core.store.codex_watches().unwrap()).unwrap(),before);
  let mut input=read["sendContext"].clone();input["text"]=json!("Exact no-watch fixture");
  let action=call("starling_prepare_action",json!({"requestId":"direct-read-send","operation":"SEND_CHAT","input":input})).unwrap();
  let sent=call("starling_execute_action",json!({"actionId":action["id"],"expectedHash":action["payloadHash"],"ruleId":null,"useOwnerAnswer":false,"assessment":"Owner-authorized isolated direct-read fixture"})).unwrap();assert_eq!(sent["result"]["status"],"SENT");
  assert_eq!(call("starling_action_receipt",json!({"actionId":action["id"],"expectedHash":action["payloadHash"]})).unwrap()["delivery"]["status"],"SENT");
  assert_eq!(crate::conversation_control::command(&core,"receipt-fixture",json!({"action":"RECEIPT","threadId":thread,"replyId":action["id"]})).unwrap()["status"],"SENT");
  assert_eq!(crate::watch_chat::command(&core,crate::watch_chat::ChatCommand::Receipt{thread_id:thread,id:action["id"].as_str().unwrap().into()}).unwrap()["status"],"SENT");
  assert_eq!(core.store.codex_watches().unwrap().len(),before.as_array().unwrap().len());assert_eq!(std::fs::read_to_string(dir.path().join("native-writes.jsonl")).unwrap().lines().count(),1);core.shutdown_owned_adapter();
 }
}

#[test]
#[ignore="explicit self-created native cold conversation; no installed Host"]
fn real_unwatched_cold_codex_application_roundtrip(){
 let thread=std::env::var("AGBRIO_RC284_NATIVE_THREAD").unwrap();
 let root=std::env::var("AGBRIO_RC284_TEST_ROOT").unwrap();
 let cwd=router_core::codex::source_index::direct_cwd(&thread).unwrap();
 assert!(router_core::codex::identity::same_project(&cwd,&root),"Only the explicitly created test project is allowed");
 let proof=std::path::PathBuf::from(std::env::var("AGBRIO_RC284_APP_PROOF").unwrap());
 assert!(!proof.exists(),"Never replay an application native test");
 let dir=tempfile::tempdir().unwrap();
 let core=RouterCore{store:Arc::new(RouterStore::open_at(dir.path().join("router.db")).unwrap()),session:Arc::new(Mutex::new(Session::default()))};
 let mut cmd=std::process::Command::new(std::env::var("AGBRIO_RC284_CODEX_ENGINE").unwrap());cmd.current_dir(&cwd);
 let mut adapter=crate::codex::adapter::CodexAdapter::start_command_validation(cmd,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();
 let before=adapter.request("thread/read",json!({"threadId":thread,"includeTurns":false})).unwrap();assert_eq!(before.pointer("/thread/status/type").and_then(Value::as_str),Some("notLoaded"));
 core.session.lock().unwrap().adapter=Some(adapter);
 let grant=core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Owner-authorized native rc284 test".into(),expires_at:now_ms()+600000}).unwrap();
 let call=|name:&str,args|crate::assistant_mcp::call(&core,&grant.id,name,args);
 let read=call("starling_read_chat",json!({"threadId":thread})).unwrap();
 assert!(read["history"]["messages"].is_array());assert!(core.store.codex_watches().unwrap().is_empty());
 let mut input=read["sendContext"].clone();input["text"]=json!("只回复 RC284_APP_COLD_DELIVERED。不要调用工具，不读写文件，不创建Goal，不进行后续操作。");
 let request=uuid::Uuid::new_v4().to_string();
 let action=call("starling_prepare_action",json!({"requestId":request,"operation":"SEND_CHAT","input":input})).unwrap();
 std::fs::write(&proof,json!({"state":"PREPARED_NO_REPLAY","threadId":thread,"requestId":request,"action":action,"coldBefore":before}).to_string()).unwrap();
 let executed=call("starling_execute_action",json!({"actionId":action["id"],"expectedHash":action["payloadHash"],"ruleId":null,"useOwnerAnswer":false,"assessment":"Explicit owner authorization for this self-created isolated test conversation; exact reviewed bytes; no watch, no business conversation and no replay"})).unwrap();
 std::fs::write(&proof,json!({"state":"EXECUTED_NO_REPLAY","threadId":thread,"action":action,"executed":executed}).to_string()).unwrap();
 let receipt=call("starling_action_receipt",json!({"actionId":action["id"],"expectedHash":action["payloadHash"]})).unwrap();
 assert_eq!(receipt["delivery"]["status"],"SENT","{receipt}");
 let until=Instant::now()+std::time::Duration::from_secs(120);
 let after=loop{
  let value=call("starling_read_chat",json!({"threadId":thread})).unwrap();
  if value["state"]["externalBusy"]==false&&value["state"]["ownedTurnId"].is_null()&&value["history"]["messages"].as_array().is_some_and(|rows|rows.iter().any(|r|r["role"]=="assistant"&&r["text"]=="RC284_APP_COLD_DELIVERED")){break value}
  assert!(Instant::now()<until,"No final native row; inspect original action, never replay");std::thread::sleep(std::time::Duration::from_secs(1));
 };
 assert!(core.store.codex_watches().unwrap().is_empty());
 std::fs::write(&proof,json!({"state":"NATIVE_APPLICATION_ROUNDTRIP_COMPLETED","coldBefore":true,"threadId":thread,"action":action,"receipt":receipt,"historyAfter":after["history"],"watchRows":0}).to_string()).unwrap();
 core.shutdown_owned_adapter();
}

#[test]
#[ignore="explicit original conversation; read-only native history, no prompts"]
fn real_missing_project_history_is_read_only(){
 let thread=std::env::var("AGBRIO_RC284_HISTORY_THREAD").unwrap();
 let cwd=router_core::codex::source_index::direct_cwd(&thread).unwrap();
 assert!(!std::path::Path::new(&cwd).exists(),"Original missing-project precondition changed");
 let dir=tempfile::tempdir().unwrap();
 let core=RouterCore{store:Arc::new(RouterStore::open_at(dir.path().join("router.db")).unwrap()),session:Arc::new(Mutex::new(Session::default()))};
 let mut cmd=std::process::Command::new(std::env::var("AGBRIO_RC284_CODEX_ENGINE").unwrap());cmd.current_dir(dir.path());
 let mut adapter=crate::codex::adapter::CodexAdapter::start_command_validation(cmd,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();core.session.lock().unwrap().adapter=Some(adapter);
 let grant=core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"Owner-authorized read-only historical regression".into(),expires_at:now_ms()+600000}).unwrap();
 let history=crate::assistant_mcp::call(&core,&grant.id,"starling_read_chat",json!({"threadId":thread})).unwrap();
 assert_eq!(history["state"]["readOnly"],true);assert_eq!(history["state"]["inputReady"],false);
 let count=history["history"]["messages"].as_array().unwrap().len();assert!(count>0,"Original public history must actually be readable");
 let owner=crate::conversation_control::command(&core,"rc284-read-only-history",json!({"action":"READ","threadId":thread})).unwrap();assert_eq!(owner["readOnly"],true);
 assert!(!std::path::Path::new(&cwd).exists());assert!(core.store.codex_watches().unwrap().is_empty());
 let requests=core.session.lock().unwrap().adapter.as_ref().unwrap().request_counts();
 for method in ["thread/start","thread/resume","turn/start","turn/steer"]{assert!(!requests.contains_key(method),"History must not load or write: {requests:?}");}
 let proof=std::env::var("AGBRIO_RC284_HISTORY_PROOF").unwrap();
 std::fs::write(proof,json!({"state":"NATIVE_HISTORY_READ_ONLY_CONFIRMED","threadId":thread,"historyCount":count,"readOnly":true,"inputReady":false,"notice":history["state"]["readOnlyNotice"],"ownerCliReadPassed":true,"projectStillMissing":true,"watchRows":0,"requests":requests,"providerWrites":0}).to_string()).unwrap();
 core.shutdown_owned_adapter();
}
