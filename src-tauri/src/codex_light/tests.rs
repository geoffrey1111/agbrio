//! Offline tests: a fake Desktop pipe and a scripted backend. No real Codex process or model.
use super::{
    hub::{host_request_id, parse_host_request_id, Config, Hub, TurnEvent, TurnTracker},
    ipc::{parse_version_table, versions_match, PeerPolicy, VALIDATED_VERSIONS},
    native_files::{Boundary, BoundaryKind},
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::ServerOptions,
    sync::mpsc,
};

const THREAD: &str = "11111111-1111-4111-8111-111111111111";

/// Answers like Codex for the few methods the routing needs, and logs every call.
const BACKEND_SCRIPT: &str = r#"
const fs=require('fs');const log=process.argv[2];const rollout=process.argv[3];const cwd=fs.existsSync(rollout+'.cwd')?fs.readFileSync(rollout+'.cwd','utf8'):'C:/project';let reads=0,mcpFresh=false,goalStatus='paused',replacementGoal=undefined;const loaded=new Set(['new-thread']);
require('readline').createInterface({input:process.stdin}).on('line',line=>{
 const m=JSON.parse(line);if(m.id===9&&m.result){fs.appendFileSync(log,'answer:'+m.result.decision+'\n');return process.stdout.write(JSON.stringify({method:'serverRequest/resolved',params:{threadId:'asks',requestId:9}})+'\n');}if(m.id===undefined)return;fs.appendFileSync(log,m.method+'\n');fs.appendFileSync(log+'.requests',JSON.stringify(m)+'\n');
  const reply=result=>process.stdout.write(JSON.stringify({id:m.id,result})+'\n');
 if(m.method==='initialize')return reply({});
 if(m.method==='app/installed'){if(fs.existsSync(rollout+'.fail-reload'))return process.stdout.write(JSON.stringify({id:m.id,error:{code:-32603,message:'fixture reload failed'}})+'\n');mcpFresh=true;return reply({});}
 if(m.method==='mcpServerStatus/list')return reply({data:[{name:'codex_apps',tools:{agbrio_cloud_starling_read_chat:{description:mcpFresh?'Use DeliveryHelp then SendConversationFallback only before any prepare/execute':'old catalog'}}}],nextCursor:null});

 if(m.method==='turn/start'&&m.params.threadId==='lost')return process.exit(1);
 if(m.method==='thread/read'&&m.params.threadId==='materializing'&&reads++<2)return process.stdout.write(JSON.stringify({id:m.id,error:{code:-32603,message:'failed to read thread: thread-store internal error: failed to read session metadata x: rollout at x is empty'}})+'\n');
 if(m.method==='thread/read'&&m.params.threadId==='never-written')return process.stdout.write(JSON.stringify({id:m.id,error:{code:-32603,message:'failed to read thread: rollout at x is empty'}})+'\n');
 if(m.method==='thread/read'&&m.params.threadId==='other-error')return process.stdout.write(JSON.stringify({id:m.id,error:{code:-32600,message:'no rollout found'}})+'\n');
 if(m.method==='thread/read'&&fs.existsSync(rollout+'.goal-replace'))return reply({thread:{id:m.params.threadId,cwd,path:rollout,status:{type:fs.existsSync(rollout+'.active')?'active':loaded.has(m.params.threadId)?'idle':'notLoaded'}}});
 if(m.method==='thread/read')return reply({thread:{id:m.params.threadId,cwd,path:rollout,status:{type:'notLoaded'},read:++reads}});
 if(fs.existsSync(rollout+'.goal-replace')&&m.method.startsWith('thread/goal/')){
  if(replacementGoal===undefined)replacementGoal={threadId:m.params.threadId,objective:'existing fixture goal',status:goalStatus,tokenBudget:null,tokensUsed:43,timeUsedSeconds:21,createdAt:1,updatedAt:2};
  if(m.method==='thread/goal/get')return reply({goal:replacementGoal});
  if(fs.existsSync(rollout+'.goal-replace-error'))return process.stdout.write(JSON.stringify({id:m.id,error:{code:-32603,message:'fixture uncertain stage'}})+'\n');
  if(m.params.origin!=='user')throw Error('replacement provenance missing');
  if(m.method==='thread/goal/clear'){replacementGoal=null;return reply({cleared:true});}
  if(m.params.objective){if(replacementGoal!==null||m.params.status!=='paused'||m.params.tokenBudget!==null)throw Error('replacement must clear then create paused unlimited');replacementGoal={threadId:m.params.threadId,objective:m.params.objective,status:'paused',tokenBudget:null,tokensUsed:0,timeUsedSeconds:0,createdAt:4,updatedAt:4};}
  else replacementGoal={...replacementGoal,status:m.params.status,updatedAt:3};
  return reply({goal:fs.existsSync(rollout+'.goal-replace-active-reply')?{...replacementGoal,status:'active'}:replacementGoal});
 }
 if(m.method==='thread/goal/get'){
  if(m.params.threadId==='new-thread')return reply({goal:null});
  const goal={threadId:m.params.threadId,objective:'existing fixture goal',status:fs.existsSync(rollout+'.goal-complete')?'complete':goalStatus,tokenBudget:null,createdAt:1,updatedAt:2};
  if(goal.status==='complete')process.stdout.write(JSON.stringify({method:'thread/goal/updated',params:{threadId:m.params.threadId,goal}})+'\n');return reply({goal});
 }
 if(m.method==='thread/goal/set'){
  goalStatus=m.params.status;
  const goal={threadId:m.params.threadId,objective:'existing fixture goal',status:m.params.status,tokenBudget:null,createdAt:1,updatedAt:3};reply({goal});
  if(fs.existsSync(rollout+'.goal-round')){
   process.stdout.write(JSON.stringify({method:'turn/started',params:{threadId:m.params.threadId,turn:{id:'goal-round',status:'inProgress'}}})+'\n');
   process.stdout.write(JSON.stringify({method:'turn/completed',params:{threadId:m.params.threadId,turn:{id:'goal-round',status:'completed'}}})+'\n');
  }return;
 }
 if(m.method==='thread/turns/list')return reply({data:[{id:'running-turn',status:fs.existsSync(rollout+'.active')?'inProgress':'interrupted'}],nextCursor:null});
 if(m.method==='thread/start')return reply({thread:{id:'new-thread',cwd,path:rollout}});
 if(m.method==='thread/unsubscribe'&&fs.existsSync(rollout+'.lost-empty-discard'))return process.stdout.write(JSON.stringify({id:m.id,error:{code:-32603,message:'fictional unsubscribe acknowledgement lost'}})+'\n');
 if(m.method==='thread/resume'&&fs.existsSync(rollout+'.slow')){
    const timer=setInterval(()=>{if(!fs.existsSync(rollout+'.finish'))return;clearInterval(timer);loaded.add(m.params.threadId);reply({thread:{id:m.params.threadId,cwd,path:rollout}});},15);return;
 }
 if(m.method==='thread/resume'&&m.params.threadId==='gone')return process.stdout.write(JSON.stringify({id:m.id,error:{code:-32600,message:'no rollout found'}})+'\n');
 if(m.method==='thread/resume'){loaded.add(m.params.threadId);return reply({thread:{id:m.params.threadId,cwd,path:rollout}});}
 if(m.method==='turn/start'&&!loaded.has(m.params.threadId))return process.stdout.write(JSON.stringify({id:m.id,error:{code:-32600,message:'thread not found: '+m.params.threadId}})+'\n');
 if(m.method==='turn/start'&&m.params.threadId==='asks'){reply({turn:{id:'backend-turn',status:'inProgress'}});return process.stdout.write(JSON.stringify({id:9,method:'item/commandExecution/requestApproval',params:{threadId:'asks',turnId:'backend-turn',itemId:'item'}})+'\n');}
 if(m.method==='turn/start'&&m.params.threadId==='finishes'){reply({turn:{id:'backend-turn',status:'inProgress'}});return process.stdout.write(JSON.stringify({method:'turn/completed',params:{threadId:'finishes',turn:{id:'backend-turn',status:'completed'}}})+'\n');}
 if(m.method==='turn/start')return reply({turn:{id:'backend-turn',status:'inProgress'}});
 return reply({ok:true});
});
"#;

struct Harness {
    hub: Arc<Hub>,
    outgoing: mpsc::UnboundedReceiver<Value>,
    pipe_log: Arc<Mutex<Vec<Value>>>,
    backend_log: PathBuf,
    rollout: PathBuf,
    home: tempfile::TempDir,
}

