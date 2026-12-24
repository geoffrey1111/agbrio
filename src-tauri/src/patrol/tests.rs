use super::*;
use std::{
    cell::{Cell, RefCell},
    sync::{Arc, Mutex},
};
const ROOT: &str = "00000000-0000-4000-8000-000000000001";
#[test]
fn explicit_stop_still_alerts_when_an_owner_question_or_unknown_blocks_sending() {
    let (_t, c) = fixture();
    let sends = Cell::new(0);
    let notices = RefCell::new(vec![]);
    let mut o = idle();
    o.pending = true;
    o.root_first_line = "【停：等用户】请选窗口".into();
    step(&c, 100, o.clone(), &sends, &notices);
    step(&c, 101, o, &sends, &notices);
    assert_eq!(sends.get(), 0);
    assert_eq!(notices.borrow().len(), 1);
}
#[test]
fn proven_terminal_activity_already_quiet_does_not_wait_another_interval() {
    let (_t, c) = fixture();
    let sends = Cell::new(0);
    let notices = RefCell::new(vec![]);
    let mut o = idle();
    o.last_activity = 90 * MINUTE;
    step(&c, 100, o, &sends, &notices);
    assert_eq!(sends.get(), 1);
}
#[test]
fn fresh_busy_projection_avoids_rpc_and_preserves_exact_own_turn() {
    let (_t, c) = fixture();
    c.store
        .enable_codex_watch(
            ROOT,
            "Fictional busy manager",
            "D:/fictional-patrol",
            &router_core::store::codex_watch::WatchSnapshot {
                state: "RUNNING".into(),
                turn_id: Some("patrol-root-turn".into()),
                item_id: None,
                text: String::new(),
            },
        )
        .unwrap();
    let zone=c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Busy fixture","managerId":ROOT})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
    let (rev, mut d) = load(&c).unwrap();
    d.config.as_mut().unwrap().zone_ids = vec![zone];
    save(&c, rev, &d, None).unwrap();
    let o = observe(&c, d.config.as_ref().unwrap()).unwrap();
    assert_eq!(o.running, vec![ROOT.to_string()]);
    assert_eq!(o.root_turn.as_deref(), Some("patrol-root-turn"));
    assert_eq!(o.summary["observation"], "FRESH_BUSY");
    assert!(c.session.lock().unwrap().adapter.is_none());
}
#[test]
fn patrol_native_fixture_records_exactly_one_sent_receipt() {
    let (t, c) = fixture();
    let cwd = t.path().to_str().unwrap();
    let calls = t.path().join("native-calls.jsonl");
    c.store
        .enable_codex_watch(
            ROOT,
            "Fictional native manager",
            cwd,
            &router_core::store::codex_watch::WatchSnapshot {
                state: "RESULT_READY".into(),
                turn_id: Some("old-root-turn".into()),
                item_id: Some("final".into()),
                text: "previous fixture result".into(),
            },
        )
        .unwrap();
    let zone=c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Native patrol fixture","managerId":ROOT})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
    let (rev, mut d) = load(&c).unwrap();
    d.config.as_mut().unwrap().zone_ids = vec![zone];
    let shape = fingerprint(
        &topology(
            &c.store.management_zones().unwrap(),
            d.config.as_ref().unwrap(),
        )
        .unwrap(),
    );
    save(&c, rev, &d, None).unwrap();
    let script = r#"const fs=require('node:fs');const [cwd,root,log]=process.argv.slice(1);require('node:readline').createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id===undefined)return;let result={};if(q.method==='thread/read'||q.method==='thread/resume')result={thread:{id:root,cwd,status:{type:'idle'}}};else if(q.method==='thread/turns/list')result={data:[{id:'old-root-turn',status:'completed',itemsView:'notLoaded'}],nextCursor:null};else if(q.method==='thread/items/list')result={data:[{turnId:'old-root-turn',item:{id:'final',type:'agentMessage',phase:'final_answer',text:'previous fixture result'}}],nextCursor:null};else if(q.method==='thread/goal/get')result={goal:null};else if(q.method==='turn/start'){fs.appendFileSync(log,JSON.stringify(q)+'\n');result={turn:{id:'patrol-root-turn'}};}else if(q.method!=='initialize')throw Error('unexpected '+q.method);process.stdout.write(JSON.stringify({id:q.id,result})+'\n');});"#;
    let mut cmd = std::process::Command::new("node");
    cmd.args(["-e", script, cwd, ROOT, calls.to_str().unwrap()]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut adapter =
        crate::codex::adapter::CodexAdapter::start_shared_validation(cmd, Arc::new(|_| {}))
            .unwrap();
    adapter.initialize().unwrap();
    c.session.lock().unwrap().adapter = Some(adapter);
    let mut o = idle();
    o.shape = shape;
    for n in [100, 101, 102] {
        evaluate(
            &c,
            n * MINUTE,
            &|_| Ok(o.clone()),
            &|config, obs, id| send(&c, config, obs, id),
            &|_, _, _| Ok(()),
        )
        .unwrap();
    }
    let wake = load(&c).unwrap().1.state.wake.unwrap();
    assert_eq!(wake.status, "SENT");
    let receipt = c.store.watch_reply(&wake.id).unwrap().unwrap();
    assert_eq!(receipt.status, "SENT");
    assert_eq!(receipt.turn_id.as_deref(), Some("patrol-root-turn"));
    assert_eq!(receipt.text, MESSAGE);
    let log = std::fs::read_to_string(calls).unwrap();
    assert_eq!(log.lines().count(), 1);
    let native: Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert_eq!(native["params"]["threadId"], ROOT);
    assert_eq!(native["params"]["input"][0]["text"], MESSAGE);
    c.shutdown_owned_adapter();
}
fn fixture() -> (tempfile::TempDir, RouterCore) {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../runtime/patrol-fixtures");
    std::fs::create_dir_all(&base).unwrap();
    let temp = tempfile::tempdir_in(base).unwrap();
    let core = RouterCore {
        store: Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap()),
        session: Arc::new(Mutex::new(Default::default())),
    };
    let d = Document {
        last_change: None,
        enabled: true,
        config: Some(Config {
            chain_root:None,
            root_zone_id: None,
            root_thread_id: ROOT.into(),
            wake_zone_ids: Vec::new(),
            zone_ids: vec!["00000000-0000-4000-8000-000000000002".into()],
            interval_minutes: 1,
            quiet_minutes: 1,
            blocked_alert_minutes:30,
        }),
        ..Default::default()
    };
    save(&core, 0, &d, None).unwrap();
    (temp, core)
}
fn idle() -> Observation {
    Observation {
        root_turn: Some("old-root-turn".into()),
        root_generation: 1,
        summary: json!({"zones":[{"id":"fictional","states":{"RESULT_READY":3}}]}),
        ..Default::default()
    }
}
fn step(
    core: &RouterCore,
    minute: i64,
    o: Observation,
    sends: &Cell<usize>,
    notices: &RefCell<Vec<String>>,
) {
    evaluate(
        core,
        minute * MINUTE,
        &|_| Ok(o.clone()),
        &|c, _, id| {
            assert_eq!(c.root_thread_id, ROOT);
            sends.set(sends.get() + 1);
            Ok(json!({"id":id,"status":"SENT","turnId":"patrol-root-turn"}))
        },
        &|_, body, _| {
            notices.borrow_mut().push(body.into());
            Ok(())
        },
    )
    .unwrap();
}
#[test]
fn running_members_never_wake_or_notify() {
    let (_t, c) = fixture();
    let sends = Cell::new(0);
    let notices = RefCell::new(vec![]);
    for n in 100..106 {
        let mut o = idle();
        o.running = vec!["executor".into()];
        step(&c, n, o, &sends, &notices);
    }
    assert_eq!(sends.get(), 0);
    assert!(notices.borrow().is_empty());
    assert!(c
        .store
        .patrol_history(false)
        .unwrap()
        .iter()
        .all(|v| v["decision"] == "不动"));
}
#[test]
fn idle_wakes_once_and_its_own_root_turn_does_not_rearm() {
    let (_t, c) = fixture();
    let sends = Cell::new(0);
    let notices = RefCell::new(vec![]);
    step(&c, 100, idle(), &sends, &notices);
    step(&c, 101, idle(), &sends, &notices);
    let mut running = idle();
    running.running = vec![ROOT.into()];
    running.root_turn = Some("patrol-root-turn".into());
    step(&c, 102, running, &sends, &notices);
    for n in [103, 131, 132, 133] {
        step(&c, n, idle(), &sends, &notices);
    }
    assert_eq!(sends.get(), 1);
    assert_eq!(notices.borrow().len(), 1);
    assert!(notices.borrow()[0].contains("巡检叫醒后仍空着"));
    let logs = c.store.patrol_history(false).unwrap();
    assert_eq!(logs.iter().filter(|v| v["at"] == 101 * MINUTE).count(), 1);
    assert!(logs
        .iter()
        .any(|v| v["decision"] == "叫醒" && v["receiptId"].is_string()));
    assert_eq!(
        logs.iter().filter(|v| v["decision"] == "提醒用户").count(),
        1
    );
}
#[test]
fn first_line_stop_is_reminded_once_per_exact_turn() {
    let (_t, c) = fixture();
    let sends = Cell::new(0);
    let notices = RefCell::new(vec![]);
    let mut o = idle();
    o.root_first_line = "【停：等用户】请确认 A 还是 B".into();
    for n in 100..104 {
        step(&c, n, o.clone(), &sends, &notices);
    }
    assert_eq!(sends.get(), 0);
    assert_eq!(notices.borrow().len(), 1);
    assert!(notices.borrow()[0].contains(&o.root_first_line));
    assert!(notices.borrow()[0].contains("old-root-turn"));
    o.root_turn = Some("different-root-turn".into());
    o.root_first_line = "【停：等决策】等管理确定窗口".into();
    step(&c, 104, o, &sends, &notices);
    assert_eq!(notices.borrow().len(), 2);
    assert_eq!(
        c.store
            .patrol_history(false)
            .unwrap()
            .iter()
            .filter(|v| v["decision"] == "提醒用户")
            .count(),
        2
    );
}

