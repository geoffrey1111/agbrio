//! A fictional app that follows the published protocol and nothing more: it greets on its own
//! output stream, wants a sign-in first, describes models as options and asks before it writes.
use super::*;
use std::path::Path;

const AGENT: &str = r#"
const fs=require('fs'),dir=process.argv[2],flags=process.argv.slice(3);
const send=v=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',...v})+'\n');
const log=line=>fs.appendFileSync(dir+'/calls.txt',line+'\n');
const update=(sessionId,u)=>send({method:'session/update',params:{sessionId,update:u}});
const say=(id,text)=>update(id,{sessionUpdate:'agent_message_chunk',content:{type:'text',text}});
let model='small',mode='ask',asked;
const options=()=>[{id:'the-model',name:'Model',category:'model',type:'select',currentValue:model,options:[{group:'g',name:'G',options:[{value:'small',name:'Small'},{value:'large',name:'Large'}]}]},{id:'the-mode',name:'Mode',category:'mode',type:'select',currentValue:mode,options:[{value:'ask',name:'Ask'},{value:'auto',name:'Auto'}]}];
process.stdout.write('Welcome to the fictional agent\n');log('start');
require('readline').createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line),p=r.params||{},ok=result=>send({id:r.id,result});
 if(r.method)log(r.method+(p.value?' '+p.configId+'='+p.value:''));
 if(r.method==='initialize')return ok({protocolVersion:1,authMethods:[{id:'login',name:'Log in'}],agentCapabilities:{loadSession:!flags.includes('no-load'),sessionCapabilities:{close:{}}}});
 if(r.method==='session/new'){if(!fs.existsSync(dir+'/signed-in'))return send({id:r.id,error:{code:-32000,message:'Authentication required'}});return ok({sessionId:'ses_1',configOptions:options()});}
 if(r.method==='session/load'){model='small';if(flags.includes('replay')){update(p.sessionId,{sessionUpdate:'user_message_chunk',content:{type:'text',text:'from the app'}});}return ok({configOptions:options()});}
 if(r.method==='session/set_config_option'){if(p.configId==='the-model')model=p.value;else mode=p.value;return ok({configOptions:options()});}
 if(r.method==='session/close')return ok({});
 if(r.method==='session/prompt'){
  const text=p.prompt[0].text;
  if(text==='write'){asked=r;return send({id:'ask-1',method:'session/request_permission',params:{sessionId:p.sessionId,options:[{optionId:'y',name:'Allow',kind:'allow_once'},{optionId:'n',name:'Reject',kind:'reject_once'}]}});}
  return setTimeout(()=>{say(p.sessionId,model+':'+text);ok({stopReason:'end_turn'});},text==='slow'?1500:100);
 }
 if(r.id==='ask-1'&&r.result){log('answer '+r.result.outcome.optionId);say(asked.params.sessionId,'done');send({id:asked.id,result:{stopReason:'end_turn'}});}
});
"#;
fn opencode() -> &'static AcpAgent {
    acp::by_id("OPENCODE").unwrap()
}
fn start(flags: &[&str]) -> (tempfile::TempDir, RouterCore) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("agent.cjs"), AGENT).unwrap();
    let mut args: Vec<String> = vec![dir.path().join("agent.cjs").to_string_lossy().into(), dir.path().to_string_lossy().into()];
    args.extend(flags.iter().map(|v| v.to_string()));
    TEST_LAUNCH.with(|v| *v.borrow_mut() = Some(("node".into(), args)));
    let core = RouterCore {
        store: Arc::new(RouterStore::open_at(dir.path().join("router.sqlite")).unwrap()),
        session: Arc::new(Mutex::new(Default::default())),
    };
    (dir, core)
}
fn sign_in(dir: &Path) {
    std::fs::write(dir.join("signed-in"), "").unwrap();
}
fn calls(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("calls.txt")).unwrap_or_default().lines().map(str::to_owned).collect()
}
fn create(core: &RouterCore, dir: &Path, model: Option<&str>) -> Result<String, String> {
    let request = uuid::Uuid::new_v4().to_string();
    let payload = json!({"requestId":request});
    core.store.claim_owner_conversation_creation(&request, &payload)?;
    create_empty(core, opencode(), &request, &dir.to_string_lossy(), model, None).map(|v| v["threadId"].as_str().unwrap().to_owned())
}
fn say(core: &RouterCore, key: &str, mode: &str, text: &str, options: ReplyOptions) -> Result<String, String> {
    let id = uuid::Uuid::new_v4().to_string();
    send(core, key, &id, 1, mode, text.into(), options, false).map(|_| id)
}
fn texts(core: &RouterCore, key: &str) -> Vec<String> {
    core.store.managed_public_history(key, None).unwrap()["messages"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap().to_owned()).collect()
}
fn settled(core: &RouterCore, id: &str) {
    let until = Instant::now() + Duration::from_secs(10);
    while core.store.watch_reply(id).unwrap().is_none_or(|r| r.status != "SENT") {
        assert!(Instant::now() < until, "{:?}", core.store.watch_reply(id));
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn another_app_takes_work_asks_first_and_hands_back_its_result() {
    let (dir, core) = start(&[]);
    // Signed out: said plainly, nothing recorded, and the next attempt starts the app afresh.
    assert_eq!(create(&core, dir.path(), None).unwrap_err(), "AGENT_LOGIN_REQUIRED");
    assert!(service(&core).unwrap().slot(opencode()).lock().unwrap().is_none());
    sign_in(dir.path());
    assert_eq!(create(&core, dir.path(), Some("huge")).unwrap_err(), "AGENT_OPTION_UNAVAILABLE");
    assert!(core.store.managed_conversation("opencode:ses_1").is_err());
    let key = create(&core, dir.path(), Some("large")).unwrap();
    assert_eq!(key, "opencode:ses_1");
    assert!(!calls(dir.path()).contains(&"authenticate".to_string()), "signing in stays in the app");
    let view = state(&core, &key).unwrap();
    assert_eq!((&view["provider"], &view["runtime"]["model"], &view["runtime"]["modelLabel"]), (&json!("OPENCODE"), &json!("large"), &json!("Large")));
    assert_eq!(view["sendCapabilities"]["steer"], false);
    let first = say(&core, &key, "SEND", "hello", Default::default()).unwrap();
    settled(&core, &first);
    assert_eq!(texts(&core, &key), ["hello", "large:hello"]);
    // The question waits for the owner; only the offered one-time answers are accepted.
    let write = say(&core, &key, "SEND", "write", Default::default()).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    let request = loop {
        let view = state(&core, &key).unwrap();
        if let Some(row) = view["requests"].as_array().and_then(|rows| rows.first()) { break row["requestId"].as_str().unwrap().to_owned(); }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10));
    };
    let answer = |decision: &str| command(&core, ChatCommand::Respond { thread_id: key.clone(), request_id: request.clone(), input: crate::host_application::MobileCodexResponseInput { revision: 1, decision: Some(decision.into()), answers: None } });
    assert!(answer("always").is_err());
    answer("y").unwrap();
    settled(&core, &write);
    assert!(calls(dir.path()).contains(&"answer y".to_string()));
}

