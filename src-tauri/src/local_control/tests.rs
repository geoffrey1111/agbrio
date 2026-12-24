use super::*;
use std::sync::{Arc,Mutex,atomic::{AtomicUsize,Ordering}};
pub(super) fn fixture()->(tempfile::TempDir,RouterCore,HostRuntime){
    let temp=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(temp.path().join("router.db")).unwrap());
    let core=RouterCore{store,session:Arc::new(Mutex::new(Default::default()))};
    (temp,core,HostRuntime::default())
}
pub(super) fn request(command:&str,expected:Option<&str>)->Vec<u8>{serde_json::to_vec(&json!({"apiVersion":1,"requestId":uuid::Uuid::new_v4().to_string(),"command":command,"expectedInstance":expected})).unwrap()}
#[test]fn owner_operation_receipt_reads_original_config_rejection_without_replaying_or_reconfiguring(){
 let(_d,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
 let mut invalid:Value=serde_json::from_slice(&request("PRODUCTION_MONITOR_CONFIGURE",Some(host.instance_id()))).unwrap();
 invalid["productionMonitor"]=json!({"expectedRevision":0,"config":{}});
 let original=dispatch(&core,&host,&serde_json::to_vec(&invalid).unwrap(),&mut seen).0;
 assert_eq!(original["errorCode"],"PRODUCTION_MONITOR_CONFIG_INVALID");
 let mut query:Value=serde_json::from_slice(&request("OWNER_OPERATION_RECEIPT",Some(host.instance_id()))).unwrap();
 query["conversationCommand"]=json!({"requestId":invalid["requestId"]});
 let receipt=dispatch(&core,&host,&serde_json::to_vec(&query).unwrap(),&mut seen).0;
 assert_eq!(receipt["data"]["state"],"REJECTED");assert_eq!(receipt["data"]["command"],"PRODUCTION_MONITOR_CONFIGURE");assert_eq!(receipt["data"]["response"],original);
 assert_eq!(core.store.production_monitor_read().unwrap(),(0,Value::Null));
 query["expectedInstance"]=json!("another-host");assert_eq!(dispatch(&core,&host,&serde_json::to_vec(&query).unwrap(),&mut seen).0["errorCode"],"APP_CONTROL_INSTANCE_CHANGED");
 assert!(core.session.lock().unwrap().adapter.is_none());
}
#[test]fn owner_queue_cancel_is_exact_and_never_clears_an_attempted_write(){
 let(d,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
 core.store.enable_codex_watch("exact","fixture",d.path().to_str().unwrap(),&router_core::store::codex_watch::WatchSnapshot{state:"INTERRUPTED".into(),turn_id:Some("old".into()),item_id:None,text:String::new()}).unwrap();
 let id=uuid::Uuid::new_v4().to_string();let r=core.store.prepare_watch_reply(&router_core::store::watch_reply::WatchReply{id:id.clone(),thread_id:"exact".into(),cwd:d.path().to_string_lossy().into(),generation:1,source_sequence:None,expected_turn_id:Some("old".into()),mode:"QUEUE".into(),text:"obsolete metadata".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0}).unwrap();
 let mut q:Value=serde_json::from_slice(&request("CONVERSATION_COMMAND",None)).unwrap();q["conversationCommand"]=json!({"action":"CANCEL_QUEUED","threadId":"exact","generation":1,"replyId":id,"expectedHash":r.payload_hash});
 assert_eq!(dispatch(&core,&host,&serde_json::to_vec(&q).unwrap(),&mut seen).0["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
 q["requestId"]=json!(uuid::Uuid::new_v4().to_string());q["expectedInstance"]=json!(host.instance_id());
 let bytes=serde_json::to_vec(&q).unwrap();let first=dispatch(&core,&host,&bytes,&mut seen).0;assert_eq!(first["data"]["status"],"CANCELLED");assert_eq!(dispatch(&core,&host,&bytes,&mut seen).0,first);
 assert_eq!(core.store.watch_reply(&id).unwrap().unwrap().status,"CANCELLED");
}
#[test]
fn patrol_owner_commands_pin_host_validate_zone_and_replay_without_resetting_state(){
    let(_temp,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
    let status=dispatch(&core,&host,&request("PATROL_STATUS",None),&mut seen).0;
    assert_eq!(status["data"]["enabled"],false);
    assert_eq!(dispatch(&core,&host,&request("PATROL_ENABLE",None),&mut seen).0["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
    assert_eq!(dispatch(&core,&host,&request("PATROL_ENABLE",Some("old-host")),&mut seen).0["errorCode"],"APP_CONTROL_INSTANCE_CHANGED");
    let root=uuid::Uuid::new_v4().to_string();
    core.store.enable_codex_watch(&root,"Fictional manager","D:/fictional-patrol",&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
    let zone=core.store.change_management_zone(&serde_json::from_value(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Patrol fixture","managerId":root})).unwrap()).unwrap()["zoneId"].clone();
    let mut enable:Value=serde_json::from_slice(&request("PATROL_ENABLE",Some(host.instance_id()))).unwrap();
    enable["patrolConfig"]=json!({"rootThreadId":root,"zoneIds":[zone]});
    let bytes=serde_json::to_vec(&enable).unwrap();
    let first=dispatch(&core,&host,&bytes,&mut seen).0;
    assert_eq!(first["data"]["enabled"],true,"{first}");
    assert_eq!(first["data"]["config"]["intervalMinutes"],30);
    assert_eq!(first["data"]["config"]["quietMinutes"],10);
    assert_eq!(dispatch(&core,&host,&bytes,&mut seen).0,first);
    let disabled=dispatch(&core,&host,&request("PATROL_DISABLE",Some(host.instance_id())),&mut seen).0;
    assert_eq!(disabled["data"]["enabled"],false);
    assert_eq!(disabled["data"]["config"],first["data"]["config"]);
    assert!(core.session.lock().unwrap().adapter.is_none());
}
#[test]
fn more_than_128_publications_succeed_and_old_replays_keep_the_original_result(){let _serial=crate::test_overrides();
    let(temp,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
    let folder=temp.path().join("board");std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("agbrio-board.json"),r#"{"schemaVersion":1,"title":"Fixture","entry":"index.html","files":["index.html"]}"#).unwrap();
    *crate::published_boards::TEST_STORE.lock().unwrap()=Some(temp.path().join("registry.json"));
    struct Reset;impl Drop for Reset{fn drop(&mut self){*crate::published_boards::TEST_STORE.lock().unwrap()=None;}}
    let _reset=Reset;
    let mut originals=Vec::new();
    for n in 0..512{
        std::fs::write(folder.join("index.html"),format!("<h1>Revision {n}</h1>")).unwrap();
        let mut input:Value=serde_json::from_slice(&request("PUBLISH_BOARD",Some(host.instance_id()))).unwrap();input["folder"]=json!(folder);
        let bytes=serde_json::to_vec(&input).unwrap();let(reply,shutdown)=dispatch(&core,&host,&bytes,&mut seen);
        assert!(!shutdown);assert!(reply.get("errorCode").is_none(),"publication {n}: {reply}");
        originals.push((bytes,reply));
    }
    // The sources have changed 511 times: replay must not invoke publish again.
    std::fs::remove_file(folder.join("index.html")).unwrap();
    for(bytes,reply)in &originals{assert_eq!(dispatch(&core,&host,bytes,&mut seen),(reply.clone(),false));}
    let mut changed:Value=serde_json::from_slice(&originals[0].0).unwrap();changed["command"]=json!("REGISTER_CODEX_NOTICES");
    assert_eq!(dispatch(&core,&host,&serde_json::to_vec(&changed).unwrap(),&mut seen).0["errorCode"],"APP_CONTROL_REPLAY_CONFLICT");
    assert!(core.session.lock().unwrap().adapter.is_none());
}

#[test]
fn reserved_unknown_requests_are_fenced_and_disk_receipts_have_a_fixed_page_cache(){
    let(_temp,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
    let bytes=request("SHUTDOWN",Some(host.instance_id()));let input:Request=serde_json::from_slice(&bytes).unwrap();
    seen.reserve(&input).unwrap();
    assert_eq!(dispatch(&core,&host,&bytes,&mut seen).0["errorCode"],"APP_CONTROL_REQUEST_UNCONFIRMED");
    let mut changed:Value=serde_json::from_slice(&bytes).unwrap();changed["command"]=json!("STATUS");
    assert_eq!(dispatch(&core,&host,&serde_json::to_vec(&changed).unwrap(),&mut seen).0["errorCode"],"APP_CONTROL_REPLAY_CONFLICT");
    assert_eq!(seen.cache_kib(),256);
}
#[test]fn publication_requires_current_host_and_never_becomes_a_remote_path_reader(){let(_temp,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();assert_eq!(dispatch(&core,&host,&request("PUBLISH_BOARD",None),&mut seen).0["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");assert_eq!(dispatch(&core,&host,&request("PUBLISH_BOARD",Some("old")),&mut seen).0["errorCode"],"APP_CONTROL_INSTANCE_CHANGED");assert_eq!(dispatch(&core,&host,&request("PUBLISH_BOARD",Some(host.instance_id())),&mut seen).0["errorCode"],"PUBLISHED_BOARD_FOLDER_REQUIRED");assert!(core.session.lock().unwrap().adapter.is_none());}
#[test]fn shutdown_pins_exact_host_and_cannot_replay_or_become_a_shell(){
    let(_temp,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
    assert_eq!(dispatch(&core,&host,&request("SHUTDOWN",None),&mut seen).0["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
    assert_eq!(dispatch(&core,&host,&request("SHUTDOWN",Some("old-host")),&mut seen).0["errorCode"],"APP_CONTROL_INSTANCE_CHANGED");
    for op in ["RESTART_PROVIDER","SHELL","SEND_CHAT"]{assert_eq!(dispatch(&core,&host,&request(op,None),&mut seen).0["errorCode"],"APP_CONTROL_COMMAND_UNSUPPORTED");}
    let command=request("SHUTDOWN",Some(host.instance_id()));let(first,stop)=dispatch(&core,&host,&command,&mut seen);assert!(stop);
    let(replayed,stop)=dispatch(&core,&host,&command,&mut seen);assert_eq!(replayed,first);assert!(!stop);
    let mut changed:Value=serde_json::from_slice(&command).unwrap();changed["command"]=json!("STATUS");assert_eq!(dispatch(&core,&host,&serde_json::to_vec(&changed).unwrap(),&mut seen).0["errorCode"],"APP_CONTROL_REPLAY_CONFLICT");
    assert!(core.session.lock().unwrap().adapter.is_none());assert!(core.store.codex_watches().unwrap().is_empty());
}
#[test]fn diagnostic_reads_do_not_disclose_private_rows_or_invent_provider_health(){
    let(_temp,core,host)=fixture();let private_root=_temp.path().to_string_lossy().replace('\\',"/");core.store.enable_codex_watch("private-native-id","private-conversation-title",private_root.as_str(),&router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("private-turn".into()),item_id:Some("private-item".into()),text:"PRIVATE-CHAT-CONTENT".into()}).unwrap();
    let value=app_control::diagnostics(&core,Some(&host)).unwrap();let text=value.to_string();
    for secret in ["private-native-id","private-conversation-title",private_root.as_str(),"private-turn","PRIVATE-CHAT-CONTENT"]{assert!(!text.contains(secret));}
    assert_eq!(value["providerProbePerformed"],false);assert_eq!(value["watches"]["total"],1);assert_eq!(value["codex"]["connected"],false);
    let lock=core.session.lock().unwrap();assert_eq!(app_control::diagnostics(&core,Some(&host)).unwrap()["codex"]["observation"],"BUSY");drop(lock);
}
#[cfg(windows)]
#[test]fn real_current_user_pipe_requires_ack_and_exact_instance_for_shutdown(){
    use tokio::{io::{AsyncBufReadExt,AsyncWriteExt,BufReader},net::windows::named_pipe::ClientOptions};
    let(_temp,core,host)=fixture();let runtime=tokio::runtime::Runtime::new().unwrap();let(name,sid)=pipe::endpoint().unwrap();let name=format!("{name}-test-{}",uuid::Uuid::new_v4());let calls=Arc::new(AtomicUsize::new(0));
    runtime.block_on(async{
        let count=calls.clone();let owned=host.clone();let addr=name.clone();let server=tokio::spawn(pipe::serve(core,owned,addr,sid,move||{count.fetch_add(1,Ordering::SeqCst);}));
        async fn connect(name:&str)->tokio::net::windows::named_pipe::NamedPipeClient{
            for _ in 0..100{if let Ok(c)=ClientOptions::new().open(name){return c}tokio::time::sleep(std::time::Duration::from_millis(10)).await;}panic!("pipe did not open")
        }
        async fn exchange(name:&str,bytes:&[u8],ack:bool)->Value{
            let mut client=BufReader::new(connect(name).await);
            client.get_mut().write_all(bytes).await.expect("write request");
            client.get_mut().write_all(b"\n").await.expect("write delimiter");
            let mut text=String::new();client.read_line(&mut text).await.expect("read response");
            if ack{client.get_mut().write_all(b"ACK\n").await.expect("ack response");let mut eof=String::new();let _=client.read_line(&mut eof).await;}
            serde_json::from_str(&text).unwrap()
        }
        assert_eq!(exchange(&name,&request("STATUS",None),true).await["data"]["instanceId"],host.instance_id());
        for _ in 0..32{assert_eq!(exchange(&name,&request("STATUS",None),true).await["data"]["instanceId"],host.instance_id());}
        assert_eq!(exchange(&name,&request("SHUTDOWN",Some("wrong-host")),false).await["errorCode"],"APP_CONTROL_INSTANCE_CHANGED");
        let abandoned=request("SHUTDOWN",Some(host.instance_id()));assert_eq!(exchange(&name,&abandoned,false).await["data"]["state"],"SHUTTING_DOWN");
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;assert_eq!(calls.load(Ordering::SeqCst),0);
        let _=exchange(&name,&abandoned,true).await;assert_eq!(calls.load(Ordering::SeqCst),0);
        let _=exchange(&name,&request("SHUTDOWN",Some(host.instance_id())),true).await;
        tokio::time::timeout(std::time::Duration::from_secs(5),server).await.unwrap().unwrap().unwrap();assert_eq!(calls.load(Ordering::SeqCst),1);
    });
}

#[test]
fn replace_zone_manager_discovers_desktop_child_and_moves_routes_atomically() {let _serial=crate::test_overrides();
    let (temp,core,host)=fixture();
    let mut seen=ReplayStore::new().unwrap();
    let cwd=temp.path().to_string_lossy().into_owned();
    let old=uuid::Uuid::new_v4().to_string();
    let child=uuid::Uuid::new_v4().to_string();
    let alias=format!("local_{}",uuid::Uuid::new_v4());
    let source=uuid::Uuid::new_v4().to_string();
    for (id,label) in [(&old,"Old manager"),(&source,"Executor")] {
        core.store.enable_codex_watch(id,label,&cwd,&router_core::store::codex_watch::WatchSnapshot{
            state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()
        }).unwrap();
    }
    let change=|input:Value|core.store.change_management_zone(&serde_json::from_value(input).unwrap());
    let zone=change(json!({"requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Fixture","managerId":old})).unwrap()["zoneId"].as_str().unwrap().to_owned();
    change(json!({"requestId":uuid::Uuid::new_v4(),"action":"ADD","zoneId":zone,"revision":1,"threadId":source,"generation":1})).unwrap();
    let roots=&crate::claude_code_desktop::TEST_ROOTS;
    *roots.lock().unwrap()=vec![temp.path().to_owned()];
    struct Reset;
    impl Drop for Reset{fn drop(&mut self){crate::claude_code_desktop::TEST_ROOTS.lock().unwrap().clear();}}
    let _reset=Reset;
    let dir=temp.path().join("claude-code-sessions/account/project");
    std::fs::create_dir_all(&dir).unwrap();
    let path=dir.join(format!("{alias}.json"));
    std::fs::write(&path,format!("{{\"sessionId\":\"{alias}\",\"cliSessionId\":\"{child}\",\"cwd\":{},\"lastActivityAt\":123,\"title\":\"Child manager\",\"spawnedFrom\":{{\"sessionId\":\"local_parent\"}}}}",json!(cwd))).unwrap();
    let candidate=crate::management_zones::read(&core,true).unwrap()["candidates"].as_array().unwrap().iter()
        .find(|row|row["localSessionId"]==alias).cloned().expect("fresh unregistered child in picker");
    let manager=format!("claude_code:{child}");
    assert_eq!(candidate["threadId"],manager);
    assert_eq!(candidate["label"],"Child manager");
    assert_eq!(candidate["available"],false);
    let mut input=json!({"apiVersion":1,"requestId":uuid::Uuid::new_v4(),"command":"REPLACE_ZONE_MANAGER",
        "zoneId":zone,"expectedRevision":1,"newManager":{"provider":"CLAUDE_CODE","sessionId":alias}});
    let mut call=|v:&Value|dispatch(&core,&host,&serde_json::to_vec(v).unwrap(),&mut seen).0;
    assert_eq!(call(&input)["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
    input["expectedInstance"]=json!(host.instance_id());
    assert_eq!(call(&input)["errorCode"],"MANAGEMENT_CHANGED_REFRESH");
    assert_eq!(core.store.management_zones().unwrap()["zones"][0]["managerId"],old);
    input["expectedRevision"]=json!(2);
    let receipt=call(&input);
    assert_eq!(receipt["data"]["managerId"],manager,"{receipt}");
    assert_eq!(receipt["data"]["revision"],3);
    std::fs::write(&path,format!("{{\"sessionId\":\"{alias}\",\"cliSessionId\":\"{child}\",\"cwd\":{},\"pendingSystemReminder\":\"ignored\",\"lastActivityAt\":124,\"title\":\"Renamed child manager\"}}",json!(cwd))).unwrap();
    let refreshed=crate::management_zones::read(&core,true).unwrap();
    assert_eq!(refreshed["zones"][0]["manager"]["label"],"Renamed child manager");
    assert_eq!(refreshed["zones"][0]["revision"],3);
    // The exact retry returns its durable receipt even if discovery later hides it.
    std::fs::write(dir.join("archived-sessions.idx"),json!({"archived":[alias]}).to_string()).unwrap();
    assert_eq!(call(&input),receipt);
    input["newManager"]["sessionId"]=json!(old);
    assert_eq!(call(&input)["errorCode"],"MANAGEMENT_REQUEST_CONFLICT");
    let view=call(&json!({"apiVersion":1,"requestId":uuid::Uuid::new_v4(),"command":"READ_MANAGEMENT_ZONE","zoneId":zone}));
    let row=&view["data"];
    assert_eq!(row["managerId"],manager);
    assert_eq!(row["revision"],3);
    assert_eq!(row["members"][0]["threadId"],source);
    let routes=row["members"][0]["subscriptions"].as_array().unwrap();
    assert_eq!(routes.len(),1);
    assert_eq!(routes[0]["receiverSid"],child);
    assert_eq!(routes[0]["receiverProvider"],"CLAUDE_CODE");
    assert!(core.store.claude_session(&child).is_err(),"owner selection must not register a publisher");
}

#[test]
fn local_owner_adds_multiple_executors_and_routes_in_one_revision(){
    let(temp,core,host)=fixture();
    let mut seen=ReplayStore::new().unwrap();
    let mut call=|v:&Value|dispatch(&core,&host,&serde_json::to_vec(v).unwrap(),&mut seen).0;
    let cwd=temp.path().to_string_lossy().into_owned();
    let manager=uuid::Uuid::new_v4().to_string();
    let a=uuid::Uuid::new_v4().to_string();
    let b=uuid::Uuid::new_v4().to_string();
    for id in [&manager,&a,&b]{
        core.store.enable_codex_watch(id,"Fixture",&cwd,&router_core::store::codex_watch::WatchSnapshot{
            state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()
        }).unwrap();
    }
    let zone=core.store.change_management_zone(&serde_json::from_value(json!({
        "requestId":uuid::Uuid::new_v4(),"action":"CREATE","name":"Fixture","managerId":manager
    })).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
    let mut request=json!({"apiVersion":1,"requestId":uuid::Uuid::new_v4(),"command":"ADD_ZONE_EXECUTORS",
        "zoneId":zone,"expectedRevision":1,"executors":[{"threadId":a,"generation":1},{"threadId":b,"generation":2}]});
    assert_eq!(call(&request)["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
    request["expectedInstance"]=json!(host.instance_id());
    assert_eq!(call(&request)["errorCode"],"MANAGEMENT_SOURCE_CHANGED_REFRESH");
    assert_eq!(core.store.management_zones().unwrap()["zones"][0]["members"],json!([]));
    request["executors"][1]["generation"]=json!(1);
    let receipt=call(&request);
    assert_eq!(receipt["data"]["addedThreadIds"],json!([a,b]),"{receipt}");
    assert_eq!(receipt["data"]["revision"],2);
    assert_eq!(call(&request),receipt);
    request["expectedRevision"]=json!(2);
    assert_eq!(call(&request)["errorCode"],"MANAGEMENT_REQUEST_CONFLICT");
    request["requestId"]=json!(uuid::Uuid::new_v4());
    assert_eq!(call(&request)["data"]["alreadyAssignedThreadIds"],json!([a,b]));
    let view=core.store.management_zones().unwrap();
    assert_eq!(view["zones"][0]["revision"],2);
    for member in view["zones"][0]["members"].as_array().unwrap(){
        assert_eq!(member["subscriptions"].as_array().unwrap().len(),1);
        assert_eq!(member["subscriptions"][0]["receiverSid"],manager);
    }
}

#[test]
fn owner_cli_management_uses_the_shared_action_and_durable_receipt() {
    let (_temp,core,host)=fixture();
    let mut seen=ReplayStore::new().unwrap();
    let manager=uuid::Uuid::new_v4().to_string();
    core.store.enable_codex_watch(&manager,"Manager","C:/fixture",&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
    let id=uuid::Uuid::new_v4().to_string();
    let mut wire=json!({"apiVersion":1,"requestId":id,"command":"CHANGE_MANAGEMENT_ZONE","expectedInstance":null,"managementChange":{"requestId":id,"action":"CREATE","managerId":manager,"name":"CLI fixture"}});
    let mut send=|v:&Value|dispatch(&core,&host,&serde_json::to_vec(v).unwrap(),&mut seen).0;
    assert_eq!(send(&wire)["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
    wire["expectedInstance"]=json!(host.instance_id());
    let applied=send(&wire);
    assert!(applied["data"]["zoneId"].is_string(),"{applied}");
    assert_eq!(send(&wire),applied);
    wire["managementChange"]["name"]=json!("Changed");
    assert_eq!(send(&wire)["errorCode"],"MANAGEMENT_REQUEST_CONFLICT");
    let result=dispatch(&core,&host,&request("LIST_MANAGEMENT_ZONES",None),&mut seen).0;
    assert_eq!(result["data"]["zones"][0]["name"],"CLI fixture");
}

#[test]
fn owner_creation_cli_requires_exact_instance_and_original_identity_and_reads_unknown_receipts(){
 let (_temp,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
 let id=uuid::Uuid::new_v4().to_string();
 let input=json!({"requestId":id,"provider":"CODEX","directory":"D:/unavailable-fixture","model":null,"effort":null,"text":"fixture only; never sent"});
 let request=|expected:Option<&str>,payload:Value|serde_json::to_vec(&json!({"apiVersion":1,"requestId":id,"command":"CREATE_CONVERSATION","expectedInstance":expected,"creationInput":payload})).unwrap();
 assert_eq!(dispatch(&core,&host,&request(None,input.clone()),&mut seen).0["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
 let mut wrong=input.clone();wrong["requestId"]=json!(uuid::Uuid::new_v4().to_string());
 assert_eq!(dispatch(&core,&host,&request(Some(host.instance_id()),wrong),&mut seen).0["errorCode"],"CONVERSATION_CREATION_REQUEST_ID_MISMATCH_NOT_STARTED");
 core.store.claim_owner_conversation_creation(&id,&input).unwrap();
 core.store.checkpoint_owner_conversation_created(&id,"original-native-id").unwrap();
 core.store.finish_owner_conversation_creation(&id,&json!({"error":"fixture unknown"}),true).unwrap();
 let before=core.store.owner_conversation_creation(&id).unwrap();
 let reply=dispatch(&core,&host,&request(Some(host.instance_id()),input.clone()),&mut seen).0;
 assert!(reply.get("errorCode").is_none(),"{reply}");assert_eq!(reply["data"]["nativeId"],"original-native-id");
 let receipt=serde_json::to_vec(&json!({"apiVersion":1,"requestId":id,"command":"CONVERSATION_RECEIPT","expectedInstance":host.instance_id()})).unwrap();
 assert_eq!(dispatch(&core,&host,&receipt,&mut seen).0["data"],serde_json::to_value(before).unwrap());
 let mut changed=input.clone();changed["text"]=json!("changed input");
 assert!(dispatch(&core,&host,&request(Some(host.instance_id()),changed),&mut seen).0.get("errorCode").is_some());
}

#[test]fn permission_default_can_only_be_changed_by_exact_local_owner_and_replays_are_fenced(){let(_d,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();let mut r:Value=serde_json::from_slice(&request("SET_ANTIGRAVITY_PERMISSIONS",None)).unwrap();r["permissionMode"]=json!("FULL_ACCESS");assert_eq!(dispatch(&core,&host,&serde_json::to_vec(&r).unwrap(),&mut seen).0["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");assert_eq!(core.store.antigravity_permission_mode().unwrap(),"ASK");r["expectedInstance"]=json!(host.instance_id());let bytes=serde_json::to_vec(&r).unwrap();let reply=dispatch(&core,&host,&bytes,&mut seen).0;assert_eq!(reply["data"]["defaultMode"],"FULL_ACCESS","{reply}");assert_eq!(dispatch(&core,&host,&bytes,&mut seen).0,reply);r["permissionMode"]=json!("ASK");assert!(dispatch(&core,&host,&serde_json::to_vec(&r).unwrap(),&mut seen).0.get("errorCode").is_some());assert_eq!(core.store.antigravity_permission_mode().unwrap(),"FULL_ACCESS");}

#[test]fn claude_manager_wake_owner_only_setting_is_pinned_and_replay_safe(){
 let(_temp,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
 assert_eq!(dispatch(&core,&host,&request("CLAUDE_MANAGER_WAKE",None),&mut seen).0["data"]["enabled"],false);
 assert_eq!(dispatch(&core,&host,&request("SET_CLAUDE_MANAGER_WAKE",None),&mut seen).0["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
 let mut input:Value=serde_json::from_slice(&request("SET_CLAUDE_MANAGER_WAKE",Some(host.instance_id()))).unwrap();input["claudeWakeEnabled"]=json!(true);let bytes=serde_json::to_vec(&input).unwrap();let applied=dispatch(&core,&host,&bytes,&mut seen);assert_eq!(applied.0["data"]["enabled"],true);core.store.set_claude_manager_wake(false).unwrap();assert_eq!(dispatch(&core,&host,&bytes,&mut seen),applied);assert_eq!(core.store.claude_manager_wake_settings().unwrap()["enabled"],false);
}

#[test]
fn claude_owner_connection_pins_host_and_replays_only_safe_results(){
 let (_d,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
 for op in ["CONNECT_CLAUDE_PLUGIN","SET_CLAUDE_PLUGIN_AUTO_RENEW"]{
  assert_eq!(dispatch(&core,&host,&request(op,None),&mut seen).0["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
  assert_eq!(dispatch(&core,&host,&request(op,Some("stale")),&mut seen).0["errorCode"],"APP_CONTROL_INSTANCE_CHANGED");
 }
 let cmd=request("CONNECT_CLAUDE_PLUGIN",Some(host.instance_id()));
 // No plugin resources or engine in the isolated test executable's directory.
 let response=dispatch(&core,&host,&cmd,&mut seen).0;
 assert_eq!(response["errorCode"],"CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED");
 assert!(!response.to_string().contains("token"));
 let mut changed:Value=serde_json::from_slice(&cmd).unwrap();
 changed["command"]=json!("STATUS");
 assert_eq!(dispatch(&core,&host,&serde_json::to_vec(&changed).unwrap(),&mut seen).0["errorCode"],"APP_CONTROL_REPLAY_CONFLICT");
 assert_eq!(dispatch(&core,&host,&cmd,&mut seen).0,response);
 assert!(core.store.claude_connections().unwrap().is_empty());
}
#[test]
fn claude_auto_renew_is_opt_in_bound_to_one_live_connection_and_never_revives_expired(){
 let (d,core,host)=fixture(); let mut seen=ReplayStore::new().unwrap();
 let command=|enabled:bool|{
    let mut q:Value=serde_json::from_slice(&request("SET_CLAUDE_PLUGIN_AUTO_RENEW",Some(host.instance_id()))).unwrap();
    q["claudeAutoRenew"]=json!(enabled);serde_json::to_vec(&q).unwrap()
 };
 let on=command(true);
 let pair=core.store.create_claude_connection().unwrap();
 let policy=||core.store.claude_connection_policy().unwrap();
 assert_eq!(policy()["autoRenew"],false);
 let db=rusqlite::Connection::open(d.path().join("router.db")).unwrap();
 let set=|at:i64|db.execute("UPDATE claude_connections SET expires_at=?1 WHERE id=?2",rusqlite::params![at,&pair.connection_id]).unwrap();
 let at=crate::local_safety::now(); set(at+60000);
 let sid=uuid::Uuid::new_v4().to_string();let instance=uuid::Uuid::new_v4().to_string();
 let event=|kind:&str,seq:i64|router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:seq,cwd:d.path().to_string_lossy().to_string(),version:"2.1.317".into(),kind:kind.into(),turn_id:None,text:None,completed_at:None};
 let ingest=|event:&_|core.store.ingest_claude_event(&pair.token,event);
 ingest(&event("SESSION_START",1)).unwrap();
 let beat=event("HEARTBEAT",2);ingest(&beat).unwrap();
 assert_eq!(policy()["latestExpiresAt"],at+60000);
 let answer=dispatch(&core,&host,&on,&mut seen).0;
 assert_eq!(answer["data"]["autoRenew"],true);
 assert!(!answer.to_string().contains(&pair.token));
 assert!(!ingest(&beat).unwrap());
 assert!(ingest(&event("HEARTBEAT",1)).is_err());
 assert_eq!(policy()["latestExpiresAt"],at+60000);
 ingest(&event("HEARTBEAT",3)).unwrap();
 let extended=policy()["latestExpiresAt"].as_i64().unwrap();
 assert!(extended>=at+365*86_400_000);
 ingest(&event("HEARTBEAT",4)).unwrap();assert_eq!(policy()["latestExpiresAt"],extended);
 assert_eq!(dispatch(&core,&host,&command(false),&mut seen).0["data"]["autoRenew"],false);
 assert_eq!(dispatch(&core,&host,&on,&mut seen).0,answer);
 set(at+60000);ingest(&event("HEARTBEAT",5)).unwrap();assert_eq!(policy()["latestExpiresAt"],at+60000);
 assert_eq!(dispatch(&core,&host,&command(true),&mut seen).0["data"]["autoRenew"],true);
 set(at-1);assert!(ingest(&event("HEARTBEAT",6)).is_err());assert_eq!(policy()["latestExpiresAt"],at-1);
 let replacement=core.store.create_claude_connection().unwrap();assert_eq!(policy()["autoRenew"],false);
 let second=core.store.create_claude_connection().unwrap();
 assert_eq!(dispatch(&core,&host,&command(true),&mut seen).0["errorCode"],"CLAUDE_SINGLE_ACTIVE_CONNECTION_REQUIRED");
 core.store.revoke_claude_connection(&second.connection_id).unwrap();
 core.store.revoke_claude_connection(&replacement.connection_id).unwrap();
 assert_eq!(dispatch(&core,&host,&command(true),&mut seen).0["errorCode"],"CLAUDE_SINGLE_ACTIVE_CONNECTION_REQUIRED");
}

#[test]
fn plugin_validation_is_read_only_bound_to_the_exact_host_and_does_not_claim_a_publisher(){
 let (_d,core,host)=fixture();let mut seen=ReplayStore::new().unwrap();
 let call=|instance|request("CHECK_CLAUDE_PLUGIN",instance);
 assert_eq!(dispatch(&core,&host,&call(None),&mut seen).0["errorCode"],"APP_CONTROL_EXPECTED_INSTANCE_REQUIRED");
 assert_eq!(dispatch(&core,&host,&call(Some("old")),&mut seen).0["errorCode"],"APP_CONTROL_INSTANCE_CHANGED");
 let v=dispatch(&core,&host,&call(Some(host.instance_id())),&mut seen).0;
 assert_eq!(v["errorCode"],"CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED");
 assert!(core.store.claude_connections().unwrap().is_empty());
}
