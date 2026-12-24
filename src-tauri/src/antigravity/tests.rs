use super::*;

// A fictional ACP process: never executes agy or submits an inference request.
#[test]fn auto_continue_uses_normal_acp_result_once_and_retains_native_receipt(){
 let(d,core,c,_)=fixture();let key=c.register(&core.store,&uuid::Uuid::new_v4().to_string(),&d.path().to_string_lossy(),json!({})).unwrap();let manager=uuid::Uuid::new_v4().to_string();
 core.store.enable_codex_watch(&manager,"fixture manager",&d.path().to_string_lossy(),&WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();let zone=core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"ACP auto fixture","managerId":manager})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":key,"generation":1})).unwrap()).unwrap();core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":zone,"revision":2,"threadId":key,"generation":1,"reportMode":"IMPORTANT","autoContinue":true})).unwrap()).unwrap();
 let first=uuid::Uuid::new_v4().to_string();send(&core,&key,&first,1,"SEND","deliver-auto-fixture".into(),Default::default(),false).unwrap();wait(&core,&first,"SENT");
 let until=Instant::now()+Duration::from_secs(8);let poll=||crate::member_auto_continue::poll_with(&core,|_,_|Ok(true));let id=loop{poll();let rows=core.store.member_auto_continue_history(&zone).unwrap();if let Some(row)=rows.iter().find(|r|r["sourceTurnId"]==format!("managed:acp-agent:{first}")&&core.store.watch_reply(r["id"].as_str().unwrap()).unwrap().is_some()){break row["id"].as_str().unwrap().to_owned()}assert!(Instant::now()<until);std::thread::sleep(Duration::from_millis(20));};wait(&core,&id,"SENT");for _ in 0..3{poll()}let r=core.store.watch_reply(&id).unwrap().unwrap();assert_eq!(r.text,router_core::store::member_auto_continue::INSTRUCTION);assert_eq!(r.mode,"SEND");assert_eq!(core.store.member_auto_continue_history(&zone).unwrap().iter().filter(|r|r["sourceTurnId"]==format!("managed:acp-agent:{first}")).count(),1);
 // An ordinary completion does not interrupt the manager, but it stays durable
 // and comes due after the five-minute window.
 assert!(core.store.watch_replies(&manager).unwrap().is_empty());assert!(core.store.due_notice_receiver_refreshes(now()+20_000).unwrap().is_empty());
 assert_eq!(core.store.due_notice_receiver_refreshes(now()+6*60_000).unwrap(),vec![("CODEX".to_owned(),manager)]);
}
fn fixture() -> (tempfile::TempDir, RouterCore, Arc<Client>, String) {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("agent.cjs");
    std::fs::write(&script, r#"
const send=v=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',...v})+'\n');
const update=(sessionId,role,text)=>send({method:'session/update',params:{sessionId,update:{sessionUpdate:role+'_message_chunk',content:{type:'text',text}}}});
let permission;
require('readline').createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line),p=r.params||{};
 if(r.method==='initialize')return send({id:r.id,result:{protocolVersion:1}});
 if(r.method==='session/load'){
  update(p.sessionId,'user','old ');update(p.sessionId,'user','question');
  update(p.sessionId,'agent','old ');update(p.sessionId,'agent','answer');
  return send({id:r.id,result:{}});
 }
 if(r.method==='session/prompt'){
  const text=p.prompt[0].text;
  if(text==='disconnect')return process.exit(0);
  if(text==='permission'){
   permission=r;
   return send({id:'native-permission',method:'session/request_permission',params:{sessionId:p.sessionId,options:[{optionId:'once',name:'Allow once',kind:'allow_once'},{optionId:'always',name:'Always',kind:'allow_always'},{optionId:'reject',name:'Reject once',kind:'reject_once'}]}});
  }
  update(p.sessionId,'user',text);
  return setTimeout(()=>{update(p.sessionId,'agent',text==='deliver-auto-fixture'?'【交付】 fictional ACP result':'reply:'+text);send({id:r.id,result:{stopReason:'end_turn'}})},text==='slow'?2000:250);
 }
 if(r.id==='native-permission'&&r.result){
  update(permission.params.sessionId,'agent','permission handled');
  send({id:permission.id,result:{stopReason:'end_turn'}});permission=null;
 }
});
"#).unwrap();
    let store = Arc::new(RouterStore::open_at(dir.path().join("router.sqlite")).unwrap());
    let core = RouterCore {
        store: store.clone(),
        session: Arc::new(Mutex::new(Default::default())),
    };
    let target: Arc<Mutex<Weak<Client>>> = Arc::new(Mutex::new(Weak::new()));
    let weak = target.clone();
    let db = Arc::downgrade(&store);
    let mut command = Command::new("node");
    command.arg(script);
    let rpc = rpc::Rpc::start(
        command,
        Arc::new(move |event| {
            if let (Some(c), Some(store)) = (weak.lock().unwrap().upgrade(), db.upgrade()) {
                c.event(&store, event);
            }
        }),
    )
    .unwrap();
    rpc.request("initialize", json!({"protocolVersion":1}))
        .unwrap();
    let c = Arc::new(Client {agent:ANTIGRAVITY,
        host_session:Arc::downgrade(&core.session),
        permission_mode: "ASK".into(),
        rpc,
        epoch: "fixture-epoch".into(),
        sessions: Mutex::new(HashMap::new()),
        permissions: Mutex::new(HashMap::new()),
        gate: Mutex::new(()),
        capabilities: json!({}),
    });
    *target.lock().unwrap() = Arc::downgrade(&c);
    *service(&core).unwrap().slot(ANTIGRAVITY).lock().unwrap() = Some(c.clone());
    let key = c
        .register(
            &store,
            "fixture-native",
            &dir.path().to_string_lossy(),
            json!({}),
        )
        .unwrap();
    (dir, core, c, key)
}
fn wait(core: &RouterCore, id: &str, expected: &str) {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        if core
            .store
            .watch_reply(id)
            .unwrap()
            .is_some_and(|r| r.status == expected)
        {
            return;
        }
        assert!(Instant::now() < until, "receipt did not reach {expected}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
#[test]
fn original_send_and_explicit_queue_are_once_only_and_chronological() {
    let (_dir, core, _c, key) = fixture();
    let generation = core.store.codex_chat_context(&key).unwrap().generation;
    let first = uuid::Uuid::new_v4().to_string();
    let second = uuid::Uuid::new_v4().to_string();
    let result = send(
        &core,
        &key,
        &first,
        generation,
        "SEND",
        "one".into(),
        Default::default(),
        false,
    )
    .unwrap();
    assert_eq!(result["status"], "SENDING");
    assert_eq!(
        send(
            &core,
            &key,
            &first,
            generation,
            "SEND",
            "one".into(),
            Default::default(),
            false
        )
        .unwrap()["status"],
        "SENDING"
    );
    assert!(send(
        &core,
        &key,
        &first,
        generation,
        "SEND",
        "changed".into(),
        Default::default(),
        false
    )
    .is_err());
    assert_eq!(
        send(
            &core,
            &key,
            &second,
            generation,
            "QUEUE",
            "two".into(),
            Default::default(),
            false
        )
        .unwrap()["status"],
        "QUEUED"
    );
    wait(&core, &first, "SENT");
    wait(&core, &second, "SENT");
    let h = core.store.managed_public_history(&key, None).unwrap();
    let texts: Vec<_> = h["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, vec!["one", "reply:one", "two", "reply:two"]);
}
#[test]
fn disconnect_is_unknown_and_never_dispatches_next_queue() {
    let (_dir, core, _c, key) = fixture();
    let generation = core.store.codex_chat_context(&key).unwrap().generation;
    let first = uuid::Uuid::new_v4().to_string();
    send(
        &core,
        &key,
        &first,
        generation,
        "SEND",
        "disconnect".into(),
        Default::default(),
        false,
    )
    .unwrap();
    wait(&core, &first, "UNKNOWN");
    // Reading the original attempt works even when the native process is gone.
    assert_eq!(
        send(
            &core,
            &key,
            &first,
            generation,
            "SEND",
            "disconnect".into(),
            Default::default(),
            false
        )
        .unwrap()["status"],
        "UNKNOWN"
    );
    assert!(core
        .store
        .prepare_managed_owner_reply(&WatchReply {
            id: uuid::Uuid::new_v4().to_string(),
            thread_id: key,
            cwd: _dir.path().to_string_lossy().into_owned(),
            generation,
            source_sequence: None,
            expected_turn_id: None,
            mode: "QUEUE".into(),
            text: "never send".into(),
            options: json!({}),
            payload_hash: String::new(),
            status: String::new(),
            turn_id: None,
            error_code: None,
            created_at: 0,
            updated_at: 0
        })
        .is_err());
}
#[test]
fn permission_uses_exact_native_request_and_rejects_persistent_grants() {
    let (_dir, core, c, key) = fixture();
    let generation = core.store.codex_chat_context(&key).unwrap().generation;
    let id = uuid::Uuid::new_v4().to_string();
    send(
        &core,
        &key,
        &id,
        generation,
        "SEND",
        "permission".into(),
        Default::default(),
        false,
    )
    .unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while c.permissions.lock().unwrap().is_empty() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10));
    }
    let view = state(&core, &key).unwrap();
    assert_eq!(view["requests"][0]["choices"].as_array().unwrap().len(), 2);
    let request = view["requests"][0]["requestId"].as_str().unwrap();
    let answer = |decision: &str| crate::host_application::MobileCodexResponseInput {
        revision: 1,
        decision: Some(decision.into()),
        answers: None,
    };
    assert!(validate_response(&core, &key, request, &answer("always")).is_err());
    assert!(validate_response(&core, &key, request, &answer("once")).is_ok());
    command(
        &core,
        ChatCommand::Respond {
            thread_id: key.clone(),
            request_id: request.into(),
            input: answer("once"),
        },
    )
    .unwrap();
    assert!(validate_response(&core, &key, request, &answer("once")).is_err());
    wait(&core, &id, "SENT");
}
#[test]
fn load_replay_is_grouped_and_replaces_previous_observations() {
    let (_dir, core, c, key) = fixture();
    for _ in 0..2 {
        c.sessions.lock().unwrap().remove("fixture-native");
        c.ensure(&core, &key).unwrap();
        let h = core.store.managed_public_history(&key, None).unwrap();
        let rows = h["messages"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["text"], "old question");
        assert_eq!(rows[1]["text"], "old answer");
    }
}