#[derive(Clone, Default)]
struct DesktopScript {
    owns: bool,
    state: Option<Value>,
    interrupted_turn: Option<String>,
    close_on_write: bool,
    patch_stream: bool,
}

async fn fake_desktop(pipe: String, script: DesktopScript, log: Arc<Mutex<Vec<Value>>>) {
    let mut server = ServerOptions::new().first_pipe_instance(true).create(&pipe).unwrap();
    tokio::spawn(async move {
        loop {
            if server.connect().await.is_err() {
                return;
            }
            let current = server;
            server = ServerOptions::new().create(&pipe).unwrap();
            let log = log.clone();
            let script = script.clone();
            tokio::spawn(async move {
                let (mut read, mut write) = tokio::io::split(current);
                loop {
                    let Ok(length) = read.read_u32_le().await else { return };
                    let mut body = vec![0_u8; length as usize];
                    if read.read_exact(&mut body).await.is_err() {
                        return;
                    }
                    let message: Value = serde_json::from_slice(&body).unwrap();
                    log.lock().unwrap().push(message.clone());
                    let method = message["method"].as_str().unwrap_or_default().to_owned();
                    let request_id = message["requestId"].clone();
                    let mut frames = Vec::new();
                    match method.as_str() {
                        "initialize" => frames.push(json!({"type":"response","requestId":request_id,"resultType":"success","method":method,"result":{"clientId":"light-1"}})),
                        "thread-owner-discovery" if script.owns => frames.push(json!({"type":"response","requestId":request_id,"resultType":"success","method":method,"handledByClientId":"owner-1","result":{}})),
                        "thread-owner-discovery" => frames.push(json!({"type":"response","requestId":request_id,"resultType":"error","error":"no-client-found"})),
                        "thread-stream-following-changed" => {
                            if message.pointer("/params/following") == Some(&json!(true)) {
                                if let Some(state) = &script.state {
                                    frames.push(json!({"type":"broadcast","method":"thread-stream-state-changed","sourceClientId":"owner-1","version":11,"params":{"conversationId":THREAD,"hostId":"local","change":{"type":"snapshot","revision":1,"conversationState":state}}}));
                                    if script.patch_stream{
                                        for revision in 2..=101{frames.push(json!({"type":"broadcast","method":"thread-stream-state-changed","sourceClientId":"owner-1","version":11,"params":{"conversationId":THREAD,"hostId":"local","change":{"type":"patches","baseRevision":revision-1,"revision":revision,"patches":[{"op":"replace","path":["turnHistory","history","entitiesByKey","turn:live","items",0,"text"],"value":"streaming output"}]}}}));}
                                        frames.push(json!({"type":"broadcast","method":"thread-stream-state-changed","sourceClientId":"owner-1","version":11,"params":{"conversationId":THREAD,"hostId":"local","change":{"type":"patches","baseRevision":101,"revision":102,"patches":[{"op":"add","path":["requests",0],"value":{"id":42,"method":"item/commandExecution/requestApproval","params":{"threadId":THREAD,"turnId":"live"}}}]}}}));
                                    }
                                }
                            }
                        }
                        m if m.starts_with("thread-follower-") => {
                            if script.close_on_write {
                                return;
                            }
                            let result = match m {
                                "thread-follower-interrupt-turn" => json!({"interruptedTurnId":script.interrupted_turn,"ok":true}),
                                _ => json!({"result":{"turn":{"id":"desktop-turn","status":"inProgress"}}}),
                            };
                            frames.push(json!({"type":"response","requestId":request_id,"resultType":"success","method":method,"handledByClientId":"owner-1","result":result}));
                        }
                        _ => {}
                    }
                    for frame in frames {
                        let body = frame.to_string().into_bytes();
                        if write.write_all(&(body.len() as u32).to_le_bytes()).await.is_err() || write.write_all(&body).await.is_err() {
                            return;
                        }
                    }
                }
            });
        }
    });
}

fn validated_versions() -> HashMap<String, u64> {
    VALIDATED_VERSIONS.iter().map(|(method, version)| ((*method).to_owned(), *version)).collect()
}

fn write_rollout(path: &Path, lines: &[Value]) {
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(path, text).unwrap();
}

async fn harness(script: DesktopScript, versions: HashMap<String, u64>) -> Harness {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join("thread-writer-locks")).unwrap();
    let rollout = home.path().join("rollout.jsonl");
    write_rollout(&rollout, &[json!({"type":"event_msg","payload":{"type":"task_complete","turn_id":"old-turn"}})]);
    let backend_log = home.path().join("backend.log");
    std::fs::write(&backend_log, "").unwrap();
    let script_path = home.path().join("backend.cjs");
    std::fs::write(&script_path, BACKEND_SCRIPT).unwrap();
    let pipe = format!(r"\\.\pipe\agbrio-light-test-{}", uuid::Uuid::new_v4());
    let pipe_log: Arc<Mutex<Vec<Value>>> = Arc::default();
    fake_desktop(pipe.clone(), script, pipe_log.clone()).await;
    let (out, outgoing) = mpsc::unbounded_channel();
    let (log, roll, source) = (backend_log.clone(), rollout.clone(), script_path);
    let config = Config {
        pipe,
        policy: PeerPolicy { verify: false, versions: Some(versions) },
        codex_home: home.path().to_path_buf(),
        backend_command: Box::new(move || {
            // The real launcher adds "app-server --stdio"; node ignores them after the script's own args.
            let mut command = Command::new("node");
            command.arg(&source).arg(&log).arg(&roll);
            command
        }),
        runtime_files: {
            let program = home.path().join("installed-version");
            Box::new(move |_| Some(program.clone()).into_iter().filter(|file| file.is_file()).collect())
        },
        idle_grace: Duration::ZERO,
        release_after_turn: Duration::ZERO,
    };
    Harness { hub: Hub::new(config, out), outgoing, pipe_log, backend_log, rollout, home }
}

impl Harness {
    async fn call(&self, method: &str, params: Value) -> Option<Value> {
        self.hub.clone().handle_request(json!(7), method.to_owned(), params).await
    }
    fn backend_calls(&self, method: &str) -> usize {
        std::fs::read_to_string(&self.backend_log).unwrap().lines().filter(|line| *line == method).count()
    }
    fn pipe_calls(&self, method: &str) -> Vec<Value> {
        self.pipe_log.lock().unwrap().iter().filter(|message| message["method"] == method).cloned().collect()
    }
    fn hold_lock(&self, thread: &str) -> std::fs::File {
        let file = std::fs::File::create(self.home.path().join("thread-writer-locks").join(format!("{thread}.lock"))).unwrap();
        file.try_lock().unwrap();
        file
    }
    async fn next_where(&mut self, predicate: impl Fn(&Value) -> bool) -> Value {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let message = self.outgoing.recv().await.expect("transport closed");
                if predicate(&message) {
                    return message;
                }
            }
        })
        .await
        .expect("expected message never arrived")
    }
}

const READ: fn() -> Value = || json!({"threadId":THREAD,"includeTurns":false});

#[tokio::test]
async fn failed_empty_creation_can_be_discarded_once_without_a_first_turn_or_replay(){
 let t=harness(DesktopScript::default(),validated_versions()).await;
 t.call("thread/start",json!({"cwd":"C:/project"})).await.unwrap();
 let reply=t.call("agbrio/creation/discard-empty",json!({"threadId":"new-thread"})).await.unwrap();assert_eq!(reply["result"]["discarded"],true);assert_eq!(t.backend_calls("thread/unsubscribe"),1);assert_eq!(t.backend_calls("turn/start"),0);
 let repeated=t.call("agbrio/creation/discard-empty",json!({"threadId":"new-thread"})).await.unwrap();assert!(repeated.get("error").is_some());assert_eq!(t.backend_calls("thread/unsubscribe"),1);
}
#[tokio::test]
async fn uncertain_empty_withdrawal_is_not_reoffered_by_a_repeat_or_the_idle_reaper(){
 let t=harness(DesktopScript::default(),validated_versions()).await;t.call("thread/start",json!({"cwd":"C:/project"})).await.unwrap();std::fs::write(t.rollout.with_extension("jsonl.lost-empty-discard"),"fixture").unwrap();
 let r=t.call("agbrio/creation/discard-empty",json!({"threadId":"new-thread"})).await.unwrap();assert!(r.get("error").is_some());let r=t.call("agbrio/creation/discard-empty",json!({"threadId":"new-thread"})).await.unwrap();assert!(r.get("error").is_some());assert_eq!(t.backend_calls("thread/unsubscribe"),1);
 let backend=t.hub.pinned_backend("new-thread").await.unwrap();backend.age_pin_for_test("new-thread");assert!(backend.release_finished(Duration::ZERO).is_empty());assert_eq!(t.backend_calls("turn/start"),0);
}
#[tokio::test]
async fn empty_creation_rollback_refuses_a_first_turn_resumed_thread_and_a_paused_goal(){
 for kind in 0..3{
  let t=harness(DesktopScript::default(),validated_versions()).await;
  let id=if kind==1{t.call("thread/resume",json!({"threadId":"resumed","excludeTurns":true})).await.unwrap();"resumed"}else{t.call("thread/start",json!({"cwd":"C:/project"})).await.unwrap();"new-thread"};
  if kind==0{t.call("turn/start",json!({"threadId":id,"input":[{"type":"text","text":"fixture only"}]})).await.unwrap();}
  if kind==2{let backend=t.hub.pinned_backend(id).await.unwrap();backend.call("thread/goal/set",json!({"threadId":id,"objective":"fixture only","status":"paused"}),Duration::from_secs(3)).await.ok().unwrap();}
  let r=t.call("agbrio/creation/discard-empty",json!({"threadId":id})).await.unwrap();assert!(r.get("error").is_some());assert_eq!(t.backend_calls("thread/unsubscribe"),0);
 }
}

