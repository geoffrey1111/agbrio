use crate::claude_code::*;
use crate::host_application::Session;
use router_core::claude_code::Event;
use router_core::store::role_bridge::RoleBindingInput;
use std::{collections::HashMap,sync::{Arc,Mutex}};
#[test]
fn claude_phone_distinguishes_recoverable_lease_loss_from_expired_authorization(){
 let temp=tempfile::tempdir().unwrap();
 let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::default(),store:store.clone()};
 let sid=uuid::Uuid::new_v4().to_string();let key=format!("claude_code:{sid}");
 let pair=store.create_claude_connection().unwrap();
 let start=event(temp.path(),&sid,"SESSION_START",1);
 store.ingest_claude_event(&pair.token,&start).unwrap();
 store.offer_claude_manual(&pair.token,&start).unwrap();
 crate::claude_chat::enable(&core,&key).unwrap();
 let read=||crate::claude_chat::state(&core,&key).unwrap();
 assert_eq!(read()["inputReady"],true);
 let db=rusqlite::Connection::open(temp.path().join("router.db")).unwrap();
 db.execute("UPDATE claude_sessions SET lease_until=0",[]).unwrap();
 assert_eq!(read()["inputBlocker"],"CLAUDE_SESSION_LEASE_EXPIRED");
 assert_eq!(read()["inputReady"],false);
 let beat=event(temp.path(),&sid,"HEARTBEAT",2);
 store.ingest_claude_event(&pair.token,&beat).unwrap();
 store.offer_claude_manual(&pair.token,&beat).unwrap();
 assert_eq!(read()["inputReady"],true);
 db.execute("UPDATE claude_connections SET expires_at=1",[]).unwrap();
 assert_eq!(read()["inputBlocker"],"CLAUDE_CONNECTION_EXPIRED");
 assert_eq!(read()["inputReady"],false);
 assert_eq!(crate::app_control::diagnostics(&core,None).unwrap()["claude"]["connectionState"],"EXPIRED");
 assert!(store.ingest_claude_event(&pair.token,&event(temp.path(),&sid,"HEARTBEAT",3)).is_err());
 assert!(store.watch_replies(&key).unwrap().is_empty());
}
#[test] fn native_claude_titles_reach_phone_candidates_and_observed_chats_without_provider_writes() {let _serial=crate::test_overrides();
 let temp=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::new(Mutex::new(Session::default())),store:store.clone()};
 let pair=store.create_claude_connection().unwrap();let sid="10000000-0000-4000-8000-000000000003";
 ingest(&core,&pair.token,&event(temp.path(),sid,"SESSION_START",1)).unwrap();
 let projects=temp.path().join("projects");let folder=projects.join("fixture");std::fs::create_dir_all(&folder).unwrap();
 let path=folder.join(format!("{sid}.jsonl"));let body=serde_json::json!({"sessionId":sid,"cwd":temp.path(),"type":"user","message":{"role":"user","content":"手机监听应显示这个标题"}}).to_string();std::fs::write(&path,&body).unwrap();
 *crate::claude_transcript::TEST_PROJECTS.lock().unwrap()=Some(projects);
 *crate::claude_code_desktop::TEST_ROOTS.lock().unwrap()=vec![];
 assert_eq!(catalog(&core).unwrap().sessions[0].title.as_deref(),Some("手机监听应显示这个标题"));
 assert_eq!(observed_session(&core,sid,None).unwrap().title.as_deref(),Some("手机监听应显示这个标题"));
 let candidates=crate::codex_watch::candidates(&core).unwrap();
 let candidate=candidates.threads.iter().find(|t|t.id==format!("claude_code:{sid}")).unwrap();
 assert_eq!(candidate.label,"手机监听应显示这个标题");
 use std::io::Write;let mut out=std::fs::OpenOptions::new().append(true).open(&path).unwrap();
 writeln!(out,"\n{}",serde_json::json!({"type":"custom-title","sessionId":sid,"customTitle":"重命名即时刷新"})).unwrap();
 assert_eq!(catalog(&core).unwrap().sessions[0].title.as_deref(),Some("重命名即时刷新"));
 let key=format!("claude_code:{sid}");crate::claude_chat::enable(&core,&key).unwrap();
 assert_eq!(crate::claude_chat::list(&core).unwrap()[0].watch.label,"重命名即时刷新");
 let app=temp.path().join("app");let metadata=app.join("claude-code-sessions/account/org");std::fs::create_dir_all(&metadata).unwrap();
 std::fs::write(metadata.join("local_fixture.json"),format!("{{\"title\":\"桌面标题优先\",\"cliSessionId\":\"{sid}\",\"cwd\":{}}}",serde_json::to_string(temp.path()).unwrap())).unwrap();
 *crate::claude_code_desktop::TEST_ROOTS.lock().unwrap()=vec![app];
 assert_eq!(catalog(&core).unwrap().sessions[0].title.as_deref(),Some("桌面标题优先"));
 assert_eq!(crate::claude_chat::list(&core).unwrap()[0].watch.label,"桌面标题优先");
 assert!(core.session.lock().unwrap().adapter.is_none());assert!(store.claude_session(sid).unwrap().title.is_none());
 *crate::claude_transcript::TEST_PROJECTS.lock().unwrap()=None;
 *crate::claude_code_desktop::TEST_ROOTS.lock().unwrap()=vec![];
}
fn event(root:&std::path::Path,session:&str,kind:&str,sequence:i64)->Event {
 Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:session.into(),instance_id:format!("20000000-0000-4000-8000-{}",&session[24..]),sequence,cwd:root.to_string_lossy().into(),version:"2.1.286".into(),kind:kind.into(),turn_id:None,text:None,completed_at:None}
}
#[test]fn codex_wait_http_is_local_metadata_only_and_never_opens_a_provider(){
 let temp=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::new(Mutex::new(Session::default())),store:store.clone()};let host=crate::HostRuntime::default();
 *host.test_web_auth.lock().unwrap()=Some(Arc::new(crate::web_auth::WebAuth::open(None).unwrap()));
 let config=crate::mobile_http::MobileHttpConfig{port:0,allowed_host:"127.0.0.1:0".into(),allowed_origin:"http://127.0.0.1:0".into(),access_issuer:String::new(),access_audience:String::new(),access_jwks_url:String::new(),static_dir:temp.path().into()};
 host.ensure_mobile(core.clone(),config);let address=host.mobile_address().unwrap();let pair=store.create_claude_connection().unwrap();let sid="10000000-0000-4000-8000-000000000001";let e=event(temp.path(),sid,"SESSION_START",1);store.ingest_claude_event(&pair.token,&e).unwrap();
 let tid=uuid::Uuid::new_v4().to_string();let turn=uuid::Uuid::new_v4().to_string();let snapshot=router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(turn.clone()),item_id:None,text:"private source body".into()};// A terminal snapshot alone has no fresh event for the legacy probe.
 store.enable_codex_watch(&tid,"private label",&e.cwd,&router_core::store::codex_watch::WatchSnapshot{state:"RUNNING".into(),text:String::new(),..snapshot.clone()}).unwrap();
 store.record_codex_watch(&tid,1,&snapshot).unwrap();
 let input=serde_json::json!({"sessionId":sid,"instanceId":e.instance_id,"cwd":e.cwd,"threadId":tid,"generation":1,"turnId":turn});let client=reqwest::blocking::Client::new();let url=format!("http://{address}/v1/claude-code/codex-wait");
 assert!(!client.post(&url).json(&input).send().unwrap().status().is_success());
 let response=client.post(&url).bearer_auth(&pair.token).json(&input).send().unwrap();assert!(response.status().is_success());assert_eq!(response.headers()["cache-control"],"no-store");let value:serde_json::Value=response.json().unwrap();assert_eq!(value["state"],"RESULT_READY");assert_eq!(value.as_object().unwrap().len(),4);
 for name in ["origin","cf-connecting-ip","x-forwarded-for"]{assert!(!client.post(&url).bearer_auth(&pair.token).header(name,"fictional").json(&input).send().unwrap().status().is_success());}
 store.revoke_claude_connection(&pair.connection_id).unwrap();assert!(!client.post(&url).bearer_auth(&pair.token).json(&input).send().unwrap().status().is_success());
 assert!(core.session.lock().unwrap().adapter.is_none());assert_eq!(store.registered_codex_watch(&tid).unwrap().send_count,0);host.shutdown(&core);
}
#[test]fn manual_claude_chat_uses_current_bridge_generation_and_never_enables_mcp_writes(){
 let temp=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::new(Mutex::new(Session::default())),store:store.clone()};
 let pair=store.create_claude_connection().unwrap();let sid="10000000-0000-4000-8000-000000000001";
 ingest(&core,&pair.token,&event(temp.path(),sid,"SESSION_START",1)).unwrap();
 let project=store.create_project("fictional".into(),None).unwrap();let w=store.create_workstream(&project.id,"fictional".into()).unwrap();
 let input=RoleBindingInput{provider:"CLAUDE_CODE".into(),external_id:sid.into(),label:"original Claude".into(),cwd:Some(temp.path().to_string_lossy().into())};
 ingest(&core,&pair.token,&event(temp.path(),"10000000-0000-4000-8000-000000000002","SESSION_START",1)).unwrap();
 crate::role_bridge::bind(&core,&w.id,w.binding_revision,input.clone(),RoleBindingInput{external_id:"10000000-0000-4000-8000-000000000002".into(),..input}).unwrap();
 let turn=uuid::Uuid::new_v4().to_string();let mut running=event(temp.path(),sid,"RUNNING",2);running.turn_id=Some(turn.clone());ingest(&core,&pair.token,&running).unwrap();
 let mut complete=event(temp.path(),sid,"COMPLETE",3);complete.turn_id=Some(turn.clone());complete.text=Some("observed original answer".into());complete.completed_at=Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64);ingest(&core,&pair.token,&complete).unwrap();
 let key=format!("claude_code:{sid}");let before=crate::claude_chat::state(&core,&key).unwrap();assert_eq!(before["inputReady"],false);let generation=before["watch"]["generation"].as_i64().unwrap();assert!(generation<0);
 let mut beat=event(temp.path(),sid,"HEARTBEAT",4);beat.turn_id=Some(turn.clone());ingest(&core,&pair.token,&beat).unwrap();store.offer_claude_manual(&pair.token,&beat).unwrap();assert_eq!(crate::claude_chat::state(&core,&key).unwrap()["inputReady"],true);
 let command=|generation|crate::watch_chat::ChatCommand::Send{queue_requested:false,thread_id:key.clone(),id:uuid::Uuid::new_v4().to_string(),generation,source_sequence:None,expected_turn_id:Some(turn.clone()),mode:"SEND".into(),text:"owner supplied actual reply".into(),options:Default::default()};
 assert_eq!(crate::claude_chat::command(&core,command(generation-1)).unwrap_err(),"REPLY_TARGET_CHANGED_REFRESH");
 let r=crate::claude_chat::command(&core,command(generation)).unwrap();// A direct send to an idle conversation stays SEND; only an explicit queue is QUEUE.
 assert_eq!(r["status"],"QUEUED");assert_eq!(r["mode"],"SEND");
 let mut retry=command(generation);if let crate::watch_chat::ChatCommand::Send{id,..}=&mut retry{*id=r["id"].as_str().unwrap().to_string();}
 assert_eq!(crate::claude_chat::command(&core,retry).unwrap(),r);
 let offered=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_eq!(offered.session_id,sid);
 assert!(!router_core::claude_code::WRITES_ENABLED);assert_eq!(router_core::claude_code::require_write_capability().unwrap_err(),"CLAUDE_WRITES_DISABLED_BY_OWNER");
 assert!(crate::claude_chat::command(&core,crate::watch_chat::ChatCommand::Stop{thread_id:key,turn_id:turn}).is_err());
}
#[test] fn claude_fixture_bridge_read_review_and_send_gate_without_any_provider() {
 let temp=tempfile::tempdir().unwrap();
 let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::new(Mutex::new(Session::default())),store:store.clone()};
 let pair=store.create_claude_connection().unwrap();
 let a="10000000-0000-4000-8000-000000000001";let b="10000000-0000-4000-8000-000000000002";
 for session in [a,b] {ingest(&core,&pair.token,&event(temp.path(),session,"SESSION_START",1)).unwrap();}
 let project=store.create_project("fictional Claude test".into(),None).unwrap();let w=store.create_workstream(&project.id,"fictional bridge".into()).unwrap();
 let side=|session:&str|RoleBindingInput{provider:"CLAUDE_CODE".into(),external_id:session.into(),label:"fictional".into(),cwd:None};
 let bindings=crate::role_bridge::bind(&core,&w.id,w.binding_revision,side(a),side(b)).unwrap();
 // Resident callback must not depend on the currently selected UI project.
 let other=store.create_project("other selected project".into(),None).unwrap();store.select_workspace(&other.id,None).unwrap();
 assert!(store.snapshot().unwrap().workstreams.iter().all(|row|row.id!=w.id));
 let mut complete=event(temp.path(),a,"COMPLETE",3);complete.turn_id=Some(uuid::Uuid::new_v4().to_string());complete.text=Some("仅模拟验收\n\n```text\n完整指令\n```".into());complete.completed_at=Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64);
 let mut start=event(temp.path(),a,"RUNNING",2);start.turn_id=complete.turn_id.clone();ingest(&core,&pair.token,&start).unwrap();
 assert!(ingest(&core,&pair.token,&complete).unwrap());assert!(!ingest(&core,&pair.token,&complete).unwrap());
 assert_eq!(store.reply_observations_for_workstream(&w.id).unwrap().len(),1); // before any explicit read/materialize
 assert_eq!(store.snapshot().unwrap().selected_project_id.as_deref(),Some(other.id.as_str()));
 let state=crate::role_bridge::read(&core,&w.id,"DECISION").unwrap();assert_eq!(state.replies.len(),1);assert_eq!(state.replies[0].text,complete.text.clone().unwrap());
 let activity=crate::role_bridge::directory_activity(&core,&[w.id.clone()]).unwrap();assert_eq!(activity[0].sides[0].state,"COMPLETE");assert!(activity[0].sides[0].result_observation_id.is_some());
 let h=crate::role_bridge::prepare(&core,&w.id,"DECISION",&state.replies[0].id,"完整指令",&[]).unwrap();
 assert_eq!(h.direction,"CLAUDE_CODE_TO_CLAUDE_CODE");
 let approved=crate::role_bridge::approve(&core,&h.id,&h.payload_hash).unwrap();assert_eq!(approved.status,"APPROVED");
 assert_eq!(crate::role_bridge::send(&core,&h.id).err().unwrap(),"CLAUDE_WRITES_OWNER_ONLY");
 assert_eq!(store.role_handoff(&h.id).unwrap().status,"APPROVED");
 assert_eq!(store.claim_role_handoff(&h.id).unwrap_err(),"CLAUDE_WRITES_DISABLED_BY_OWNER");
 assert_eq!(store.role_handoff(&h.id).unwrap().status,"APPROVED");
 assert!(core.session.lock().unwrap().adapter.is_none());
 let mut running=event(temp.path(),a,"RUNNING",4);running.turn_id=Some(uuid::Uuid::new_v4().to_string());ingest(&core,&pair.token,&running).unwrap();
 let activity=crate::role_bridge::directory_activity(&core,&[w.id.clone()]).unwrap();assert_eq!(activity[0].sides[0].state,"RUNNING");
 assert!(!ingest(&core,&pair.token,&complete).unwrap()); // old duplicate after a newer active turn
 assert_eq!(store.claude_session(a).unwrap().state,"RUNNING");
 assert_eq!(crate::role_bridge::read(&core,&w.id,"DECISION").unwrap().replies.len(),1); // retained prior history, no new complete reply
 store.trash_workstream(&w.id).unwrap();
 let mut later=complete.clone();later.event_id=uuid::Uuid::new_v4().to_string();later.sequence=5;later.turn_id=running.turn_id.clone();
 ingest(&core,&pair.token,&later).unwrap();assert_eq!(store.reply_observations_for_workstream(&w.id).unwrap().len(),1);
 assert!(bindings.explicit_roles);
}

