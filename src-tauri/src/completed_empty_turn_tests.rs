//! Exact fictional native peer: no owner chats, model prompts or global state.
use crate::host_application::{RouterCore, Session};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
const THREAD: &str = "fixture-empty-completed";
fn fixture(mode: &str, shared: bool) -> (tempfile::TempDir, RouterCore) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../runtime/item15-fixtures");
    std::fs::create_dir_all(&root).unwrap();
    let d = tempfile::tempdir_in(root).unwrap();
    let store = Arc::new(crate::RouterStore::open_at(d.path().join("router.db")).unwrap());
    store
        .enable_codex_watch(
            THREAD,
            "fixture",
            d.path().to_str().unwrap(),
            &router_core::store::codex_watch::WatchSnapshot {
                state: "IDLE".into(),
                turn_id: None,
                item_id: None,
                text: String::new(),
            },
        )
        .unwrap();
    let script = r#"const fs=require('node:fs'),rl=require('node:readline').createInterface({input:process.stdin}),root=process.argv[1],mode=process.argv[2];let resumed=false;rl.on('line',line=>{const r=JSON.parse(line);if(r.id===undefined)return;fs.appendFileSync(root+'/rpc.jsonl',JSON.stringify(r)+'\n');let result={};const thread={id:'fixture-empty-completed',cwd:root,status:{type:mode==='ACTIVE'||mode==='RACE_ACTIVE'&&resumed?'active':mode==='COLD'?'notLoaded':mode==='UNKNOWN'?'unknown':'idle'}};if(r.method==='thread/read'||r.method==='thread/resume'){if(r.method==='thread/resume'){resumed=true;if(mode==='LOCKED'){process.stdout.write(JSON.stringify({id:r.id,error:{code:-32600,message:'owned by another application'}})+'\n');return;}}result={thread};}else if(r.method==='thread/turns/list')result={data:[{id:mode==='RACE_TURN'&&resumed?'newer-turn':'completed-empty',status:mode==='INTERRUPTED'?'interrupted':'completed',itemsView:'notLoaded'}],nextCursor:null};else if(r.method==='thread/items/list')result={data:[],nextCursor:null};else if(r.method==='thread/goal/get')result={goal:null};else if(r.method==='turn/start')result={turn:{id:'new-fictional-turn'}};else if(r.method!=='initialize'){process.stdout.write(JSON.stringify({id:r.id,error:{code:-32600,message:'Unexpected '+r.method}})+'\n');return;}process.stdout.write(JSON.stringify({id:r.id,result})+'\n');});"#;
    let mut command = std::process::Command::new("node");
    command.args(["-e", script]).arg(d.path()).arg(mode);
    let listener: Arc<dyn Fn(&Value) + Send + Sync> = Arc::new(|_| {});
    let mut adapter = if shared {
        crate::codex::adapter::CodexAdapter::start_shared_validation(command, listener).unwrap()
    } else {
        crate::codex::adapter::CodexAdapter::start_command_validation(command, listener).unwrap()
    };
    adapter.initialize().unwrap();
    let core = RouterCore {
        store,
        
        session: Arc::new(Mutex::new(Session {
            adapter: Some(adapter),
            ..Default::default()
        })),
    };
    (d, core)
}
#[test]
fn shared_idle_completed_without_assistant_accepts_next_reviewed_send_once() {
    let (d, core) = fixture("IDLE", true);
    let view = serde_json::to_value(crate::watch_chat::state(&core, THREAD).unwrap()).unwrap();
    assert_eq!(view["latestTurn"]["confirmedTerminal"], true);
    assert_eq!(view["latestTurn"]["confirmationSource"], "SHARED_IDLE_READ");
    assert_eq!(view["watch"]["snapshot"]["state"], "RESULT_PENDING");
    assert!(view["publicMessages"].as_array().unwrap().is_empty());
    let command = || crate::watch_chat::ChatCommand::Send {
        thread_id: THREAD.into(),
        id: "00000000-0000-4000-8000-000000000015".into(),
        generation: 1,
        source_sequence: None,
        expected_turn_id: Some("completed-empty".into()),
        mode: "SEND".into(),
        queue_requested: false,
        text: "fictional isolated transport check".into(),
        options: Default::default(),
    };
    let result = crate::watch_chat::command(&core, command()).unwrap();
    assert_eq!(result["status"], "SENT");
    assert_eq!(result["turnId"], "new-fictional-turn");
    let duplicate = crate::watch_chat::command(&core, command()).unwrap();
    assert_eq!(duplicate["id"], result["id"]);
    let requests = std::fs::read_to_string(d.path().join("rpc.jsonl")).unwrap();
    assert_eq!(
        requests
            .lines()
            .filter(|r| serde_json::from_str::<Value>(r).unwrap()["method"] == "turn/start")
            .count(),
        1
    );
    core.shutdown_owned_adapter();
}
#[test]
fn persisted_cold_active_unknown_and_nonshared_never_become_confirmed() {
    for (mode, shared) in [
        ("COLD", true),
        ("ACTIVE", true),
        ("UNKNOWN", true),
        ("INTERRUPTED", false),
        ("IDLE", false),
    ] {
        let (d, core) = fixture(mode, shared);
        let view = serde_json::to_value(crate::watch_chat::state(&core, THREAD).unwrap()).unwrap();
        assert_eq!(
            view["latestTurn"]["confirmedTerminal"], false,
            "{mode}/{shared}"
        );
        let requests = std::fs::read_to_string(d.path().join("rpc.jsonl")).unwrap();
        assert!(!requests
            .lines()
            .any(|r| serde_json::from_str::<Value>(r).unwrap()["method"] == "turn/start"));
        core.shutdown_owned_adapter();
    }
}
#[test]
fn terminal_reconcile_preserves_newer_owned_turn_and_exact_identity() {
    let (d, core) = fixture("IDLE", true);
    let mut session = core.session.lock().unwrap();
    let adapter = session.adapter.as_mut().unwrap();
    adapter
        .subscribe_shared_thread(THREAD, d.path().to_str().unwrap())
        .unwrap();
    let metadata = json!({"id":THREAD,"cwd":d.path().to_str().unwrap(),"status":{"type":"idle"}});
    let turn = json!({"id":"completed-empty","status":"completed"});
    assert!(!adapter.reconcile_shared_idle_terminal(
        "other",
        d.path().to_str().unwrap(),
        &metadata,
        &turn
    ));
    assert!(!adapter.reconcile_shared_idle_terminal(THREAD, "wrong-cwd", &metadata, &turn));
    adapter.mark_turn_started(THREAD, "newer");
    assert!(!adapter.reconcile_shared_idle_terminal(
        THREAD,
        d.path().to_str().unwrap(),
        &metadata,
        &turn
    ));
    assert_eq!(adapter.active_turn_id(THREAD).as_deref(), Some("newer"));
    assert!(adapter
        .terminal_turn_status(THREAD, "completed-empty")
        .is_none());
    drop(session);
    core.shutdown_owned_adapter();
}