#[test]
fn reviewed_mcp_send_keeps_provenance_and_revocation_blocks_queued_native_offer() {
    let (_dir, core, _c, key) = fixture();
    let generation = core.store.codex_chat_context(&key).unwrap().generation;
    let grant = core
        .store
        .connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput {
            label: "Fixture manager".into(),
            expires_at: now() + 600000,
        })
        .unwrap();
    let call = |name: &str, args| crate::assistant_mcp::call(&core, &grant.id, name, args);
    let view = call("starling_read_chat", json!({"threadId":key})).unwrap();
    assert_eq!(view["state"]["provider"], "ANTIGRAVITY");
    let approved = |a: &Value| json!({"actionId":a["id"],"expectedHash":a["payloadHash"],"ruleId":null,"useOwnerAnswer":false,"assessment":"Owner-delegated fictional message"});
    let first=call("starling_prepare_action",json!({"requestId":"fixture-first","operation":"SEND_CHAT","input":{"threadId":key,"generation":generation,"mode":"AUTO","text":"slow"}})).unwrap();
    assert_eq!(
        call("starling_execute_action", approved(&first)).unwrap()["status"],
        "APPLIED"
    );
    assert_eq!(
        call("starling_execute_action", approved(&first)).unwrap()["status"],
        "APPLIED"
    );
    let next=call("starling_prepare_action",json!({"requestId":"fixture-next","operation":"SEND_CHAT","input":{"threadId":key,"generation":generation,"mode":"QUEUE","queueRequested":true,"text":"revoked-never-offered"}})).unwrap();
    assert_eq!(
        call("starling_execute_action", approved(&next)).unwrap()["result"]["status"],
        "QUEUED"
    );
    core.store.revoke_assistant_grant(&grant.id).unwrap();
    wait(&core, first["id"].as_str().unwrap(), "SENT");
    wait(&core, next["id"].as_str().unwrap(), "FAILED");
    let h = core.store.managed_public_history(&key, None).unwrap();
    assert_eq!(h["messages"].as_array().unwrap().len(), 2);
    assert_eq!(h["messages"][0]["text"], "slow");
}