#[tokio::test]
async fn reads_stop_needing_a_backend_until_the_rollout_changes() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    let first = t.call("thread/read", READ()).await.unwrap();
    assert_eq!(first["id"], 7);
    assert_eq!(first["result"]["thread"]["cwd"], "C:/project");
    for _ in 0..3 {
        let again = t.call("thread/read", READ()).await.unwrap();
        assert_eq!(again["result"]["thread"]["read"], 1);
    }
    assert_eq!(t.backend_calls("thread/read"), 1);

    std::fs::write(&t.rollout, "{\"changed\":true}\n{\"more\":true}\n").unwrap();
    assert_eq!(t.call("thread/read", READ()).await.unwrap()["result"]["thread"]["read"], 2);
    assert_eq!(t.backend_calls("thread/read"), 2);
}

#[tokio::test]
async fn an_idle_backend_exits_and_comes_back_on_demand() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    t.call("model/list", json!({"limit":100})).await.unwrap();
    t.call("model/list", json!({"limit":100})).await.unwrap();
    assert_eq!(t.backend_calls("model/list"), 1, "catalog reads are served from the TTL cache");
    t.hub.reap().await;
    t.call("account/read", json!({})).await.unwrap();
    assert_eq!(t.backend_calls("initialize"), 2, "a reaped backend restarts only when needed");
}

#[tokio::test]
async fn a_new_thread_keeps_its_backend_until_the_pin_is_released() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    let created = t.call("thread/start", json!({"cwd":"C:/project"})).await.unwrap();
    assert_eq!(created["result"]["thread"]["id"], "new-thread");
    t.hub.reap().await;
    t.call("account/read", json!({})).await.unwrap();
    assert_eq!(t.backend_calls("initialize"), 1, "an empty thread only exists in its backend, so it must survive reaping");
    t.call("thread/unsubscribe", json!({"threadId":"new-thread"})).await.unwrap();
    t.hub.reap().await;
    t.call("config/read", json!({})).await.unwrap();
    assert_eq!(t.backend_calls("initialize"), 2);
}

#[tokio::test]
async fn desktop_status_comes_from_the_rollout_tail_only_while_owned() {
    let t = harness(DesktopScript { owns: true, ..Default::default() }, validated_versions()).await;
    assert_eq!(t.call("thread/read", READ()).await.unwrap()["result"]["thread"]["status"]["type"], "idle");
    write_rollout(&t.rollout, &[json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"running-turn"}})]);
    t.call("thread/read", READ()).await.unwrap();
    assert_eq!(t.call("thread/read", READ()).await.unwrap()["result"]["thread"]["status"]["type"], "active");
    let turns = t.call("thread/turns/list", json!({"threadId":THREAD,"limit":1,"sortDirection":"desc","cursor":null,"itemsView":"notLoaded"})).await.unwrap();
    assert_eq!(turns["result"]["data"][0]["status"], "inProgress", "a reader sees Desktop's running turn as interrupted");
}

#[tokio::test]
async fn an_open_boundary_without_an_owner_is_not_running() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    write_rollout(&t.rollout, &[json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"crashed"}})]);
    t.call("thread/read", READ()).await.unwrap();
    assert_eq!(t.call("thread/read", READ()).await.unwrap()["result"]["thread"]["status"]["type"], "notLoaded");
}

#[tokio::test]
async fn sends_to_a_desktop_thread_go_through_the_owner_and_never_the_backend() {
    let t = harness(DesktopScript { owns: true, ..Default::default() }, validated_versions()).await;
    let reply = t.call("turn/start", json!({"threadId":THREAD,"input":[{"type":"text","text":"hello"}]})).await.unwrap();
    assert_eq!(reply["result"]["turn"]["id"], "desktop-turn");
    assert_eq!(t.backend_calls("turn/start"), 0);
    let sent = t.pipe_calls("thread-follower-start-turn");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["targetClientId"], "owner-1");
    assert_eq!(sent[0]["version"], 2);
    let request = &sent[0]["params"]["turnStart"]["request"];
    assert_eq!(request["input"][0]["text_elements"], json!([]));
    assert!(request["clientUserMessageId"].is_string());
    assert_eq!(sent[0]["params"]["turnStart"]["context"]["inheritThreadSettings"], true);
}

#[tokio::test]
async fn a_thread_held_by_another_writer_is_refused_without_touching_anything() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    let _held = t.hold_lock(THREAD);
    for (method, params) in [("turn/start", json!({"threadId":THREAD,"input":[]})), ("thread/resume", json!({"threadId":THREAD})), ("thread/archive", json!({"threadId":THREAD}))] {
        let reply = t.call(method, params).await.unwrap();
        assert!(reply["error"]["message"].as_str().unwrap().starts_with("CODEX_LIGHT_THREAD_HELD_ELSEWHERE"), "{method}");
        assert_eq!(t.backend_calls(method), 0);
    }
}

#[tokio::test]
async fn retry_during_slow_resume_joins_only_the_same_load_without_stealing_the_writer() {
    let t=harness(DesktopScript::default(),validated_versions()).await;
    std::fs::write(t.rollout.with_extension("jsonl.slow"),"").unwrap();
    let request=|id|t.hub.clone().handle_request(json!(id),"thread/resume".into(),json!({"threadId":THREAD,"excludeTurns":true}));
    let first=tokio::spawn(request(81));
    tokio::time::timeout(Duration::from_secs(5),async{
        while t.backend_calls("thread/resume")==0{tokio::time::sleep(Duration::from_millis(10)).await;}
    }).await.unwrap();
    let held=t.hold_lock(THREAD);
    let retry=tokio::spawn(request(82));
    let other=t.call("thread/resume",json!({"threadId":THREAD,"excludeTurns":false})).await.unwrap();
    assert!(other["error"]["message"].as_str().unwrap().starts_with("CODEX_LIGHT_THREAD_HELD_ELSEWHERE"));
    let turn=t.call("turn/start",json!({"threadId":THREAD,"input":[]})).await.unwrap();
    assert!(turn["error"]["message"].as_str().unwrap().starts_with("CODEX_LIGHT_THREAD_HELD_ELSEWHERE"));
    tokio::time::sleep(Duration::from_millis(50)).await;
    std::fs::write(t.rollout.with_extension("jsonl.finish"),"").unwrap();
    let a=first.await.unwrap().unwrap();let b=retry.await.unwrap().unwrap();
    assert_eq!(a["id"],81);assert_eq!(b["id"],82);
    assert_eq!(a["result"]["thread"]["id"],THREAD);
    assert_eq!(b["result"],a["result"]);
    assert_eq!(t.backend_calls("thread/resume"),1);assert_eq!(t.backend_calls("turn/start"),0);
    drop(held);
    // A later request must not reuse a completed load.
    assert_eq!(request(83).await.unwrap()["result"]["thread"]["id"],THREAD);
    assert_eq!(t.backend_calls("thread/resume"),2);
}

#[tokio::test]
async fn a_free_thread_uses_the_backend() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    assert_eq!(t.call("thread/resume", json!({"threadId":THREAD})).await.unwrap()["result"]["thread"]["id"], THREAD);
    assert_eq!(t.call("turn/start", json!({"threadId":THREAD,"input":[]})).await.unwrap()["result"]["turn"]["id"], "backend-turn");
    assert_eq!(t.backend_calls("turn/start"), 1);
}

