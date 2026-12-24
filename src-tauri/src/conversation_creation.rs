//! Authenticated owner creation, shared by desktop and paired mobile.
use crate::host_application::RouterCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Input {
    pub request_id: String,
    pub provider: String,
    pub directory: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub text: String,
}
#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "SCREAMING_SNAKE_CASE",
    deny_unknown_fields
)]
pub(crate) enum Command {
    Options,
    Create {
        input: Input,
    },
    Receipt {
        #[serde(rename = "requestId")]
        request_id: String,
    },
}
pub(crate) fn command_with_host(
    core: &RouterCore,
    host: &crate::HostRuntime,
    input: Command,
) -> Result<Value, String> {
    command(core, input)
}
pub(crate) fn command(core: &RouterCore, input: Command) -> Result<Value, String> {
    match input {
        Command::Options => {
            core.store.reclaim_inactive_watches(crate::local_safety::now())?;
            let capacity=core.store.codex_watch_capacity()?;
            let models = core.codex_creation_models();
            let mut projects = std::collections::BTreeSet::new();
            for w in core.store.codex_watches()? {
                if !w.cwd.is_empty() && std::path::Path::new(&w.cwd).is_dir() {
                    projects.insert(w.cwd);
                }
            }
            let claude:Result<Value,String> = Err("CLAUDE_DESKTOP_NATIVE_CREATION_PENDING".into());
            let antigravity = crate::antigravity::models();
            let mut options=
                json!({"providers":[{"id":"CODEX","label":"Codex","available":models.is_ok(),"reason":models.as_ref().err(),"models":models.as_ref().ok().map(|v|&v["models"])},{"id":"CLAUDE_CODE","label":"Claude Code","available":claude.is_ok(),"reason":claude.as_ref().err(),"models":claude.as_ref().ok().map(|v|&v["models"])},{"id":"ANTIGRAVITY","label":"Antigravity","available":antigravity.is_ok(),"reason":antigravity.as_ref().err(),"models":antigravity.as_ref().ok().map(|v|&v["models"]),"creationDefaults":antigravity.as_ref().ok().map(|v|&v["creationDefaults"])}],"projects":projects,"models":models.as_ref().ok().map(|v|&v["models"]).unwrap_or(&Value::Null)});
            // Only what is installed: the rest would be a list of things that cannot be chosen.
            if let Some(rows)=options["providers"].as_array_mut(){
                for agent in router_core::acp::AGENTS.iter().filter(|agent|agent.id!="ANTIGRAVITY"&&crate::antigravity::available(agent).is_ok()){
                    let known=crate::antigravity::agent_models(core,agent).unwrap_or_default();
                    rows.push(json!({"id":agent.id,"label":agent.label,"available":true,"reason":null,"models":known["models"]}));
                }
            }
            options["watchCapacity"]=json!(capacity);Ok(options)
        }
        Command::Receipt { request_id } => {
            reconcile_empty_creation(core,&request_id);
            serde_json::to_value(core.store.owner_conversation_creation(&request_id)?)
                .map_err(|_| "CONVERSATION_CREATION_RESPONSE_INVALID".into())
        }
        Command::Create { input } => {
            // Repeated requests are receipt reads even if provider state has changed.
            // Retain the original payload: a removed directory, changed symlink target
            // or disconnected provider cannot turn an admitted request into NOT_STARTED.
            let payload =
                serde_json::to_value(&input).map_err(|_| "CONVERSATION_CREATION_INPUT_INVALID")?;
            if let Some(receipt) = core
                .store
                .matching_owner_conversation_creation(&input.request_id, &payload)?
            {
                return serde_json::to_value(receipt)
                    .map_err(|_| "CONVERSATION_CREATION_RESPONSE_INVALID".into());
            }
            let agent = router_core::acp::by_id(&input.provider);
            if agent.is_none() && !matches!(input.provider.as_str(), "CODEX" | "CLAUDE_CODE") {
                return Err("CONVERSATION_CREATION_PROVIDER_UNAVAILABLE_NOT_STARTED".into());
            }
            if input.provider=="CLAUDE_CODE"{return Err("CONVERSATION_CREATION_CLAUDE_DESKTOP_PENDING_NOT_STARTED".into());}
            if input.text.trim().is_empty() || input.text.len() > 100000 {
                return Err("CONVERSATION_CREATION_INSTRUCTION_INVALID_NOT_STARTED".into());
            }
            let directory = crate::assistant_operations::create_directory(&input.directory)
                .map_err(|_| "CONVERSATION_CREATION_PROJECT_UNAVAILABLE_NOT_STARTED")?;
            let settings = crate::codex::creation::Settings {
                model: input.model.clone(),
                effort: input.effort.clone(),
                service_tier: None,
            };
            match input.provider.as_str() {
                "CODEX" => core.validate_codex_creation_settings(&settings),
                "CLAUDE_CODE" => crate::claude_creation::preflight(
                    &directory,
                    input.model.as_deref(),
                    input.effort.as_deref(),
                ),
                "ANTIGRAVITY" => crate::antigravity::preflight(input.model.as_deref(), input.effort.as_deref()),
                // What it offers is checked by the app itself once the conversation is open.
                _ => agent.map_or(Err("CONVERSATION_CREATION_PROVIDER_UNAVAILABLE_NOT_STARTED".into()), crate::antigravity::available),
            }
            .map_err(|_| "CONVERSATION_CREATION_SETTINGS_UNAVAILABLE_NOT_STARTED")?;
            let (receipt,mut slot,claimed)=if input.provider=="CODEX"{core.store.claim_owner_conversation_with_watch_slot(&input.request_id,&payload)?}else{let(r,claimed)=core.store.claim_owner_conversation_creation(&input.request_id,&payload)?;(r,None,claimed)};
            if !claimed {
                return serde_json::to_value(receipt)
                    .map_err(|_| "CONVERSATION_CREATION_RESPONSE_INVALID".into());
            }
            if input.provider == "CLAUDE_CODE" {
                return crate::claude_creation::create(core, input, directory);
            }
            let mut new_native:Option<String>=None;let mut first_message_attempted=false;
            let result = (|| -> Result<Value, String> {
                if let Some(agent) = agent {
                    let mut created = crate::antigravity::create_empty(
                        core,
                        agent,
                        &input.request_id,
                        &directory,
                        input.model.as_deref(),
                        input.effort.as_deref(),
                    )?;
                    let key = created["threadId"]
                        .as_str()
                        .ok_or("ANTIGRAVITY_NATIVE_IDENTITY_UNCONFIRMED")?;
                    let generation = created["watch"]["generation"]
                        .as_i64()
                        .ok_or("ANTIGRAVITY_NATIVE_IDENTITY_UNCONFIRMED")?;
                    let delivery = crate::antigravity::send(
                        core,
                        key,
                        &input.request_id,
                        generation,
                        "SEND",
                        input.text,
                        Default::default(),
                        false,
                    )?;
                    created["firstMessageSent"] = json!(delivery["status"] == "SENT");
                    created["delivery"] = delivery;
                    return Ok(created);
                }
                let created = core.start_configured_codex_thread(&directory, &settings)?;
                let id = created
                    .pointer("/thread/id")
                    .and_then(Value::as_str)
                    .filter(|s| uuid::Uuid::parse_str(s).is_ok())
                    .ok_or("CONVERSATION_CREATION_NATIVE_ID_UNCONFIRMED")?;
                new_native=Some(id.into());
                core.store
                    .checkpoint_owner_conversation_created(&input.request_id, id)?;
                crate::codex::creation::verify(&created, &settings)?;
                core.store.enable_codex_watch_with_slot(
                    id,
                    "新 Codex 对话",
                    &directory,
                    &router_core::store::codex_watch::WatchSnapshot {
                        state: "IDLE".into(),
                        turn_id: None,
                        item_id: None,
                        text: String::new(),
                    },
                    slot.as_mut().ok_or("WATCH_CAPACITY_SLOT_MISSING")?,
                ).map_err(|code|if code=="WATCH_LIMIT_REACHED"{"CONVERSATION_CREATION_WATCH_REGISTRATION_FULL".into()}else{code})?;
                let watch = core.store.codex_chat_context(id)?;
                first_message_attempted=true;
                let delivery = crate::watch_chat::command(
                    core,
                    crate::watch_chat::ChatCommand::Send {
                        thread_id: id.into(),
                        id: input.request_id.clone(),
                        generation: watch.generation,
                        source_sequence: None,
                        expected_turn_id: None,
                        mode: "SEND".into(),
                        queue_requested: false,
                        text: input.text,
                        options: crate::watch_chat::ReplyOptions::default(),
                    },
                )?;
                Ok(
                    json!({"threadId":id,"watch":watch,"delivery":delivery,"firstMessageSent":delivery["status"]=="SENT","automaticRetry":false}),
                )
            })();
            let receipt=match result{
   Ok(value)=>core.store.finish_owner_conversation_creation(&input.request_id,&value,false)?,
   Err(code)=>{
    let cancellable=match core.store.watch_reply(&input.request_id){Ok(None)=>{first_message_attempted=false;true},Ok(Some(r))if matches!(r.status.as_str(),"QUEUED"|"FAILED"|"CANCELLED")=>new_native.as_ref().is_some_and(|id|core.store.abandon_watch_reply(id,&input.request_id).unwrap_or(false)),_=>false};
    if cancellable&&new_native.as_ref().is_some_and(|id|discard_empty_creation(core,id,&directory).is_ok()){
     let id=new_native.as_deref().unwrap();
     match core.store.registered_codex_watch(id){Ok(_)=>core.store.set_watch_item_removed("WATCH",id,true)?,Err(code)if code=="WATCH_CONVERSATION_NOT_REGISTERED"=>{},Err(code)=>return Err(code)}
     core.store.reject_owner_creation_after_confirmed_empty_rollback(&input.request_id,id,&json!({"error":code,"phase":"BEFORE_FIRST_MESSAGE","rollbackConfirmed":true,"firstMessageSent":false,"nativeMessageAttempted":false,"automaticRetry":false}))?
    }else{finish_creation_error(core,&input.request_id,&code,first_message_attempted)?}
   },
  };
            serde_json::to_value(receipt)
                .map_err(|_| "CONVERSATION_CREATION_RESPONSE_INVALID".into())
        }
    }
}
// Read-only original-receipt reconciliation. No creation/resume/send/rollback is
// performed here. An unavailable adapter or index is still UNKNOWN.
fn reconcile_empty_creation(core:&RouterCore,request:&str){
 let Ok(Some((native,cwd)))=core.store.empty_creation_probe(request)else{return};
 if uuid::Uuid::parse_str(&native).is_err(){return}
 use router_core::codex::source_index::{self,Availability};
 if !matches!(source_index::current(&native,&cwd),Ok(None|Some(Availability::FileMissing))){return}
 let Ok(mut session)=core.session.lock()else{return};let Some(adapter)=session.adapter.as_mut()else{return};
 let Err(error)=adapter.request_with_timeout("thread/read",json!({"threadId":native,"includeTurns":false}),std::time::Duration::from_secs(3))else{return};
 let Some(raw)=error.strip_prefix("Codex JSON-RPC error: ")else{return};
 let Ok(value)=serde_json::from_str::<Value>(raw)else{return};
 if value["code"]!=-32600 || ![format!("thread not loaded: {native}"),format!("thread not found: {native}")].iter().any(|s|value["message"].as_str()==Some(s)){return}
 let _=core.store.reject_creation_after_absence_proof(request,&native,&cwd);
}
fn discard_empty_creation(core:&RouterCore,id:&str,cwd:&str)->Result<(),String>{
 let mut session=core.session.lock().map_err(|_|"CONVERSATION_CREATION_ROLLBACK_UNCONFIRMED")?;let adapter=session.adapter.as_mut().ok_or("CONVERSATION_CREATION_ROLLBACK_UNCONFIRMED")?;
 let metadata=adapter.request_with_timeout("thread/read",json!({"threadId":id,"includeTurns":false}),std::time::Duration::from_secs(3))?;
 if !router_core::codex::identity::matches_thread(&metadata["thread"],id,cwd){return Err("CONVERSATION_CREATION_ROLLBACK_UNCONFIRMED".into())}
 let result=adapter.request_with_timeout("agbrio/creation/discard-empty",json!({"threadId":id}),std::time::Duration::from_secs(10))?;
 if result["discarded"]!=true{return Err("CONVERSATION_CREATION_ROLLBACK_UNCONFIRMED".into())}Ok(())
}
fn finish_creation_error(core:&RouterCore,request:&str,_code:&str,first_message_attempted:bool)->Result<router_core::store::conversation_creation::CreationReceipt,String>{
 let result=if first_message_attempted{json!({"error":"CONVERSATION_CREATION_UNCONFIRMED_CHECK_ORIGINAL_RECEIPT","automaticRetry":false})}else{json!({"error":"CONVERSATION_CREATION_BEFORE_FIRST_MESSAGE_ROLLBACK_UNCONFIRMED","phase":"BEFORE_FIRST_MESSAGE","nativeMessageAttempted":false,"rollbackConfirmed":false,"automaticRetry":false})};
 core.store.finish_owner_conversation_creation(request,&result,true)
}