#[test]fn owner_default_is_persisted_without_changing_the_running_native_process(){let(_d,core,c,_key)=fixture();assert_eq!(permissions(&core).unwrap()["defaultMode"],"ASK");core.store.set_antigravity_permission_mode("FULL_ACCESS").unwrap();let v=permissions(&core).unwrap();assert_eq!(v["defaultMode"],"FULL_ACCESS");assert_eq!(v["runningMode"],"ASK");assert_eq!(v["pendingNextLaunch"],true);assert!(!c.rpc.closed());assert!(core.store.set_antigravity_permission_mode("INVALID").is_err());}

#[test]fn full_access_uses_the_native_flag_and_regular_mode_never_silently_adds_it(){for(mode,want)in[("ASK",false),("FULL_ACCESS",true)]{let mut cmd=Command::new("fictional-native-agent");configure_permissions(&mut cmd,mode).unwrap();assert_eq!(cmd.get_args().any(|v|v=="--dangerously-skip-permissions"),want)}assert!(configure_permissions(&mut Command::new("fixture"),"unknown").is_err());}

#[test]
fn native_configuration_never_guesses_model_from_title_or_prompt() {
    assert!(runtime_configuration(&json!({"title":"gemini-fiction", "text":"high"})).is_none());
    let r=runtime_configuration(&json!({"models":{"currentModelId":"native-model","availableModels":[{"modelId":"native-model","name":"Native Model"}]},"configOptions":[{"id":"thought_level","currentValue":"high"}]})).unwrap();
    assert_eq!(r["model"], "native-model");
    assert_eq!(r["modelLabel"], "Native Model");
    assert_eq!(r["effort"], "high");
    assert_eq!(r["source"], "NATIVE");
}
#[test]
fn pending_observation_and_snapshot_identity_survive_silent_tools_without_replaying() {
    let (_dir,core,c,key)=fixture();
    let generation=core.store.codex_chat_context(&key).unwrap().generation;
    let id=uuid::Uuid::new_v4().to_string();
    send(&core,&key,&id,generation,"SEND","slow".into(),Default::default(),false).unwrap();
    // A stale observer timestamp is repaired by checking the live pending call.
    c.refresh_pending_observations(&core.store);
    let w=core.store.codex_chat_context(&key).unwrap();
    assert_eq!(w.snapshot.state,"RUNNING");
    assert_eq!(core.store.watch_reply(&id).unwrap().unwrap().status,"SENDING");
    std::thread::sleep(Duration::from_millis(2400));
    let h=core.store.managed_public_history(&key,None).unwrap();
    assert_eq!(h["messages"].as_array().unwrap().len(),2);
    assert_eq!(h["messages"][0]["clientId"],id);
    let w=core.store.codex_chat_context(&key).unwrap();
    assert_eq!(w.snapshot.state,"RESULT_READY");
    assert_eq!(json!(w.snapshot.turn_id),h["messages"][1]["turnId"]);
    assert_eq!(json!(w.snapshot.item_id),h["messages"][1]["id"]);
    c.refresh_pending_observations(&core.store);
    c.snapshot(&core.store,"fixture-native","RUNNING").unwrap();
    assert_eq!(core.store.codex_chat_context(&key).unwrap().snapshot.state,"RESULT_READY");
}

#[test]
fn a_new_pending_prompt_never_borrows_the_previous_answer_as_current_progress() {
    let (_dir,core,c,key)=fixture();
    core.store.managed_append_text(&key,&c.epoch,"previous-answer","assistant","previous complete answer").unwrap();
    let id=uuid::Uuid::new_v4().to_string();
    send(&core,&key,&id,1,"SEND","slow".into(),Default::default(),false).unwrap();
    c.refresh_pending_observations(&core.store);
    let w=core.store.codex_chat_context(&key).unwrap();
    assert_eq!(w.snapshot.turn_id.as_deref(),Some(format!("managed:acp-agent:{id}").as_str()));
    assert!(w.snapshot.item_id.is_none());
    assert!(w.snapshot.text.is_empty());
    assert_eq!(w.snapshot.state,"RUNNING");
    wait(&core,&id,"SENT");
    let w=core.store.codex_chat_context(&key).unwrap();
    assert_eq!(w.snapshot.text,"reply:slow");
}

