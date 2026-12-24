//! Owner-selected task notice routing. Only fixed metadata enters Codex; all
//! native send guards/receipts remain in WatchChat. No MCP scope is enlarged.
use crate::host_application::{RouterCore,Session};
use router_core::store::RouterStore;
use std::sync::{Arc,Mutex,atomic::{AtomicBool,AtomicUsize,Ordering}};
use sha2::{Digest,Sha256};

use router_core::store::management_zones::{Change,Conversation};
use serde_json::{json,Value};
use std::collections::{HashMap,HashSet};

pub(crate) fn read(core:&RouterCore,refresh_titles:bool)->Result<Value,String>{
    let mut view=core.store.management_zones()?;
    let desktop=if refresh_titles {crate::claude_code_desktop::fresh_sessions()} else {crate::claude_code_desktop::sessions()};
    let metadata:HashMap<_,_>=desktop.iter().map(|s|(format!("claude_code:{}",s.session_id),s)).collect();
    fn decorate(value:&mut Value,metadata:&HashMap<String,&crate::claude_code_desktop::DesktopSession>){
        match value{
            Value::Object(object)=>{
                if object.get("provider").and_then(Value::as_str)==Some("CODEX"){
                    if let (Some(id),Some(cwd))=(object.get("threadId").and_then(Value::as_str),object.get("cwd").and_then(Value::as_str)){
                        let current=object.get("label").and_then(Value::as_str).unwrap_or_default();
                        if let Some(title)=router_core::codex::source_index::current_display_title(id,cwd).and_then(|title|title.for_watch(current)){object.insert("label".into(),json!(title));}
                    }
                }
                if object.contains_key("provider"){
                    let native=object.get("threadId").and_then(Value::as_str).and_then(|id|metadata.get(id));
                    let cwd=object.get("cwd").and_then(Value::as_str);
                    if let Some(s)=native.filter(|s|cwd.is_some_and(|cwd|router_core::claude_code::same_root(cwd,&s.cwd)||router_core::claude_code::spare_root(cwd))){
                        if let Some(title)=&s.title{object.insert("label".into(),json!(title));}
                        if let Some(local)=&s.local_id{object.insert("localSessionId".into(),json!(local));}
                    }
                }
                for v in object.values_mut(){decorate(v,metadata);}
            }
            Value::Array(rows)=>for row in rows{decorate(row,metadata);},_=>{},
        }
    }
    if let Some(rows)=view["candidates"].as_array_mut(){
        let existing:HashSet<_>=rows.iter().filter_map(|row|row["threadId"].as_str().map(str::to_owned)).collect();
        rows.retain(|row|!metadata.get(row["threadId"].as_str().unwrap_or_default()).is_some_and(|s|s.archived));
        for s in desktop.iter().filter(|s|!s.archived){
            let id=format!("claude_code:{}",s.session_id);
            if existing.contains(&id){continue;}
            rows.push(json!(Conversation{thread_id:id,label:format!("Claude Code · {}",&s.session_id[..8]),provider:"CLAUDE_CODE".into(),cwd:s.cwd.clone(),generation:1,state:"DESKTOP".into(),checked_at:s.last_activity,available:false,watch_enabled:false}));
        }
    }
    decorate(&mut view,&metadata);
    // Only the desktop/PWA presentation consumes this metadata. Assignments,
    // revisions and notification subscriptions are deliberately untouched.
    if let Some(zones)=view["zones"].as_array_mut(){
        for zone in zones{
            let Some(members)=zone["members"].as_array_mut() else{continue;};
            for member in members{
                let row=&mut member["conversation"];
                let Some(id)=row["threadId"].as_str() else{continue;};
                let Some(cwd)=row["cwd"].as_str() else{continue;};
                let activity=match row["provider"].as_str(){
                    Some("CODEX")=>router_core::codex::source_index::current_activity_at(id,cwd),
                    Some("CLAUDE_CODE")=>metadata.get(id).filter(|s|router_core::claude_code::same_root(&s.cwd,cwd)).map(|s|s.last_activity),
                    Some("PI")=>id.strip_prefix("pi:").and_then(|sid|core.store.pi_management_activity(sid)),
                    _=>None,
                };
                if let Some(at)=activity.filter(|at|*at>0){row["lastActivityAt"]=json!(at);}
            }
        }
    }
    Ok(view)
}