#[test] fn every_unarchived_desktop_conversation_is_selectable_before_it_reports() {let _serial=crate::test_overrides();
 let temp=tempfile::tempdir().unwrap();
 let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::new(Mutex::new(Session::default())),store:store.clone()};
 let pair=store.create_claude_connection().unwrap();
 let live="10000000-0000-4000-8000-000000000001";let quiet="10000000-0000-4000-8000-000000000003";let archived="10000000-0000-4000-8000-000000000004";
 ingest(&core,&pair.token,&event(temp.path(),live,"SESSION_START",1)).unwrap();
 let cwd=serde_json::to_string(&temp.path().to_string_lossy()).unwrap();
 let app=temp.path().join("app");
 for (account,id,title,archived) in [("one",quiet,"没上报的对话",false),("two",archived,"已归档",true)] {
  let d=app.join(format!("claude-code-sessions/{account}/org"));std::fs::create_dir_all(&d).unwrap();
  std::fs::write(d.join(format!("local_{id}.json")),format!("{{\"sessionId\":\"local_{id}\",\"cliSessionId\":\"{id}\",\"cwd\":{cwd},\"lastActivityAt\":5,\"isArchived\":{archived},\"title\":\"{title}\"}}")).unwrap();
 }
 *crate::claude_code_desktop::TEST_ROOTS.lock().unwrap()=vec![app.clone()];
 let catalog=catalog(&core).unwrap();
 let ids:Vec<_>=catalog.sessions.iter().map(|s|(s.session_id.as_str(),s.state.as_str())).collect();
 assert!(ids.contains(&(live,"SESSION_START")));assert!(ids.contains(&(quiet,"DESKTOP")));assert!(!ids.iter().any(|(id,_)|*id==archived));
 // Bind and watch the quiet conversation by its exact native identity.
 let project=store.create_project("fictional".into(),None).unwrap();let w=store.create_workstream(&project.id,"fictional".into()).unwrap();
 let side=|id:&str|RoleBindingInput{provider:"CLAUDE_CODE".into(),external_id:id.into(),label:"x".into(),cwd:None};
 let bound=crate::role_bridge::bind(&core,&w.id,w.binding_revision,side(live),side(quiet)).unwrap();
 assert_eq!(bound.execution.unwrap().cwd.as_deref(),Some(temp.path().to_string_lossy().as_ref()));
 assert_eq!(crate::role_bridge::read(&core,&w.id,"EXECUTION").unwrap().replies.len(),0);
 assert!(crate::role_bridge::bind(&core,&w.id,w.binding_revision+1,side(live),side(archived)).is_err());
 let key=format!("claude_code:{quiet}");crate::claude_chat::enable(&core,&key).unwrap();
 let state=crate::claude_chat::state(&core,&key).unwrap();assert_eq!(state["inputReady"],false);assert!(state["watch"]["label"].is_string());
 *crate::claude_code_desktop::TEST_ROOTS.lock().unwrap()=vec![];
}
#[test] fn owner_relay_into_claude_rides_the_plugin_heartbeat_at_most_once() {
 let temp=tempfile::tempdir().unwrap();let db=temp.path().join("router.db");
 let store=Arc::new(crate::RouterStore::open_at(&db).unwrap());
 let core=RouterCore{session:Arc::new(Mutex::new(Session::default())),store:store.clone()};
 let pair=store.create_claude_connection().unwrap();
 let a="10000000-0000-4000-8000-000000000001";let b="10000000-0000-4000-8000-000000000002";
 for session in [a,b] {ingest(&core,&pair.token,&event(temp.path(),session,"SESSION_START",1)).unwrap();}
 let project=store.create_project("fictional".into(),None).unwrap();let w=store.create_workstream(&project.id,"fictional".into()).unwrap();
 let side=|session:&str|RoleBindingInput{provider:"CLAUDE_CODE".into(),external_id:session.into(),label:"fictional".into(),cwd:None};
 crate::role_bridge::bind(&core,&w.id,w.binding_revision,side(a),side(b)).unwrap();
 let at=||std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
 let finish=|session:&str,seq:i64,text:&str|{let turn=uuid::Uuid::new_v4().to_string();let mut r=event(temp.path(),session,"RUNNING",seq);r.turn_id=Some(turn.clone());ingest(&core,&pair.token,&r).unwrap();let mut c=event(temp.path(),session,"COMPLETE",seq+1);c.turn_id=Some(turn);c.text=Some(text.into());c.completed_at=Some(at());ingest(&core,&pair.token,&c).unwrap();};
 finish(a,2,"指令一");
 let relay=|text:&str|{let state=crate::role_bridge::read(&core,&w.id,"DECISION").unwrap();let reply=state.replies.last().unwrap().id.clone();let h=crate::role_bridge::prepare(&core,&w.id,"DECISION",&reply,text,&[]).unwrap();crate::role_bridge::approve(&core,&h.id,&h.payload_hash).unwrap();h};
 let h=relay("指令一");
 // MCP stays closed; an unavailable/busy target never silently queues an owner relay.
 assert_eq!(crate::role_bridge::send(&core,&h.id).err().unwrap(),"CLAUDE_WRITES_OWNER_ONLY");
 assert!(crate::role_bridge::send_owner(&core,&h.id).err().unwrap().contains("CLAUDE_BUSY_NO_IMPLICIT_QUEUE"));assert_eq!(store.role_handoff(&h.id).unwrap().status,"APPROVED");
 let beat=|seq:i64|event(temp.path(),b,"HEARTBEAT",seq);
 ingest(&core,&pair.token,&beat(2)).unwrap();
 // Destination is not idle yet (SESSION_START): nothing is offered.
 assert!(store.offer_claude_manual(&pair.token,&beat(3)).unwrap().is_none());
 finish(b,3,"执行端空闲");
 crate::role_bridge::send_owner(&core,&h.id).unwrap();assert_eq!(store.role_handoff(&h.id).unwrap().status,"SENDING");
 let cmd=store.offer_claude_manual(&pair.token,&beat(5)).unwrap().unwrap();
 assert_eq!((cmd.request_id.as_str(),cmd.session_id.as_str(),cmd.text.as_str()),(h.id.as_str(),b,"指令一"));
 assert!(store.offer_claude_manual(&pair.token,&beat(6)).unwrap().is_none()); // never offered twice
 assert_eq!(uuid::Uuid::parse_str(&cmd.request_id).unwrap().get_version_num(),4); // plugin fence requires a native UUID
 let receipt=|id:&str,status:&str,sha:&str|router_core::store::claude_manual::ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:id.into(),session_id:b.into(),instance_id:format!("20000000-0000-4000-8000-{}",&b[24..]),cwd:temp.path().to_string_lossy().into(),status:status.into(),message_id:(status=="SENT").then(||uuid::Uuid::new_v4().to_string()),text_sha256:sha.into()};
 assert!(store.accept_claude_manual_receipt(&pair.token,&receipt(&h.id,"SENT",&"0".repeat(64))).is_err());
 let sent=receipt(&h.id,"SENT",&cmd.text_sha256);store.accept_claude_manual_receipt(&pair.token,&sent).unwrap();store.accept_claude_manual_receipt(&pair.token,&sent).unwrap();
 assert_eq!(store.role_handoff(&h.id).unwrap().status,"SENT");
 assert!(store.accept_claude_manual_receipt(&pair.token,&receipt(&h.id,"NOT_SENT",&cmd.text_sha256)).is_err());
 // A plugin NOT_SENT is a proven pre-write failure.
 finish(a,4,"指令二");let h2=relay("指令二");crate::role_bridge::send_owner(&core,&h2.id).unwrap();
 let cmd2=store.offer_claude_manual(&pair.token,&beat(7)).unwrap().unwrap();
 store.accept_claude_manual_receipt(&pair.token,&receipt(&h2.id,"NOT_SENT",&cmd2.text_sha256)).unwrap();
 assert_eq!(store.role_handoff(&h2.id).unwrap().status,"FAILED");
 // An offer without any receipt becomes UNKNOWN after 30s and is never re-offered.
 finish(a,6,"指令三");let h3=relay("指令三");crate::role_bridge::send_owner(&core,&h3.id).unwrap();
 store.offer_claude_manual(&pair.token,&beat(8)).unwrap().unwrap();
 rusqlite::Connection::open(&db).unwrap().execute("UPDATE claude_bridge_commands SET offered_at=offered_at-31000 WHERE handoff_id=?1",[&h3.id]).unwrap();
 assert_eq!(store.expire_claude_manual_offers().unwrap(),1);let unknown=store.role_handoff(&h3.id).unwrap();assert_eq!((unknown.status.as_str(),unknown.error_code.as_deref()),("SENDING",Some("CLAUDE_RECEIPT_NOT_OBSERVED")));assert_eq!(store.expire_claude_manual_offers().unwrap(),0);
 assert!(store.offer_claude_manual(&pair.token,&beat(9)).unwrap().is_none());
 assert!(core.session.lock().unwrap().adapter.is_none());
}