#[test]
fn creation_label_is_visible_before_first_prompt_and_native_title_can_follow() {
    let (_dir,core,c,key)=fixture();
    apply_creation_label(&core.store,&key,Some("Experiment 1 - Neon")).unwrap();
    assert_eq!(core.store.codex_chat_context(&key).unwrap().label,"Experiment 1 - Neon");
    assert!(core.store.watch_replies(&key).unwrap().is_empty());
    assert!(apply_creation_label(&core.store,&key,Some("bad\ntitle")).is_err());
    c.event(&core.store,json!({"method":"session/update","params":{"sessionId":"fixture-native","update":{"sessionUpdate":"session_info_update","title":"Native title"}}}));
    assert_eq!(core.store.codex_chat_context(&key).unwrap().label,"Native title");
}
#[test]
fn progress_exposes_bounded_thought_and_tool_titles_never_arguments_or_ids() {
    let mut p=Progress::default();
    p.observe(&json!({"sessionUpdate":"agent_thought_chunk","content":{"text":"Checking runner entrypoints"}}));
    p.observe(&json!({"sessionUpdate":"tool_call","toolCallId":"private-id","title":"Read runner.cs","kind":"read","status":"in_progress","rawInput":{"secret":"DO_NOT_EXPOSE"}}));
    let v=p.view(true,true);
    p.observe(&json!({"sessionUpdate":"plan","entries":[{"content":"Public next step","status":"in_progress","rawInput":"SECRET"}]}));assert_eq!(p.view(true,true)["publicPlan"][0]["content"],"Public next step");assert!(!p.view(true,true).to_string().contains("SECRET"));
    assert_eq!(v["thoughtText"],"Checking runner entrypoints");
    assert_eq!(v["recentTools"][0]["title"],"Read runner.cs");
    assert_eq!(v["recentTools"][0]["status"],"in_progress");
    assert_eq!(v["activeTools"],1);assert_eq!(v["promptPending"],true);
    assert!(v["lastPublicTextAt"].is_null());assert!(v["lastNativeEventAt"].is_i64());
    for forbidden in ["DO_NOT_EXPOSE","private-id"] {assert!(!v.to_string().contains(forbidden));}
    p.observe(&json!({"sessionUpdate":"tool_call_update","toolCallId":"private-id","status":"completed"}));
    assert_eq!(p.view(true,true)["activeTools"],0);
    assert_eq!(p.view(true,true)["latestToolStatus"],"completed");
    assert_eq!(p.view(true,true)["recentTools"][0]["status"],"completed");
}
#[test]
fn long_silent_task_retains_pending_receipt_and_progress_checks_never_resend() {
    let (_dir,core,c,key)=fixture();let id=uuid::Uuid::new_v4().to_string();
    let generation=core.store.codex_chat_context(&key).unwrap().generation;
    send(&core,&key,&id,generation,"SEND","slow".into(),Default::default(),false).unwrap();
    // The fictional agent echoes the prompt at once; only what follows is the silence being tested.
    let until=Instant::now()+Duration::from_secs(2);while progress(&core,&key).unwrap()["lastNativeEventAt"].is_null(){assert!(Instant::now()<until);std::thread::sleep(Duration::from_millis(5));}
    {let mut sessions=c.sessions.lock().unwrap();let l=sessions.get_mut("fixture-native").unwrap();l.progress.last_native_event_at=Some(now()-60*60*1000);}
    let old=progress(&core,&key).unwrap()["lastNativeEventAt"].clone();
    for _ in 0..3 {c.refresh_pending_observations(&core.store);}
    assert_eq!(core.store.codex_chat_context(&key).unwrap().snapshot.state,"RUNNING");
    let v=progress(&core,&key).unwrap();assert_eq!(v["lastNativeEventAt"],old);assert_eq!(v["promptPending"],true);
    assert_eq!(core.store.watch_reply(&id).unwrap().unwrap().status,"SENDING");
    assert_eq!(core.store.watch_replies(&key).unwrap().len(),1);
    wait(&core,&id,"SENT");
    // The durable receipt is written first; the in-memory flag clears just after.
    let until=Instant::now()+Duration::from_secs(2);while progress(&core,&key).unwrap()["promptPending"]!=false{assert!(Instant::now()<until,"prompt stayed pending after its receipt");std::thread::sleep(Duration::from_millis(5));}
}