#[test]
fn physical_patrol_guard_fences_policy_and_responsibility_changes() {
    let (_t, c) = fixture();
    c.store
        .enable_codex_watch(
            ROOT,
            "Fictional manager",
            "D:/fictional-patrol",
            &router_core::store::codex_watch::WatchSnapshot {
                state: "IDLE".into(),
                turn_id: Some("source".into()),
                item_id: None,
                text: String::new(),
            },
        )
        .unwrap();
    let zone=c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Guard fixture","managerId":ROOT})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
    let (rev, mut d) = load(&c).unwrap();
    d.config.as_mut().unwrap().zone_ids = vec![zone];
    let config = d.config.as_ref().unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    d.state.wake = Some(Wake {
        id: id.clone(),
        status: "CLAIMED".into(),
        source_turn: Some("source".into()),
        shape: fingerprint(&topology(&c.store.management_zones().unwrap(), config).unwrap()),
        ..Default::default()
    });
    save(&c, rev, &d, None).unwrap();
    let mut r:router_core::store::watch_reply::WatchReply=serde_json::from_value(json!({"id":id,"threadId":ROOT,"cwd":"D:/fictional-patrol","generation":1,"sourceSequence":null,"expectedTurnId":"source","mode":"SEND","text":MESSAGE,"options":{},"payloadHash":"fictional","status":"QUEUED","turnId":null,"errorCode":null,"createdAt":1,"updatedAt":1})).unwrap();
    let mut session = c.session.lock().unwrap();
    assert!(guard(&c, &r, &session).is_ok());
    let pending=crate::host_application::PendingCodexRequest{action_id:"question-original".into(),raw_request_id:json!(1),method:"item/tool/requestUserInput".into(),thread_id:"member-exact".into(),turn_id:"member-turn".into(),item_id:None,params:json!({}),revision:1,responded:false};
    session.pending_codex_requests.insert("fixture".into(),pending);
    assert!(guard(&c,&r,&session).is_ok(),"member question does not block an idle Root");
    session.pending_codex_requests.get_mut("fixture").unwrap().thread_id=ROOT.into();
    assert_eq!(guard(&c,&r,&session).unwrap_err(),"PATROL_REQUEST_BECAME_PENDING_NOT_SENT");
    session.pending_codex_requests.clear();
    r.mode = "STEER".into();
    assert_eq!(
        guard(&c, &r, &session).unwrap_err(),
        "PATROL_POLICY_CHANGED_NOT_SENT"
    );
    r.mode = "SEND".into();
    let (rev, mut d) = load(&c).unwrap();
    d.state.wake.as_mut().unwrap().shape = "changed".into();
    save(&c, rev, &d, None).unwrap();
    assert_eq!(
        guard(&c, &r, &session).unwrap_err(),
        "PATROL_MEMBERS_CHANGED_NOT_SENT"
    );
    let (rev, mut d) = load(&c).unwrap();
    d.enabled = false;
    save(&c, rev, &d, None).unwrap();
    assert_eq!(
        guard(&c, &r, &session).unwrap_err(),
        "PATROL_POLICY_CHANGED_NOT_SENT"
    );
    assert!(c.store.watch_reply(&id).unwrap().is_none());
}
#[test]
fn requests_unknown_receipts_and_read_errors_fail_closed() {
    let (_t, c) = fixture();
    let sends = Cell::new(0);
    let notices = RefCell::new(vec![]);
    let mut o = idle();
    o.pending = true;
    for n in 100..104 {
        step(&c, n, o.clone(), &sends, &notices);
    }
    evaluate(
        &c,
        105 * MINUTE,
        &|_| Err("FICTIONAL_READ_FAILED".into()),
        &|_, _, _| panic!("must not send"),
        &|_, _, _| panic!("must not notify"),
    )
    .unwrap();
    assert_eq!(sends.get(), 0);
    assert_eq!(
        c.store.patrol_history(false).unwrap()[0]["decision"],
        "读取失败"
    );
    assert!(!blockers::chat(ROOT,"Root",&json!({"replies":[{"status":"UNKNOWN"}]})).is_empty());
    assert!(!blockers::chat(ROOT,"Root",&json!({"asyncQuestions":[{"responseSent":false}]})).is_empty());
}
#[test]
fn executor_rearms_but_hourly_limit_still_caps_two_wakes() {
    let (_t, c) = fixture();
    let sends = Cell::new(0);
    let notices = RefCell::new(vec![]);
    for n in [100, 101, 102, 103, 104, 105, 106, 107] {
        let mut o = idle();
        if n == 102 || n == 105 {
            o.running = vec!["executor".into()];
        }
        step(&c, n, o, &sends, &notices);
    }
    assert_eq!(sends.get(), 2);
    assert!(c
        .store
        .patrol_history(false)
        .unwrap()
        .iter()
        .any(|v| v["errorCode"] == "HOURLY_LIMIT"));
}
#[test]
fn crash_after_intent_and_missing_receipt_never_resends_after_reopen() {
    let (t, c) = fixture();
    let sends = Cell::new(0);
    let notices = RefCell::new(vec![]);
    step(&c, 100, idle(), &sends, &notices);
    let crash = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        evaluate(
            &c,
            101 * MINUTE,
            &|_| Ok(idle()),
            &|_, _, _| panic!("fictional crash after journal"),
            &|_, _, _| Ok(()),
        )
    }));
    assert!(crash.is_err());
    let id = load(&c).unwrap().1.state.wake.unwrap().id;
    drop(c);
    let c = RouterCore {
        store: Arc::new(crate::RouterStore::open_at(t.path().join("router.db")).unwrap()),
        session: Arc::new(Mutex::new(Default::default())),
    };
    for n in [102, 131, 132] {
        step(&c, n, idle(), &sends, &notices);
    }
    assert_eq!(sends.get(), 0);
    let w = load(&c).unwrap().1.state.wake.unwrap();
    assert_eq!(w.id, id);
    assert_eq!(w.status, "UNKNOWN");
}
#[test]
fn followup_deadline_is_not_delayed_by_a_long_configured_interval() {
    let (_t, c) = fixture();
    let sends = Cell::new(0);
    let notices = RefCell::new(vec![]);
    step(&c, 100, idle(), &sends, &notices);
    step(&c, 101, idle(), &sends, &notices);
    let (rev, mut d) = load(&c).unwrap();
    d.config.as_mut().unwrap().interval_minutes = 180;
    save(&c, rev, &d, None).unwrap();
    step(&c, 131, idle(), &sends, &notices);
    assert_eq!(notices.borrow().len(), 1);
    step(&c, 132, idle(), &sends, &notices);
    assert_eq!(notices.borrow().len(), 1);
}
#[test]
fn disabled_and_invalid_configuration_never_touch_a_provider() {
    let (_t, c) = fixture();
    let (rev, mut d) = load(&c).unwrap();
    d.enabled = false;
    save(&c, rev, &d, None).unwrap();
    evaluate(
        &c,
        100 * MINUTE,
        &|_| panic!("disabled read"),
        &|_, _, _| panic!("disabled send"),
        &|_, _, _| panic!("disabled notification"),
    )
    .unwrap();
    let cfg: Config = serde_json::from_value(
        json!({"rootThreadId":ROOT,"zoneIds":["00000000-0000-4000-8000-000000000002"]}),
    )
    .unwrap();
    assert_eq!(cfg.interval_minutes, 30);
    assert_eq!(cfg.quiet_minutes, 10);
    cfg.validate().unwrap();
    let mut bad = cfg;
    bad.root_thread_id = "claude_code:fake".into();
    assert!(bad.validate().is_err());
    assert!(!stop_line("稍后处理\n【停：等用户】不在第一行"));
}
#[test]
fn owner_form_replay_stale_revision_and_unknown_wake_are_fenced() {
 let (_t,c)=fixture();
 let revision=load(&c).unwrap().0;
 let request=OwnerChange{request_id:uuid::Uuid::new_v4().to_string(),revision,enabled:false,config:None};
 change(&c,request.clone()).unwrap();
 assert_eq!(load(&c).unwrap().0,revision+1);
 change(&c,request.clone()).unwrap();
 assert_eq!(load(&c).unwrap().0,revision+1);
 let mut conflict=request.clone();conflict.enabled=true;
 assert_eq!(change(&c,conflict).unwrap_err(),"PATROL_REQUEST_CONFLICT");
 let mut stale=request;stale.request_id=uuid::Uuid::new_v4().to_string();
 assert_eq!(change(&c,stale).unwrap_err(),"PATROL_STATE_CHANGED");
 let (rev,mut d)=load(&c).unwrap();d.enabled=true;
 d.state.wake=Some(Wake{id:"uncertain".into(),status:"UNKNOWN".into(),..Default::default()});d.state.hour_wakes=vec![100*MINUTE];
 save(&c,rev,&d,None).unwrap();
 let mut busy=idle();busy.running=vec!["another-worker".into()];
 let sends=Cell::new(0);let notices=RefCell::new(vec![]);step(&c,101,busy,&sends,&notices);
 let state=load(&c).unwrap().1.state;
 assert_eq!(state.wake.unwrap().id,"uncertain");assert_eq!(state.hour_wakes.len(),1);assert_eq!(sends.get(),0);
}
#[test]
fn selected_seat_follows_codex_and_pauses_without_discarding_old_wake() {
 let (_t,c)=fixture();
 let watch=router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
 c.store.enable_codex_watch(ROOT,"First manager","D:/patrol-fictional",&watch).unwrap();
 let zone=c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Seat fixture","managerId":ROOT})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
 let cfg=Config{chain_root:None,root_thread_id:ROOT.into(),root_zone_id:Some(zone.clone()),wake_zone_ids:Vec::new(),zone_ids:vec![zone.clone()],interval_minutes:30,quiet_minutes:10,blocked_alert_minutes:30};
 let (_,mut doc)=load(&c).unwrap();doc.state.wake=None;doc.config=Some(cfg.clone());
 let rev=load(&c).unwrap().0;save(&c,rev,&doc,None).unwrap();
 let new=uuid::Uuid::new_v4().to_string();c.store.enable_codex_watch(&new,"Next manager","D:/patrol-fictional",&watch).unwrap();
 let z=c.store.management_zones().unwrap()["zones"][0].clone();
 c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"APPOINT","zoneId":zone,"revision":z["revision"],"managerId":new})).unwrap()).unwrap();
 assert_eq!(resolve(&c,&cfg,&[]).unwrap().0.root_thread_id,new);
 let wake=Wake{id:"original".into(),status:"UNKNOWN".into(),..Default::default()};
 assert_eq!(resolve(&c,&cfg,&[&wake]).err().unwrap(),"PATROL_HANDOVER_EXISTING_WAKE");
 let (rev,mut d)=load(&c).unwrap();d.state.wake=Some(wake);save(&c,rev,&d,None).unwrap();
 assert_eq!(status(&c).unwrap()["actualState"],"PAUSED");
 let off=OwnerChange{request_id:uuid::Uuid::new_v4().to_string(),revision:load(&c).unwrap().0,enabled:false,config:None};
 change(&c,off).unwrap();assert_eq!(load(&c).unwrap().1.state.wake.unwrap().id,"original");
}