#[test]
fn native_setup_uses_live_listener_not_deployment_parser_or_working_directory(){
 let temp=tempfile::tempdir().unwrap();
 let core=RouterCore{session:Arc::default(),store:Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap())};
 let host=crate::HostRuntime::default();
 assert!(setup(&core,&host,temp.path()).is_err());assert!(core.store.claude_connections().unwrap().is_empty());
 let plugin=temp.path().join("starling-plugin/.claude-plugin");std::fs::create_dir_all(&plugin).unwrap();std::fs::write(plugin.join("plugin.json"),"{}").unwrap();
 assert_eq!(setup(&core,&host,temp.path()).unwrap_err(),"CLAUDE_OBSERVATION_HOST_UNAVAILABLE");assert!(core.store.claude_connections().unwrap().is_empty());
 // No index.html is required by observation setup, and configured port0 is not
 // the returned address: the actual kernel-assigned live listener is authoritative.
 *host.test_web_auth.lock().unwrap()=Some(Arc::new(crate::web_auth::WebAuth::open(None).unwrap()));
 let config=crate::mobile_http::MobileHttpConfig{port:0,allowed_host:"127.0.0.1:0".into(),allowed_origin:"http://127.0.0.1:0".into(),access_issuer:String::new(),access_audience:String::new(),access_jwks_url:String::new(),static_dir:temp.path().into()};
 host.ensure_mobile(core.clone(),config);
 let before=host.mobile_address().unwrap();let result=setup(&core,&host,temp.path()).unwrap();
 assert_eq!(result["hostUrl"],format!("http://{before}"));assert_eq!(result["writesEnabled"],false);assert_eq!(core.store.claude_connections().unwrap().len(),1);assert!(core.session.lock().unwrap().adapter.is_none());
 let event=event(temp.path(),"10000000-0000-4000-8000-000000000001","SESSION_START",1);
 let response=reqwest::blocking::Client::new().post(format!("http://{before}/v1/claude-code/events")).bearer_auth(result["token"].as_str().unwrap()).json(&event).send().unwrap();assert!(response.status().is_success());
 assert_eq!(host.mobile_address(),Some(before));host.shutdown(&core);
}

struct FakePluginAdmin {
 path:std::path::PathBuf,
 configured:Mutex<HashMap<String,(String,String)>>,
 calls:Mutex<Vec<Vec<String>>>,
 fail_inline:bool,
 enabled:Mutex<bool>,
 update_version:Option<String>,
 earlier:Mutex<bool>,
 installed:Mutex<bool>,
 marketplace_added:Mutex<bool>,
 fail_first_install:Mutex<bool>,
 project_only:bool,
}
fn connect_admin(core:&RouterCore,host:&crate::HostRuntime,resources:&std::path::Path,admin:&dyn crate::claude_code_desktop::PluginAdmin,cache_root:&std::path::Path)->Result<ConnectionResult,String>{
 connect_admin_as(core,host,resources,admin,cache_root,ClaudeIssuer::DesktopConnect)
}