#[test]
fn observed_native_processing_is_exact_reply_scoped_and_does_not_complete_receipt(){
 let(_dir,core,c,key)=fixture();let generation=core.store.codex_chat_context(&key).unwrap().generation;let id=uuid::Uuid::new_v4().to_string();
 send(&core,&key,&id,generation,"SEND","slow".into(),ReplyOptions::default(),false).unwrap();
 let until=Instant::now()+Duration::from_secs(1);loop{let p=progress(&core,&key).unwrap();if p["processingObservedAt"].is_number(){assert_eq!(p["replyId"],id);assert_eq!(p["phase"],"ACCEPTED");break;}assert!(Instant::now()<until);std::thread::sleep(Duration::from_millis(10));}
 assert_eq!(core.store.watch_reply(&id).unwrap().unwrap().status,"SENDING");
 c.event(&core.store,json!({"method":"session/update","params":{"sessionId":"fixture-native","update":{"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"PRIVATE_REASONING_DO_NOT_SHOW"}}}}));
 assert_eq!(progress(&core,&key).unwrap()["phase"],"THINKING");let s=state(&core,&key).unwrap();assert_eq!(s["progress"]["thoughtText"],"PRIVATE_REASONING_DO_NOT_SHOW");assert!(!s["publicMessages"].to_string().contains("PRIVATE_REASONING_DO_NOT_SHOW"));
 wait(&core,&id,"SENT");
}

#[test]fn cached_native_auth_finishes_before_session_consumer_and_missing_method_fails_closed(){
 let dir=tempfile::tempdir().unwrap();let script=dir.path().join("auth.cjs");std::fs::write(&script,r#"let ready=false;require('readline').createInterface({input:process.stdin}).on('line',line=>{const r=JSON.parse(line);let result={};if(r.method==='authenticate')ready=true;if(r.method==='session/load'&&!ready)return process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:-32000}})+'\n');process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result})+'\n');});"#).unwrap();
 let mut cmd=Command::new("node");cmd.arg(script);let rpc=rpc::Rpc::start(cmd,Arc::new(|_|{})).unwrap();let init=json!({"authMethods":[{"id":"oauth-personal"}]});assert!(rpc.request("session/load",json!({})).is_err());authenticate_cached(&rpc,&init).unwrap();assert!(rpc.request("session/load",json!({})).is_ok());assert!(authenticate_cached(&rpc,&json!({"authMethods":[{"id":"unavailable"}]})).is_err());
}

#[test]
fn only_enabled_native_agbrio_http_is_forwarded_without_credentials(){
 assert_eq!(configured_mcp_servers(&json!({})).unwrap(),json!([]));
 assert_eq!(configured_mcp_servers(&json!({"mcpServers":{"agbrio":{"disabled":true,"serverUrl":"invalid"}}})).unwrap(),json!([]));
 let servers=configured_mcp_servers(&json!({"mcpServers":{"agbrio":{"serverUrl":"http://127.0.0.1:47114/mcp","headers":{"Authorization":"PRIVATE"}},"other":{"serverUrl":"https://example.com"}}})).unwrap();
 assert_eq!(servers,json!([{"type":"http","name":"starling","url":"http://127.0.0.1:47114/mcp","headers":[]}]));
 assert!(!servers.to_string().contains("PRIVATE"));
 let renamed=configured_mcp_servers(&json!({"mcpServers":{"agbrio":{"disabled":true},"starling":{"serverUrl":"http://127.0.0.1:47114/mcp"}}})).unwrap();assert_eq!(renamed[0]["name"],"starling");
 assert!(configured_mcp_servers(&json!({"mcpServers":{"agbrio":{"serverUrl":"https://user:secret@example.com/mcp"}}})).is_err());
}

#[test]
fn native_manager_notification_queues_behind_original_turn_and_finishes_once(){
 let(_d,core,_c,key)=fixture();let cwd=core.store.codex_chat_context(&key).unwrap().cwd;
 let source=uuid::Uuid::new_v4().to_string();core.store.enable_codex_watch(&source,"executor",&cwd,&WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
 let zone=core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"AGY manager","managerId":key})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_string();
 core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":source,"generation":1})).unwrap()).unwrap();
 let first=uuid::Uuid::new_v4().to_string();send(&core,&key,&first,1,"SEND","slow".into(),Default::default(),false).unwrap();
 core.store.publish_management_event(&source,1,"executor-turn","QUESTION","ACTION_REQUIRED",Some("exact-question"),now()).unwrap();
 crate::management_zones::poll(&core.store,&core.session);
 // While the original turn runs nothing is offered, and the question is held.
 assert!(core.store.management_codex_deliveries().unwrap().is_empty());assert_eq!(core.store.watch_replies(&key).unwrap().len(),1);
 assert_eq!(core.store.due_notice_receiver_refreshes(now()+20_000).unwrap(),vec![("ANTIGRAVITY".to_owned(),key.clone())]);
 wait(&core,&first,"SENT");
 let until=Instant::now()+Duration::from_secs(8);let(notice,reply)=loop{
  let _=super::notice_preflight(&core,&key,false);crate::management_zones::poll(&core.store,&core.session);
  if let Some(r)=core.store.management_codex_deliveries().unwrap().into_iter().find_map(|r|r.2.clone().map(|reply|(r.0.id.clone(),reply))){break r}
  assert!(Instant::now()<until);std::thread::sleep(Duration::from_millis(20));
 };
 assert!(core.store.watch_reply(&reply).unwrap().unwrap().text.contains("exact-question"));
 wait(&core,&reply,"SENT");core.store.reconcile_management_codex_notice(&notice,&reply).unwrap();
 for _ in 0..3{let _=super::notice_preflight(&core,&key,false);crate::management_zones::poll(&core.store,&core.session);}
 assert!(core.store.management_codex_deliveries().unwrap().is_empty());
 assert_eq!(core.store.watch_replies(&key).unwrap().len(),2);
}

#[test]
fn opted_in_agy_patrol_wakes_exact_idle_manager_through_original_guard(){
 let(_d,core,c,key)=fixture();let cwd=core.store.codex_chat_context(&key).unwrap().cwd;
 let native=uuid::Uuid::new_v4().to_string();let manager=c.register(&core.store,&native,&cwd,json!({})).unwrap();
 let zone=core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"AGY patrol","managerId":manager})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_string();
 crate::patrol::change(&core,serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"revision":0,"enabled":true,"config":{"rootThreadId":manager,"rootZoneId":zone,"zoneIds":[zone],"intervalMinutes":1,"quietMinutes":1}})).unwrap()).unwrap();
 let(rev,mut document)=core.store.patrol_read().unwrap().unwrap();document["state"]["idleSince"]=json!(now()-120_000);core.store.patrol_save(rev,&document,None).unwrap();
 crate::patrol::tick(&core);let status=crate::patrol::status(&core).unwrap();
 let id=status["state"]["wake"]["id"].as_str().expect("AGY patrol must record original wake");wait(&core,id,"SENT");
 let receipt=core.store.watch_reply(id).unwrap().unwrap();assert_eq!(receipt.thread_id,manager);assert_eq!(receipt.mode,"SEND");
 crate::patrol::tick(&core);assert_eq!(core.store.watch_replies(&manager).unwrap().len(),1);
}