#[cfg(test)]
#[path = "conversation_creation_live.rs"]
mod live;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    fn fixture() -> (tempfile::TempDir, RouterCore) {
        let d = tempfile::tempdir().unwrap();
        let store = Arc::new(crate::RouterStore::open_at(d.path().join("router.sqlite")).unwrap());
        let core = RouterCore {
            store,
            session: Arc::new(Mutex::new(Default::default())),
        };
        (d, core)
    }
    fn fill_watches(core:&RouterCore,cwd:&str){for i in 0..router_core::store::codex_watch::MAX_ACTIVE_WATCHES{core.store.enable_codex_watch(&format!("capacity-{i}"),"fixture",cwd,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();}}
    #[test]fn model_verification_failure_discards_only_an_empty_creation_and_retains_uncertain_rollback(){
        for lost in [false,true]{
            let(d,core)=fixture();let cwd=d.path().to_string_lossy().into_owned();let log=d.path().join("native-calls.txt");let native=uuid::Uuid::new_v4().to_string();
            let script=r#"const fs=require('node:fs'),rl=require('node:readline');const[cwd,log,id,lost]=process.argv.slice(1);rl.createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id===undefined)return;fs.appendFileSync(log,q.method+'\n');const reply=result=>process.stdout.write(JSON.stringify({id:q.id,result})+'\n');if(q.method==='initialize')return reply({});if(q.method==='model/list')return reply({data:[{id:'chosen',model:'chosen',supportedReasoningEfforts:[]}],nextCursor:null});if(q.method==='thread/start')return reply({thread:{id,cwd},model:'different',reasoningEffort:null,serviceTier:null});if(q.method==='thread/read')return reply({thread:{id,cwd,status:{type:'idle'}}});if(q.method==='agbrio/creation/discard-empty'){if(lost==='true')return process.stdout.write(JSON.stringify({id:q.id,error:{code:-32603,message:'fixture rollback reply lost'}})+'\n');return reply({discarded:true});}throw Error('Unexpected native call '+q.method);});"#;
            let mut process=std::process::Command::new("node");process.args(["-e",script,&cwd,log.to_str().unwrap(),&native,if lost{"true"}else{"false"}]);let mut adapter=crate::codex::adapter::CodexAdapter::start_shared_validation(process,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();core.session.lock().unwrap().adapter=Some(adapter);
            let id=uuid::Uuid::new_v4().to_string();let input=||Input{request_id:id.clone(),provider:"CODEX".into(),directory:cwd.clone(),model:Some("chosen".into()),effort:None,text:"fixture never submitted".into()};
            let result=command(&core,Command::Create{input:input()}).unwrap();assert_eq!(result["status"],if lost{"UNKNOWN"}else{"REJECTED"});assert_eq!(result["result"]["nativeMessageAttempted"],false);assert_eq!(result["result"]["rollbackConfirmed"],!lost);assert_eq!(core.store.codex_watch_capacity().unwrap().reserved,0);
            assert_eq!(command(&core,Command::Create{input:input()}).unwrap(),result);let calls=std::fs::read_to_string(log).unwrap();assert_eq!(calls.lines().filter(|s|*s=="thread/start").count(),1);assert_eq!(calls.lines().filter(|s|*s=="turn/start").count(),0);assert_eq!(calls.lines().filter(|s|*s=="agbrio/creation/discard-empty").count(),1);
        }
    }
    #[test]fn full_capacity_is_durably_rejected_before_any_native_create(){
        let(d,core)=fixture();let cwd=d.path().to_string_lossy().into_owned();fill_watches(&core,&cwd);
        let id=uuid::Uuid::new_v4().to_string();let input=||Input{request_id:id.clone(),provider:"CODEX".into(),directory:cwd.clone(),model:None,effort:None,text:"never sent".into()};
        let result=command(&core,Command::Create{input:input()}).unwrap();assert_eq!(result["status"],"REJECTED");assert!(result["nativeId"].is_null());assert_eq!(result["result"]["nativeMessageAttempted"],false);assert!(core.session.lock().unwrap().adapter.is_none());
        core.store.pause_codex_watch("capacity-0").unwrap();let repeated=command(&core,Command::Create{input:input()}).unwrap();assert_eq!(repeated,result);assert!(core.store.require_watch_capacity().is_ok());
    }
    #[test]fn pre_message_rollback_failure_stays_unknown_and_never_recreates(){
        let(d,core)=fixture();let id=uuid::Uuid::new_v4().to_string();let input=||Input{request_id:id.clone(),provider:"CODEX".into(),directory:d.path().to_string_lossy().into_owned(),model:None,effort:None,text:"never sent".into()};let payload=serde_json::to_value(input()).unwrap();
        core.store.claim_owner_conversation_creation(&id,&payload).unwrap();core.store.checkpoint_owner_conversation_created(&id,"same-native").unwrap();
        let r=finish_creation_error(&core,&id,"rollback lost",false).unwrap();assert_eq!(r.status,"UNKNOWN");assert_eq!(r.result.as_ref().unwrap()["rollbackConfirmed"],false);
        let repeated=command(&core,Command::Create{input:input()}).unwrap();assert_eq!(repeated["nativeId"],"same-native");assert_eq!(repeated["status"],"UNKNOWN");assert!(core.store.watch_reply(&id).unwrap().is_none());
    }
    #[test]
    fn unavailable_provider_is_not_silently_replaced_and_creates_no_intent() {
        let (d, core) = fixture();
        let id = uuid::Uuid::new_v4().to_string();
        for provider in ["UNSUPPORTED", "INVALID"] {
            let result = command(
                &core,
                Command::Create {
                    input: Input {
                        request_id: id.clone(),
                        provider: provider.into(),
                        directory: d.path().to_string_lossy().into_owned(),
                        model: None,
                        effort: None,
                        text: "fixture: never sent".into(),
                    },
                },
            );
            assert!(result.unwrap_err().ends_with("NOT_STARTED"));
            assert!(core.store.owner_conversation_creation(&id).is_err());
        }
    }
    #[test]
    fn invalid_project_or_unavailable_model_cannot_start_a_native_creation() {
        let (d, core) = fixture();
        let id = uuid::Uuid::new_v4().to_string();
        let input = |directory: String| Input {
            request_id: id.clone(),
            provider: "CODEX".into(),
            directory,
            model: Some("fixture-model".into()),
            effort: None,
            text: "fixture: never sent".into(),
        };
        assert!(command(
            &core,
            Command::Create {
                input: input(d.path().join("absent").to_string_lossy().into_owned())
            }
        )
        .unwrap_err()
        .ends_with("NOT_STARTED"));
        assert!(command(
            &core,
            Command::Create {
                input: input(d.path().to_string_lossy().into_owned())
            }
        )
        .unwrap_err()
        .ends_with("NOT_STARTED"));
        assert!(core.store.owner_conversation_creation(&id).is_err());
    }
    #[test]
    fn admitted_creation_returns_original_receipt_even_when_project_and_provider_are_unavailable() {
        let (d, core) = fixture();
        let id = uuid::Uuid::new_v4().to_string();
        let input = || Input {
            request_id: id.clone(),
            provider: "CODEX".into(),
            directory: d
                .path()
                .join("no-longer-present")
                .to_string_lossy()
                .into_owned(),
            model: Some("fixture-unavailable".into()),
            effort: None,
            text: "fixture: never sent".into(),
        };
        let payload = serde_json::to_value(input()).unwrap();
        core.store
            .claim_owner_conversation_creation(&id, &payload)
            .unwrap();
        core.store
            .checkpoint_owner_conversation_created(&id, "original-native")
            .unwrap();
        core.store
            .finish_owner_conversation_creation(&id, &json!({"automaticRetry":false}), true)
            .unwrap();
        let r = command(&core, Command::Create { input: input() }).unwrap();
        assert_eq!(r["status"], "UNKNOWN");
        assert_eq!(r["nativeId"], "original-native");
        let mut changed = input();
        changed.text.push_str(" changed");
        assert_eq!(
            command(&core, Command::Create { input: changed }).unwrap_err(),
            "CONVERSATION_CREATION_REQUEST_CHANGED"
        );
    }
}