#[test]
fn owner_cli_renews_legacy_authorization_after_plugin_update_without_exposing_secrets(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,mut admin)=connection_fixture(&temp);
 let manifest=temp.path().join("starling-plugin/.claude-plugin/plugin.json");
 let mut pkg:serde_json::Value=serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
 pkg["version"]=serde_json::json!("0.1.30");std::fs::write(&manifest,pkg.to_string()).unwrap();
 admin.update_version=Some("0.1.30".into());
 let old=core.store.create_claude_connection().unwrap();
 let origin=format!("http://{}",host.mobile_address().unwrap());
 for name in ["starling-agents@starling","starling-agents@inline"]{
  admin.configured.lock().unwrap().insert(name.into(),(origin.clone(),old.token.clone()));
 }
 let db=rusqlite::Connection::open(temp.path().join("router.db")).unwrap();
 db.execute("DELETE FROM claude_authorization",[]).unwrap();
 db.execute("UPDATE claude_connections SET expires_at=1",[]).unwrap();
 let run=||connect_admin_as(&core,&host,temp.path(),&admin,&cache,ClaudeIssuer::OwnerCli).unwrap();
 let result=run();
 assert_eq!(result.authorization,"RENEWED");assert_eq!(result.phase,"WAITING_SESSION");
 let view=crate::local_control::connection_view(&core,result).unwrap();
 assert_eq!(view["policy"]["initialDays"],365);assert_eq!(view["policy"]["issuedVia"],"LOCAL_OWNER_CLI");
 assert_eq!(view["policy"]["latestExpiresAt"].as_i64().unwrap()-view["policy"]["issuedAt"].as_i64().unwrap(),365_i64*86400000);
 let cfg=admin.configured.lock().unwrap().clone();
 let current=&cfg["starling-agents@inline"];
 assert_eq!(current,&cfg["starling-agents@starling"]);assert_eq!(current.0,origin);assert_ne!(current.1,old.token);
 for private in [&current.1,&old.token,&origin]{assert!(!view.to_string().contains(private));}
 assert_eq!(run().authorization,"PRESERVED");
 assert_eq!(core.store.claude_connections().unwrap().len(),2);
 host.shutdown(&core);
}
impl crate::claude_code_desktop::PluginAdmin for FakePluginAdmin {
 fn run(&self,args:&[String],input:Option<&[u8]>)->Result<serde_json::Value,String>{
  assert!(!args.iter().any(|a|matches!(a.as_str(),"-p"|"--resume"|"--continue"|"--force"|"--fork-session")));
  self.calls.lock().unwrap().push(args.to_vec());
  if args==["plugin","list","--json"] {
   let mut rows=Vec::new();
   if *self.installed.lock().unwrap(){rows.push(serde_json::json!({"id":"starling-agents@starling","scope":"user","enabled":*self.enabled.lock().unwrap(),"installPath":self.path}));}
   if *self.earlier.lock().unwrap(){rows.push(serde_json::json!({"id":"agbrio-bridge@agbrio-observation","scope":"user","enabled":true,"installPath":self.path}));}
   if self.project_only{rows.push(serde_json::json!({"id":"starling-agents@starling","scope":"project","enabled":true,"installPath":self.path}));}
   return Ok(serde_json::json!(rows));
  }
  if args==["plugin","uninstall","agbrio-bridge@agbrio-observation","--scope","user","--json"] {
   // The renamed plugin must already be installed, enabled and fully configured.
   assert!(*self.installed.lock().unwrap()&&*self.enabled.lock().unwrap());assert_eq!(self.configured.lock().unwrap().values().filter(|(host,token)|!host.is_empty()&&!token.is_empty()).count(),2);
   *self.earlier.lock().unwrap()=false;return Ok(serde_json::json!({"outcome":"ok"}));
  }
  if args==["plugin","marketplace","remove","agbrio-observation","--json"] {assert!(!*self.earlier.lock().unwrap());return Ok(serde_json::json!({"outcome":"ok"}));}
  if args.get(1).is_some_and(|a|a=="marketplace") {assert_eq!(args[2],"add");assert_eq!(args[4],"--json");*self.marketplace_added.lock().unwrap()=true;return Ok(serde_json::json!({"outcome":"ok"}));}
  if args.get(1).is_some_and(|a|a=="install") {
   assert_eq!(args,["plugin","install","starling-agents@starling","--scope","user","--json"]);assert!(*self.marketplace_added.lock().unwrap());
   if std::mem::take(&mut *self.fail_first_install.lock().unwrap()){return Err("CLAUDE_PLUGIN_ADMIN_REFUSED".into());}
   *self.installed.lock().unwrap()=true;return Ok(serde_json::json!({"outcome":"ok"}));
  }
  if args.get(1).is_some_and(|a|a=="update") {
   assert_eq!(args,["plugin","update","starling-agents@starling","--scope","user","--json"]);
   if let Some(version)=&self.update_version {let p=self.path.join(".claude-plugin/plugin.json");let mut v:serde_json::Value=serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();v["version"]=serde_json::json!(version);std::fs::write(p,v.to_string()).unwrap();}
   return Ok(serde_json::json!({"updated":self.update_version.is_some()}));
  }
  if args.get(1).is_some_and(|a|a=="enable") {*self.enabled.lock().unwrap()=true;return Ok(serde_json::json!({"enabled":true}));}
  // Claude 2.1.299+: --plugin-dir hides the installed identity; only the inline one takes it.
  let args=if args[0]=="--plugin-dir"{assert_eq!(args[4],"starling-agents@inline");&args[2..]}else{assert_eq!(args[2],"starling-agents@starling");args};
  assert_eq!(args[0],"plugin");assert_eq!(args[1],"configure");
  let identity=&args[2];
  if let Some(input)=input {
   if self.fail_inline&&identity=="starling-agents@inline" {return Err("CLAUDE_PLUGIN_ADMIN_REFUSED".into());}
   let value:serde_json::Value=serde_json::from_slice(input).unwrap();
   if let Some(token)=value["token"].as_str(){assert_eq!(token.len(),64);assert!(!args.iter().any(|a|a.contains(token)));}
   let old=self.configured.lock().unwrap().get(identity).cloned().unwrap_or_default();
   self.configured.lock().unwrap().insert(identity.clone(),(value["hostUrl"].as_str().unwrap_or(&old.0).into(),value["token"].as_str().unwrap_or(&old.1).into()));
   Ok(serde_json::json!({"saved":value.as_object().unwrap().keys().collect::<Vec<_>>(),"unconfigured":[]}))
  }else if let Some((host,token))=self.configured.lock().unwrap().get(identity) {
   let configured=[("hostUrl",!host.is_empty()),("token",!token.is_empty())].into_iter().filter_map(|(k,present)|present.then_some(k)).collect::<Vec<_>>();
   let unconfigured=[("hostUrl",host.is_empty()),("token",token.is_empty())].into_iter().filter_map(|(k,missing)|missing.then_some(k)).collect::<Vec<_>>();
   Ok(serde_json::json!({"pluginId":identity,"configured":configured,"unconfigured":unconfigured,"inputs":{"hostUrl":host,"token":""}}))
  }else{Ok(serde_json::json!({"pluginId":identity,"configured":[],"unconfigured":["hostUrl","token"],"inputs":{"hostUrl":"","token":""}}))}
 }
}
fn connection_fixture(temp:&tempfile::TempDir)->(RouterCore,crate::HostRuntime,std::path::PathBuf,FakePluginAdmin){
 let core=RouterCore{session:Arc::default(),store:Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap())};
 let host=crate::HostRuntime::default();*host.test_web_auth.lock().unwrap()=Some(Arc::new(crate::web_auth::WebAuth::open(None).unwrap()));
 host.ensure_mobile(core.clone(),crate::mobile_http::MobileHttpConfig{port:0,allowed_host:"127.0.0.1:0".into(),allowed_origin:"http://127.0.0.1:0".into(),access_issuer:String::new(),access_audience:String::new(),access_jwks_url:String::new(),static_dir:temp.path().into()});
 let package=temp.path().join("starling-plugin/.claude-plugin");let cache=temp.path().join("cache/starling/starling-agents/0.1.2/.claude-plugin");
 let manifest=serde_json::json!({"name":"starling-agents","version":"0.1.2","userConfig":{"token":{"sensitive":true}}}).to_string();
 for folder in [&package,&cache] {std::fs::create_dir_all(folder).unwrap();std::fs::write(folder.join("plugin.json"),&manifest).unwrap();}
 let admin=FakePluginAdmin{path:cache.parent().unwrap().into(),configured:Mutex::default(),calls:Mutex::default(),fail_inline:false,earlier:Mutex::new(false),enabled:Mutex::new(true),update_version:None,installed:Mutex::new(true),marketplace_added:Mutex::new(true),fail_first_install:Mutex::new(false),project_only:false};
 (core,host,temp.path().join("cache"),admin)
}
#[test]fn explicit_connection_updates_an_old_disabled_plugin_and_checks_the_installed_version(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,mut admin)=connection_fixture(&temp);
 let package=temp.path().join("starling-plugin/.claude-plugin/plugin.json");let mut manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(&package).unwrap()).unwrap();manifest["version"]=serde_json::json!("0.1.3");std::fs::write(package,manifest.to_string()).unwrap();
 admin.update_version=Some("0.1.3".into());*admin.enabled.lock().unwrap()=false;
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");
 let calls=admin.calls.lock().unwrap();assert_eq!(calls.iter().filter(|c|c.get(1).is_some_and(|v|v=="update")).count(),1);assert!(calls.iter().any(|c|c.get(1).is_some_and(|v|v=="enable")));drop(calls);host.shutdown(&core);
}
#[test]fn first_connection_installs_from_an_empty_plugin_list_before_configuring_both_identities(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,admin)=connection_fixture(&temp);*admin.installed.lock().unwrap()=false;*admin.marketplace_added.lock().unwrap()=false;
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");
 let calls=admin.calls.lock().unwrap();assert_eq!(calls[0].as_slice(),["plugin","list","--json"]);assert_eq!(calls[1][1],"marketplace");assert_eq!(calls[2][1],"install");assert_eq!(calls[3].as_slice(),["plugin","list","--json"]);drop(calls);
 assert_eq!(admin.configured.lock().unwrap().len(),2);assert_eq!(core.store.claude_connections().unwrap().len(),1);host.shutdown(&core);
}
#[test]fn the_renamed_plugin_is_ready_before_the_earlier_one_is_removed_and_open_conversations_stay_connected(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,mut admin)=connection_fixture(&temp);*admin.installed.lock().unwrap()=false;*admin.marketplace_added.lock().unwrap()=false;*admin.earlier.lock().unwrap()=true;
 let open=core.store.create_claude_connection().unwrap();
 admin.fail_inline=true;assert!(connect_admin(&core,&host,temp.path(),&admin,&cache).is_err());assert!(*admin.earlier.lock().unwrap(),"an unfinished switch keeps the working plugin");
 admin.fail_inline=false;assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");
 assert!(!*admin.earlier.lock().unwrap());assert!(core.store.claude_connections().unwrap().iter().any(|c|c.connection_id==open.connection_id&&!c.revoked));
 // A conversation registered by the earlier plugin moves to the renamed one by itself: refused
 // while the earlier publisher still reports, accepted on the plugin's retry once it is quiet.
 let sid=uuid::Uuid::new_v4().to_string();ingest(&core,&open.token,&event(temp.path(),&sid,"SESSION_START",1)).unwrap();
 let renamed=admin.configured.lock().unwrap()["starling-agents@starling"].1.clone();assert_ne!(renamed,open.token);
 let mut start=event(temp.path(),&sid,"SESSION_START",1);start.instance_id=uuid::Uuid::new_v4().to_string();
 let db=rusqlite::Connection::open(temp.path().join("router.db")).unwrap();db.execute("UPDATE claude_authorization SET issued_at=issued_at-1000 WHERE connection_id=?1",[&open.connection_id]).unwrap();
 assert_eq!(ingest(&core,&renamed,&start).unwrap_err(),"CLAUDE_SESSION_ALREADY_OWNED");
 db.execute("UPDATE claude_sessions SET lease_until=0 WHERE session_id=?1",[&sid]).unwrap();drop(db);
 ingest(&core,&renamed,&start).unwrap();let mut beat=start.clone();beat.event_id=uuid::Uuid::new_v4().to_string();beat.kind="HEARTBEAT".into();beat.sequence=2;ingest(&core,&renamed,&beat).unwrap();
 let last=admin.calls.lock().unwrap().last().unwrap().clone();assert_eq!(last,["plugin","marketplace","remove","agbrio-observation","--json"]);host.shutdown(&core);
}
#[test]fn a_conversation_that_has_not_reloaded_gets_the_wording_its_plugin_accepts(){
 let sid="90000000-0000-4000-8000-0000000000a1";let notice=||serde_json::json!({"notice":{"text":"Starling Codex task notice (metadata only)\nRead the exact source in Starling."}});
 assert_eq!(notice_for_plugin(sid,notice())["notice"]["text"],"Agbrio Codex task notice (metadata only)\nRead the exact source in Starling.");
 record_plugin_version(sid,"0.1.34");assert!(notice_for_plugin(sid,notice())["notice"]["text"].as_str().unwrap().starts_with("Agbrio "));
 record_plugin_version(sid,"0.2.0");assert!(notice_for_plugin(sid,notice())["notice"]["text"].as_str().unwrap().starts_with("Starling "));
 assert!(notice_for_plugin(sid,serde_json::json!({"notice":null}))["notice"].is_null());
}
#[test]fn first_connection_resumes_after_marketplace_added_but_install_refused_without_issuing_early_credentials(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,admin)=connection_fixture(&temp);*admin.installed.lock().unwrap()=false;*admin.marketplace_added.lock().unwrap()=false;*admin.fail_first_install.lock().unwrap()=true;
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).err().unwrap(),"CLAUDE_PLUGIN_ADMIN_REFUSED");assert!(core.store.claude_connections().unwrap().is_empty());
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");assert_eq!(core.store.claude_connections().unwrap().len(),1);host.shutdown(&core);
}
#[test]fn first_user_connection_installs_user_scope_even_if_only_a_project_install_exists(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,mut admin)=connection_fixture(&temp);*admin.installed.lock().unwrap()=false;admin.project_only=true;
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");assert!(admin.project_only);assert!(*admin.installed.lock().unwrap());host.shutdown(&core);
}
#[test]fn explicit_connection_refuses_to_claim_ready_if_official_update_keeps_the_old_version(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,admin)=connection_fixture(&temp);
 let package=temp.path().join("starling-plugin/.claude-plugin/plugin.json");let mut manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(&package).unwrap()).unwrap();manifest["version"]=serde_json::json!("0.1.3");std::fs::write(package,manifest.to_string()).unwrap();
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).err().unwrap(),"CLAUDE_PLUGIN_UPDATE_REQUIRED");assert!(core.store.claude_connections().unwrap().is_empty());host.shutdown(&core);
}
#[test]fn explicit_connection_repairs_missing_host_without_reading_or_rotating_existing_credentials(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,admin)=connection_fixture(&temp);let saved="c".repeat(64);
 for id in ["starling-agents@starling","starling-agents@inline"]{admin.configured.lock().unwrap().insert(id.into(),(String::new(),saved.clone()));}
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");assert!(core.store.claude_connections().unwrap().is_empty());
 for(host,token)in admin.configured.lock().unwrap().values(){assert!(host.starts_with("http://127.0.0.1:"));assert_eq!(token,&saved);}
 let calls=admin.calls.lock().unwrap().len();assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");assert_eq!(admin.calls.lock().unwrap().len(),calls+3);host.shutdown(&core);
}
#[test] fn native_connect_configures_both_identities_via_stdin_and_reuses_saved_config(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,admin)=connection_fixture(&temp);
 let first=connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap();assert_eq!(first.phase,"WAITING_SESSION");
 assert!(!first.writes_enabled);assert!(core.store.claude_catalog().unwrap().sessions.is_empty());
 assert_eq!(core.store.claude_connections().unwrap().len(),1);
 let saved=admin.configured.lock().unwrap();assert_eq!(saved["starling-agents@inline"],saved["starling-agents@starling"]);drop(saved);
 let second=connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap();assert_eq!(second.phase,"WAITING_SESSION");
 assert_eq!(core.store.claude_connections().unwrap().len(),1);assert!(core.session.lock().unwrap().adapter.is_none());host.shutdown(&core);
}
#[test] fn native_connect_reuses_real_registered_publisher_without_admin_or_credentials(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,admin)=connection_fixture(&temp);
 let sid=uuid::Uuid::new_v4().to_string();let pair=core.store.create_claude_connection().unwrap();ingest(&core,&pair.token,&event(temp.path(),&sid,"SESSION_START",1)).unwrap();record_plugin_version(&sid,"0.1.2");
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"CONNECTED");
 assert!(admin.calls.lock().unwrap().is_empty());assert_eq!(core.store.claude_connections().unwrap().len(),1);host.shutdown(&core);
}
#[test] fn partial_configuration_failure_revokes_only_its_new_connection(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,mut admin)=connection_fixture(&temp);admin.fail_inline=true;
 let prior=core.store.create_claude_connection().unwrap();
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).err().unwrap(),"CLAUDE_PLUGIN_ADMIN_REFUSED");
 let connections=core.store.claude_connections().unwrap();assert_eq!(connections.len(),2);
 assert!(!connections.iter().find(|c|c.connection_id==prior.connection_id).unwrap().revoked);
 assert!(connections.iter().find(|c|c.connection_id!=prior.connection_id).unwrap().revoked);host.shutdown(&core);
}
#[test] fn native_connect_never_overwrites_other_host_configuration(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,admin)=connection_fixture(&temp);
 admin.configured.lock().unwrap().insert("starling-agents@starling".into(),("http://127.0.0.1:12345".into(),"not exported".into()));
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).err().unwrap(),"CLAUDE_PLUGIN_DIFFERENT_HOST");assert!(core.store.claude_connections().unwrap().is_empty());host.shutdown(&core);
}
#[test]
fn owner_reply_before_first_plugin_registration_waits_and_delivers_once(){
 let temp=tempfile::tempdir().unwrap();
 let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::default(),store:store.clone()};
 let pair=store.create_claude_connection().unwrap();
 let sid="10000000-0000-4000-8000-000000000001";let key=format!("claude_code:{sid}");
 let cwd=temp.path().to_string_lossy().to_string();let turn="claude_turn:original";
 // The native transcript is visible before this desktop session loads its plugin.
 store.apply_claude_transcript(sid,&cwd,"RUNNING",Some(turn),None).unwrap();
 crate::claude_chat::enable(&core,&key).unwrap();
 let state=crate::claude_chat::state(&core,&key).unwrap();assert_eq!(state["inputReady"],false);
 let id=uuid::Uuid::new_v4().to_string();
 let send=||crate::watch_chat::ChatCommand::Send{queue_requested:true,thread_id:key.clone(),id:id.clone(),generation:state["watch"]["generation"].as_i64().unwrap(),source_sequence:None,expected_turn_id:Some(turn.into()),mode:"QUEUE".into(),text:"owner approved reply".into(),options:Default::default()};
 assert_eq!(crate::claude_chat::command(&core,send()).unwrap()["status"],"QUEUED");
 assert_eq!(crate::claude_chat::command(&core,send()).unwrap()["status"],"QUEUED");
 let start=event(temp.path(),sid,"SESSION_START",1);store.ingest_claude_event_owned(&pair.token,&start,true).unwrap();
 store.apply_claude_transcript(sid,&cwd,"RUNNING",Some(turn),None).unwrap(); // resident reread after START
 let beat=event(temp.path(),sid,"HEARTBEAT",2);store.ingest_claude_event_owned(&pair.token,&beat,true).unwrap();
 assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none()); // original turn still busy
 store.apply_claude_transcript(sid,&cwd,"COMPLETE",Some("claude_turn:next"),None).unwrap();
 let command=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_eq!(command.request_id,id);
 assert_eq!(command.instance_id,start.instance_id);assert_eq!(command.text,"owner approved reply");
 assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
 let receipt=router_core::store::claude_manual::ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:id.clone(),session_id:sid.into(),instance_id:start.instance_id,cwd,status:"SENT".into(),message_id:Some(uuid::Uuid::new_v4().to_string()),text_sha256:command.text_sha256};
 store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();
 assert_eq!(store.watch_reply(&id).unwrap().unwrap().status,"SENT");
 assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
}
#[test] fn opening_an_unwatched_session_projects_the_native_turn_without_rewriting_store(){let _serial=crate::test_overrides();
 let temp=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::default(),store:store.clone()};
 let sid="10000000-0000-4000-8000-0000000000c1";let cwd=temp.path().to_string_lossy().to_string();
 let pair=store.create_claude_connection().unwrap();ingest(&core,&pair.token,&event(temp.path(),sid,"SESSION_START",1)).unwrap();
 store.apply_claude_transcript(sid,&cwd,"COMPLETE",Some("claude_turn:old"),None).unwrap();
 let projects=temp.path().join("projects");let folder=projects.join("p");std::fs::create_dir_all(&folder).unwrap();
 struct Reset;impl Drop for Reset{fn drop(&mut self){*crate::claude_transcript::TEST_PROJECTS.lock().unwrap()=None;*crate::claude_code_desktop::TEST_ROOTS.lock().unwrap()=vec![];}}
 let _reset=Reset;*crate::claude_transcript::TEST_PROJECTS.lock().unwrap()=Some(projects);
 let rows=[serde_json::json!({"type":"user","sessionId":sid,"uuid":"u-new","promptId":"new","cwd":cwd,"isMeta":true,"turnOrigin":"peer","origin":{"kind":"peer"},"message":{"content":"new peer prompt"}}),serde_json::json!({"type":"assistant","sessionId":sid,"message":{"id":"native-new","stop_reason":"end_turn","content":[{"type":"text","text":"fresh native result"}]}})];
 std::fs::write(folder.join(format!("{sid}.jsonl")),rows.iter().map(|r|r.to_string()).collect::<Vec<_>>().join("\n")).unwrap();
 let s=observed_session(&core,sid,Some(&cwd)).unwrap();assert_eq!(s.turn_id.as_deref(),Some("claude_turn:new"));
 let snapshot=crate::claude_chat::snapshot(&s);assert_eq!(snapshot.item_id.as_deref(),Some("claude_msg:native-new"));assert_eq!(snapshot.text,"fresh native result");
 assert_eq!(store.claude_session(sid).unwrap().turn_id.as_deref(),Some("claude_turn:old"));assert!(store.codex_watches().unwrap().is_empty());
 let child="10000000-0000-4000-8000-0000000000c2";let desktop=temp.path().join("desktop");let partition=desktop.join("claude-code-sessions/a/b");std::fs::create_dir_all(&partition).unwrap();
 for (name,value) in [("local_root",serde_json::json!({"sessionId":"local_root","cliSessionId":sid,"cwd":cwd,"title":"manager","spawnedFrom":null})),("local_child",serde_json::json!({"sessionId":"local_child","cliSessionId":child,"cwd":cwd,"title":"child","spawnedFrom":{"sessionId":"local_root"}}))]{std::fs::write(partition.join(format!("{name}.json")),value.to_string()).unwrap();}
 std::fs::write(folder.join(format!("{child}.jsonl")),serde_json::json!({"type":"user","sessionId":child,"promptId":"child-running","uuid":"child-prompt","cwd":cwd,"message":{"content":"child task"}}).to_string()).unwrap();
 *crate::claude_code_desktop::TEST_ROOTS.lock().unwrap()=vec![desktop];
 let key=format!("claude_code:{sid}");crate::claude_chat::enable(&core,&key).unwrap();
 let list=crate::claude_chat::list(&core).unwrap();assert_eq!(list.len(),1);assert_eq!(list[0].task_tree.as_ref().unwrap().running,1);assert_eq!(list[0].watch.snapshot.state,"RESULT_READY");
 assert_eq!(store.claude_session(sid).unwrap().turn_id.as_deref(),Some("claude_turn:old"));
 let generation=list[0].watch.generation;
 let read=|id:&str,generation|crate::claude_chat::command(&core,crate::watch_chat::ChatCommand::ChildHistory{thread_id:key.clone(),generation,child_id:id.into(),cursor:None});
 assert_eq!(read(child,generation).unwrap()["messages"][0]["text"],"child task");
 assert!(read(sid,generation).is_err());assert!(read(child,generation+1).is_err());
 let opened=crate::claude_chat::command(&core,crate::watch_chat::ChatCommand::ChildOpen{thread_id:key.clone(),generation,child_id:child.into()}).unwrap();let child_key=format!("claude_code:{child}");let child_generation=opened["watch"]["generation"].as_i64().unwrap();assert_eq!(opened["watch"]["threadId"],child_key);assert!(child_generation<0);assert_eq!(store.codex_watches().unwrap().len(),1);
 ingest(&core,&pair.token,&event(temp.path(),child,"SESSION_START",1)).unwrap();
 let request=router_core::store::claude_owner_requests::NativeRequest{id:uuid::Uuid::new_v4().to_string(),session_id:child.into(),instance_id:event(temp.path(),child,"HEARTBEAT",2).instance_id,cwd:cwd.clone(),tool_use_id:"native-choice".into(),kind:"QUESTION".into(),payload:serde_json::json!({"questions":[{"question":"Which layout?","options":[{"label":"A"},{"label":"B"}]}]})};
 assert_eq!(crate::claude_owner_requests::capture(&core,&pair.token,&request).unwrap()["captured"],true);assert_eq!(crate::claude_chat::state(&core,&child_key).unwrap()["ownerRequests"][0]["id"],request.id);
 let answer=serde_json::json!({"action":"ANSWER","answers":{"Which layout?":"A"}});assert!(crate::claude_owner_requests::answer(&core,&key,generation,Some("other"),&request.id,1,&answer).is_err());crate::claude_owner_requests::answer(&core,&child_key,child_generation,None,&request.id,1,&answer).unwrap();assert_eq!(store.poll_claude_owner_request(&pair.token,child,&request.instance_id,&cwd,&request.id).unwrap()["status"],"ANSWER");assert!(store.watch_replies(&child_key).unwrap().is_empty());
 assert!(!store.child_results_enabled(&key).unwrap());
 crate::claude_chat::command(&core,crate::watch_chat::ChatCommand::ChildNotifications{thread_id:key.clone(),generation,enabled:true}).unwrap();
 assert!(store.child_results_enabled(&key).unwrap());
 store.pause_codex_watch(&key).unwrap();assert!(read(child,generation).is_err());assert!(!store.child_results_enabled(&key).unwrap());
 assert_eq!(store.codex_watches().unwrap().len(),1);
}
#[test] fn a_bridge_receives_a_claude_reply_from_the_transcript_even_without_plugin_turn_events(){let _serial=crate::test_overrides();
 let temp=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::new(Mutex::new(Session::default())),store:store.clone()};
 let pair=store.create_claude_connection().unwrap();
 let a="10000000-0000-4000-8000-0000000000a1";let b="10000000-0000-4000-8000-0000000000b1";
 for s in [a,b]{ingest(&core,&pair.token,&event(temp.path(),s,"SESSION_START",1)).unwrap();}
 let projects=temp.path().join("projects");let folder=projects.join("D--p");std::fs::create_dir_all(&folder).unwrap();
 *crate::claude_transcript::TEST_PROJECTS.lock().unwrap()=Some(projects.clone());
 let cwd=temp.path().to_string_lossy().to_string();
 let line=|v:serde_json::Value|v.to_string();
 let transcript=[line(serde_json::json!({"type":"user","sessionId":a,"promptId":"p1","cwd":cwd,"message":{"role":"user","content":"出一个方案"}})),
  line(serde_json::json!({"type":"assistant","sessionId":a,"cwd":cwd,"timestamp":"2026-10-21T08:31:33.000Z","message":{"id":"m1","stop_reason":"end_turn","content":[{"type":"text","text":"方案：先做 A 再做 B"}]}})),
  line(serde_json::json!({"type":"system","subtype":"stop_hook_summary","sessionId":a}))].join("\n");
 let path=folder.join(format!("{a}.jsonl"));std::fs::write(&path,transcript).unwrap();
 let project=store.create_project("p".into(),None).unwrap();let w=store.create_workstream(&project.id,"w".into()).unwrap();
 let side=|id:&str|RoleBindingInput{provider:"CLAUDE_CODE".into(),external_id:id.into(),label:"x".into(),cwd:None};
 crate::role_bridge::bind(&core,&w.id,w.binding_revision,side(a),side(b)).unwrap();
 // A plugin RUNNING event for a transcript-owned session changes liveness only.
 let mut running=event(temp.path(),a,"RUNNING",2);running.turn_id=Some(uuid::Uuid::new_v4().to_string());ingest(&core,&pair.token,&running).unwrap();
 assert_eq!(store.claude_session(a).unwrap().state,"SESSION_START");
 crate::claude_watch::observe(&core,&path,a,None).unwrap();
 let s=store.claude_session(a).unwrap();assert_eq!((s.state.as_str(),s.turn_id.as_deref()),("COMPLETE",Some("claude_turn:p1")));
 let replies=crate::role_bridge::read(&core,&w.id,"DECISION").unwrap().replies;
 assert_eq!(replies.iter().map(|r|r.text.as_str()).collect::<Vec<_>>(),vec!["方案：先做 A 再做 B"]);
 // Observing the same file again records nothing new.
 crate::claude_watch::observe(&core,&path,a,None).unwrap();assert_eq!(crate::role_bridge::read(&core,&w.id,"DECISION").unwrap().replies.len(),1);
 // Resident recovery must not depend on a transcript file changing.
 let mut watcher=crate::claude_watch::Watcher::default();assert_eq!(watcher.tick(&core).unwrap(),1);
 assert_eq!(watcher.tick(&core).unwrap(),0);
 ingest(&core,&pair.token,&event(temp.path(),a,"SESSION_END",3)).unwrap();
 let ended=store.claude_session(a).unwrap();assert_eq!(crate::claude_chat::snapshot(&ended).state,"UNKNOWN");
 assert_eq!(watcher.tick(&core).unwrap(),1);assert_eq!(store.claude_session(a).unwrap().state,"COMPLETE");
 let mut next=event(temp.path(),a,"SESSION_START",1);next.instance_id=uuid::Uuid::new_v4().to_string();ingest(&core,&pair.token,&next).unwrap();
 assert_eq!(watcher.tick(&core).unwrap(),1);assert_eq!(watcher.tick(&core).unwrap(),0);
 assert_eq!(crate::role_bridge::read(&core,&w.id,"DECISION").unwrap().replies.len(),1);
 let mut unknown=store.claude_session(a).unwrap();unknown.state="FUTURE_PLUGIN_STATE".into();assert_eq!(crate::claude_chat::snapshot(&unknown).state,"UNKNOWN");
 *crate::claude_transcript::TEST_PROJECTS.lock().unwrap()=None;
}