#[test]
fn concurrent_steer_promotes_to_active_and_retains_updates_after_primary_finishes() {
 let (_d, core, c, key) = fixture();
 let sid = "fixture-native";
 let orig_id = uuid::Uuid::new_v4().to_string();
 let steer_id = uuid::Uuid::new_v4().to_string();
 {
  let mut sessions = c.sessions.lock().unwrap();
  let live = sessions.get_mut(sid).unwrap();
  live.active = Some(Active {
   reply: orig_id.clone(),
   control: "ctrl-orig".into(),
   agent_message: format!("acp-agent:{orig_id}"),
   user_message: format!("acp-user:{orig_id}"),
   user_text: "original".into(),
  });
  live.pending_steers.push_back(Active {
   reply: steer_id.clone(),
   control: "ctrl-steer".into(),
   agent_message: format!("acp-agent:{steer_id}"),
   user_message: format!("acp-user:{steer_id}"),
   user_text: "steer follow-up".into(),
  });
  live.progress.start(orig_id.clone());
  let (promoted, all_done) = live.finish_turn(&orig_id);
  assert!(promoted);
  assert!(!all_done);
  assert_eq!(live.active.as_ref().unwrap().reply, steer_id);
  assert_eq!(live.control_token().as_deref(), Some("ctrl-steer"));
 }
 // Subsequent session/update events must NOT be dropped after primary finishes.
 c.event(
  &core.store,
  json!({"method":"session/update","params":{"sessionId":sid,"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"STEER_VISIBLE_REPLY"}}}}),
 );
 let p = progress(&core, &key).unwrap();
 assert_eq!(p["replyId"], steer_id);
 assert_eq!(p["phase"], "PUBLIC_MESSAGE");
 let hist = core.store.managed_public_history(&key, None).unwrap();
 assert!(hist["messages"].to_string().contains("STEER_VISIBLE_REPLY"));
 let (promoted2, all_done2) = {
  let mut sessions = c.sessions.lock().unwrap();
  sessions.get_mut(sid).unwrap().finish_turn(&steer_id)
 };
 assert!(!promoted2);
 assert!(all_done2);
}

#[test]
fn disconnected_marks_both_active_and_pending_steers_unknown() {
 let (_d, core, c, key) = fixture();
 let sid = "fixture-native";
 let cwd = core.store.codex_chat_context(&key).unwrap().cwd;
 let orig_id = uuid::Uuid::new_v4().to_string();
 let steer_id = uuid::Uuid::new_v4().to_string();
 for (rid, mode) in [(&orig_id, "SEND"), (&steer_id, "STEER")] {
  let r = router_core::store::watch_reply::WatchReply {
   id: rid.clone(), thread_id: key.clone(), cwd: cwd.clone(), generation: 1,
   source_sequence: None, expected_turn_id: None, mode: mode.into(),
   text: "fixture".into(), options: json!({}), payload_hash: String::new(),
   status: String::new(), turn_id: None, error_code: None, created_at: 0, updated_at: 0,
  };
  core.store.prepare_managed_owner_reply(&r).unwrap();
  core.store.authorize_managed_reply(rid, &key).unwrap();
  core.store.claim_watch_reply(rid).unwrap();
 }
 {
  let mut sessions = c.sessions.lock().unwrap();
  let live = sessions.get_mut(sid).unwrap();
  live.active = Some(Active {
   reply: orig_id.clone(), control: "c1".into(),
   agent_message: format!("acp-agent:{orig_id}"),
   user_message: format!("acp-user:{orig_id}"), user_text: "a".into(),
  });
  live.pending_steers.push_back(Active {
   reply: steer_id.clone(), control: "c2".into(),
   agent_message: format!("acp-agent:{steer_id}"),
   user_message: format!("acp-user:{steer_id}"), user_text: "b".into(),
  });
 }
 c.event(&core.store, json!({"method":"agbrio/disconnected"}));
 assert_eq!(core.store.watch_reply(&orig_id).unwrap().unwrap().status, "UNKNOWN");
 assert_eq!(core.store.watch_reply(&steer_id).unwrap().unwrap().status, "UNKNOWN");
}

#[test]
fn ensure_restores_saved_model_and_effort_after_unload_and_fails_closed_on_rejection() {
 let dir = tempfile::tempdir().unwrap();
 let script = dir.path().join("model_restore.cjs");
 std::fs::write(&script, r#"
const send=v=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',...v})+'\n');
const sessionModels={};
require('readline').createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line),p=r.params||{};
 if(r.method==='initialize')return send({id:r.id,result:{protocolVersion:1}});
 if(r.method==='session/close'){delete sessionModels[p.sessionId];return send({id:r.id,result:{}});}
 if(r.method==='session/load'){
  // Simulate native agy dropping back to gemini-4-neon-high & medium effort on reload.
  sessionModels[p.sessionId]='gemini-4-neon-high';
  return send({id:r.id,result:{
   models:{currentModelId:'gemini-4-neon-high',availableModels:[
    {modelId:'gemini-4-neon-high',name:'Neon High'},
    {modelId:'gemini-4-hydrogen-high',name:'Hydrogen High'},
    {modelId:'gemini-4-carbon-high',name:'Carbon High'},
    {modelId:'gemini-4-reject-me',name:'Reject Me'}
   ]},
   configOptions:[{id:'thought_level',category:'thought_level',currentValue:'medium'}]
  }});
 }
 if(r.method==='session/set_model'){
  if(p.modelId==='gemini-4-reject-me')return send({id:r.id,error:{code:-32602,message:'model rejected'}});
  sessionModels[p.sessionId]=p.modelId;
  return send({id:r.id,result:{
   models:{currentModelId:p.modelId},
   configOptions:[{id:'thought_level',category:'thought_level',currentValue:'medium'}]
  }});
 }
 if(r.method==='session/set_config_option'){
  if(p.configId==='thought_level')return send({id:r.id,result:{configOptions:[{id:'thought_level',category:'thought_level',currentValue:p.value}]}});
  return send({id:r.id,error:{code:-32602,message:'unsupported option'}});
 }
 if(r.method==='session/prompt'){
  const m=sessionModels[p.sessionId]||'unknown';
  send({method:'session/update',params:{sessionId:p.sessionId,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'used:'+m}}}});
  return send({id:r.id,result:{stopReason:'end_turn'}});
 }
});
"#).unwrap();
 let store = Arc::new(RouterStore::open_at(dir.path().join("router.sqlite")).unwrap());
 let core = RouterCore { store: store.clone(), session: Arc::new(Mutex::new(Default::default())) };
 let target: Arc<Mutex<Weak<Client>>> = Arc::new(Mutex::new(Weak::new()));
 let weak = target.clone();
 let db = Arc::downgrade(&store);
 let mut cmd = Command::new("node");
 cmd.arg(script);
 let rpc = rpc::Rpc::start(cmd, Arc::new(move |event| {
  if let (Some(c), Some(store)) = (weak.lock().unwrap().upgrade(), db.upgrade()) { c.event(&store, event); }
 })).unwrap();
 rpc.request("initialize", json!({"protocolVersion":1})).unwrap();
 let c = Arc::new(Client {agent:ANTIGRAVITY,
  host_session: Arc::downgrade(&core.session), permission_mode: "ASK".into(), rpc,
  epoch: "restore-epoch".into(), sessions: Mutex::new(HashMap::new()),
  permissions: Mutex::new(HashMap::new()), gate: Mutex::new(()), capabilities: json!({}),
 });
 *target.lock().unwrap() = Arc::downgrade(&c);
 *service(&core).unwrap().slot(ANTIGRAVITY).lock().unwrap() = Some(c.clone());
 let cwd = dir.path().to_string_lossy().to_string();

 // 1. Hydrogen and Carbon sessions: unload, reload via ensure(), verify model & effort restored.
 for (sid, model) in [("hydrogen-sid", "gemini-4-hydrogen-high"), ("carbon-sid", "gemini-4-carbon-high")] {
  let cfg = json!({
   "models":{"currentModelId":model,"availableModels":[{"modelId":model,"name":model},{"modelId":"gemini-4-neon-high","name":"Neon High"}]},
   "configOptions":[{"id":"thought_level","category":"thought_level","currentValue":"high"}]
  });
  let key = c.register(&store, sid, &cwd, cfg).unwrap();
  assert!(c.unload_session(&store, sid).unwrap());
  assert!(!c.sessions.lock().unwrap().contains_key(sid));
  c.ensure(&core, &key).unwrap();
  let st = state(&core, &key).unwrap();
  assert_eq!(st["runtime"]["model"], model);
  assert_eq!(st["runtime"]["effort"], "high");
  let rid = uuid::Uuid::new_v4().to_string();
  send(&core, &key, &rid, 1, "SEND", "check model".into(), Default::default(), false).unwrap();
  wait(&core, &rid, "SENT");
  let history = store.managed_public_history(&key, None).unwrap();
  let last_text = history["messages"].as_array().unwrap().last().unwrap()["text"].as_str().unwrap();
  assert_eq!(last_text, format!("used:{model}"));
 }

 // 2. Rejection fail-closed: never silently fall back to neon-high; surface error & reflect actual native model.
 let bad_cfg = json!({
  "models":{"currentModelId":"gemini-4-reject-me"},
  "configOptions":[{"id":"thought_level","category":"thought_level","currentValue":"high"}]
 });
 let bad_key = c.register(&store, "reject-sid", &cwd, bad_cfg).unwrap();
 assert!(c.unload_session(&store, "reject-sid").unwrap());
 let err = c.ensure(&core, &bad_key).unwrap_err();
 assert_eq!(err, "ANTIGRAVITY_NATIVE_MODEL_RESTORE_FAILED");
 assert!(!c.sessions.lock().unwrap().contains_key("reject-sid"));
 assert_eq!(state(&core, &bad_key).unwrap()["runtime"]["model"], "gemini-4-neon-high");
}

