//! Owner-local maintenance. No TCP listener, credential access or implicit retries.
use crate::{app_control,host_application::RouterCore,HostRuntime};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
mod replay;
use replay::ReplayStore;

#[cfg(target_os="macos")]
mod unix;

#[derive(Clone,PartialEq,Eq,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Request { #[serde(default,skip_serializing_if="Option::is_none")]conversation_command:Option<Value>, #[serde(default,skip_serializing_if="Option::is_none")]chain_autosync:Option<Value>, #[serde(default,skip_serializing_if="Option::is_none")]queue_resume:Option<Value>, #[serde(default)]production_monitor:Option<Value>, #[serde(default,skip_serializing_if="Option::is_none")]claude_auto_renew:Option<bool>,#[serde(default)]claude_wake_enabled:Option<bool>, #[serde(default)]patrol_change:Option<crate::patrol::OwnerChange>, #[serde(default)]patrol_config:Option<crate::patrol::Config>, #[serde(default)]permission_mode:Option<String>, #[serde(default)]queued_messages:Option<String>,#[serde(default)]creation_input:Option<Value>,#[serde(default)]review_port:Option<u16>,#[serde(default)]title:Option<String>,api_version:u32,request_id:String,command:String,expected_instance:Option<String>,#[serde(default)]folder:Option<String>,#[serde(default)]notice_binding:Option<router_core::store::codex_notices::Binding>,#[serde(default)]zone_id:Option<String>,#[serde(default)]expected_revision:Option<i64>,#[serde(default)]new_manager:Option<crate::management_zones::ManagerTarget>,#[serde(default)]executors:Option<Vec<router_core::store::management_zones::ExecutorTarget>>,#[serde(default)]management_change:Option<router_core::store::management_zones::Change> }

pub(crate) fn connection_view(core:&RouterCore,result:crate::claude_code::ConnectionResult)->Result<Value,String>{
    Ok(json!({"phase":result.phase,"authorization":result.authorization,"writesEnabled":result.writes_enabled,
        "policy":core.store.claude_connection_policy()?,"reloadExistingSessions":result.phase=="WAITING_SESSION",
        "liveSessionsInterrupted":false,"automaticReplay":false}))
}