#[test]fn owner_phone_image_upload_uses_existing_claude_manual_receipt_once(){
 let temp=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());let core=RouterCore{store:store.clone(),session:Arc::default(),};let pair=store.create_claude_connection().unwrap();let sid="10000000-0000-4000-8000-000000000001";let key=format!("claude_code:{sid}");let start=event(temp.path(),sid,"SESSION_START",1);ingest(&core,&pair.token,&start).unwrap();let turn="claude_turn:photo";store.apply_claude_transcript(sid,&start.cwd,"COMPLETE",Some(turn),None).unwrap();crate::claude_chat::enable(&core,&key).unwrap();let beat=event(temp.path(),sid,"HEARTBEAT",2);ingest(&core,&pair.token,&beat).unwrap();store.offer_claude_manual(&pair.token,&beat).unwrap();
 use base64ct::{Base64,Encoding};let mut png=std::io::Cursor::new(Vec::new());image::DynamicImage::new_rgb8(2,2).write_to(&mut png,image::ImageFormat::Png).unwrap();let uploaded=crate::claude_chat::command(&core,crate::watch_chat::ChatCommand::Upload{thread_id:key.clone(),name:"phone.png".into(),data:Base64::encode_string(png.get_ref())}).unwrap();let generation=store.codex_chat_context(&key).unwrap().generation;let id=uuid::Uuid::new_v4().to_string();let send=||crate::watch_chat::ChatCommand::Send{queue_requested:false,thread_id:key.clone(),id:id.clone(),generation,source_sequence:None,expected_turn_id:Some(turn.into()),mode:"SEND".into(),text:"请检查这张图".into(),options:crate::watch_chat::ReplyOptions{attachments:vec![uploaded["id"].as_str().unwrap().into()],..Default::default()}};
 let r=crate::claude_chat::command(&core,send()).unwrap();assert_eq!(r["status"],"QUEUED");assert_eq!(crate::claude_chat::command(&core,send()).unwrap(),r);let native=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert!(native.text.contains("attachment.png"));assert!(native.text.starts_with("请检查这张图"));assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());let receipt=router_core::store::claude_manual::ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:id.clone(),session_id:sid.into(),instance_id:start.instance_id,cwd:start.cwd,status:"SENT".into(),message_id:Some(uuid::Uuid::new_v4().to_string()),text_sha256:native.text_sha256};store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();assert_eq!(store.watch_reply(&id).unwrap().unwrap().status,"SENT");assert_eq!(store.watch_replies(&key).unwrap().len(),1);
}