/// The Host still counts a thread as loaded after the backend let it go when its turn ended.
#[tokio::test]
async fn a_free_thread_the_host_did_not_resume_still_takes_the_message() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    assert_eq!(t.call("turn/start", json!({"threadId":THREAD,"input":[]})).await.unwrap()["result"]["turn"]["id"], "backend-turn");
    assert_eq!(t.backend_calls("thread/resume"), 1);
    assert_eq!(t.backend_calls("turn/start"), 1);
    assert_eq!(t.call("turn/start", json!({"threadId":THREAD,"input":[]})).await.unwrap()["result"]["turn"]["id"], "backend-turn");
    assert_eq!(t.backend_calls("thread/resume"), 1, "already loaded the second time");
}

#[tokio::test]
async fn a_failed_resume_is_a_refusal_and_sends_no_turn() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    let reply = t.call("turn/start", json!({"threadId":"gone","input":[]})).await.unwrap();
    assert_eq!(reply["error"]["message"], "no rollout found");
    assert_eq!(t.backend_calls("turn/start"), 0);
}

#[tokio::test]
async fn an_unvalidated_desktop_build_cannot_be_written_to() {
    let mut versions = validated_versions();
    versions.insert("thread-follower-start-turn".into(), 3);
    let t = harness(DesktopScript { owns: true, ..Default::default() }, versions).await;
    let reply = t.call("turn/start", json!({"threadId":THREAD,"input":[]})).await.unwrap();
    assert!(reply["error"]["message"].as_str().unwrap().starts_with("CODEX_LIGHT_DESKTOP_VERSION_UNSUPPORTED"));
    assert!(t.pipe_calls("thread-follower-start-turn").is_empty());
}

#[tokio::test]
async fn an_uncertain_desktop_write_gets_no_reply() {
    let t = harness(DesktopScript { owns: true, close_on_write: true, ..Default::default() }, validated_versions()).await;
    assert!(t.call("turn/start", json!({"threadId":THREAD,"input":[]})).await.is_none(), "the Host's timeout must record UNKNOWN");
    assert_eq!(t.pipe_calls("thread-follower-start-turn").len(), 1, "never resent");
}

#[tokio::test]
async fn a_backend_lost_during_a_write_gets_no_reply() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    assert!(t.call("turn/start", json!({"threadId":"lost","input":[]})).await.is_none());
    assert_eq!(t.backend_calls("turn/start"), 1, "never resent");
}

#[tokio::test]
async fn interrupt_succeeds_only_when_that_exact_turn_stopped() {
    let stale = harness(DesktopScript { owns: true, interrupted_turn: None, ..Default::default() }, validated_versions()).await;
    let reply = stale.call("turn/interrupt", json!({"threadId":THREAD,"turnId":"old"})).await.unwrap();
    assert_eq!(reply["error"]["message"], "CODEX_LIGHT_INTERRUPT_TURN_NOT_RUNNING");

    let exact = harness(DesktopScript { owns: true, interrupted_turn: Some("live".into()), ..Default::default() }, validated_versions()).await;
    assert!(exact.call("turn/interrupt", json!({"threadId":THREAD,"turnId":"live"})).await.unwrap().get("result").is_some());
    let sent = exact.pipe_calls("thread-follower-interrupt-turn");
    assert_eq!((sent[0]["version"].as_u64(), sent[0]["params"]["expectedTurnId"].as_str()), (Some(4), Some("live")));
}

#[tokio::test]
async fn a_stale_steer_is_refused_and_a_current_one_carries_restore_message() {
    let t = harness(DesktopScript { owns: true, ..Default::default() }, validated_versions()).await;
    t.call("thread/read", READ()).await.unwrap();
    write_rollout(&t.rollout, &[json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"live"}})]);
    let stale = t.call("turn/steer", json!({"threadId":THREAD,"expectedTurnId":"old","input":[{"type":"text","text":"x"}]})).await.unwrap();
    assert!(stale["error"]["message"].as_str().unwrap().starts_with("CODEX_LIGHT_STEER_TURN_MISMATCH"));
    assert!(t.pipe_calls("thread-follower-steer-turn").is_empty());

    let reply = t.call("turn/steer", json!({"threadId":THREAD,"expectedTurnId":"live","input":[{"type":"text","text":"go"}]})).await.unwrap();
    assert!(reply.get("result").is_some(), "{reply}");
    let params = &t.pipe_calls("thread-follower-steer-turn")[0]["params"];
    assert_eq!(params["restoreMessage"]["cwd"], "C:/project");
    assert_eq!(params["restoreMessage"]["context"]["workspaceRoots"], json!(["C:/project"]));
    assert_eq!(params["restoreMessage"]["id"], params["clientUserMessageId"]);
}

#[tokio::test]
async fn goal_writes_and_unknown_methods_are_refused() {
    let t = harness(DesktopScript { owns: true, ..Default::default() }, validated_versions()).await;
    for method in ["thread/goal/set", "thread/goal/clear"] {
        assert_eq!(t.call(method, json!({"threadId":THREAD})).await.unwrap()["error"]["message"], "CODEX_LIGHT_GOAL_WRITE_UNSUPPORTED");
    }
    assert_eq!(t.call("command/exec", json!({})).await.unwrap()["error"]["message"], "CODEX_LIGHT_METHOD_UNSUPPORTED");
    assert_eq!(t.backend_calls("command/exec"), 0);
}

#[tokio::test]
async fn explicit_goal_resume_uses_the_loaded_backend_without_a_chat_or_new_thread() {
    let t=harness(DesktopScript::default(),validated_versions()).await;
    t.call("thread/resume",json!({"threadId":THREAD,"excludeTurns":true})).await.unwrap();
    let r=t.call("thread/goal/set",json!({"threadId":THREAD,"status":"active","origin":"user"})).await.unwrap();
    assert_eq!(r["result"]["goal"]["objective"],"existing fixture goal","{r}");
    assert_eq!(t.backend_calls("thread/goal/set"),1);
    assert_eq!(t.backend_calls("turn/start"),0);
    assert_eq!(t.backend_calls("thread/start"),0);
    t.hub.shut_down().await;
}

#[tokio::test]
async fn explicit_goal_check_refreshes_goal_only_without_changing_background_cache_policy(){
    let t=harness(DesktopScript::default(),validated_versions()).await;
    t.call("thread/read",READ()).await.unwrap(); // establish the native rollout cache key
    let args=json!({"threadId":THREAD});
    assert_eq!(t.call("thread/goal/get",args.clone()).await.unwrap()["result"]["goal"]["status"],"paused");
    std::fs::write(t.rollout.with_extension("jsonl.goal-complete"),"").unwrap();
    assert_eq!(t.call("thread/goal/get",args.clone()).await.unwrap()["result"]["goal"]["status"],"paused");
    t.call("agbrio/goal/availability",args.clone()).await.unwrap();
    assert_eq!(t.call("thread/goal/get",args).await.unwrap()["result"]["goal"]["status"],"complete");
    assert_eq!(t.backend_calls("thread/goal/get"),2);assert_eq!(t.backend_calls("thread/resume"),0);assert_eq!(t.backend_calls("thread/goal/set"),0);
    t.hub.shut_down().await;
}

#[tokio::test]
async fn a_goal_keeps_its_backend_between_rounds_and_releases_after_native_completion(){
    let mut t=harness(DesktopScript::default(),validated_versions()).await;
    std::fs::write(t.rollout.with_extension("jsonl.goal-round"),"").unwrap();
    t.call("thread/resume",json!({"threadId":THREAD,"excludeTurns":true})).await.unwrap();
    let r=t.call("thread/goal/set",json!({"threadId":THREAD,"status":"active","origin":"user"})).await.unwrap();assert!(r.get("result").is_some());
    t.next_where(|v|v["method"]=="turn/completed").await;
    t.hub.reap().await;
    t.call("thread/goal/get",json!({"threadId":THREAD})).await.unwrap();
    assert_eq!(t.backend_calls("initialize"),1,"Goal gap must not retire its backend");
    std::fs::write(t.rollout.with_extension("jsonl.goal-complete"),"").unwrap();
    t.call("thread/goal/get",json!({"threadId":THREAD})).await.unwrap();t.hub.reap().await;
    // A cold read after completion needs a fresh backend: the old one was released.
    t.call("thread/turns/list",json!({"threadId":THREAD})).await.unwrap();assert_eq!(t.backend_calls("initialize"),2);
    t.hub.shut_down().await;
}