fn dispatch(core:&RouterCore,host:&HostRuntime,bytes:&[u8],seen:&mut ReplayStore)->(Value,bool) {
    let failure=|code:&str|(json!({"apiVersion":1,"errorCode":code}),false);
    if bytes.len()>131072 {return failure("APP_CONTROL_REQUEST_TOO_LARGE");}
    let Ok(r)=serde_json::from_slice::<Request>(bytes)else{return failure("APP_CONTROL_REQUEST_INVALID")};
    if r.api_version!=1||!uuid::Uuid::parse_str(&r.request_id).is_ok_and(|id|id.to_string()==r.request_id){return failure("APP_CONTROL_REQUEST_INVALID");}
    match seen.lookup(&r){Ok(Some(reply))=>return (reply,false),Ok(None)=>{},Err(code)=>return failure(&code)}
    if r.expected_instance.as_deref().is_some_and(|s|s!=host.instance_id()){return failure("APP_CONTROL_INSTANCE_CHANGED");}
    let write=matches!(r.command.as_str(),"CHAIN_AUTOSYNC_CONFIGURE"|"SHUTDOWN"|"RESUME_INTERRUPTED_QUEUE"|"PUBLISH_BOARD"|"PUBLISH_REVIEW_BOARD"|"REGISTER_CODEX_NOTICES"|"SET_ANTIGRAVITY_PERMISSIONS"|"SET_ANTIGRAVITY_QUEUED_MESSAGES"|"SET_CLAUDE_MANAGER_WAKE"|"REFRESH_CLAUDE_PLUGIN"|"CONNECT_CLAUDE_PLUGIN"|"SET_CLAUDE_PLUGIN_AUTO_RENEW"|"PATROL_ENABLE"|"PATROL_DISABLE"|"PATROL_CHANGE"|"PRODUCTION_MONITOR_CONFIGURE")
        && r.expected_instance.as_deref()==Some(host.instance_id());
    let write=write || (r.command=="CONVERSATION_COMMAND" && r.conversation_command.as_ref().is_some_and(|v|!matches!(v["action"].as_str(),Some("READ"|"RECEIPT"|"NOTICE_RECEIPT"|"WATCH_STATUS"|"TURN_OUTCOMES"|"STALL_STATUS"|"HANDOFF_CHECK"|"TEAM_FOLDER_CHECK"))&&!(v["action"]=="MCP_TOOLS"&&v["statusOnly"]==true)) && r.expected_instance.as_deref()==Some(host.instance_id()));
    if write {if let Err(code)=seen.reserve(&r){return failure(&code)}}
    let outcome=(||{
    let (data,shutdown)=match r.command.as_str(){
        "OWNER_OPERATION_RECEIPT" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            let Some(id)=r.conversation_command.as_ref().and_then(|v|v["requestId"].as_str()).filter(|id|uuid::Uuid::parse_str(id).is_ok())else{return failure("APP_CONTROL_RECEIPT_ID_INVALID")};
            match seen.read_receipt(id){Ok(v)=>(v,false),Err(e)=>return failure(&e)}
        },
        "OWNER_OPERATION_RECEIPT"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "CHAIN_AUTOSYNC_STATUS"=>match crate::chain_autosync::status(core){Ok(v)=>(v,false),Err(e)=>return failure(&e)},
        "CHAIN_AUTOSYNC_CONFIGURE" if r.expected_instance.as_deref()==Some(host.instance_id())=>match r.chain_autosync.clone().ok_or_else(||"CHAIN_CONFIG_REQUIRED".to_string()).and_then(|v|crate::chain_autosync::configure(core,v)){Ok(v)=>(v,false),Err(e)=>return failure(&e)},
        "CHAIN_AUTOSYNC_CONFIGURE"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "PRODUCTION_MONITOR_STATUS"=>match crate::production_monitor::status(core){Ok(v)=>(v,false),Err(e)=>return failure(&e)},
        "PRODUCTION_MONITOR_CONFIGURE" if r.expected_instance.as_deref()==Some(host.instance_id())=>match r.production_monitor.clone().ok_or_else(||"PRODUCTION_MONITOR_CONFIG_REQUIRED".to_string()).and_then(|v|crate::production_monitor::configure(core,v)){Ok(v)=>(v,false),Err(e)=>return failure(&e)},
        "PRODUCTION_MONITOR_CONFIGURE"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "CONVERSATION_COMMAND" if r.expected_instance.as_deref()==Some(host.instance_id())=>match r.conversation_command.clone().ok_or_else(||"CONVERSATION_COMMAND_INVALID".to_string()).and_then(|v|crate::conversation_control::command(core,&r.request_id,v)){Ok(v)=>(v,false),Err(e)=>return failure(&e)},
        "CONVERSATION_COMMAND"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "STATUS"=>(json!({"state":"RUNNING","instanceId":host.instance_id(),"pid":std::process::id(),"appVersion":app_control::version()}),false),
        "RESUME_INTERRUPTED_QUEUE" if r.expected_instance.as_deref()==Some(host.instance_id())=>match r.queue_resume.clone().ok_or_else(||"QUEUE_RESUME_INPUT_INVALID".to_string()).and_then(|v|crate::queue_resumption::release(core,v)){Ok(v)=>(v,false),Err(e)=>return failure(&e)},
        "RESUME_INTERRUPTED_QUEUE"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "UPDATE_READINESS"=>match crate::update_safety::readiness(core){Ok(v)=>(v,false),Err(e)=>return failure(&e)},
        "CAPABILITIES"=>(app_control::capabilities("OWNER"),false),
        "DIAGNOSTICS"=>match app_control::diagnostics(core,Some(host)){Ok(mut v)=>{match core.store.codex_report_event_failures(){Ok(rows)=>v["codexReportEvents"]["recentFailures"]=json!(rows),Err(_)=>return failure("APP_DIAGNOSTICS_STORE_UNAVAILABLE")};(v,false)},Err(_)=>return failure("APP_DIAGNOSTICS_STORE_UNAVAILABLE")},
        "PATROL_CHANGE" if r.expected_instance.as_deref()==Some(host.instance_id())=>{let Some(input)=r.patrol_change else{return failure("PATROL_CONFIG_REQUIRED")};match crate::patrol::change(core,input){Ok(v)=>(v,false),Err(code)=>return failure(&code)}},
        "PATROL_CHANGE"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "PATROL_STATUS"=>match crate::patrol::status(core){Ok(v)=>(v,false),Err(code)=>return failure(&code)},
        "PATROL_ENABLE"|"PATROL_DISABLE" if r.expected_instance.as_deref()==Some(host.instance_id())=>match crate::patrol::configure(core,r.patrol_config.clone(),r.command=="PATROL_ENABLE"){Ok(v)=>(v,false),Err(code)=>return failure(&code)},
        "PATROL_ENABLE"|"PATROL_DISABLE"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "REFRESH_CLAUDE_PLUGIN" if r.expected_instance.as_deref()==Some(host.instance_id())=>{let resources=match std::env::current_exe().ok().and_then(|p|p.parent().map(std::path::Path::to_path_buf)){Some(p)=>p,None=>return failure("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED")};match crate::claude_code::refresh_plugin_only(&resources){Ok(v)=>(v,false),Err(code)=>return failure(&code)}},
        "CHECK_CLAUDE_PLUGIN" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            let Some(resources)=std::env::current_exe().ok().and_then(|p|p.parent().map(std::path::Path::to_path_buf)) else{return failure("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED")};
            match crate::claude_code::check_plugin(&resources){Ok(v)=>(v,false),Err(code)=>return failure(&code)}
        },
        "CONNECT_CLAUDE_PLUGIN" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            let Some(resources)=std::env::current_exe().ok().and_then(|p|p.parent().map(std::path::Path::to_path_buf)) else{return failure("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED")};
            match crate::claude_code::connect(core,host,&resources,router_core::store::claude_code::ClaudeIssuer::OwnerCli)
                .and_then(|result|connection_view(core,result)){Ok(v)=>(v,false),Err(code)=>return failure(&code)}
        },
        "SET_CLAUDE_PLUGIN_AUTO_RENEW" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            let Some(enabled)=r.claude_auto_renew else{return failure("CLAUDE_RENEW_SETTING_REQUIRED")};
            match core.store.set_claude_auto_renew(enabled).and_then(|_|core.store.claude_connection_policy()){
                Ok(v)=>(v,false),Err(code)=>return failure(&code)
            }
        },
        "CHECK_CLAUDE_PLUGIN"|"REFRESH_CLAUDE_PLUGIN"|"CONNECT_CLAUDE_PLUGIN"|"SET_CLAUDE_PLUGIN_AUTO_RENEW"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "CLAUDE_MANAGER_WAKE"=>match core.store.claude_manager_wake_settings(){Ok(v)=>(v,false),Err(code)=>return failure(&code)},
        "SET_CLAUDE_MANAGER_WAKE" if r.expected_instance.as_deref()==Some(host.instance_id())=>{let Some(enabled)=r.claude_wake_enabled else{return failure("CLAUDE_WAKE_SETTING_REQUIRED")};match core.store.set_claude_manager_wake(enabled){Ok(v)=>(v,false),Err(code)=>return failure(&code)}},
        "SET_CLAUDE_MANAGER_WAKE"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "ANTIGRAVITY_PERMISSIONS"=>match crate::antigravity::permissions(core){Ok(v)=>(v,false),Err(code)=>return failure(&code)},
        "SET_ANTIGRAVITY_PERMISSIONS" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
          let Some(mode)=r.permission_mode.as_deref()else{return failure("ANTIGRAVITY_PERMISSION_SETTING_INVALID")};
          if let Err(code)=core.store.set_antigravity_permission_mode(mode){return failure(&code)}
          match crate::antigravity::permissions(core){Ok(v)=>(v,false),Err(code)=>return failure(&code)}
        },
        "SET_ANTIGRAVITY_PERMISSIONS"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "SET_ANTIGRAVITY_QUEUED_MESSAGES" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
          let Some(mode)=r.queued_messages.as_deref()else{return failure("ANTIGRAVITY_QUEUED_MESSAGES_INVALID")};
          match crate::antigravity::set_queued_messages(core,mode){Ok(v)=>(v,false),Err(code)=>return failure(&code)}
        },
        "SET_ANTIGRAVITY_QUEUED_MESSAGES"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "CONVERSATION_OPTIONS"=>match crate::conversation_creation::command_with_host(core,host,crate::conversation_creation::Command::Options){Ok(v)=>(v,false),Err(code)=>return failure(&code)},
        "CONVERSATION_RECEIPT"=>match crate::conversation_creation::command(core,crate::conversation_creation::Command::Receipt{request_id:r.request_id.clone()}){Ok(v)=>(v,false),Err(code)=>return failure(&code)},
        "CREATE_CONVERSATION" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            let Some(value)=r.creation_input.as_ref()else{return failure("CONVERSATION_CREATION_INPUT_INVALID_NOT_STARTED")};
            let Ok(input)=serde_json::from_value::<crate::conversation_creation::Input>(value.clone())else{return failure("CONVERSATION_CREATION_INPUT_INVALID_NOT_STARTED")};
            if input.request_id!=r.request_id{return failure("CONVERSATION_CREATION_REQUEST_ID_MISMATCH_NOT_STARTED")}
            // Shared owner journal fences the native creation and first instruction;
            // repeated original input reads the same receipt, never another send.
            match crate::conversation_creation::command_with_host(core,host,crate::conversation_creation::Command::Create{input}){Ok(v)=>(v,false),Err(code)=>return failure(&code)}
        },
        "CREATE_CONVERSATION"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "PUBLISH_REVIEW_BOARD" if r.expected_instance.as_deref()==Some(host.instance_id())=>{match r.folder.as_deref().ok_or("REVIEW_BOARD_ROOT_REQUIRED".to_string()).and_then(|folder|crate::review_boards::publish(folder,r.review_port.unwrap_or(47816),r.title.as_deref().unwrap_or("互动审批看板"))){Ok(v)=>(json!(v),false),Err(code)=>return failure(&code)}},
        "PUBLISH_REVIEW_BOARD"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "PUBLISH_BOARD" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            match r.folder.as_deref().ok_or_else(||"PUBLISHED_BOARD_FOLDER_REQUIRED".to_string()).and_then(crate::published_boards::publish){Ok(v)=>(json!(v),false),Err(code)=>return failure(&code)}
        },
        "PUBLISH_BOARD"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "REGISTER_CODEX_NOTICES" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            let Some(binding)=r.notice_binding.as_ref()else{return failure("CLAUDE_NOTICE_BINDING_INVALID")};
            match core.store.register_codex_notice(binding){Ok(v)=>{if binding.mode=="PI"{if let Err(code)=core.store.observe_pi_manager_notice_target(Some(&binding.thread_id)){return failure(&code);}}(json!(v),false)},Err(code)=>return failure(&code)}
        },
        "REGISTER_CODEX_NOTICES"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "LIST_MANAGEMENT_ZONES"=>match crate::management_zones::read(core,false){Ok(v)=>(v,false),Err(code)=>return failure(&code)},
        "CHANGE_MANAGEMENT_ZONE" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            let Some(input)=r.management_change.as_ref().filter(|input|input.request_id==r.request_id) else{return failure("MANAGEMENT_REQUEST_INVALID")};
            match crate::management_zones::change(core,input){Ok(v)=>(v,false),Err(code)=>return failure(&code)}
        },
        "CHANGE_MANAGEMENT_ZONE"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "READ_MANAGEMENT_ZONE"=>{
            let Some(zone)=r.zone_id.as_deref() else{return failure("MANAGEMENT_ZONE_NOT_FOUND")};
            let view=match crate::management_zones::read(core,false){Ok(v)=>v,Err(code)=>return failure(&code)};
            let Some(row)=view["zones"].as_array().and_then(|rows|rows.iter().find(|row|row["id"]==zone)) else{return failure("MANAGEMENT_ZONE_NOT_FOUND")};
            (row.clone(),false)
        },
        // APPOINT and its durable receipt commit together. Do not put a second
        // reservation in front of that atomic transaction.
        "REPLACE_ZONE_MANAGER" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            let (Some(zone),Some(revision),Some(target))=(r.zone_id.as_deref(),r.expected_revision,r.new_manager.as_ref()) else{return failure("MANAGEMENT_REQUEST_INVALID")};
            match crate::management_zones::replace(core,&r.request_id,zone,revision,target){Ok(v)=>(v,false),Err(code)=>return failure(&code)}
        },
        "REPLACE_ZONE_MANAGER"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "ADD_ZONE_EXECUTORS" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            let (Some(zone),Some(revision),Some(executors))=(r.zone_id.as_deref(),r.expected_revision,r.executors.as_deref()) else{return failure("MANAGEMENT_REQUEST_INVALID")};
            match core.store.add_management_executors(&r.request_id,zone,revision,executors){Ok(v)=>(v,false),Err(code)=>return failure(&code)}
        },
        "ADD_ZONE_EXECUTORS"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        "SHUTDOWN" if r.expected_instance.as_deref()==Some(host.instance_id())=>{
            if let Err(e)=crate::update_safety::seal(core){return failure(&e)}
            (json!({"state":"SHUTTING_DOWN","instanceId":host.instance_id(),"pid":std::process::id()}),true)
        },
        "SHUTDOWN"=>return failure("APP_CONTROL_EXPECTED_INSTANCE_REQUIRED"),
        _=>return failure("APP_CONTROL_COMMAND_UNSUPPORTED")
    };
    let reply=json!({"apiVersion":1,"requestId":r.request_id,"data":data});
    (reply,shutdown)
    })();
    let write=write || (r.command=="CONVERSATION_COMMAND" && r.conversation_command.as_ref().is_some_and(|v|!matches!(v["action"].as_str(),Some("READ"|"RECEIPT"|"NOTICE_RECEIPT"|"WATCH_STATUS"|"TURN_OUTCOMES"|"STALL_STATUS"|"HANDOFF_CHECK"|"TEAM_FOLDER_CHECK"))&&!(v["action"]=="MCP_TOOLS"&&v["statusOnly"]==true)) && r.expected_instance.as_deref()==Some(host.instance_id()));
    if write {if seen.complete(&r.request_id,&outcome.0).is_err(){if outcome.1{crate::update_safety::unseal_after_receipt_failure(core)}return failure("APP_CONTROL_REQUEST_UNCONFIRMED")}}
    outcome
}