#[test]fn a_live_old_publisher_cannot_skip_the_explicit_required_package_update(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,mut admin)=connection_fixture(&temp);
 let package=temp.path().join("starling-plugin/.claude-plugin/plugin.json");let mut manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(&package).unwrap()).unwrap();manifest["version"]=serde_json::json!("0.1.3");std::fs::write(package,manifest.to_string()).unwrap();admin.update_version=Some("0.1.3".into());
 let sid=uuid::Uuid::new_v4().to_string();let pair=core.store.create_claude_connection().unwrap();ingest(&core,&pair.token,&event(temp.path(),&sid,"SESSION_START",1)).unwrap();record_plugin_version(&sid,"0.1.2");
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");assert!(admin.calls.lock().unwrap().iter().any(|args|args.get(1).map(String::as_str)==Some("update")));host.shutdown(&core);
}

#[test]
fn explicit_connection_renews_expired_same_host_and_preserves_existing_managed_subscription(){
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,admin)=connection_fixture(&temp);
 let old=core.store.create_claude_connection().unwrap();
 let origin=format!("http://{}",host.mobile_address().unwrap());
 for id in ["starling-agents@starling","starling-agents@inline"] {
  admin.configured.lock().unwrap().insert(id.into(),(origin.clone(),old.token.clone()));
 }
 let sid=uuid::Uuid::new_v4().to_string();let mut publisher=event(temp.path(),&sid,"SESSION_START",1);
 ingest(&core,&old.token,&publisher).unwrap();
 let source=uuid::Uuid::new_v4().to_string();
 core.store.enable_codex_watch(&source,"Executor",&publisher.cwd,&router_core::store::codex_watch::WatchSnapshot{
  state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()
 }).unwrap();
 let change=|value|core.store.change_management_zone(&serde_json::from_value(value).unwrap()).unwrap();
 let area=change(serde_json::json!({"action":"CREATE","requestId":uuid::Uuid::new_v4(),"name":"Fixture","managerId":format!("claude_code:{sid}")}));
 change(serde_json::json!({"action":"ADD","requestId":uuid::Uuid::new_v4(),"zoneId":area["zoneId"],"revision":1,"threadId":source,"generation":1}));
 let before=core.store.management_zones().unwrap()["zones"].clone();
 let original=before[0]["members"][0]["subscriptions"][0]["id"].clone();
 assert_eq!(core.store.claude_connection_policy().unwrap()["days"],365);
 assert!(core.store.set_claude_connection_days(9999).is_err());
 core.store.set_claude_connection_days(730).unwrap();
 assert_eq!(core.store.claude_connection_policy().unwrap()["latestExpiresAt"],old.expires_at);
 let db=rusqlite::Connection::open(temp.path().join("router.db")).unwrap();
 db.execute("UPDATE claude_connections SET expires_at=0 WHERE id=?1",[&old.connection_id]).unwrap();
 drop(db);
 let request=|instance:&str|serde_json::from_value(serde_json::json!({
  "sessionId":sid,"instanceId":instance,"cwd":publisher.cwd,"action":"REGISTER","threadId":source,"generation":1,"followTask":true
 })).unwrap();
 assert_eq!(crate::codex_notices::register(&core,&old.token,&request(&publisher.instance_id)).unwrap_err(),"CLAUDE_CONNECTION_UNAUTHORIZED");
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");
 let new_token=admin.configured.lock().unwrap()["starling-agents@inline"].1.clone();
 assert_ne!(new_token,old.token);
 assert_eq!(core.store.claude_connections().unwrap().len(),2);
 let remaining=core.store.claude_connections().unwrap()[0].expires_at-crate::local_safety::now();
 assert!((730*86_400_000-60_000..=730*86_400_000).contains(&remaining));
 let request_before_reload=request(&publisher.instance_id);
 assert!(crate::codex_notices::register(&core,&new_token,&request_before_reload).is_err());
 publisher.event_id=uuid::Uuid::new_v4().to_string();
 publisher.instance_id=uuid::Uuid::new_v4().to_string();
 ingest(&core,&new_token,&publisher).unwrap();
 let result=crate::codex_notices::register(&core,&new_token,&request(&publisher.instance_id)).unwrap();
 assert_eq!(result["subscription"]["id"],original);
 assert_eq!(result["alreadyRegistered"],true);
 let after=core.store.management_zones().unwrap()["zones"].clone();
 assert_eq!(after[0]["revision"],before[0]["revision"]);
 assert_eq!(after[0]["members"][0]["subscriptions"],before[0]["members"][0]["subscriptions"]);
 assert_eq!(connect_admin(&core,&host,temp.path(),&admin,&cache).unwrap().phase,"WAITING_SESSION");
 assert_eq!(core.store.claude_connections().unwrap().len(),2);
 host.shutdown(&core);
}