#[test]
fn idle_member_question_wakes_root_and_alerts_once_after_threshold(){
 let (_t,c)=fixture();let sends=Cell::new(0);let notices=RefCell::new(vec![]);
 let mut o=idle();o.last_activity=60*MINUTE;o.pending=true;o.blockers=vec![Blocker::new("member-exact","执行线 A","QUESTION","question-original","请选择 A 或 B")];
 step(&c,100,o.clone(),&sends,&notices);assert_eq!(sends.get(),1);assert!(notices.borrow().is_empty());
 step(&c,130,o.clone(),&sends,&notices);step(&c,131,o.clone(),&sends,&notices);assert_eq!(sends.get(),1);
 let rows=c.store.patrol_history(true).unwrap();assert_eq!(rows.iter().filter(|r|r["kind"]=="BLOCKED").count(),1);
 assert!(blockers::wake_message(ROOT,&o.blockers).contains("member-exact 挂着 提问卡"));assert!(!blockers::wake_message(ROOT,&o.blockers).contains("请选择"));
 assert_eq!(status(&c).unwrap()["blockers"][0]["identity"],"question-original");
}
#[test]
fn root_question_never_wakes_and_new_blocker_has_distinct_one_shot_alert(){
 let (_t,c)=fixture();let sends=Cell::new(0);let notices=RefCell::new(vec![]);let mut o=idle();o.pending=true;o.blockers=vec![Blocker::new(ROOT,"Root","QUESTION","first","原提问")];
 step(&c,100,o.clone(),&sends,&notices);step(&c,130,o.clone(),&sends,&notices);step(&c,131,o.clone(),&sends,&notices);assert_eq!(sends.get(),0);assert_eq!(notices.borrow().len(),1);
 o.blockers[0].identity="second".into();step(&c,132,o.clone(),&sends,&notices);step(&c,162,o,&sends,&notices);assert_eq!(notices.borrow().len(),2);assert_eq!(sends.get(),0);
}
#[test]
fn active_goal_is_not_a_question_and_three_failed_reads_alert_once(){
 let chat=json!({"goal":{"status":"active"},"requests":[],"asyncQuestions":[],"watch":{"snapshot":{"state":"IDLE"}}});assert!(blockers::chat(ROOT,"Root",&chat).is_empty());
 let (_t,c)=fixture();let notices=RefCell::new(vec![]);
 for n in [100,101,102,103]{evaluate(&c,n*MINUTE,&|_|Err("PATROL_BACKEND_BUSY".into()),&|_,_,_|panic!("must not send on read failure"),&|_,body,_|{notices.borrow_mut().push(body.to_owned());Ok(())}).unwrap();}
 assert_eq!(notices.borrow().len(),1);assert_eq!(load(&c).unwrap().1.state.read_error_streak,4);
}