#[tokio::test]
async fn goal_resume_never_takes_a_desktop_or_foreign_writer_and_rejects_objective_changes(){
    let args=json!({"threadId":THREAD,"status":"active","origin":"user"});
    let t=harness(DesktopScript{owns:true,..Default::default()},validated_versions()).await;
    let available=t.call("agbrio/goal/availability",json!({"threadId":THREAD})).await.unwrap();assert_eq!(available["result"]["reason"],"GOAL_DESKTOP_OWNER_UNSUPPORTED");assert_eq!(t.backend_calls("initialize"),0,"Availability must not launch a backend");
    assert_eq!(t.call("thread/goal/set",args.clone()).await.unwrap()["error"]["message"],"CODEX_LIGHT_GOAL_DESKTOP_OWNER_UNSUPPORTED");
    assert_eq!(t.backend_calls("thread/goal/set"),0);assert!(t.pipe_calls("thread-follower-start-turn").is_empty());
    let t=harness(DesktopScript::default(),validated_versions()).await;let _held=t.hold_lock(THREAD);
    assert_eq!(t.call("agbrio/goal/availability",json!({"threadId":THREAD})).await.unwrap()["result"]["reason"],"GOAL_THREAD_HELD_ELSEWHERE");
    assert!(t.call("thread/goal/set",args.clone()).await.unwrap()["error"]["message"].as_str().unwrap().contains("HELD_ELSEWHERE"));
    let mut changed=args;changed["objective"]=json!("another task");
    assert_eq!(t.call("thread/goal/set",changed).await.unwrap()["error"]["message"],"CODEX_LIGHT_GOAL_WRITE_UNSUPPORTED");assert_eq!(t.backend_calls("thread/goal/set"),0);
}

#[tokio::test]
async fn a_native_request_reaches_the_host_and_its_answer_reaches_the_owner() {
    let state = json!({
        "threadRuntimeStatus":{"type":"active","activeFlags":["waitingOnApproval"]},
        "requests":[{"id":42,"method":"item/commandExecution/requestApproval","params":{"threadId":THREAD,"turnId":"live"}}]
    });
    let mut t = harness(DesktopScript { owns: true, state: Some(state), ..Default::default() }, validated_versions()).await;
    let resumed = t.call("thread/resume", json!({"threadId":THREAD,"excludeTurns":true})).await.unwrap();
    assert_eq!(resumed["result"]["thread"]["id"], THREAD);
    assert_eq!(t.backend_calls("thread/resume"), 0, "Desktop already holds it; a second backend must not load it");

    let request = t.next_where(|m| m["method"] == "item/commandExecution/requestApproval").await;
    assert_eq!(request["params"]["threadId"], THREAD);
    t.hub.handle_response(&request["id"], &json!({"decision":"accept"})).await;
    let answered = t.pipe_calls("thread-follower-command-approval-decision");
    assert_eq!(answered.len(), 1);
    assert_eq!(answered[0]["params"]["requestId"], 42);
    assert_eq!(answered[0]["params"]["decision"], "accept");
}

#[test]
fn host_request_ids_round_trip_string_and_number_ids() {
    for raw in [json!(42), json!("abc:def")] {
        let wire = host_request_id(THREAD, "item/tool/requestUserInput", &raw);
        assert_eq!(parse_host_request_id(wire.as_str().unwrap()), Some((THREAD.to_owned(), "item/tool/requestUserInput".to_owned(), raw)));
    }
    assert_eq!(parse_host_request_id("backend:7"), None);
}

#[test]
fn the_version_table_is_read_from_bundle_text_and_compared_strictly() {
    let body: String = VALIDATED_VERSIONS.iter().map(|(method, version)| format!("\"{method}\":{version}")).collect::<Vec<_>>().join(",");
    let bundle = format!("var x=1;const t={{\"a\":1,{body},\"z\":2}};var y=2;");
    let table = parse_version_table(&bundle).unwrap();
    assert!(versions_match(&table));
    let mut changed = table.clone();
    changed.insert("thread-follower-steer-turn".into(), 2);
    assert!(!versions_match(&changed));
    changed = table;
    changed.remove("thread-owner-discovery");
    assert!(!versions_match(&changed));
    assert_eq!(parse_version_table("no table here"), None);
}

fn boundary(kind: BoundaryKind, turn: &str) -> Option<Boundary> {
    Some(Boundary { kind, turn_id: Some(turn.to_owned()) })
}

#[test]
fn a_turn_stopped_before_any_snapshot_saw_it_running_still_ends() {
    let mut t = TurnTracker::default();
    assert_eq!(t.observe(false, None, boundary(BoundaryKind::Completed, "old").as_ref()), TurnEvent::None);
    // Sent and interrupted between snapshots: the only trace is the send reply.
    let event = t.observe(false, Some("sent".into()), boundary(BoundaryKind::Aborted, "sent").as_ref());
    assert_eq!(event, TurnEvent::Ended { turn: "sent".into(), unseen: true, stale: false });
    assert_eq!(t.observe(false, None, boundary(BoundaryKind::Aborted, "sent").as_ref()), TurnEvent::None, "reported once");
}

#[test]
fn a_sent_turn_announces_its_start_when_it_is_seen_running() {
    let mut t = TurnTracker::default();
    t.observe(false, None, boundary(BoundaryKind::Completed, "old").as_ref());
    let running = boundary(BoundaryKind::Started, "sent");
    assert_eq!(t.observe(true, Some("sent".into()), running.as_ref()), TurnEvent::Started("sent".into()));
    assert_eq!(t.observe(true, None, running.as_ref()), TurnEvent::None);
    assert_eq!(t.observe(false, None, boundary(BoundaryKind::Completed, "sent").as_ref()), TurnEvent::Ended { turn: "sent".into(), unseen: false, stale: false });
}

#[test]
fn a_late_end_record_waits_then_counts_as_stale() {
    let mut t = TurnTracker::default();
    t.observe(false, None, boundary(BoundaryKind::Completed, "old").as_ref());
    let open = boundary(BoundaryKind::Started, "sent");
    assert_eq!(t.observe(false, Some("sent".into()), open.as_ref()), TurnEvent::None);
    assert!(t.settling());
    for _ in 0..4 {
        assert_eq!(t.observe(false, None, open.as_ref()), TurnEvent::None);
    }
    assert_eq!(t.observe(false, None, open.as_ref()), TurnEvent::Ended { turn: "sent".into(), unseen: true, stale: true });
    assert!(!t.settling());
}

#[test]
fn the_end_record_arriving_during_settling_is_a_normal_end() {
    let mut t = TurnTracker::default();
    t.observe(false, None, boundary(BoundaryKind::Completed, "old").as_ref());
    assert_eq!(t.observe(false, Some("sent".into()), boundary(BoundaryKind::Started, "sent").as_ref()), TurnEvent::None);
    assert_eq!(t.observe(false, None, boundary(BoundaryKind::Completed, "sent").as_ref()), TurnEvent::Ended { turn: "sent".into(), unseen: true, stale: false });
}

#[test]
fn a_desktop_turn_between_snapshots_is_reported_with_its_start() {
    let mut t = TurnTracker::default();
    t.observe(false, None, boundary(BoundaryKind::Completed, "old").as_ref());
    assert_eq!(t.observe(false, None, boundary(BoundaryKind::Completed, "quick").as_ref()), TurnEvent::Ended { turn: "quick".into(), unseen: true, stale: false });
}

#[test]
fn history_before_the_follow_is_quiet_and_a_leftover_open_record_is_stale() {
    let mut t = TurnTracker::default();
    assert_eq!(t.observe(false, None, boundary(BoundaryKind::Completed, "old").as_ref()), TurnEvent::None);
    let mut crashed = TurnTracker::default();
    assert_eq!(crashed.observe(false, None, boundary(BoundaryKind::Started, "dead").as_ref()), TurnEvent::Ended { turn: "dead".into(), unseen: false, stale: true });
}

#[test]
fn a_newer_running_turn_closes_the_older_one_first() {
    let mut t = TurnTracker::default();
    assert_eq!(t.observe(true, None, boundary(BoundaryKind::Started, "first").as_ref()), TurnEvent::Started("first".into()));
    assert_eq!(t.observe(true, None, boundary(BoundaryKind::Started, "second").as_ref()), TurnEvent::Ended { turn: "first".into(), unseen: false, stale: false });
    assert_eq!(t.observe(true, None, boundary(BoundaryKind::Started, "second").as_ref()), TurnEvent::Started("second".into()));
}