#[test]
fn explicit_options_model_compares_against_live_native_not_stored_meta() {
 let dir = tempfile::tempdir().unwrap();
 let script = dir.path().join("live_model.cjs");
 std::fs::write(&script, r#"
const send=v=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',...v})+'\n');
let activeModel='gemini-4-neon-high';
require('readline').createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line),p=r.params||{};
 if(r.method==='initialize')return send({id:r.id,result:{protocolVersion:1}});
 if(r.method==='session/set_model'){activeModel=p.modelId;return send({id:r.id,result:{models:{currentModelId:p.modelId}}});}
 if(r.method==='session/prompt'){
  send({method:'session/update',params:{sessionId:p.sessionId,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'ran:'+activeModel}}}});
  return send({id:r.id,result:{stopReason:'end_turn'}});
 }
});
"#).unwrap();
 let store = Arc::new(RouterStore::open_at(dir.path().join("router.sqlite")).unwrap());
 let core = RouterCore { store: store.clone(), session: Arc::new(Mutex::new(Default::default())) };
 let target: Arc<Mutex<Weak<Client>>> = Arc::new(Mutex::new(Weak::new()));
 let weak = target.clone();
 let db = Arc::downgrade(&store);
 let mut cmd = Command::new("node");
 cmd.arg(script);
 let rpc = rpc::Rpc::start(cmd, Arc::new(move |event| {
  if let (Some(c), Some(store)) = (weak.lock().unwrap().upgrade(), db.upgrade()) { c.event(&store, event); }
 })).unwrap();
 rpc.request("initialize", json!({"protocolVersion":1})).unwrap();
 let c = Arc::new(Client {agent:ANTIGRAVITY,
  host_session: Arc::downgrade(&core.session), permission_mode: "ASK".into(), rpc,
  epoch: "live-epoch".into(), sessions: Mutex::new(HashMap::new()),
  permissions: Mutex::new(HashMap::new()), gate: Mutex::new(()), capabilities: json!({}),
 });
 *target.lock().unwrap() = Arc::downgrade(&c);
 *service(&core).unwrap().slot(ANTIGRAVITY).lock().unwrap() = Some(c.clone());
 let cwd = dir.path().to_string_lossy().to_string();
 let key = c.register(&store, "drift-sid", &cwd, json!({"models":{"currentModelId":"gemini-4-hydrogen-high"}})).unwrap();
 // Simulate live native drifting to neon-high while stored meta still says hydrogen-high.
 c.sessions.lock().unwrap().get_mut("drift-sid").unwrap().configuration = json!({"models":{"currentModelId":"gemini-4-neon-high"}});
 // UI / read_chat must report the live native model, not stale stored metadata.
 assert_eq!(state(&core, &key).unwrap()["runtime"]["model"], "gemini-4-neon-high");
 TEST_MODELS.with(|v| *v.borrow_mut() = Some(json!({"models":[{"model":"gemini-4-hydrogen-high"},{"model":"gemini-4-neon-high"}]})));
 // Explicitly requesting hydrogen-high must still invoke session/set_model because live native is neon-high.
 let rid = uuid::Uuid::new_v4().to_string();
 send(&core, &key, &rid, 1, "SEND", "force hydrogen".into(), ReplyOptions { model: Some("gemini-4-hydrogen-high".into()), ..Default::default() }, false).unwrap();
 wait(&core, &rid, "SENT");
 let history = store.managed_public_history(&key, None).unwrap();
 let last_text = history["messages"].as_array().unwrap().last().unwrap()["text"].as_str().unwrap();
 assert_eq!(last_text, "ran:gemini-4-hydrogen-high");
 assert_eq!(state(&core, &key).unwrap()["runtime"]["model"], "gemini-4-hydrogen-high");
}

#[test]
fn focus_patrol_queues_only_the_exact_agy_pm_and_persists_its_receipt(){
 let(d,core,c,_)=fixture();let cwd=d.path().to_string_lossy();let manager=c.register(&core.store,&uuid::Uuid::new_v4().to_string(),&cwd,json!({})).unwrap();let source=uuid::Uuid::new_v4().to_string();core.store.enable_codex_watch(&source,"executor",&cwd,&WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
 let zone=core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"focus patrol","managerId":manager})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_string();core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":source,"generation":1})).unwrap()).unwrap();
 crate::patrol::change(&core,serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"revision":0,"enabled":true,"config":{"chainRoot":cwd,"rootThreadId":manager,"rootZoneId":zone,"zoneIds":[zone],"intervalMinutes":30,"quietMinutes":10}})).unwrap()).unwrap();
 let at=now();let mut report=json!({"schemaVersion":1,"checkedAt":at,"findings":[{"kind":"GOAL_MISSING","itemId":"t-fixture","threadId":source,"zoneId":zone,"managerId":manager}],"readErrors":[]});crate::patrol::chain_fixture(&core,at,report.clone()).unwrap();let rows=core.store.watch_replies(&manager).unwrap();assert_eq!(rows.len(),1);wait(&core,&rows[0].id,"SENT");let receipt=core.store.watch_reply(&rows[0].id).unwrap().unwrap();assert_eq!(receipt.thread_id,manager);assert_eq!(receipt.mode,"QUEUE");assert!(receipt.text.contains("t-fixture"));assert!(core.store.watch_replies(&source).unwrap().is_empty());report["checkedAt"]=json!(at+30*60_000);crate::patrol::chain_fixture(&core,at+30*60_000,report).unwrap();assert_eq!(core.store.watch_replies(&manager).unwrap().len(),1);
}