#[test]
fn a_running_turn_is_never_interrupted_by_a_second_prompt() {
    let (dir, core) = start(&[]);
    sign_in(dir.path());
    let key = create(&core, dir.path(), None).unwrap();
    let slow = say(&core, &key, "SEND", "slow", Default::default()).unwrap();
    assert_eq!(say(&core, &key, "STEER", "now", Default::default()).unwrap_err(), "AGENT_STEER_UNSUPPORTED");
    assert_eq!(say(&core, &key, "SEND", "now", Default::default()).unwrap_err(), "ANTIGRAVITY_NATIVE_BUSY_OR_PERMISSION_PENDING");
    assert_eq!(calls(dir.path()).iter().filter(|c| *c == "session/prompt").count(), 1);
    let next = say(&core, &key, "QUEUE", "next", ReplyOptions { model: Some("large".into()), mode: Some("auto".into()), ..Default::default() }).unwrap();
    settled(&core, &slow);
    settled(&core, &next);
    assert_eq!(texts(&core, &key), ["slow", "small:slow", "next", "large:next"]);
    let list = command(&core, ChatCommand::Options { thread_id: key.clone() }).unwrap();
    assert_eq!(list["models"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect::<Vec<_>>(), ["small", "large"]);
    assert_eq!(list["modes"]["currentModeId"], "auto");
    assert_eq!(agent_models(&core, opencode()).unwrap()["models"][1]["displayName"], "Large");
}

#[test]
fn an_idle_app_is_closed_and_the_conversation_goes_on_where_it_was() {
    for (flags, kept) in [(&[][..], vec!["hello", "large:hello"]), (&["replay"][..], vec!["from the app"])] {
        let (dir, core) = start(flags);
        sign_in(dir.path());
        let key = create(&core, dir.path(), Some("large")).unwrap();
        settled(&core, &say(&core, &key, "SEND", "hello", Default::default()).unwrap());
        let until = Instant::now() + Duration::from_secs(5);
        while service(&core).unwrap().slot(opencode()).lock().unwrap().is_some() {
            unload_idle_sessions(&core, 0).unwrap();
            assert!(Instant::now() < until, "an idle app must not stay in memory");
            std::thread::sleep(Duration::from_millis(20));
        }
        // Reading never starts it again; the next task does, with the same model.
        assert_eq!(state(&core, &key).unwrap()["inputReady"], false);
        assert_eq!(calls(dir.path()).iter().filter(|c| *c == "start").count(), 1);
        settled(&core, &say(&core, &key, "SEND", "again", Default::default()).unwrap());
        assert_eq!(calls(dir.path()).iter().filter(|c| *c == "start").count(), 2);
        let now = texts(&core, &key);
        assert_eq!(now[..kept.len()], kept[..]);
        assert_eq!(now[now.len() - 2..], ["again", "large:again"]);
    }
}

#[test]
fn an_app_that_cannot_reopen_keeps_its_conversation_loaded_and_says_so_after_a_restart() {
    let (dir, core) = start(&["no-load"]);
    sign_in(dir.path());
    let key = create(&core, dir.path(), None).unwrap();
    settled(&core, &say(&core, &key, "SEND", "hello", Default::default()).unwrap());
    assert_eq!(unload_idle_sessions(&core, 0).unwrap()["remainingLoadedCount"], 1);
    *service(&core).unwrap().slot(opencode()).lock().unwrap() = None;
    assert_eq!(say(&core, &key, "SEND", "again", Default::default()).unwrap_err(), "AGENT_CANNOT_REOPEN");
    assert_eq!(texts(&core, &key), ["hello", "small:hello"]);
}

#[test]
fn another_app_can_lead_an_area_and_be_told_when_a_member_asks() {
    let (dir, core) = start(&[]);
    sign_in(dir.path());
    let key = create(&core, dir.path(), None).unwrap();
    let cwd = core.store.codex_chat_context(&key).unwrap().cwd;
    let member = uuid::Uuid::new_v4().to_string();
    core.store.enable_codex_watch(&member, "executor", &cwd, &WatchSnapshot { state: "IDLE".into(), turn_id: None, item_id: None, text: String::new() }).unwrap();
    let change = |value: Value| core.store.change_management_zone(&serde_json::from_value(value).unwrap()).unwrap();
    let zone = change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Led by another app","managerId":key}))["zoneId"].as_str().unwrap().to_owned();
    change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":member,"generation":1}));
    core.store.publish_management_event(&member, 1, "executor-turn", "QUESTION", "ACTION_REQUIRED", Some("exact-question"), now()).unwrap();
    let until = Instant::now() + Duration::from_secs(8);
    let reply = loop {
        let _ = notice_preflight(&core, &key, false);
        crate::management_zones::poll(&core.store, &core.session);
        if let Some(reply) = core.store.management_codex_deliveries().unwrap().into_iter().find_map(|r| r.2) { break reply; }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    };
    settled(&core, &reply);
    assert!(core.store.watch_reply(&reply).unwrap().unwrap().text.contains("exact-question"));
}

#[test]
fn an_app_the_owner_adds_must_answer_first_and_then_takes_work_like_the_others() {
    let _turn = crate::added_agents::test_turn();
    let (dir, core) = start(&[]);
    let node = |args: &[&std::ffi::OsStr]| { let mut cmd = Command::new("node"); cmd.args(args); cmd };
    speaks_acp(node(&[dir.path().join("agent.cjs").as_os_str(), dir.path().as_os_str()])).unwrap();
    assert_eq!(speaks_acp(node(&["-e".as_ref(), "console.log('hello')".as_ref()])).unwrap_err(), "ADDED_AGENT_NOT_ACP");
    assert_eq!(speaks_acp(Command::new(dir.path().join("missing.exe"))).unwrap_err(), "ADDED_AGENT_NOT_STARTED");
    sign_in(dir.path());
    let agent = acp::add("Fixture App", "node", &[]).unwrap();
    let request = uuid::Uuid::new_v4().to_string();
    core.store.claim_owner_conversation_creation(&request, &json!({"requestId":request})).unwrap();
    let key = create_empty(&core, agent, &request, &dir.path().to_string_lossy(), None, None).unwrap()["threadId"].as_str().unwrap().to_owned();
    assert_eq!(key, "added_Fixture_App:ses_1");
    let sent = say(&core, &key, "SEND", "hello", Default::default()).unwrap();
    settled(&core, &sent);
    assert_eq!(texts(&core, &key), ["hello", "small:hello"]);
    assert_eq!(state(&core, &key).unwrap()["provider"], json!("ADDED_Fixture_App"));
    // Taken off the list, it starts nothing new and its conversation can still be read.
    let gone = acp::add("Fixture App", "", &[]).unwrap();
    let_go(&core, gone);
    assert!(available(gone).is_err());
    assert_eq!(texts(&core, &key), ["hello", "small:hello"]);
}