#[tokio::test]
async fn a_recorded_interruption_is_reported_once_and_only_with_its_own_abort_record() {
    let mut t = harness(DesktopScript::default(), validated_versions()).await;
    let list = || json!({"threadId":THREAD,"limit":1,"sortDirection":"desc","cursor":null,"itemsView":"notLoaded"});
    t.call("thread/read", READ()).await.unwrap();
    t.call("thread/turns/list", list()).await.unwrap();
    assert!(t.outgoing.try_recv().is_err(), "the newest record does not belong to this turn");

    write_rollout(&t.rollout, &[json!({"type":"event_msg","payload":{"type":"turn_aborted","turn_id":"running-turn"}})]);
    t.call("thread/read", READ()).await.unwrap();
    t.call("thread/turns/list", list()).await.unwrap();
    let event = t.next_where(|m| m["method"] == "turn/completed").await;
    assert_eq!(event["params"]["turn"], json!({"id":"running-turn","status":"interrupted"}));
    t.call("thread/turns/list", list()).await.unwrap();
    assert!(t.outgoing.try_recv().is_err(), "reported once");
}

#[tokio::test]
async fn backend_crash_reloads_live_turn_without_a_rollout_change_or_resend() {
    let mut t = harness(DesktopScript::default(), validated_versions()).await;
    let list = || json!({"threadId":THREAD,"limit":1,"sortDirection":"desc","cursor":null,"itemsView":"notLoaded"});
    write_rollout(&t.rollout, &[json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"running-turn"}})]);
    let live = t.rollout.with_extension("jsonl.active");
    std::fs::write(&live,"running").unwrap();
    t.call("thread/read", READ()).await.unwrap();
    assert_eq!(t.call("thread/turns/list",list()).await.unwrap()["result"]["data"][0]["status"],"inProgress");
    t.call("thread/resume",json!({"threadId":THREAD})).await.unwrap();
    assert!(t.hub.owners().contains(THREAD));
    assert!(t.call("turn/start",json!({"threadId":"lost","input":[]})).await.is_none());
    std::fs::remove_file(live).unwrap();

    let fresh=t.call("thread/turns/list",list()).await.unwrap();
    assert_eq!(fresh["result"]["data"][0]["status"],"interrupted");
    assert!(!t.hub.owners().contains(THREAD),"a reader beating the reaper must release the crashed owner");
    assert_eq!(t.next_where(|m|m["method"]=="turn/completed").await["params"]["turn"]["id"],"running-turn");
    assert_eq!(t.backend_calls("initialize"),2);
    assert_eq!(t.backend_calls("turn/start"),1,"a lost write is never replayed");
    t.call("thread/turns/list",list()).await.unwrap();
    assert!(t.outgoing.try_recv().is_err(),"the same interruption is reported once");
}

/// What a process killed outright leaves behind: a started turn and no end record.
#[tokio::test]
async fn a_turn_with_no_end_record_counts_as_interrupted_only_once_no_writer_holds_the_thread() {
    let mut t = harness(DesktopScript::default(), validated_versions()).await;
    let list = || json!({"threadId":THREAD,"limit":1,"sortDirection":"desc","cursor":null,"itemsView":"notLoaded"});
    write_rollout(&t.rollout, &[json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"running-turn"}})]);
    t.call("thread/read", READ()).await.unwrap();
    let held = t.hold_lock(THREAD);
    t.call("thread/turns/list", list()).await.unwrap();
    assert!(t.outgoing.try_recv().is_err(), "a writer may still be running it");
    drop(held);
    t.call("thread/turns/list", list()).await.unwrap();
    let event = t.next_where(|m| m["method"] == "turn/completed").await;
    assert_eq!(event["params"]["turn"], json!({"id":"running-turn","status":"interrupted"}));
    t.call("thread/turns/list", list()).await.unwrap();
    assert!(t.outgoing.try_recv().is_err(), "reported once");
}

#[tokio::test]
async fn a_rollout_that_is_still_empty_is_read_again_and_other_errors_are_not() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    let ready = t.call("thread/read", json!({"threadId":"materializing","includeTurns":false})).await.unwrap();
    assert_eq!(ready["result"]["thread"]["id"], "materializing");
    assert_eq!(t.backend_calls("thread/read"), 3);

    let other = t.call("thread/read", json!({"threadId":"other-error","includeTurns":false})).await.unwrap();
    assert_eq!(other["error"]["message"], "no rollout found");
    assert_eq!(t.backend_calls("thread/read"), 4, "a real error is returned at once");

    let never = t.call("thread/read", json!({"threadId":"never-written","includeTurns":false})).await.unwrap();
    assert!(never["error"]["message"].as_str().unwrap().ends_with("is empty"), "the wait is bounded and the native error is kept");
    assert_eq!(t.backend_calls("thread/read"), 15);
}

#[tokio::test]
async fn a_finished_turn_frees_its_thread_for_desktop_at_once() {
    let mut t = harness(DesktopScript::default(), validated_versions()).await;
    t.call("thread/resume", json!({"threadId":"finishes"})).await.unwrap();
    t.hub.reap().await;
    t.call("config/read", json!({})).await.unwrap();
    assert_eq!(t.backend_calls("initialize"), 1, "a resume waits for the send it was made for");

    t.call("turn/start", json!({"threadId":"finishes","input":[]})).await.unwrap();
    t.next_where(|m| m["method"] == "turn/completed").await;
    t.hub.reap().await;
    t.call("account/read", json!({})).await.unwrap();
    assert_eq!(t.backend_calls("initialize"), 2, "the backend exited, which is what frees the writer lock");
}

#[tokio::test]
async fn a_running_turn_keeps_its_thread() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    t.call("thread/resume", json!({"threadId":THREAD})).await.unwrap();
    t.call("turn/start", json!({"threadId":THREAD,"input":[]})).await.unwrap();
    t.hub.reap().await;
    t.call("account/read", json!({})).await.unwrap();
    assert_eq!(t.backend_calls("initialize"), 1);
}

#[tokio::test]
async fn an_update_moves_new_work_to_the_installed_version_and_lets_running_turns_finish() {
    let mut t = harness(DesktopScript::default(), validated_versions()).await;
    let version = t.home.path().join("installed-version");
    std::fs::write(&version, "").unwrap();
    for thread in ["asks", "idle-here"] {
        t.call("thread/resume", json!({"threadId":thread})).await.unwrap();
    }
    t.call("turn/start", json!({"threadId":"asks","input":[]})).await.unwrap();
    let request = t.next_where(|m| m["method"] == "item/commandExecution/requestApproval").await;
    let status = |thread: &str| t.call("agbrio/runtime/status", json!({"threadId":thread}));
    assert_eq!(status("asks").await.unwrap()["result"]["state"], "CURRENT");

    // Codex updates itself: the version this process came from is deleted, another is installed.
    std::fs::remove_file(&version).unwrap();
    let after = status("idle-here").await.unwrap();
    assert_eq!(after["result"], json!({"state":"UPDATED_WAITING","runningOnEarlierVersion":["asks"],"threadWaiting":true,"codexAnswered":true}));
    assert_eq!(status("new-chat").await.unwrap()["result"]["threadWaiting"], false);

    // Another chat works at once, on a new process.
    t.call("thread/resume", json!({"threadId":"other"})).await.unwrap();
    assert!(t.call("turn/start", json!({"threadId":"other","input":[]})).await.unwrap()["error"].is_null());
    assert_eq!(t.backend_calls("initialize"), 2);
    // A chat the earlier process still holds is refused before anything is sent.
    let turns = t.backend_calls("turn/start");
    for thread in ["idle-here", "asks"] {
        let refused = t.call("turn/start", json!({"threadId":thread,"input":[]})).await.unwrap();
        assert!(refused["error"]["message"].as_str().unwrap().starts_with("CODEX_UPDATED_WAITING_FOR_RUNNING_TURNS"));
    }
    assert_eq!(t.backend_calls("turn/start"), turns);
    // The running turn still gets its answer, under the id it asked with.
    t.hub.handle_response(&request["id"], &json!({"decision":"accept"})).await;
    let resolved = t.next_where(|m| m["method"] == "serverRequest/resolved").await;
    assert_eq!(resolved["params"]["requestId"], request["id"]);
    t.hub.shut_down().await;
}