#[test]
fn nonshared_completed_send_acquires_writer_without_faking_terminal_receipt() {
    let (d,core)=fixture("IDLE",false);
    let view=serde_json::to_value(crate::watch_chat::state(&core,THREAD).unwrap()).unwrap();
    assert_eq!(view["latestTurn"]["confirmedTerminal"],false);
    let result=crate::watch_chat::command(&core,crate::watch_chat::ChatCommand::Send{
        thread_id:THREAD.into(),id:"00000000-0000-4000-8000-000000000016".into(),generation:1,source_sequence:None,expected_turn_id:Some("completed-empty".into()),mode:"SEND".into(),queue_requested:false,text:"fictional next instruction".into(),options:Default::default()
    }).unwrap();
    assert_eq!(result["status"],"SENT");
    let rows:Vec<Value>=std::fs::read_to_string(d.path().join("rpc.jsonl")).unwrap().lines().map(|r|serde_json::from_str(r).unwrap()).collect();
    let resume=rows.iter().position(|r|r["method"]=="thread/resume").unwrap();
    let send=rows.iter().position(|r|r["method"]=="turn/start").unwrap();
    assert!(resume<send);
    assert!(rows[resume+1..send].iter().any(|r|r["method"]=="thread/turns/list"));
    assert!(core.session.lock().unwrap().adapter.as_ref().unwrap().terminal_turn_status(THREAD,"completed-empty").is_none());
    core.shutdown_owned_adapter();
}
#[test]
fn nonshared_completed_send_preserves_writer_conflicts_and_turn_races() {
    for mode in ["LOCKED","RACE_ACTIVE","RACE_TURN","ACTIVE","UNKNOWN","INTERRUPTED"] {
        let (d,core)=fixture(mode,false);
        let result=crate::watch_chat::command(&core,crate::watch_chat::ChatCommand::Send{
            thread_id:THREAD.into(),id:"00000000-0000-4000-8000-000000000017".into(),generation:1,source_sequence:None,expected_turn_id:Some("completed-empty".into()),mode:"SEND".into(),queue_requested:false,text:"fictional next instruction".into(),options:Default::default()
        });
        if let Ok(value)=result {assert_ne!(value["status"],"SENT","{mode}");}
        let requests=std::fs::read_to_string(d.path().join("rpc.jsonl")).unwrap();
        assert!(!requests.lines().any(|r|serde_json::from_str::<Value>(r).unwrap()["method"]=="turn/start"),"{mode}");
        core.shutdown_owned_adapter();
    }
}