#[test]fn refresh_bridge_only_preserves_configuration_disabled_state_and_never_installs_or_reloads(){
 let temp=tempfile::tempdir().unwrap();let(_core,_host,cache,mut admin)=connection_fixture(&temp);
 let package=temp.path().join("starling-plugin/.claude-plugin/plugin.json");let mut manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(&package).unwrap()).unwrap();manifest["version"]=serde_json::json!("0.1.27");std::fs::write(package,manifest.to_string()).unwrap();admin.update_version=Some("0.1.27".into());*admin.enabled.lock().unwrap()=false;
 let result=refresh_plugin_at(temp.path(),&admin,&cache).unwrap();assert_eq!(result["pluginVersion"],"0.1.27");assert_eq!(result["configurationChanged"],false);assert!(!*admin.enabled.lock().unwrap());assert!(admin.configured.lock().unwrap().is_empty());assert!(admin.calls.lock().unwrap().iter().all(|args|matches!(args.get(1).map(String::as_str),Some("list"|"update"))));
 *admin.installed.lock().unwrap()=false;assert_eq!(refresh_plugin_at(temp.path(),&admin,&cache).unwrap_err(),"CLAUDE_PLUGIN_USER_INSTALL_REQUIRED");
}

#[test]
fn local_plugin_check_projects_only_the_validation_result_even_when_loader_refuses_cache(){
 struct CheckAdmin(std::path::PathBuf);
 impl crate::claude_code_desktop::PluginAdmin for CheckAdmin{
  fn run(&self,args:&[String],input:Option<&[u8]>)->Result<serde_json::Value,String>{
   assert!(input.is_none());assert_eq!(args[0],"plugin");
   if args==["plugin","list","--json"]{
    return Ok(serde_json::json!([{"id":"starling-agents@starling","scope":"user","enabled":true,"installPath":self.0}]));
   }
   assert_eq!(args[1],"validate");assert_eq!(args[3..],["--strict","--json"]);
   if std::path::Path::new(&args[2])==std::fs::canonicalize(&self.0).unwrap(){
    return Err("CLAUDE_PLUGIN_ADMIN_REFUSED:PRIVATE".into());
   }
   let hooks=["session.start","turn.start","turn.complete","session.end","command.run"].map(|name|serde_json::json!({"pattern":name}));
   Ok(serde_json::json!({"success":true,"strict":true,"extra":"PRIVATE","contents":[{"type":"hooks","modules":[{"module":"./register.mjs","hooks":hooks}]}]}))
  }
 }
 let temp=tempfile::tempdir().unwrap();let(core,host,cache,admin)=connection_fixture(&temp);
 let view=check_plugin_at(temp.path(),&CheckAdmin(admin.path),&cache).unwrap();
 assert_eq!(view["package"]["state"],"VALIDATED");
 assert_eq!(view["cache"]["state"],"VALIDATION_FAILED");
 assert_eq!(view["liveReadinessVerified"],false);assert!(!view.to_string().contains("PRIVATE"));
 let _pair=core.store.create_claude_connection().unwrap();
 assert_eq!(crate::app_control::diagnostics(&core,None).unwrap()["claude"]["publisherDiagnostic"],"NO_LIVE_PUBLISHER_CHECK_CLAUDE_PLUGIN");
 host.shutdown(&core);
}