#[tokio::test]
async fn the_earlier_version_exits_after_its_last_turn_and_its_chats_continue_on_the_new_one() {
    let mut t = harness(DesktopScript::default(), validated_versions()).await;
    let version = t.home.path().join("installed-version");
    std::fs::write(&version, "").unwrap();
    for thread in ["finishes", "idle-here"] {
        t.call("thread/resume", json!({"threadId":thread})).await.unwrap();
    }
    t.call("turn/start", json!({"threadId":"finishes","input":[]})).await.unwrap();
    t.next_where(|m| m["method"] == "turn/completed").await;
    std::fs::remove_file(&version).unwrap();
    // Nothing runs any more, so there is nothing to wait for and no click is needed.
    assert_eq!(t.call("agbrio/runtime/status", json!({"threadId":"idle-here"})).await.unwrap()["result"]["state"], "CURRENT");
    let started = t.call("turn/start", json!({"threadId":"idle-here","input":[]})).await.unwrap();
    assert!(started["error"].is_null(), "{started}");
    assert_eq!(t.backend_calls("initialize"), 2);
    t.hub.shut_down().await;
}

#[tokio::test]
async fn requests_of_two_processes_never_share_an_id() {
    use super::backend::native_request_id;
    assert_eq!(native_request_id("backend:9"), Some((0, "9")));
    assert_eq!(native_request_id("backend:g3/9"), Some((3, "9")));
    assert_eq!(native_request_id("backend:\"g3/x\""), Some((0, "\"g3/x\"")));
    assert_eq!(native_request_id("9"), None);
}

#[tokio::test]
async fn a_backend_request_is_answered_and_resolved_under_the_id_the_host_was_shown() {
    let mut t = harness(DesktopScript::default(), validated_versions()).await;
    t.call("thread/resume", json!({"threadId":"asks"})).await.unwrap();
    t.call("turn/start", json!({"threadId":"asks","input":[]})).await.unwrap();
    let request = t.next_where(|m| m["method"] == "item/commandExecution/requestApproval").await;
    assert_eq!(request["id"], "backend:9");
    t.hub.handle_response(&request["id"], &json!({"decision":"accept"})).await;
    let resolved = t.next_where(|m| m["method"] == "serverRequest/resolved").await;
    assert_eq!(resolved["params"]["requestId"], "backend:9", "otherwise the Host's card never clears");
    assert_eq!(t.backend_calls("answer:accept"), 1);
}

#[tokio::test]
async fn resuming_a_running_thread_does_not_forget_its_turn() {
    let t = harness(DesktopScript::default(), validated_versions()).await;
    t.call("thread/resume", json!({"threadId":THREAD})).await.unwrap();
    t.call("turn/start", json!({"threadId":THREAD,"input":[]})).await.unwrap();
    t.call("thread/resume", json!({"threadId":THREAD})).await.unwrap();
    t.hub.reap().await;
    t.call("account/read", json!({})).await.unwrap();
    assert_eq!(t.backend_calls("initialize"), 1, "the turn is still running, so the backend must stay");
}

#[tokio::test]
async fn native_rename_overlays_cached_metadata_without_replaying_history(){
 let t=harness(DesktopScript::default(),validated_versions()).await;
 let root=t.home.path().to_str().unwrap();std::fs::write(format!("{}.cwd",t.rollout.display()),root).unwrap();
 let db=rusqlite::Connection::open(t.home.path().join("state_5.sqlite")).unwrap();db.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,cwd TEXT,title TEXT,name TEXT)").unwrap();db.execute("INSERT INTO threads VALUES(?1,?2,'Preview','Before')",rusqlite::params![THREAD,root]).unwrap();
 assert_eq!(t.call("thread/read",READ()).await.unwrap()["result"]["thread"]["name"],"Before");
 db.execute_batch("UPDATE threads SET name='After'").unwrap();
 assert_eq!(t.call("thread/read",READ()).await.unwrap()["result"]["thread"]["name"],"After");assert_eq!(t.backend_calls("thread/read"),1);
}

#[tokio::test]
async fn streaming_desktop_patches_and_periodic_checks_do_not_request_full_snapshots_again(){
 let state=json!({"threadRuntimeStatus":{"type":"active","activeFlags":[]},"requests":[],"turnHistory":{"huge":"x".repeat(2*1024*1024)}});
 let mut t=harness(DesktopScript{owns:true,state:Some(state),patch_stream:true,..Default::default()},validated_versions()).await;
 t.call("thread/resume",json!({"threadId":THREAD,"excludeTurns":true})).await.unwrap();
 let question=t.next_where(|m|m["method"]=="item/commandExecution/requestApproval").await;
 assert!(question["id"].as_str().unwrap().contains("42"));assert_eq!(question["params"]["turnId"],"live");
 // Cross the active refresh timeout: the previous implementation re-followed
 // at this point even without a metadata change, causing another full history.
 tokio::time::sleep(Duration::from_millis(5500)).await;
 assert_eq!(t.pipe_calls("thread-stream-following-changed").iter().filter(|m|m["params"]["following"]==true).count(),1);
 assert!(t.pipe_log.lock().unwrap().iter().all(|m|!m["method"].as_str().unwrap_or_default().starts_with("thread-follower-")),"observation never writes a provider request");
}

#[tokio::test]
async fn observer_stops_following_when_this_backend_becomes_the_owner(){
 let mut t=harness(DesktopScript{owns:true,state:Some(json!({"threadRuntimeStatus":{"type":"active"},"requests":[]})),..Default::default()},validated_versions()).await;
 t.call("thread/resume",json!({"threadId":THREAD,"excludeTurns":true})).await.unwrap();
 t.next_where(|m|m["method"]=="thread/status/changed"&&m["params"]["status"]["type"]=="active").await;
 let state=super::owner_state::OwnerState::from_reply(&json!({"thread":{"id":THREAD},"model":"fixture"})).unwrap();t.hub.owners().add(THREAD,state,super::backend::PinKind::Created).unwrap();
 tokio::time::sleep(Duration::from_millis(5500)).await;
 let calls=t.pipe_calls("thread-stream-following-changed");assert_eq!(calls.iter().filter(|m|m["params"]["following"]==true).count(),1);assert_eq!(calls.iter().filter(|m|m["params"]["following"]==false).count(),1,"the direct backend route replaces, rather than duplicates, the old follower route");
}


#[tokio::test]
async fn a_lost_terminal_snapshot_recovers_in_the_same_host_without_restarting_the_turn() {
    let mut t = harness(DesktopScript{owns:true,state:Some(json!({"threadRuntimeStatus":{"type":"active"},"requests":[]})),..Default::default()},validated_versions()).await;
    let started=json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"running-turn"}});
    write_rollout(&t.rollout,&[started.clone()]);
    t.call("thread/read",READ()).await.unwrap();
    t.call("thread/resume",json!({"threadId":THREAD,"excludeTurns":true})).await.unwrap();
    t.next_where(|m|m["method"]=="turn/started"&&m["params"]["turn"]["id"]=="running-turn").await;
    assert_eq!(t.call("thread/read",READ()).await.unwrap()["result"]["thread"]["status"]["type"],"active");

    // Desktop stays connected but never sends the terminal state frame.
    write_rollout(&t.rollout,&[started,json!({"type":"event_msg","payload":{"type":"turn_aborted","turn_id":"running-turn"}})]);
    assert_eq!(t.call("thread/read",READ()).await.unwrap()["result"]["thread"]["status"]["type"],"idle");
    t.next_where(|m|m["method"]=="turn/completed"&&m["params"]["turn"]["id"]=="running-turn"&&m["params"]["turn"]["status"]=="interrupted").await;
    assert_eq!(t.call("thread/read",READ()).await.unwrap()["result"]["thread"]["status"]["type"],"idle");
    assert_eq!(t.backend_calls("initialize"),1);
    assert!(t.pipe_log.lock().unwrap().iter().all(|m|!m["method"].as_str().unwrap_or_default().starts_with("thread-follower-")));
}