#[test]
fn orphaned_agy_sending_reconciles_to_unknown_after_grace_window(){
 let d=tempfile::tempdir().unwrap();
 let store=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());
 let core=RouterCore{store:store.clone(),session:Arc::new(Mutex::new(Default::default()))};
 let cwd=d.path().to_string_lossy().to_string();
 let native_id=uuid::Uuid::new_v4().to_string();
 let key=format!("{PREFIX}{native_id}");
 store.enable_codex_watch(&key,"agy-orphan",&cwd,&WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
 let rid=uuid::Uuid::new_v4().to_string();
 let r=WatchReply{id:rid.clone(),thread_id:key.clone(),cwd,generation:1,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),text:"stuck".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
 store.prepare_watch_reply(&r).unwrap();
 store.claim_watch_reply(&rid).unwrap();
 let claimed_at=store.watch_reply(&rid).unwrap().unwrap().updated_at;
 // Within 60s grace window, do not touch SENDING.
 assert_eq!(reconcile_orphaned_sending_now(&core,claimed_at+30_000),0);
 assert_eq!(store.watch_reply(&rid).unwrap().unwrap().status,"SENDING");
 // After 60s with no active in-memory turn handle, reconcile to UNKNOWN so AcknowledgeUnknownReply can unlock it.
 assert_eq!(reconcile_orphaned_sending_now(&core,claimed_at+61_000),1);
 let settled=store.watch_reply(&rid).unwrap().unwrap();
 assert_eq!(settled.status,"UNKNOWN");
 assert_eq!(settled.error_code.as_deref(),Some("REPLY_FINISH_PERSIST_LOST"));
}

#[test]
fn exact_agy_read_send_and_receipts_do_not_require_or_restore_a_watch(){
 for watched in [false,true]{
  let(dir,core,c,_)=fixture();let key=c.register_mode(&core.store,&uuid::Uuid::new_v4().to_string(),&dir.path().to_string_lossy(),json!({}),watched).unwrap();
  let before=serde_json::to_value(core.store.codex_watches().unwrap()).unwrap();
  let now=now();let grant=core.store.connect_assistant_instance(router_core::store::assistant::AssistantConnectionInput{label:"ACP read fixture".into(),expires_at:now+600000}).unwrap();
  let call=|name:&str,args|crate::assistant_mcp::call(&core,&grant.id,name,args);
  let read=call("starling_read_chat",json!({"threadId":key})).unwrap();assert!(read["history"]["messages"].is_array());
  for extra in [json!({}),json!({"brief":true}),json!({"compact":true})]{let mut input=json!({"action":"READ","threadId":key});input.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());let owner=crate::conversation_control::command(&core,"read-fixture",input).unwrap();assert_eq!(owner["watch"]["generation"],read["sendContext"]["generation"]);}
  assert_eq!(serde_json::to_value(core.store.codex_watches().unwrap()).unwrap(),before);
  let mut input=read["sendContext"].clone();input["text"]=json!("Exact ACP no-watch fixture");
  let action=call("starling_prepare_action",json!({"requestId":"direct-acp-read-send","operation":"SEND_CHAT","input":input})).unwrap();
  call("starling_execute_action",json!({"actionId":action["id"],"expectedHash":action["payloadHash"],"ruleId":null,"useOwnerAnswer":false,"assessment":"Owner-authorized isolated ACP direct-read fixture"})).unwrap();
  let id=action["id"].as_str().unwrap();wait(&core,id,"SENT");
  assert_eq!(call("starling_action_receipt",json!({"actionId":id,"expectedHash":action["payloadHash"]})).unwrap()["delivery"]["status"],"SENT");
  assert_eq!(crate::conversation_control::command(&core,"receipt-fixture",json!({"action":"RECEIPT","threadId":key,"replyId":id})).unwrap()["status"],"SENT");
  assert_eq!(command(&core,ChatCommand::Receipt{thread_id:key,id:id.into()}).unwrap()["status"],"SENT");
  assert_eq!(core.store.codex_watches().unwrap().len(),before.as_array().unwrap().len());
 }
}

#[test]
fn offline_read_and_receipt_never_start_or_load_an_acp_client(){
 let(dir,core,c,key)=fixture();let meta=core.store.managed_conversation(&key).unwrap();let no_watch=c.register_mode(&core.store,"offline-native",&dir.path().to_string_lossy(),json!({}),false).unwrap();
 *service(&core).unwrap().slot(ANTIGRAVITY).lock().unwrap()=None;
 for thread in [&key,&no_watch]{let before=core.store.codex_watches().unwrap().len();let state=state(&core,thread).unwrap();assert_eq!(state["inputReady"],false);assert_eq!(state["inputBlocker"],"ANTIGRAVITY_SESSION_NOT_LOADED_READ_ONLY");assert!(command(&core,ChatCommand::History{thread_id:thread.clone(),cursor:None}).unwrap()["messages"].is_array());assert!(command(&core,ChatCommand::Receipt{thread_id:thread.clone(),id:"unknown-receipt".into()}).unwrap().is_null());assert_eq!(core.store.codex_watches().unwrap().len(),before);}
 assert_eq!(catalog(&core).err().unwrap(),"ANTIGRAVITY_SERVICE_UNAVAILABLE_READ_ONLY");assert!(service(&core).unwrap().slot(ANTIGRAVITY).lock().unwrap().is_none());assert_eq!(core.store.managed_conversation(&key).unwrap().native_id,meta.native_id);
}