#[test]
fn blocker_deadline_does_not_wait_for_a_long_patrol_interval(){
 let (_t,c)=fixture();let sends=Cell::new(0);let notices=RefCell::new(vec![]);let mut o=idle();o.pending=true;o.blockers=vec![Blocker::new(ROOT,"Root","QUESTION","exact","请选择")];
 step(&c,100,o.clone(),&sends,&notices);let(rev,mut d)=load(&c).unwrap();d.config.as_mut().unwrap().interval_minutes=180;save(&c,rev,&d,None).unwrap();
 step(&c,130,o,&sends,&notices);assert_eq!(notices.borrow().len(),1);assert_eq!(sends.get(),0);
}

#[test]
fn undelivered_question_alerts_once_even_when_patrol_is_disabled(){
 let(t,c)=fixture();let cwd=t.path().to_string_lossy().to_string();let pair=c.store.create_claude_connection().unwrap();let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();
 c.store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:cwd.clone(),version:"2.1.317".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();
 c.store.enable_codex_watch(ROOT,"Root fixture",&cwd,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
 let zone=c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Notice fixture","managerId":format!("claude_code:{sid}")})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
 c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"ADD","zoneId":zone,"revision":1,"threadId":ROOT,"generation":1})).unwrap()).unwrap();
 c.store.observe_codex_notices(ROOT,1,&cwd,"turn","completed",None,None,&[router_core::store::codex_notices::Question{request_id:"exact-question".into(),turn_id:"turn".into(),kind:"USER_INPUT".into()}]).unwrap();
 c.store.notice_question_summary(ROOT,1,"exact-question","请选择方案").unwrap();let(rev,mut d)=load(&c).unwrap();d.enabled=false;save(&c,rev,&d,None).unwrap();
 // Undelivered Claude manager notices must actively alert the user once (not stay silent STATUS_ONLY).
 let calls=RefCell::new(Vec::<(String,String,String)>::new());
 let notify=|title:&str,body:&str,key:&str|->Result<(),String>{calls.borrow_mut().push((title.into(),body.into(),key.into()));Ok(())};
 blockers::notice_alerts(&c,now()+61000,&notify).unwrap();blockers::notice_alerts(&c,now()+120000,&notify).unwrap();
 let alerts=c.store.patrol_history(true).unwrap();
 assert_eq!(alerts.iter().filter(|v|v["kind"]=="UNDELIVERED_QUESTION"&&v["requestId"]=="exact-question"&&v["desktopDelivery"]=="ACCEPTED_BY_OS").count(),1);
 assert_eq!(calls.borrow().len(),1);
 assert_eq!(status(&c).unwrap()["undeliveredQuestions"][0]["requestId"],"exact-question");assert_eq!(status(&c).unwrap()["blockers"][0]["kind"],"UNDELIVERED_QUESTION");
 c.store.publish_management_event(ROOT,1,"done-offline","TURN_RESULT","completed",None,now()-61000).unwrap();
 c.store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance,sequence:2,cwd:cwd.clone(),version:"2.1.317".into(),kind:"SESSION_END".into(),turn_id:None,text:None,completed_at:None}).unwrap();
 blockers::notice_alerts(&c,now(),&notify).unwrap();blockers::notice_alerts(&c,now()+1000,&notify).unwrap();
 let alerts=c.store.patrol_history(true).unwrap();
 assert_eq!(alerts.iter().filter(|v|v["kind"]=="UNDELIVERED_NOTICE"&&v["turnId"]=="done-offline"&&v["desktopDelivery"]=="ACCEPTED_BY_OS"&&v["blocker"]=="CLAUDE_SESSION_LEASE_EXPIRED").count(),1);
 assert_eq!(calls.borrow().len(),2);
 let view=status(&c).unwrap();
 assert!(view["undeliveredNotices"].as_array().unwrap().iter().any(|v|v["turnId"]=="done-offline"&&v["receiverId"]==format!("claude_code:{sid}")));
}