/// Shared by the owner desktop, paired PWA and current-user local control.
pub(crate) fn change(core:&RouterCore,input:&Change)->Result<Value,String>{
    change_with_identity(core,input,None)
}
fn change_with_identity(core:&RouterCore,input:&Change,identity:Option<&[u8]>)->Result<Value,String>{
    let desktop=if matches!(input.action.as_str(),"CREATE"|"APPOINT"){
        input.manager_id.as_deref().and_then(|id|id.strip_prefix("claude_code:")).and_then(|sid|{
            crate::claude_code_desktop::fresh_sessions().into_iter().find(|s|s.session_id==sid&&!s.archived)
        })
    }else{None};
    core.store.change_management_zone_with_identity(input,desktop.as_ref().map(|s|s.cwd.as_str()),identity)
}

#[derive(Clone,PartialEq,Eq,serde::Deserialize,serde::Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct ManagerTarget {provider:String,session_id:String}

pub(crate) fn replace(core:&RouterCore,request_id:&str,zone_id:&str,expected_revision:i64,target:&ManagerTarget)->Result<Value,String>{
    if uuid::Uuid::parse_str(zone_id).is_err()||expected_revision<1{
        return Err("MANAGEMENT_REQUEST_INVALID".into());
    }
    let identity=serde_json::to_vec(&("REPLACE_ZONE_MANAGER",zone_id,expected_revision,target)).map_err(|_|"MANAGEMENT_REQUEST_INVALID")?;
    if let Some(receipt)=core.store.management_change_receipt(request_id,&identity)?{return Ok(receipt);}
    let manager_id=match target.provider.as_str(){
        "CLAUDE_CODE"=>{
            let sid=if let Some(local)=target.session_id.strip_prefix("local_"){
                if !crate::claude_code_desktop::native_uuid(local){return Err("MANAGEMENT_CONVERSATION_INVALID".into());}
                crate::claude_code_desktop::resolve_local(&target.session_id)?
            }else{
                if !crate::claude_code_desktop::native_uuid(&target.session_id){return Err("MANAGEMENT_CONVERSATION_INVALID".into());}
                target.session_id.clone()
            };
            format!("claude_code:{sid}")
        }
        "CODEX" if uuid::Uuid::parse_str(&target.session_id).is_ok()=>target.session_id.clone(),
        "ANTIGRAVITY" if uuid::Uuid::parse_str(target.session_id.strip_prefix("antigravity:").unwrap_or(&target.session_id)).is_ok()=>format!("antigravity:{}",target.session_id.strip_prefix("antigravity:").unwrap_or(&target.session_id)),
        // The other ACP apps name their sessions themselves; not every one uses a UUID.
        provider=>{
            let agent=router_core::acp::by_id(provider).filter(|agent|agent.id!="ANTIGRAVITY").ok_or("MANAGEMENT_MANAGER_UNSUPPORTED")?;
            let native=target.session_id.strip_prefix(agent.prefix).unwrap_or(&target.session_id);
            if !router_core::acp::valid_native(native){return Err("MANAGEMENT_CONVERSATION_INVALID".into());}
            format!("{}{native}",agent.prefix)
        }
    };
    change_with_identity(core,&Change{request_id:request_id.into(),action:"APPOINT".into(),zone_id:Some(zone_id.into()),revision:Some(expected_revision),name:None,manager_id:Some(manager_id),thread_id:None,generation:None,from_revision:None,from_zone_id:None,thread_ids:None,report_mode:None,report_target_zone_id:None,auto_continue:None,auto_continue_review:None},Some(&identity))
}