#[tokio::test]
async fn rc222_mcp_refresh_waits_for_original_boundary_and_never_injects_a_message(){
 let t=harness(DesktopScript::default(),validated_versions()).await;
 t.call("thread/resume",json!({"threadId":THREAD})).await.unwrap();
 let queued=t.call("agbrio/mcpTools/refresh",json!({"threadId":THREAD})).await.unwrap();assert_eq!(queued["result"]["state"],"QUEUED_NEXT_TURN");assert_eq!(t.backend_calls("app/installed"),0);assert_eq!(t.backend_calls("turn/start"),0);
 let message=json!({"threadId":THREAD,"input":[{"type":"text","text":"original authorized fixture bytes"}]});
 t.call("turn/start",message.clone()).await.unwrap();
 let state=t.call("agbrio/mcpTools/status",json!({"threadId":THREAD})).await.unwrap();assert_eq!(state["result"]["state"],"DESCRIPTION_VERIFIED");assert_eq!(state["result"]["descriptionVerified"],true);
 assert_eq!(t.backend_calls("thread/resume"),1);assert_eq!(t.backend_calls("turn/start"),1);assert_eq!(t.backend_calls("turn/steer"),0);assert_eq!(t.backend_calls("turn/interrupt"),0);
 let calls=std::fs::read_to_string(format!("{}.requests",t.backend_log.display())).unwrap();
 let rows:Vec<Value>=calls.lines().map(|l|serde_json::from_str(l).unwrap()).collect();let reload=rows.iter().position(|r|r["method"]=="app/installed").unwrap();let turn=rows.iter().position(|r|r["method"]=="turn/start").unwrap();assert!(reload<turn);assert_eq!(rows[turn]["params"],message);
}
#[tokio::test]
async fn rc222_mcp_refresh_never_creates_a_replacement_backend_for_another_owner(){let t=harness(DesktopScript{owns:true,..Default::default()},validated_versions()).await;let result=t.call("agbrio/mcpTools/refresh",json!({"threadId":THREAD})).await.unwrap();assert_eq!(result["result"]["state"],"OWNER_NOT_AVAILABLE");assert_eq!(t.backend_calls("initialize"),0);assert_eq!(t.backend_calls("thread/resume"),0);assert_eq!(t.backend_calls("turn/start"),0);assert!(t.pipe_log.lock().unwrap().is_empty());}
#[tokio::test]
async fn rc222_mcp_refresh_failure_preserves_the_one_authorized_turn(){let t=harness(DesktopScript::default(),validated_versions()).await;std::fs::write(format!("{}.fail-reload",t.rollout.display()),"").unwrap();t.call("thread/resume",json!({"threadId":THREAD})).await.unwrap();let sent=t.call("turn/start",json!({"threadId":THREAD,"input":[{"type":"text","text":"only once"}]})).await.unwrap();assert_eq!(sent["result"]["turn"]["id"],"backend-turn");assert_eq!(t.backend_calls("turn/start"),1);let state=t.call("agbrio/mcpTools/status",json!({"threadId":THREAD})).await.unwrap();assert_eq!(state["result"]["state"],"REFRESH_UNCONFIRMED");assert_eq!(t.backend_calls("app/installed"),1);assert_eq!(t.backend_calls("turn/interrupt"),0);}

#[tokio::test]
async fn explicit_goal_replacement_stages_use_only_the_pinned_idle_backend(){
 let t=harness(DesktopScript::default(),validated_versions()).await;std::fs::write(t.rollout.with_extension("jsonl.goal-replace"),"").unwrap();let id=uuid::Uuid::new_v4().to_string();
 t.call("thread/resume",json!({"threadId":THREAD,"excludeTurns":true})).await.unwrap();let old=t.call("thread/goal/get",json!({"threadId":THREAD})).await.unwrap();let fp=crate::host_application::codex_goal_from_response(THREAD,&old["result"]).unwrap().unwrap().fingerprint;
 let clear=json!({"threadId":THREAD,"requestId":id,"step":"CLEAR","expectedGoalFingerprint":fp,"objective":null});assert_eq!(t.call("agbrio/goal/replace-step",clear.clone()).await.unwrap()["result"]["cleared"],true);assert!(t.call("thread/goal/get",json!({"threadId":THREAD})).await.unwrap()["result"]["goal"].is_null());
 let create=json!({"threadId":THREAD,"requestId":id,"step":"CREATE","expectedGoalFingerprint":null,"objective":"t-new approved work"});let made=t.call("agbrio/goal/replace-step",create.clone()).await.unwrap();assert_eq!(made["result"]["goal"]["status"],"paused");assert!(made["result"]["goal"]["tokenBudget"].is_null());assert_eq!(made["result"]["goal"]["tokensUsed"],0);
 assert!(t.call("agbrio/goal/replace-step",create).await.unwrap()["error"]["message"].as_str().unwrap().starts_with("GOAL_REPLACE_NOT_SENT_"));assert!(t.call("agbrio/goal/replace-step",clear).await.unwrap()["error"]["message"].as_str().unwrap().contains("GOAL_CHANGED"));assert_eq!(t.backend_calls("thread/goal/clear"),1);assert_eq!(t.backend_calls("thread/goal/set"),1);assert_eq!(t.backend_calls("turn/start"),0);assert_eq!(t.backend_calls("thread/start"),0);t.hub.shut_down().await;
}
#[tokio::test]
async fn goal_replacement_refuses_desktop_foreign_writer_busy_turn_and_budget_fields(){
 let input=json!({"threadId":THREAD,"requestId":uuid::Uuid::new_v4().to_string(),"step":"CLEAR","expectedGoalFingerprint":"a".repeat(64),"objective":null});
 let t=harness(DesktopScript{owns:true,..Default::default()},validated_versions()).await;assert!(t.call("agbrio/goal/replace-step",input.clone()).await.unwrap()["error"]["message"].as_str().unwrap().contains("DESKTOP_OWNER"));assert_eq!(t.backend_calls("initialize"),0);t.hub.shut_down().await;
 let t=harness(DesktopScript::default(),validated_versions()).await;let held=t.hold_lock(THREAD);assert!(t.call("agbrio/goal/replace-step",input.clone()).await.unwrap()["error"]["message"].as_str().unwrap().contains("HELD_ELSEWHERE"));assert_eq!(t.backend_calls("initialize"),0);drop(held);t.hub.shut_down().await;
 let t=harness(DesktopScript::default(),validated_versions()).await;std::fs::write(t.rollout.with_extension("jsonl.goal-replace"),"").unwrap();t.call("thread/resume",json!({"threadId":THREAD,"excludeTurns":true})).await.unwrap();std::fs::write(t.rollout.with_extension("jsonl.active"),"").unwrap();assert!(t.call("agbrio/goal/replace-step",input.clone()).await.unwrap()["error"]["message"].as_str().unwrap().contains("TURN_NOT_IDLE"));let mut finite=input;finite["tokenBudget"]=json!(1000);assert!(t.call("agbrio/goal/replace-step",finite).await.unwrap()["error"]["message"].as_str().unwrap().contains("INPUT_INVALID"));assert_eq!(t.backend_calls("thread/goal/clear"),0);assert_eq!(t.backend_calls("thread/goal/set"),0);t.hub.shut_down().await;
}

#[tokio::test]
async fn goal_replacement_keeps_active_pin_on_unexpected_active_or_error_reply(){
 for active_reply in [true,false]{
  let t=harness(DesktopScript::default(),validated_versions()).await;
  std::fs::write(t.rollout.with_extension("jsonl.goal-replace"),"").unwrap();
  t.call("thread/resume",json!({"threadId":THREAD,"excludeTurns":true})).await.unwrap();
  let backend=t.hub.pinned_backend(THREAD).await.unwrap();
  backend.mark_active(THREAD);backend.mark_idle(THREAD); // completed turn: zero reaping grace below
  let old=t.call("thread/goal/get",json!({"threadId":THREAD})).await.unwrap();
  let fp=crate::host_application::codex_goal_from_response(THREAD,&old["result"]).unwrap().unwrap().fingerprint;
  let clear=json!({"threadId":THREAD,"requestId":uuid::Uuid::new_v4().to_string(),"step":"CLEAR","expectedGoalFingerprint":fp,"objective":null});
  if active_reply{
   assert_eq!(t.call("agbrio/goal/replace-step",clear).await.unwrap()["result"]["cleared"],true);
   std::fs::write(t.rollout.with_extension("jsonl.goal-replace-active-reply"),"").unwrap();
   let result=t.call("agbrio/goal/replace-step",json!({"threadId":THREAD,"requestId":uuid::Uuid::new_v4().to_string(),"step":"CREATE","expectedGoalFingerprint":null,"objective":"t-new approved task"})).await.unwrap();
   assert_eq!(result["result"]["goal"]["status"],"active");
  }else{
   backend.set_goal_active(THREAD,true);
   std::fs::write(t.rollout.with_extension("jsonl.goal-replace-error"),"").unwrap();
   assert!(t.call("agbrio/goal/replace-step",clear).await.unwrap().get("error").is_some());
  }
  assert!(backend.release_finished(Duration::ZERO).is_empty(),"ambiguous result must not release a possibly active Goal");
  assert!(backend.is_pinned(THREAD));assert_eq!(t.backend_calls("turn/start"),0);
  backend.set_goal_active(THREAD,false);
  assert_eq!(backend.release_finished(Duration::ZERO),vec![THREAD.to_string()],"confirmed inactive Goals still release their writer");
  t.hub.shut_down().await;
 }
}