#[test]fn local_owner_send_captures_idle_anchor_once_and_replay_keeps_original(){
 let(d,core)=fixture("IDLE",true);let request=uuid::Uuid::new_v4().to_string();let input=json!({"action":"SEND","threadId":THREAD,"generation":1,"mode":"SEND","text":"fictional owner delivery"});
 let first=crate::conversation_control::command(&core,&request,input.clone()).unwrap();assert_eq!(first["status"],"SENT");assert_eq!(core.store.registered_codex_watch(THREAD).unwrap().snapshot.state,"RUNNING");assert_eq!(first["expectedTurnId"],"completed-empty");assert_eq!(crate::conversation_control::command(&core,&request,input.clone()).unwrap(),first);
 let mut changed=input;changed["text"]=json!("different");assert!(crate::conversation_control::command(&core,&request,changed).is_err());
 assert_eq!(std::fs::read_to_string(d.path().join("rpc.jsonl")).unwrap().lines().filter(|line|serde_json::from_str::<Value>(line).unwrap()["method"]=="turn/start").count(),1);core.shutdown_owned_adapter();
}
#[test]fn local_fallback_can_send_idle_without_queue_and_busy_remains_not_sent(){
 for mode in ["IDLE","ACTIVE"]{let(d,core)=fixture(mode,true);let id=uuid::Uuid::new_v4().to_string();let input=json!({"action":"SEND_FALLBACK","threadId":THREAD,"text":"fictional idle fallback","queueRequested":false,"priorMcp":{"phase":"READ_ONLY_FAILED","prepareAttempts":0,"executeAttempts":0,"actionId":null}});
 let result=crate::conversation_control::command(&core,&id,input).unwrap();assert_eq!(result["status"],if mode=="IDLE"{"SENT"}else{"NOT_SENT"});let writes=std::fs::read_to_string(d.path().join("rpc.jsonl")).unwrap().lines().filter(|line|serde_json::from_str::<Value>(line).unwrap()["method"]=="turn/start").count();assert_eq!(writes,if mode=="IDLE"{1}else{0});core.shutdown_owned_adapter();}
}
#[test]fn verified_live_read_replaces_stale_interrupted_management_snapshot(){
 let(_d,core)=fixture("IDLE",true);let mut old=core.store.codex_chat_context(THREAD).unwrap().snapshot;old.state="INTERRUPTED".into();old.turn_id=Some("obsolete".into());core.store.record_codex_watch(THREAD,1,&old).unwrap();
 let live=crate::watch_chat::state(&core,THREAD).unwrap();let saved=core.store.registered_codex_watch(THREAD).unwrap();assert_eq!(saved.snapshot.state,"RESULT_PENDING");assert_eq!(saved.snapshot.turn_id.as_deref(),Some("completed-empty"));assert_eq!(serde_json::to_value(live).unwrap()["watch"]["snapshot"]["state"],saved.snapshot.state);core.shutdown_owned_adapter();
}