#[test]
fn offline_claude_manager_lease_expired_alerts_user_once_per_epoch_and_respects_wake_grace(){
 let(t,c)=fixture();let cwd=t.path().to_string_lossy().to_string();
 let pair=c.store.create_claude_connection().unwrap();
 let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();
 c.store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:cwd.clone(),version:"2.1.352".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();
 c.store.enable_codex_watch(ROOT,"Sub PM",&cwd,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
 let top_zone=c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Top Claude","managerId":format!("claude_code:{sid}")})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
 let sub_zone=c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Sub Zone","managerId":ROOT})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
 c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"REPORTING","zoneId":sub_zone,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":top_zone})).unwrap()).unwrap();
 c.store.ingest_claude_event(&pair.token,&router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance,sequence:2,cwd:cwd.clone(),version:"2.1.352".into(),kind:"SESSION_END".into(),turn_id:None,text:None,completed_at:None}).unwrap();
 let checked=c.store.claude_session(&sid).unwrap().checked_at;
 let calls=RefCell::new(Vec::<String>::new());
 let notify=|title:&str,body:&str,_:&str|->Result<(),String>{calls.borrow_mut().push(format!("{title}:{body}"));Ok(())};
 // Under 5 minutes offline -> no alert yet.
 blockers::notice_alerts(&c,checked+60_000,&notify).unwrap();
 assert!(calls.borrow().is_empty());
 // Past 5 minutes offline -> alerts user once for this offline epoch.
 blockers::notice_alerts(&c,checked+6*60_000,&notify).unwrap();
 blockers::notice_alerts(&c,checked+7*60_000,&notify).unwrap();
 assert_eq!(calls.borrow().len(),1);
 assert!(calls.borrow()[0].contains("CLAUDE_SESSION_LEASE_EXPIRED"));
 let alerts=c.store.patrol_history(true).unwrap();
 assert_eq!(alerts.iter().filter(|v|v["kind"]=="MANAGER_LEASE_EXPIRED"&&v["desktopDelivery"]=="ACCEPTED_BY_OS").count(),1);
}