#[cfg(windows)]
pub(crate) fn process_owner_sid(process:windows::Win32::Foundation::HANDLE)->Result<String,String>{pipe::sid_for_process(process)}

#[cfg(windows)]
mod pipe {
    use super::*;
    use sha2::{Digest,Sha256};
    use tokio::{io::{AsyncReadExt,AsyncWriteExt},net::windows::named_pipe::{NamedPipeServer,ServerOptions}};
    use windows::{core::{PCWSTR,PWSTR},Win32::{Foundation::{CloseHandle,HANDLE,HLOCAL,LocalFree},Security::{Authorization::{ConvertSidToStringSidW,ConvertStringSecurityDescriptorToSecurityDescriptorW},GetTokenInformation,TokenUser,TOKEN_QUERY,TOKEN_USER,PSECURITY_DESCRIPTOR,SECURITY_ATTRIBUTES},System::Threading::{GetCurrentProcess,OpenProcessToken}}};

    fn sid()->Result<String,String>{sid_for_process(unsafe{GetCurrentProcess()})}
    pub(super) fn sid_for_process(process:HANDLE)->Result<String,String>{unsafe{
        let mut token=HANDLE::default();OpenProcessToken(process,TOKEN_QUERY,&mut token).map_err(|_|"APP_CONTROL_IDENTITY_UNAVAILABLE")?;
        let result=(||{
            let mut needed=0;let _=GetTokenInformation(token,TokenUser,None,0,&mut needed);
            if needed==0||needed>65536{return Err("APP_CONTROL_IDENTITY_UNAVAILABLE".into());}
            let mut buffer=vec![0usize;(needed as usize+std::mem::size_of::<usize>()-1)/std::mem::size_of::<usize>()];
            GetTokenInformation(token,TokenUser,Some(buffer.as_mut_ptr().cast()),needed,&mut needed).map_err(|_|"APP_CONTROL_IDENTITY_UNAVAILABLE")?;
            let user=&*buffer.as_ptr().cast::<TOKEN_USER>();let mut text=PWSTR::null();
            ConvertSidToStringSidW(user.User.Sid,&mut text).map_err(|_|"APP_CONTROL_IDENTITY_UNAVAILABLE")?;
            let result=text.to_string().map_err(|_|"APP_CONTROL_IDENTITY_UNAVAILABLE".into());let _=LocalFree(Some(HLOCAL(text.0.cast())));result
        })();let _=CloseHandle(token);result
    }}
    pub(super) fn endpoint()->Result<(String,String),String>{let sid=sid()?;Ok((format!(r"\\.\pipe\agbrio-control-v1-{:x}",Sha256::digest(sid.as_bytes())),sid))}
    fn create(name:&str,sid:&str,first:bool)->Result<NamedPipeServer,String>{unsafe{
        // Protected DACL: only the current user SID, no inherited Everyone ACE.
        let sddl:Vec<u16>=format!("D:P(A;;GA;;;{sid})").encode_utf16().chain(Some(0)).collect();let mut descriptor=PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(sddl.as_ptr()),1,&mut descriptor,None).map_err(|_|"APP_CONTROL_SECURITY_UNAVAILABLE")?;
        let mut attributes=SECURITY_ATTRIBUTES{nLength:std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,lpSecurityDescriptor:descriptor.0,bInheritHandle:false.into()};
        let result=ServerOptions::new().first_pipe_instance(first).reject_remote_clients(true).max_instances(2).create_with_security_attributes_raw(name,(&mut attributes as *mut SECURITY_ATTRIBUTES).cast());
        let _=LocalFree(Some(HLOCAL(descriptor.0)));result.map_err(|error|if error.raw_os_error()==Some(231){"APP_CONTROL_PIPE_BUSY".into()}else{"APP_CONTROL_LISTENER_UNAVAILABLE".into()})
    }}
    pub(super) async fn serve(core:RouterCore,host:HostRuntime,name:String,sid:String,on_shutdown:impl FnOnce()+Send+'static)->Result<(),String>{
        let mut listener=create(&name,&sid,true)?;let mut seen=ReplayStore::new()?;
        loop {
            listener.connect().await.map_err(|_|"APP_CONTROL_CONNECT_FAILED")?;
            // Keep a distinct listening instance available before serving this
            // client. Reusing a disconnected handle lets a quick next client
            // race the previous connection's close (ERROR_PIPE_NOT_CONNECTED).
            // Windows can retain a closing instance briefly after the Rust
            // handle drops (ERROR_PIPE_BUSY=231). Retry only listener creation,
            // never a received command; keep the two-instance resource bound.
            let deadline=std::time::Instant::now()+std::time::Duration::from_secs(1);
            let next=loop{match create(&name,&sid,false){
                Ok(next)=>break next,
                Err(code) if code=="APP_CONTROL_PIPE_BUSY"&&std::time::Instant::now()<deadline=>tokio::time::sleep(std::time::Duration::from_millis(10)).await,
                Err(code)=>return Err(code)
            }};
            let mut server=std::mem::replace(&mut listener,next);
            let mut shutdown_reserved=false;
            let exchange=tokio::time::timeout(std::time::Duration::from_secs(120),async{
                let mut bytes=Vec::new();
                loop{let byte=server.read_u8().await.map_err(|_|())?;if byte==b'\n'{break}bytes.push(byte);if bytes.len()>131072{break}}
                let (reply,shutdown)=dispatch(&core,&host,&bytes,&mut seen);
                shutdown_reserved=shutdown;
                let mut output=serde_json::to_vec(&reply).map_err(|_|())?;output.push(b'\n');
                server.write_all(&output).await.map_err(|_|())?;server.flush().await.map_err(|_|())?;
                // DisconnectNamedPipe may discard unread output. An explicit ACK
                // proves the client consumed the reply before disconnect/exit.
                let mut ack=[0u8;4];server.read_exact(&mut ack).await.map_err(|_|())?;
                if &ack!=b"ACK\n"{return Err(())}Ok::<bool,()>(shutdown)
            }).await;
            // Close this instance instead of making its handle reusable while a
            // fast client is already opening the next connection.
            drop(server);
            // If the shutdown reply was lost, do not act; the caller must inspect
            // this exact Host and may not blindly repeat the command.
            if matches!(exchange,Ok(Ok(true))){on_shutdown();return Ok(())}
            // No ACK means no shutdown. Restore admission on this exact Host;
            // replaying the retained response must still never trigger exit.
            if shutdown_reserved{crate::update_safety::unseal_after_receipt_failure(&core);}
        }
    }
}

pub(crate) fn start(app:tauri::AppHandle,core:RouterCore,host:HostRuntime){
    #[cfg(windows)]{
        let Ok((name,sid))=pipe::endpoint()else{eprintln!("APP_CONTROL_IDENTITY_UNAVAILABLE");return};
        tauri::async_runtime::spawn(async move{
            let shutdown=move||{let handle=app.clone();let _=app.run_on_main_thread(move||crate::quit_host(&handle));};
            if pipe::serve(core,host,name,sid,shutdown).await.is_err(){eprintln!("APP_CONTROL_LISTENER_UNAVAILABLE");}
        });
    }
    #[cfg(target_os="macos")]{
        tauri::async_runtime::spawn(async move{
            let shutdown=move||{let handle=app.clone();let _=app.run_on_main_thread(move||crate::quit_host(&handle));};
            if unix::serve(core,host,shutdown).await.is_err(){eprintln!("APP_CONTROL_LISTENER_UNAVAILABLE");}
        });
    }
    #[cfg(not(any(windows,target_os="macos")))]let _=(app,core,host);
}

#[cfg(test)]
mod tests;
#[cfg(all(test,windows))]
mod cli_tests;