fn request_id(notice:&str,attempt:i64)->String{
    let digest=Sha256::digest(format!("management-metadata-v1:{notice}:{attempt}"));
    let mut bytes=[0;16];bytes.copy_from_slice(&digest[..16]);
    bytes[6]=(bytes[6]&15)|64;bytes[8]=(bytes[8]&63)|128;
    uuid::Uuid::from_bytes(bytes).to_string()
}
fn submit(core:&RouterCore,intent:router_core::store::watch_reply::WatchReply){
    if intent.status=="QUEUED"{let _=crate::watch_chat::management_notice_command(core,&intent.id);}
}
/// Called from the existing Host maintenance clock, independent of whether a
/// Codex adapter is connected. A single bounded worker cannot block resource
/// alerts or multiply native writers while an earlier read is still pending.
pub(crate) fn maintain(core:&RouterCore){
    static RUNNING:AtomicBool=AtomicBool::new(false);
    if core.store.management_active()!=Ok(true)||RUNNING.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).is_err(){return;}
    let store=core.store.clone();let session=core.session.clone();
    struct Reset;impl Drop for Reset{fn drop(&mut self){RUNNING.store(false,Ordering::Release);}}
    if std::thread::Builder::new().name("management-notices".into()).spawn(move||{let _reset=Reset;poll(&store,&session);}).is_err(){RUNNING.store(false,Ordering::Release);}
}
pub(crate) fn poll(store:&Arc<RouterStore>,session:&Arc<Mutex<Session>>){
    let _=store.sync_management_routes();let _=store.observe_management_passive();let _=store.observe_antigravity_notices();
    crate::member_auto_continue::poll(&RouterCore{store:store.clone(),session:session.clone()});
    {
        use std::sync::atomic::AtomicI64;
        static LAST_STALL_CHECK:AtomicI64=AtomicI64::new(0);
        let at=crate::local_safety::now();
        if at-LAST_STALL_CHECK.load(Ordering::Relaxed)>=60_000{
            LAST_STALL_CHECK.store(at,Ordering::Relaxed);
            let _=store.reclaim_inactive_watches(at);
            let _=store.detect_stalled_manager_zones(10*60_000,at);
        }
    }
    if let Ok(receivers)=store.due_notice_receiver_refreshes(crate::local_safety::now()){
        if !receivers.is_empty(){static NEXT_REFRESH:AtomicUsize=AtomicUsize::new(0);let start=NEXT_REFRESH.fetch_add(4,Ordering::Relaxed)%receivers.len();let core=RouterCore{store:store.clone(),session:session.clone()};
            for(provider,id)in receivers.iter().cycle().skip(start).take(receivers.len().min(4)){if router_core::acp::is_provider(provider){let _=crate::antigravity::notice_preflight(&core,id,false);}else{let _=crate::watch_chat::resource_notice_preflight(&core,id);}}
        }
    }
    let Ok(rows)=store.management_codex_deliveries()else{return};if rows.is_empty(){return;}
    static NEXT:AtomicUsize=AtomicUsize::new(0);
    let offset=NEXT.fetch_add(4,Ordering::Relaxed)%rows.len();
    let core=RouterCore{store:store.clone(),session:session.clone(),};
    for(n,s,old,attempt)in rows.iter().cycle().skip(offset).take(rows.len().min(4)){
        if n.status=="UNKNOWN"{
            if let Some(reply)=old{
                // QUEUED is a durable proof that native admission has not
                // happened. Resume that same intent/ID.
                if let Ok(Some(intent))=store.management_queued_intent(&n.id,reply){submit(&core,intent);}
                let _=store.reconcile_management_codex_notice(&n.id,reply);
                // Metadata-only notices can safely self-heal after proving via native
                // rollout inspection that no turn started for the unobserved attempt.
                if s.receiver_provider=="CODEX"{
                    if let Ok(Some(reply_row))=store.watch_reply(reply){
                        if reply_row.status=="UNKNOWN"&&matches!(reply_row.error_code.as_deref(),Some("REPLY_ACK_UNOBSERVED"|"HOST_RESTART_ACK_UNKNOWN")){
                            if crate::watch_chat::probe_unobserved_codex_notice(&core,&reply_row)==Ok(true){
                                match store.retry_unobserved_management_codex_notice(&n.id,reply,3){
                                    Ok(false)=>{let _=store.escalate_failed_management_notice(&n.id,"NOTICE_DELIVERY_FAILED",crate::local_safety::now());}
                                    _=>{}
                                }
                            }
                        }
                    }
                }
            }
            continue;
        }
        if store.watch_failure_breaker_tripped(&s.binding.receiver_sid)==Ok(true){continue;}
        let preflight=if router_core::acp::is_provider(&s.receiver_provider){crate::antigravity::notice_preflight(&core,&s.binding.receiver_sid,false)}else{crate::watch_chat::resource_notice_preflight(&core,&s.binding.receiver_sid)};
        let Ok((watch,mode,turn))=preflight else{continue};
        // Automatic task metadata waits in the durable notice journal. Only
        // human/reviewed guidance may STEER a running Codex turn.
        if s.receiver_provider=="CODEX"&&(mode!="SEND"||store.require_no_watch_reply_writer(&s.binding.receiver_sid).is_err()){continue;}
        if watch.cwd!=s.binding.receiver_cwd{continue;}
        let id=request_id(&n.id,*attempt);
        let options=serde_json::to_value(crate::watch_chat::ReplyOptions::default()).unwrap_or_default();
        let intent=router_core::store::watch_reply::WatchReply{id:id.clone(),thread_id:watch.thread_id,cwd:watch.cwd,generation:watch.generation,source_sequence:None,expected_turn_id:turn,mode,text:n.text.clone(),options,payload_hash:String::new(),status:"QUEUED".into(),turn_id:None,error_code:None,created_at:0,updated_at:0};
        if store.claim_management_codex_notice(&n.id,&intent)!=Ok(true){continue;}
        if let Ok(Some(intent))=store.management_queued_intent(&n.id,&id){submit(&core,intent);}
        let _=store.reconcile_management_codex_notice(&n.id,&id);
        // One new native metadata submission per observer pass. Unknown attempts
        // on any recipient are read back, never resubmitted after a restart.
        break;
    }
}