#[test]
fn phone_manual_send_expires_timely_on_maintenance_and_reconciles_coalesced_transcript(){
 let temp=tempfile::tempdir().unwrap();
 let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::default(),store:store.clone()};
 let sid="10000000-0000-4000-8000-000000000042";
 let key=format!("claude_code:{sid}");
 let pair=store.create_claude_connection().unwrap();
 let start=event(temp.path(),sid,"SESSION_START",1);
 store.ingest_claude_event(&pair.token,&start).unwrap();
 store.offer_claude_manual(&pair.token,&start).unwrap();
 crate::claude_chat::enable(&core,&key).unwrap();
 let watch=store.codex_chat_context(&key).unwrap();
 let rid=uuid::Uuid::new_v4().to_string();
 let sent=crate::claude_chat::command(&core,crate::watch_chat::ChatCommand::Send{
  thread_id:key.clone(),id:rid.clone(),generation:watch.generation,source_sequence:None,
  expected_turn_id:None,mode:"QUEUE".into(),queue_requested:true,
  text:"同意新建".into(),options:Default::default(),
 }).unwrap();
 assert_eq!(sent["status"],"QUEUED");
 let mut beat=event(temp.path(),sid,"HEARTBEAT",2);
 beat.event_id=uuid::Uuid::new_v4().to_string();
 store.ingest_claude_event(&pair.token,&beat).unwrap();
 let offer=store.offer_claude_manual(&pair.token,&beat).unwrap().expect("manual offer");
 assert_eq!(offer.request_id,rid);
 assert_eq!(store.watch_reply(&rid).unwrap().unwrap().status,"SENDING");
 // Timely expiry via maintenance loop (not waiting 85m for a manual chat-view poll).
 let db=rusqlite::Connection::open(temp.path().join("router.db")).unwrap();
 db.execute("UPDATE claude_manual_commands SET offered_at=offered_at-180000 WHERE request_id=?1",[&rid]).unwrap();
 drop(db);
 assert_eq!(store.expire_claude_manual_offers().unwrap(),1);
 assert_eq!(store.watch_reply(&rid).unwrap().unwrap().status,"UNKNOWN");
 // Coalesced native user row in transcript still settles the exact manual segment.
 let projects=temp.path().join("projects");
 let folder=projects.join("fixture");
 std::fs::create_dir_all(&folder).unwrap();
 let path=folder.join(format!("{sid}.jsonl"));
 let combined=format!(
  "Starling Codex task notice (metadata only)\nnoticeId: n-other\n\n同意新建"
 );
 let native_uuid="50000000-0000-4000-8000-000000000042";
 std::fs::write(&path,format!("{}\n",serde_json::json!({
  "uuid":native_uuid,"sessionId":sid,"cwd":temp.path(),
  "timestamp":"2099-01-01T00:00:00.000Z","type":"user",
  "origin":{"kind":"plugin","name":"starling-agents"},
  "message":{"role":"user","content":combined}
 }))).unwrap();
 let found=crate::claude_transcript::find_plugin_prompt(&path,sid,"同意新建",0);
 assert_eq!(found.as_deref(),Some(native_uuid));
}

#[test]
#[ignore="explicit isolated benchmark for resident overhead measurement"]
fn resident_overhead_benchmark_isolated(){
 use std::time::Instant;
 let temp=tempfile::tempdir().unwrap();
 let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
 let core=RouterCore{session:Arc::default(),store:store.clone()};
 let root_sid="20000000-0000-4000-8000-000000000001";
 let root_key=format!("claude_code:{root_sid}");
 let pair=store.create_claude_connection().unwrap();
 let start=event(temp.path(),root_sid,"SESSION_START",1);
 store.ingest_claude_event(&pair.token,&start).unwrap();
 store.offer_claude_manual(&pair.token,&start).unwrap();
 crate::claude_chat::enable(&core,&root_key).unwrap();
 let create:router_core::store::management_zones::Change=serde_json::from_value(serde_json::json!({
  "requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"基准区","managerId":root_key
 })).unwrap();
 let zone=store.change_management_zone(&create).unwrap()["zoneId"].as_str().unwrap().to_string();
 let child_key="30000000-0000-4000-8000-000000000002";
 store.enable_codex_watch(child_key,"基准PM",&temp.path().to_string_lossy(),&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
 let create_child:router_core::store::management_zones::Change=serde_json::from_value(serde_json::json!({
  "requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"基准子区","managerId":child_key
 })).unwrap();
 let child_zone=store.change_management_zone(&create_child).unwrap()["zoneId"].as_str().unwrap().to_string();
 let report:router_core::store::management_zones::Change=serde_json::from_value(serde_json::json!({
  "requestId":uuid::Uuid::new_v4(),"action":"REPORTING","zoneId":child_zone,"revision":1,"reportTargetZoneId":zone,"reportMode":"IMPORTANT"
 })).unwrap();
 store.change_management_zone(&report).unwrap();
 // Benchmark 1: expire_claude_manual_offers() on 30s local_safety::maintain
 let iters_expire=1000u32;
 let t0=Instant::now();
 for _ in 0..iters_expire {
  let _=store.expire_claude_manual_offers().unwrap();
 }
 let expire_us=t0.elapsed().as_secs_f64()*1_000_000.0/(iters_expire as f64);
 // Benchmark 2: patrol tick added checks (notice_alerts + manager_lease_alerts + wake short-circuit) on 5s patrol tick
 let iters_patrol=200u32;
 let t1=Instant::now();
 for _ in 0..iters_patrol {
  let _=store.claude_manager_wake_candidates(crate::local_safety::now()).unwrap();
  let _=store.undelivered_manager_questions().unwrap();
  let _=store.undelivered_manager_events().unwrap();
  let _=store.management_zones().unwrap();
  let _=store.claude_session(root_sid).unwrap();
  let _=store.claude_manager_wake_settings().unwrap();
 }
 let patrol_checks_us=t1.elapsed().as_secs_f64()*1_000_000.0/(iters_patrol as f64);
 // Benchmark 3: stealth-update log scan across 3x1MB desktop logs (only runs when an offline candidate exists)
 let log_dir=temp.path().join("logs");
 std::fs::create_dir_all(&log_dir).unwrap();
 let filler="2026-12-18 03:20:00.000 [info] normal desktop heartbeat line padding for realistic log size\n".repeat(10_000);
 std::fs::write(log_dir.join("main2.log"),&filler).unwrap();
 std::fs::write(log_dir.join("main1.log"),&filler).unwrap();
 let mut main_log=filler.clone();
 main_log.push_str("2026-12-18 03:27:08.000 [info] [stealth-update] Triggering stealth update\n2026-12-18 03:27:08.500 [info] [LocalSessionManager] Stopping session local_bench\n");
 std::fs::write(log_dir.join("main.log"),&main_log).unwrap();
 let iters_log=50u32;
 let t2=Instant::now();
 for _ in 0..iters_log {
  let mut text=String::new();
  for name in ["main2.log","main1.log","main.log"] {
   let bytes=std::fs::read(log_dir.join(name)).unwrap();
   let slice=if bytes.len()>1_048_576 {&bytes[bytes.len()-1_048_576..]} else {&bytes};
   text.push_str(&String::from_utf8_lossy(slice));
   text.push('\n');
  }
  assert!(text.contains("Triggering stealth update"));
 }
 let log_scan_us=t2.elapsed().as_secs_f64()*1_000_000.0/(iters_log as f64);
 let out=serde_json::json!({
  "expireClaudeManualOffersAvgUs": expire_us,
  "expireClaudeManualOffersIntervalMs": 30_000,
  "expireClaudeManualOffersCpuPct": (expire_us / 30_000_000.0) * 100.0,
  "patrolChecksAvgUs": patrol_checks_us,
  "patrolChecksIntervalMs": 5_000,
  "patrolChecksCpuPct": (patrol_checks_us / 5_000_000.0) * 100.0,
  "wakeLogScan3x1MbAvgUs": log_scan_us,
  "wakeLogScanCondition": "ONLY_WHEN_OFFLINE_CANDIDATE_EXISTS_COOLDOWN_15S",
  "wakeLogScanActiveCpuPct": (log_scan_us / 15_000_000.0) * 100.0,
  "newResidentProcesses": 0,
  "newResidentThreads": 0
 });
 println!("RESIDENT_OVERHEAD_JSON={}",out);
}