#[test]
fn multi_pm_patrol_wakes_each_configured_zone_manager_independently() {
    let (t, c) = fixture();
    let cwd = t.path().to_string_lossy().to_string();
    let pm_a_native = uuid::Uuid::new_v4().to_string();
    let pm_b_native = uuid::Uuid::new_v4().to_string();
    let pm_a = format!("antigravity:{pm_a_native}");
    let pm_b = format!("antigravity:{pm_b_native}");
    for (tid, native_id, label) in [(&pm_a, &pm_a_native, "AGY PM"), (&pm_b, &pm_b_native, "AGY Art PM")] {
        c.store
            .enable_codex_watch(
                tid,
                label,
                &cwd,
                &router_core::store::codex_watch::WatchSnapshot {
                    state: "IDLE".into(),
                    turn_id: Some("turn-0".into()),
                    item_id: None,
                    text: String::new(),
                },
            )
            .unwrap();
        c.store
            .register_managed_conversation(&router_core::store::managed_conversations::ManagedConversation {
                thread_id: tid.clone(),
                native_id: native_id.clone(),
                provider: "ANTIGRAVITY".into(),
                cwd: cwd.clone(),
                epoch: "fixture".into(),
                configuration: json!({}),
            })
            .unwrap();
    }
    let z1 = c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"AGY执行区","managerId":pm_a})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
    let z2 = c.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"AGY美术区","managerId":pm_b})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
    configure(
        &c,
        Some(Config {
            chain_root:None,
            root_thread_id: String::new(),
            root_zone_id: None,
            wake_zone_ids: vec![z1.clone(), z2.clone()],
            zone_ids: vec![z1.clone(), z2.clone()],
            interval_minutes: 30,
            quiet_minutes: 10,
            blocked_alert_minutes: 30,
        }),
        true,
    )
    .unwrap();
    let st = status(&c).unwrap();
    assert_eq!(st["actualState"], "ON");
    assert_eq!(st["resolvedRootThreadId"], pm_a);
    assert_eq!(st["resolvedRootThreadIds"], json!([pm_a, pm_b]));

    let sent_targets = RefCell::new(Vec::<(String, String)>::new());
    let notices = RefCell::new(Vec::<String>::new());
    let mut o = idle();
    o.last_activity = 80 * MINUTE;
    o.roots = vec![
        RootTarget { thread_id: pm_a.clone(), turn: Some("turn-a".into()), generation: 1, first_line: String::new() },
        RootTarget { thread_id: pm_b.clone(), turn: Some("turn-b".into()), generation: 1, first_line: String::new() },
    ];
    evaluate(
        &c,
        100 * MINUTE,
        &|_| Ok(o.clone()),
        &|cfg, _obs, id| {
            sent_targets.borrow_mut().push((cfg.root_thread_id.clone(), id.to_string()));
            Ok(json!({"status":"SENT","turnId":"woke-turn"}))
        },
        &|_, body, _| { notices.borrow_mut().push(body.to_owned()); Ok(()) },
    )
    .unwrap();
    let targets = sent_targets.borrow();
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].0, pm_a);
    assert_eq!(targets[1].0, pm_b);
    assert_ne!(targets[0].1, targets[1].1);
    let (_, doc) = load(&c).unwrap();
    assert_eq!(doc.state.hour_wakes.len(), 1);
    assert_eq!(doc.state.wake.as_ref().unwrap().thread_id.as_deref(), Some(pm_a.as_str()));
    assert_eq!(doc.state.extra_wakes.len(), 1);
    assert_eq!(doc.state.extra_wakes[0].thread_id.as_deref(), Some(pm_b.as_str()));
    drop(targets);

    // Clear wakes and verify that if pm_a has a stop marker, pm_a alerts and is skipped while pm_b still wakes.
    let (rev, mut doc) = load(&c).unwrap();
    doc.state.clear_wakes();
    doc.state.idle_since = None;
    save(&c, rev, &doc, None).unwrap();
    sent_targets.borrow_mut().clear();
    let mut o2 = o.clone();
    o2.roots[0].first_line = "【停：等用户】等定方案".into();
    evaluate(
        &c,
        140 * MINUTE,
        &|_| Ok(o2.clone()),
        &|cfg, _obs, id| {
            sent_targets.borrow_mut().push((cfg.root_thread_id.clone(), id.to_string()));
            Ok(json!({"status":"SENT","turnId":"woke-b"}))
        },
        &|_, body, _| { notices.borrow_mut().push(body.to_owned()); Ok(()) },
    )
    .unwrap();
    assert_eq!(notices.borrow().len(), 1);
    assert_eq!(sent_targets.borrow().len(), 1);
    assert_eq!(sent_targets.borrow()[0].0, pm_b);
}