#[cfg(test)]mod tests{
    use super::*;
    use serde_json::json;
    /// The receiver refresh that poll() runs once its last observation is 15 s old.
    fn refresh(store:&Arc<RouterStore>,session:&Arc<Mutex<Session>>,manager:&str){
        assert_eq!(store.due_notice_receiver_refreshes(crate::local_safety::now()+20_000).unwrap(),vec![("CODEX".to_owned(),manager.to_owned())],"a held notice must keep its manager due for refresh");
        crate::watch_chat::resource_notice_preflight(&RouterCore{store:store.clone(),session:session.clone()},manager).unwrap();
    }
    /// Host polls on until the manager's previous turn has settled. Stop at the
    /// first unobserved attempt: one more poll would already heal it.
    fn attempt(store:&Arc<RouterStore>,session:&Arc<Mutex<Session>>,manager:&str)->router_core::store::watch_reply::WatchReply{
        let until=std::time::Instant::now()+std::time::Duration::from_secs(8);
        loop{
            poll(store,session);
            if let Some(r)=store.watch_replies(manager).unwrap().into_iter().find(|r|r.status=="UNKNOWN"){return r}
            // The refresh that poll() itself repeats once this observation is 15 s old.
            let _=crate::watch_chat::resource_notice_preflight(&RouterCore{store:store.clone(),session:session.clone()},manager);
            assert!(std::time::Instant::now()<until,"no unobserved attempt was made");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    #[test]fn codex_manager_receives_only_fixed_metadata_once_through_existing_native_guards(){
        let d=tempfile::tempdir().unwrap();let root=d.path().to_string_lossy().to_string();
        let store=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());
        let manager=uuid::Uuid::new_v4().to_string();let source=uuid::Uuid::new_v4().to_string();
        for(id,label)in [(&manager,"Manager"),(&source,"Executor")]{store.enable_codex_watch(id,label,&root,&router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("previous".into()),item_id:Some("final".into()),text:"private business text must not be relayed".into()}).unwrap();}
        let create:router_core::store::management_zones::Change=serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Fixture","managerId":manager})).unwrap();
        let zone=store.change_management_zone(&create).unwrap()["zoneId"].as_str().unwrap().to_string();
        store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":source,"generation":1})).unwrap()).unwrap();
        store.publish_management_event(&source,1,"source-turn","QUESTION","ACTION_REQUIRED",Some("request-a"),crate::local_safety::now()).unwrap();
        let log=d.path().join("metadata.jsonl");let stage=d.path().join("active.json");std::fs::write(&stage,"true").unwrap();
        let script=r#"const fs=require('node:fs');const [cwd,log,stage]=process.argv.slice(1);require('node:readline').createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id===undefined)return;const active=JSON.parse(fs.readFileSync(stage));let result={};if(q.method==='thread/read'||q.method==='thread/resume')result={thread:{id:q.params.threadId,cwd,status:{type:active?'active':'idle'}}};else if(q.method==='thread/turns/list')result={data:[{id:'previous',status:active?'inProgress':'completed',itemsView:'notLoaded'}],nextCursor:null};else if(q.method==='thread/items/list')result={data:[{turnId:'previous',item:{id:'final',type:'agentMessage',phase:'final_answer',text:'fixture previous'}}],nextCursor:null};else if(q.method==='thread/goal/get')result={goal:null};else if(q.method==='turn/start'){fs.appendFileSync(log,JSON.stringify(q.params)+'\n');result={turn:{id:'accepted-metadata'}};}else if(q.method!=='initialize')throw Error('unexpected '+q.method);process.stdout.write(JSON.stringify({id:q.id,result})+'\n');});"#;
        let mut command=std::process::Command::new("node");command.args(["-e",script,&root,log.to_str().unwrap(),stage.to_str().unwrap()]);
        let mut adapter=crate::codex::adapter::CodexAdapter::start_shared_validation(command,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();
        let session=Arc::new(Mutex::new(Session{adapter:Some(adapter),..Default::default()}));
        poll(&store,&session);assert!(!log.exists(),"automatic metadata must not STEER a running manager");
        assert!(store.management_codex_deliveries().unwrap().is_empty(),"a running manager is offered nothing");
        std::fs::write(&stage,"false").unwrap();refresh(&store,&session,&manager);
        let priority=router_core::store::watch_reply::WatchReply{id:uuid::Uuid::new_v4().to_string(),thread_id:manager.clone(),cwd:root.clone(),generation:1,source_sequence:None,expected_turn_id:Some("previous".into()),mode:"QUEUE".into(),text:"fictional accepted owner queue".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
        store.prepare_watch_reply(&priority).unwrap();poll(&store,&session);assert!(!log.exists(),"accepted owner queue precedes automatic metadata");store.abandon_watch_reply(&manager,&priority.id).unwrap();poll(&store,&session);
        let reopened=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());
        poll(&reopened,&session);
        let sent=std::fs::read_to_string(&log).unwrap_or_default();
        assert_eq!(sent.lines().count(),1,"{sent}");
        assert!(sent.contains("request-a"));assert!(sent.contains("metadata only"));assert!(sent.contains(&source));
        assert!(!sent.contains("private business text"));
        let core=RouterCore{store,session,};core.shutdown_owned_adapter();
    }
    #[test]fn failure_breaker_stops_management_notice_storm_after_three_failures(){
        let d=tempfile::tempdir().unwrap();let root=d.path().to_string_lossy().to_string();
        let store=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());
        let manager=uuid::Uuid::new_v4().to_string();let source=uuid::Uuid::new_v4().to_string();
        let snap=|state:&str,turn:&str|router_core::store::codex_watch::WatchSnapshot{state:state.into(),turn_id:Some(turn.into()),item_id:None,text:String::new()};
        for(id,label)in [(&manager,"Manager"),(&source,"Executor")]{store.enable_codex_watch(id,label,&root,&snap("RESULT_READY","base")).unwrap();}
        let create:router_core::store::management_zones::Change=serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Fixture","managerId":manager})).unwrap();
        let zone=store.change_management_zone(&create).unwrap()["zoneId"].as_str().unwrap().to_string();
        store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":source,"generation":1})).unwrap()).unwrap();
        store.publish_management_event(&source,1,"source-turn-1","TURN_RESULT","completed",None,crate::local_safety::now()).unwrap();
        // Trip the manager's failure breaker with 3 consecutive native FAILED turns.
        for t in ["fail-1","fail-2","fail-3"]{
            store.record_codex_watch(&manager,1,&snap("RUNNING",t)).unwrap();
            store.record_codex_watch(&manager,1,&snap("FAILED",t)).unwrap();
        }
        assert!(store.watch_failure_breaker_tripped(&manager).unwrap());
        let log=d.path().join("metadata.jsonl");
        let script=r#"const fs=require('node:fs');const [cwd,log]=process.argv.slice(1);require('node:readline').createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id===undefined)return;let result={};if(q.method==='thread/read'||q.method==='thread/resume')result={thread:{id:q.params.threadId,cwd,status:{type:'idle'}}};else if(q.method==='thread/turns/list')result={data:[{id:'fail-3',status:'failed',itemsView:'notLoaded'}],nextCursor:null};else if(q.method==='thread/items/list')result={data:[],nextCursor:null};else if(q.method==='thread/goal/get')result={goal:null};else if(q.method==='turn/start'){fs.appendFileSync(log,JSON.stringify(q.params)+'\n');result={turn:{id:'accepted-after-reset'}};}else if(q.method!=='initialize')throw Error('unexpected '+q.method);process.stdout.write(JSON.stringify({id:q.id,result})+'\n');});"#;
        let mut command=std::process::Command::new("node");command.args(["-e",script,&root,log.to_str().unwrap()]);
        let mut adapter=crate::codex::adapter::CodexAdapter::start_shared_validation(command,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();
        let session=Arc::new(Mutex::new(Session{adapter:Some(adapter),..Default::default()}));
        poll(&store,&session);
        assert!(!log.exists(),"tripped failure breaker must halt automatic management notice delivery");
        assert_eq!(store.management_codex_deliveries().unwrap()[0].0.status,"READY");
        // After manual continue resets the breaker, pending READY notices resume delivery.
        store.reset_watch_failure_breaker(&manager).unwrap();
        poll(&store,&session);
        assert_eq!(std::fs::read_to_string(&log).unwrap_or_default().lines().count(),1);
        let core=RouterCore{store,session};core.shutdown_owned_adapter();
    }
    #[test]fn unobserved_notice_auto_heals_via_rollout_and_clears_for_send_and_recover(){
        let d=tempfile::tempdir().unwrap();let root=d.path().to_string_lossy().to_string();
        let store=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());
        let manager=uuid::Uuid::new_v4().to_string();let source=uuid::Uuid::new_v4().to_string();
        let snap=|state:&str,turn:&str|router_core::store::codex_watch::WatchSnapshot{state:state.into(),turn_id:Some(turn.into()),item_id:Some("final".into()),text:"done".into()};
        for(id,label)in [(&manager,"PM"),(&source,"Config")]{store.enable_codex_watch(id,label,&root,&snap("RESULT_READY","prev-turn")).unwrap();}
        let zone=store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Eng","managerId":manager})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_string();
        store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":1,"threadId":source,"generation":1})).unwrap()).unwrap();
        // Rollout file under CODEX_HOME/sessions with only the previous turn.
        let sessions_dir=d.path().join("sessions");
        std::fs::create_dir_all(&sessions_dir).unwrap();
        let rollout=sessions_dir.join(format!("rollout-{manager}.jsonl"));
        std::fs::write(&rollout,format!("{}\n{}\n",
            json!({"timestamp":"2026-01-01T00:00:00Z","type":"session_meta","payload":{"id":manager,"cwd":root}}),
            json!({"timestamp":"2026-01-01T00:00:01Z","type":"event_msg","payload":{"type":"task_complete","turn_id":"prev-turn"}})
        )).unwrap();
        let prev_codex_home=std::env::var_os("CODEX_HOME");
        std::env::set_var("CODEX_HOME",d.path());
        struct RestoreEnv(Option<std::ffi::OsString>);
        impl Drop for RestoreEnv{fn drop(&mut self){if let Some(v)=&self.0{std::env::set_var("CODEX_HOME",v);}else{std::env::remove_var("CODEX_HOME");}}}
        let _restore_env=RestoreEnv(prev_codex_home);
        let log=d.path().join("starts.jsonl");
        let mode_file=d.path().join("mode.txt");
        std::fs::write(&mode_file,"timeout").unwrap();
        let script=r#"const fs=require('node:fs');const [cwd,rollout,log,modeFile]=process.argv.slice(1);let lastTurn='prev-turn';require('node:readline').createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id===undefined)return;let result={};if(q.method==='thread/read'||q.method==='thread/resume')result={thread:{id:q.params.threadId,cwd,path:rollout,status:{type:'idle'}}};else if(q.method==='thread/turns/list')result={data:[{id:lastTurn,status:'completed',itemsView:'notLoaded'}],nextCursor:null};else if(q.method==='thread/items/list')result={data:[{turnId:lastTurn,item:{id:'final',type:'agentMessage',phase:'final_answer',text:'prev'}}],nextCursor:null};else if(q.method==='thread/goal/get')result={goal:null};else if(q.method==='turn/start'){const mode=fs.readFileSync(modeFile,'utf8').trim();fs.appendFileSync(log,mode+':'+JSON.stringify(q.params)+'\n');if(mode==='timeout')return process.stdout.write(JSON.stringify({id:q.id,error:{code:-32000,message:'timeout'}})+'\n');lastTurn='new-turn-'+mode;fs.appendFileSync(rollout,JSON.stringify({timestamp:'2026-01-01T00:00:02Z',type:'event_msg',payload:{type:'task_complete',turn_id:lastTurn}})+'\n');process.stdout.write(JSON.stringify({id:q.id,result:{turn:{id:lastTurn}}})+'\n');process.stdout.write(JSON.stringify({method:'turn/completed',params:{threadId:q.params.threadId,turn:{id:lastTurn,status:'completed'}}})+'\n');return;}else if(q.method!=='initialize')throw Error('unexpected '+q.method);process.stdout.write(JSON.stringify({id:q.id,result})+'\n');});"#;
        let mut command=std::process::Command::new("node");command.args(["-e",script,&root,rollout.to_str().unwrap(),log.to_str().unwrap(),mode_file.to_str().unwrap()]);
        let mut adapter=crate::codex::adapter::CodexAdapter::start_shared_validation(command,Arc::new(|_|{})).unwrap();adapter.initialize().unwrap();
        let session=Arc::new(Mutex::new(Session{adapter:Some(adapter),..Default::default()}));
        let core=RouterCore{store:store.clone(),session:session.clone()};

        // 1. Notice delivery fails with REPLY_ACK_UNOBSERVED -> UNKNOWN.
        store.publish_management_event(&source,1,"turn-stuck","TURN_RESULT","completed",None,crate::local_safety::now()).unwrap();
        poll(&store,&session);
        let first_reply=store.watch_replies(&manager).unwrap().into_iter().find(|r|r.status=="UNKNOWN").expect("first attempt should be UNKNOWN");
        assert_eq!(first_reply.error_code.as_deref(),Some("REPLY_ACK_UNOBSERVED"));

        // 2. Owner/manager manual SEND is NOT permanently blocked by the unobserved system notice UNKNOWN.
        std::fs::write(&mode_file,"manual").unwrap();
        let manual_id=uuid::Uuid::new_v4().to_string();
        let sent=crate::watch_chat::command(&core,crate::watch_chat::ChatCommand::Send{thread_id:manager.clone(),id:manual_id.clone(),generation:1,source_sequence:None,expected_turn_id:Some("prev-turn".into()),mode:"SEND".into(),queue_requested:false,text:"manual dispatch".into(),options:Default::default()}).unwrap();
        assert_eq!(sent["status"],"SENT");
        assert_eq!(store.watch_reply(&first_reply.id).unwrap().unwrap().status,"ACKNOWLEDGED");

        // 3. Auto-heal: simulate another UNKNOWN system notice and verify poll() clears & retries it.
        store.publish_management_event(&source,1,"turn-stuck-2","TURN_RESULT","completed",None,crate::local_safety::now()).unwrap();
        std::fs::write(&mode_file,"timeout").unwrap();
        let second_unknown=attempt(&store,&session,&manager);
        // Verify RECOVER_UNKNOWN_CHAT no longer rejects system management notices with REPLY_RECOVERY_ORIGINAL_CHANGED.
        let grant=store.create_assistant_instance_grant(router_core::store::assistant::InstanceGrantInput{label:"test".into(),rules:vec![router_core::store::assistant::BriefRule{id:"routine".into(),text:"Allow recovery in test".into()}],expires_at:crate::local_safety::now()+600_000}).unwrap().id;
        let action=store.prepare_assistant_action(&grant,router_core::store::assistant_actions::ActionInput{request_id:uuid::Uuid::new_v4().to_string(),operation:"RECOVER_UNKNOWN_CHAT".into(),input:json!({"threadId":manager,"replyId":second_unknown.id,"generation":1})}).unwrap();
        let aid=action.id.clone();
        store.claim_assistant_action(&grant,router_core::store::assistant_actions::ActionApproval{action_id:aid.clone(),expected_hash:action.payload_hash,rule_id:None,use_owner_answer:false,assessment:"Same original content".into()}).unwrap();
        std::fs::write(&mode_file,"recovered").unwrap();
        let rec=crate::watch_chat::recover_unknown(&core,&aid,&manager,&second_unknown.id,1).unwrap();
        assert_eq!(rec["delivery"],"SENT");
        assert_eq!(store.watch_reply(&second_unknown.id).unwrap().unwrap().status,"ACKNOWLEDGED");

        // 4. Auto-heal via poll() alone without manual RECOVER: retries after backoff and succeeds.
        store.publish_management_event(&source,1,"turn-stuck-3","TURN_RESULT","completed",None,crate::local_safety::now()).unwrap();
        std::fs::write(&mode_file,"timeout").unwrap();
        let third_unknown=attempt(&store,&session,&manager);
        std::fs::write(&mode_file,"autoheal").unwrap();
        poll(&store,&session);
        assert_eq!(store.watch_reply(&third_unknown.id).unwrap().unwrap().status,"ACKNOWLEDGED");
        std::thread::sleep(std::time::Duration::from_millis(3100));
        poll(&store,&session);
        assert!(store.watch_replies(&manager).unwrap().iter().any(|r|r.status=="SENT"&&r.turn_id.as_deref()==Some("new-turn-autoheal")));
        core.shutdown_owned_adapter();
    }
}
