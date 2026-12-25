pub mod storage_layout;
mod app_icon;
mod claude_manager_wake;
#[tauri::command]
async fn claude_manager_wake_settings(state:tauri::State<'_,RouterState>)->Result<serde_json::Value,String>{state.store.claude_manager_wake_settings()}
#[tauri::command]
async fn claude_manager_wake_save(state:tauri::State<'_,RouterState>,enabled:bool)->Result<serde_json::Value,String>{state.store.set_claude_manager_wake(enabled)}
mod pi;
mod platform;
mod conversation_creation;
mod claude_creation;
mod antigravity;
#[tauri::command]
async fn owner_conversation_creation(state:tauri::State<'_,RouterState>,host:tauri::State<'_,HostRuntime>,input:conversation_creation::Command)->Result<serde_json::Value,String>{let core=state.inner().clone();let host=host.inner().clone();tauri::async_runtime::spawn_blocking(move||conversation_creation::command_with_host(&core,&host,input)).await.map_err(|_|"CONVERSATION_CREATION_UNCONFIRMED_CHECK_RECEIPT")?}
#[tauri::command]
async fn antigravity_permissions(state:tauri::State<'_,RouterState>)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||antigravity::permissions(&core)).await.map_err(|_|"ANTIGRAVITY_SERVICE_UNAVAILABLE")?}
#[tauri::command]
async fn antigravity_permissions_save(state:tauri::State<'_,RouterState>,mode:String)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||{core.store.set_antigravity_permission_mode(&mode)?;antigravity::permissions(&core)}).await.map_err(|_|"ANTIGRAVITY_SERVICE_UNAVAILABLE")?}
#[tauri::command]
async fn antigravity_queued_messages_save(state:tauri::State<'_,RouterState>,mode:String)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||antigravity::set_queued_messages(&core,&mode)).await.map_err(|_|"ANTIGRAVITY_SERVICE_UNAVAILABLE")?}
mod todo_projection;
#[cfg(test)]mod completed_empty_turn_tests;
/// Tests that redirect a process-wide store or native root take turns, because
/// `cargo test` runs them as threads of one process. Hold it before any reset guard.
#[cfg(test)]pub(crate) fn test_overrides()->std::sync::MutexGuard<'static,()>{
    static SERIAL:std::sync::Mutex<()>=std::sync::Mutex::new(());
    SERIAL.lock().unwrap_or_else(|poisoned|poisoned.into_inner())
}
mod attachment_cache;
mod local_safety;
mod codex_notices;
mod management_zones;
mod member_auto_continue;
mod production_monitor;
mod chain_autosync;
mod update_safety;
mod queue_resumption;
#[tauri::command]
async fn management_zones_read(state:tauri::State<'_,RouterState>,refresh_titles:Option<bool>)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||management_zones::read(&core,refresh_titles.unwrap_or(false))).await.map_err(|_|"MANAGEMENT_READ_UNAVAILABLE")?}
#[tauri::command]
async fn management_zones_change(state:tauri::State<'_,RouterState>,input:router_core::store::management_zones::Change)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||management_zones::change(&core,&input)).await.map_err(|_|"MANAGEMENT_CHANGE_UNCONFIRMED")?}
#[tauri::command]
async fn patrol_status(state:tauri::State<'_,RouterState>)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||patrol::status(&core)).await.map_err(|_|"PATROL_READ_UNAVAILABLE")?}
#[tauri::command]
async fn patrol_change(state:tauri::State<'_,RouterState>,input:patrol::OwnerChange)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||patrol::change(&core,input)).await.map_err(|_|"PATROL_CHANGE_UNCONFIRMED")?}
mod resource_monitor;
#[tauri::command]
async fn resource_monitor_read()->Result<serde_json::Value,String>{tauri::async_runtime::spawn_blocking(resource_monitor::read).await.map_err(|_|"RESOURCE_MONITOR_UNAVAILABLE")?}
#[tauri::command]
async fn resource_monitor_apply(config:resource_monitor::Config)->Result<serde_json::Value,String>{tauri::async_runtime::spawn_blocking(move||resource_monitor::apply(config)).await.map_err(|_|"RESOURCE_MONITOR_UNAVAILABLE")?}
#[tauri::command]
async fn local_safety_status(state:tauri::State<'_,RouterState>)->Result<local_safety::Status,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||local_safety::status(&core)).await.map_err(|_|"SAFETY_UNAVAILABLE")?}
#[tauri::command]
async fn local_safety_save(state:tauri::State<'_,RouterState>,settings:router_core::store::local_safety::Settings)->Result<local_safety::Status,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||local_safety::save(&core,settings)).await.map_err(|_|"SAFETY_UNAVAILABLE")?}
#[tauri::command]
async fn app_cache_status(state:tauri::State<'_,RouterState>)->Result<attachment_cache::Report,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||attachment_cache::inspect(&core,false)).await.map_err(|_|"CACHE_UNAVAILABLE")?}
#[tauri::command]
async fn app_cache_cleanup(state:tauri::State<'_,RouterState>)->Result<attachment_cache::Report,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||attachment_cache::inspect(&core,true)).await.map_err(|_|"CACHE_UNAVAILABLE")?}
mod app_control;
mod harness_checks;
mod published_boards;
mod review_boards;
mod production_chain;
mod review_board_status;
#[tauri::command]
async fn review_board_desktop_url(state:tauri::State<'_,RouterState>,id:String)->Result<String,String>{if id==production_chain::ID{let core=state.inner().clone();return tauri::async_runtime::spawn_blocking(move||production_chain::desktop_url(&core)).await.map_err(|_|"PRODUCTION_CHAIN_UNAVAILABLE")?;}review_boards::desktop_url(id).await}
#[tauri::command]
async fn review_board_publish(folder:String,port:u16,title:String)->Result<published_boards::BoardInfo,String>{tauri::async_runtime::spawn_blocking(move||review_boards::publish(&folder,port,&title)).await.map_err(|_|"REVIEW_BOARD_PUBLISH_UNCONFIRMED".to_string())?}
#[tauri::command]
async fn published_boards_list(state:tauri::State<'_,RouterState>)->Result<Vec<published_boards::BoardInfo>,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||{let mut rows=published_boards::list()?;rows.extend(production_chain::board(&core));Ok(rows)}).await.map_err(|_|"PUBLISHED_BOARDS_UNAVAILABLE".to_string())?}
#[tauri::command]
fn published_board_remove(id:String)->Result<(),String>{published_boards::remove(&id)}
#[tauri::command]
fn published_board_publish(folder:String)->Result<published_boards::BoardInfo,String>{published_boards::publish(&folder)}
#[tauri::command]
fn published_board_snapshot(id:String,known_revision:Option<String>)->Result<published_boards::Snapshot,String>{published_boards::snapshot(&id,known_revision.as_deref())}
#[tauri::command]
fn published_board_asset(id:String,revision:String,asset_id:String)->Result<published_boards::Asset,String>{published_boards::asset(&id,&revision,&asset_id)}
mod local_control;
mod codex_quota;
mod claude_quota;
mod antigravity_quota;
mod patrol;
mod stalled_runs;
mod claude_transcript;
mod claude_titles;
mod claude_task_tree;
mod claude_owner_requests;
mod claude_child_contexts;
mod claude_event_log;
mod claude_watch;
mod claude_code;
mod claude_mcp_setup;
mod owner_authorization;
mod managed_rules;
mod agent_setup;
mod added_agents;
use added_agents::{added_agent_save,added_agent_remove};
use agent_setup::{agent_setup_scan,agent_setup_install,agent_setup_open,agent_rules_status,agent_rules_apply,agent_rules_remove};
mod claude_chat;
mod claude_queue_policy;
mod conversation_message_time;
mod claude_code_desktop;
mod desktop_update;
use desktop_update::{desktop_update_check,desktop_update_status,desktop_update_download,desktop_update_install,desktop_update_open_release};
mod message_media;
mod character_board;
mod character_board_review;
#[tauri::command]
async fn character_board_review(revision:String,input:character_board_review::ReviewInput)->character_board_review::ReviewResponse{character_board_review::proxy(revision,input).await}


#[tauri::command]
fn board_source_read()->Option<character_board::Source>{character_board::source()}
#[tauri::command]
fn board_source_write(source:character_board::Source)->Result<character_board::Source,String>{character_board::set_source(source)}
#[tauri::command]
async fn character_board_snapshot(known_revision:Option<String>)->Result<character_board::Snapshot,String>{
    tauri::async_runtime::spawn_blocking(move||character_board::snapshot(known_revision.as_deref())).await.map_err(|_|"BOARD_UNAVAILABLE".to_string())?
}
#[tauri::command]
async fn character_board_asset(revision:String,asset_id:String,variant:Option<String>)->Result<character_board::Asset,String>{
    tauri::async_runtime::spawn_blocking(move||character_board::display_asset(&revision,&asset_id,variant.as_deref().unwrap_or("original"))).await.map_err(|_|"BOARD_UNAVAILABLE".to_string())?
}
mod artifact;
mod relay_model;
mod codex;
pub mod codex_light;
mod host;
mod host_application;
mod mobile_http;
mod mobile_connection;
mod hosted_relay;
mod web_auth;
mod web_availability;

use host::HostRuntime;
use host_application::*;
mod persistence;
mod presentation;
mod push;
mod runtime_reconciler;
mod role_bridge;
mod assistant_mcp;
mod watch_status;
mod assistant_files;
mod conversation_control;
mod assistant_events;
mod event_keychain;
mod assistant_help;
mod assistant_connection_endpoint;
mod assistant_operations;
mod assistant_claude;

#[tauri::command]
fn assistant_settings(state:tauri::State<'_,RouterState>,host:tauri::State<'_,HostRuntime>)->Result<serde_json::Value,String>{
    let mut view=assistant_settings_view(state.inner(),host.mobile_configuration().map(|c|c.allowed_origin))?;
    view["claudeConnectionPolicy"]=state.store.claude_connection_policy()?;
    Ok(view)
}
#[tauri::command]
fn claude_code_set_connection_days(days:i64,state:State<'_,RouterState>)->Result<(),String>{
    state.store.set_claude_connection_days(days)
}
pub(crate) fn assistant_settings_view(core:&RouterCore,live_origin:Option<String>)->Result<serde_json::Value,String>{
    let bridges=core.store.snapshot()?.workstreams.into_iter().filter(|w|w.trashed_at.is_none()&&w.archived_at.is_none()).filter_map(|w|{
        core.store.role_bridge(&w.id).ok().filter(|b|b.decision.is_some()&&b.execution.is_some()).map(|bindings|serde_json::json!({"id":w.id,"name":w.name,"bindings":bindings}))
    }).collect::<Vec<_>>();
    let saved=if live_origin.is_none(){mobile_http::configured_mobile_allowed_origin()}else{None};
    let endpoint=assistant_connection_endpoint::endpoint(live_origin.as_deref(),saved.as_deref());
    Ok(serde_json::json!({"grants":core.store.assistant_grants()?,"grantsInUse":core.store.assistant_grants_in_use()?,"bridges":bridges,"mcpUrl":endpoint}))
}
#[tauri::command]
fn pi_settings(state:tauri::State<'_,RouterState>)->Result<serde_json::Value,String>{pi::application::owner_settings(state.inner())}
#[tauri::command]
async fn pi_authorize_directory(root:String,writable:bool,state:tauri::State<'_,RouterState>)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||pi::application::owner_authorize(&core,&root,writable)).await.map_err(|_|"PI_SETTINGS_UNAVAILABLE".to_string())?}
#[tauri::command]
async fn pi_authorize_workspace(input:pi::workspaces::WorkspaceInput,state:tauri::State<'_,RouterState>)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||pi::workspaces::owner_authorize(&core,input)).await.map_err(|_|"PI_SETTINGS_UNAVAILABLE".to_string())?}
#[tauri::command]
async fn pi_prepare_administrator(state:tauri::State<'_,RouterState>)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||{pi::prepare_administrator()?;pi::application::owner_settings(&core)}).await.map_err(|_|"PI_SETTINGS_UNAVAILABLE".to_string())?}
#[tauri::command]
async fn pi_revoke_directory(scope_id:String,generation:i64,state:tauri::State<'_,RouterState>)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||pi::application::owner_revoke(&core,&scope_id,generation)).await.map_err(|_|"PI_SETTINGS_UNAVAILABLE".to_string())?}
#[tauri::command]
fn assistant_create_grant(input:router_core::store::assistant::GrantInput,state:tauri::State<'_,RouterState>)->Result<router_core::store::assistant::AssistantGrant,String>{state.store.create_assistant_grant(input)}
#[tauri::command]
fn assistant_connect_instance(input:router_core::store::assistant::AssistantConnectionInput,state:tauri::State<'_,RouterState>)->Result<router_core::store::assistant::AssistantGrant,String>{state.store.connect_assistant_instance(input)}
#[tauri::command]
fn assistant_create_instance_grant(input:router_core::store::assistant::InstanceGrantInput,state:tauri::State<'_,RouterState>)->Result<router_core::store::assistant::AssistantGrant,String>{state.store.create_assistant_instance_grant(input)}
#[tauri::command]
fn assistant_revoke_grant(grant_id:String,state:tauri::State<'_,RouterState>)->Result<(),String>{state.store.revoke_assistant_grant(&grant_id)}
/// One press gives a connection 30 more days from now.
pub(crate) fn renew_grant(core:&RouterCore,grant_id:&str)->Result<router_core::store::assistant::AssistantGrant,String>{core.store.renew_assistant_instance(grant_id,local_safety::now()+30*86_400_000)}
#[tauri::command]
fn assistant_renew_grant(grant_id:String,state:tauri::State<'_,RouterState>)->Result<router_core::store::assistant::AssistantGrant,String>{renew_grant(state.inner(),&grant_id)}
mod codex_watch;
mod observer_batch;
mod watch_notifications;
#[cfg(test)]
mod reply_removal_tests;
mod watch_chat;
mod goal_control;
#[cfg(windows)]
mod notification_activation;

#[tauri::command]
async fn codex_watch_chat(thread_id:String,state:State<'_,RouterState>)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||watch_chat::read_value(&core,&thread_id)).await.map_err(|_|"WATCH_CHAT_FAILED".to_string())?}
#[tauri::command]
async fn codex_watch_chat_command(input:watch_chat::ChatCommand,state:State<'_,RouterState>)->Result<serde_json::Value,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||watch_chat::command(&core,input)).await.map_err(|_|"WATCH_CHAT_FAILED".to_string())?}

#[tauri::command]
async fn codex_connection_status(state:tauri::State<'_,RouterState>)->Result<codex_light::Status,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||Ok(codex_light::status_for(&core))).await.map_err(|_|"CODEX_CONNECTION_STATUS_UNAVAILABLE".to_string())?}
/// Desktop only: the owner's confirmation that an old shared backend may be stopped.
#[tauri::command]
async fn codex_retire_shared()->Result<(),String>{
 #[cfg(windows)]
 return tauri::async_runtime::spawn_blocking(codex_light::retirement::confirm_stop).await.map_err(|_|"SHARED_RETIREMENT_BUSY".to_owned())?;
 #[cfg(not(windows))]
 Err("CODEX_LIGHT_UNSUPPORTED_PLATFORM".into())
}
#[tauri::command]
fn web_availability_status(host:State<'_,HostRuntime>)->web_availability::Status{host.web.status()}
#[tauri::command]
fn web_availability_retry(host:State<'_,HostRuntime>){host.web.retry();}
#[tauri::command]
fn web_availability_setup(app:tauri::AppHandle)->Result<(),String>{web_availability::request_setup(app.path().resource_dir().map_err(|_|"WEB_RECOVERY_SETUP_UNAVAILABLE")?)}
#[tauri::command]
fn mobile_connection_view(host:State<'_,HostRuntime>)->Result<mobile_connection::ConnectionView,String>{mobile_connection::view(host.inner())}
#[tauri::command]
fn hosted_connection_status(host:State<'_,HostRuntime>)->hosted_relay::Status{hosted_relay::status(host.inner())}
#[tauri::command]
async fn hosted_connection_connect(core:State<'_,RouterCore>,host:State<'_,HostRuntime>)->Result<hosted_relay::Status,String>{let core=core.inner().clone();let host=host.inner().clone();tauri::async_runtime::spawn_blocking(move||hosted_relay::connect(&core,&host)).await.map_err(|_|"HOSTED_CONNECTION_FAILED".to_string())?}
#[tauri::command]
async fn hosted_connection_redeem(input:hosted_relay::RedeemInput,core:State<'_,RouterCore>,host:State<'_,HostRuntime>)->Result<hosted_relay::Status,String>{let core=core.inner().clone();let host=host.inner().clone();tauri::async_runtime::spawn_blocking(move||hosted_relay::redeem(&core,&host,input)).await.map_err(|_|"HOSTED_ACTIVATION_FAILED".to_string())?}
#[tauri::command]
async fn hosted_connection_trial(core:State<'_,RouterCore>,host:State<'_,HostRuntime>)->Result<hosted_relay::Status,String>{let core=core.inner().clone();let host=host.inner().clone();tauri::async_runtime::spawn_blocking(move||hosted_relay::start_trial(&core,&host)).await.map_err(|_|"HOSTED_ACTIVATION_FAILED".to_string())?}
#[tauri::command]
async fn mobile_connection_configure(input:mobile_connection::ConnectionInput,core:State<'_,RouterCore>,host:State<'_,HostRuntime>)->Result<mobile_connection::ConnectionView,String>{let core=core.inner().clone();let host=host.inner().clone();tauri::async_runtime::spawn_blocking(move||mobile_connection::configure(&core,&host,input)).await.map_err(|_|"MOBILE_CONFIG_FAILED".to_string())?}
#[tauri::command]
fn web_pairing_code(replace_device_id:Option<String>)->Result<web_auth::PairingCode,String>{web_auth::global()?.issue_replacing(replace_device_id)}
#[tauri::command]
fn web_paired_devices()->Result<Vec<web_auth::Device>,String>{web_auth::global()?.devices()}
#[tauri::command]
fn web_revoke_device(device_id:String)->Result<(),String>{web_auth::global()?.revoke(Some(&device_id),None)}

#[tauri::command]
async fn codex_delivery_settings(state:State<'_,RouterState>)->Result<watch_notifications::SettingsView,String>{let store=state.store.clone();tauri::async_runtime::spawn_blocking(move||watch_notifications::view(&store)).await.map_err(|_|"DELIVERY_SETTINGS_UNAVAILABLE".to_string())?}
#[tauri::command]
async fn codex_request_desktop_notifications()->Result<(),String>{
    #[cfg(target_os="macos")]{tauri::async_runtime::spawn_blocking(platform::macos_notifications::request_permission).await.map_err(|_|"MACOS_NOTIFICATION_UNAVAILABLE".to_string())?}
    #[cfg(not(target_os="macos"))]{Err(platform::UNSUPPORTED.into())}
}
#[tauri::command]
async fn codex_delivery_command(input:watch_notifications::DeliveryCommand,state:State<'_,RouterState>)->Result<String,String>{let store=state.store.clone();tauri::async_runtime::spawn_blocking(move||watch_notifications::command(&store,input)).await.map_err(|_|"DELIVERY_COMMAND_FAILED".to_string())?}
#[tauri::command]
fn codex_notification_navigation(state:State<'_,watch_notifications::NotificationNavigation>)->Option<i64>{state.0.lock().ok()?.take()}

#[tauri::command]
fn app_capabilities()->serde_json::Value{app_control::capabilities("OWNER")}
#[tauri::command]
fn app_diagnostics(core:State<'_,RouterCore>,host:State<'_,HostRuntime>)->Result<serde_json::Value,String>{app_control::diagnostics(&core,Some(&host))}

#[tauri::command]
fn claude_watch_chat(thread_id:String,state:State<'_,RouterState>)->Result<serde_json::Value,String>{claude_chat::state(state.inner(),&thread_id)}
#[tauri::command]
fn claude_watch_chat_command(input:watch_chat::ChatCommand,state:State<'_,RouterState>)->Result<serde_json::Value,String>{claude_chat::command(state.inner(),input)}
#[tauri::command]
fn codex_watch_candidates(state:State<'_,RouterState>)->Result<ExistingCodexThreadCatalog,String>{codex_watch::candidates(state.inner())}
#[tauri::command]
async fn codex_watch_list(state:State<'_,RouterState>)->Result<Vec<serde_json::Value>,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||crate::todo_projection::watches(&core)).await.map_err(|_|"WATCH_LIST_READ_UNAVAILABLE")?}
#[tauri::command]
fn codex_watch_mark_thread_read(thread_id:String,up_to_sequence:Option<i64>,state:State<'_,RouterState>)->Result<serde_json::Value,String>{state.store.todo_mark_thread_read(&thread_id,up_to_sequence)}
#[tauri::command]
fn computer_identity()->serde_json::Value{todo_projection::computer_identity()}
#[tauri::command]
fn codex_watch_enable(thread_id:String,state:State<'_,RouterState>)->Result<(),String>{codex_watch::enable(state.inner(),&thread_id)}
#[tauri::command]
fn codex_watch_show(thread_id:String,state:State<'_,RouterState>)->Result<serde_json::Value,String>{state.store.show_codex_watch(&thread_id).map(|shown_at|serde_json::json!({"shownAt":shown_at}))}
#[tauri::command]
fn codex_watch_pause(thread_id:String,state:State<'_,RouterState>)->Result<(),String>{state.store.pause_codex_watch(&thread_id)}
#[tauri::command]
fn codex_watch_remove(kind:String,id:String,removed:bool,state:State<'_,RouterState>)->Result<(),String>{
    state.store.set_watch_item_removed(&kind,&id,removed)?;
    if kind=="WATCH"&&removed&&antigravity::owns(&id){
        let core=state.inner().clone();
        let _=std::thread::Builder::new().name("agy-archive-unload".into()).spawn(move||{let _=antigravity::unload_session(&core,&id);});
    }
    Ok(())
}
#[tauri::command]
fn codex_watch_archived(state:State<'_,RouterState>)->Result<Vec<serde_json::Value>,String>{state.store.archived_codex_watches()}
#[tauri::command]
async fn antigravity_unload_idle(idle_minutes:Option<u64>,state:tauri::State<'_,RouterState>)->Result<serde_json::Value,String>{
    let core=state.inner().clone();
    let ms=(idle_minutes.unwrap_or(0) as i64).saturating_mul(60_000);
    tauri::async_runtime::spawn_blocking(move||antigravity::unload_idle_sessions(&core,ms)).await.map_err(|_|"ANTIGRAVITY_SERVICE_UNAVAILABLE")?
}
#[tauri::command]
fn codex_watch_mark_seen(sequence:i64,state:State<'_,RouterState>)->Result<(),String>{state.store.mark_codex_watch_event_seen(sequence)}
#[tauri::command]
fn codex_watch_mark_read(sequence:i64,state:State<'_,RouterState>)->Result<(),String>{state.store.acknowledge_codex_watch_event(sequence)}
#[tauri::command]
fn codex_watch_feed(after:i64,state:State<'_,RouterState>)->Result<router_core::store::codex_watch::WatchFeed,String>{state.store.codex_watch_feed(after)}
#[tauri::command]
fn codex_watch_event(sequence:i64,state:State<'_,RouterState>)->Result<router_core::store::codex_watch::WatchEvent,String>{state.store.codex_watch_event(sequence)}
#[tauri::command]
fn codex_notifications_web_url()->Option<String>{crate::mobile_http::configured_mobile_allowed_origin().and_then(|s|{let mut u=url::Url::parse(&s).ok()?;if u.scheme()!="https"||u.host_str().is_none()||!u.username().is_empty()||u.password().is_some(){return None;}u.set_path("/mobile/notifications");u.set_query(None);u.set_fragment(None);Some(u.to_string())})}

use artifact::detector::{detect, AttachmentCandidate};
#[cfg(test)]
use codex::adapter::CodexAdapter;
use persistence::{
    DashboardProjection, Endpoint, ExternalProjectLink, Project, RouterStore,
    WorkspaceSnapshot, Workstream,
};
use presentation::TauriEventSink;
use serde::Serialize;
#[cfg(test)]
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::menu::{MenuBuilder, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State, WebviewWindow, WindowEvent};

#[tauri::command]
fn read_message_media(input:message_media::MediaInput,state:State<'_,RouterState>)->Result<message_media::MediaFile,String>{message_media::read(state.inner(),input)}
#[tauri::command]
fn inspect_message_file(app:AppHandle,input:message_media::MediaInput,state:State<'_,RouterState>)->Result<serde_json::Value,String>{message_media::inspect_desktop(state.inner(),&input,|path|app.asset_protocol_scope().allow_file(path).map_err(|_|"MEDIA_FILE_SCOPE_UNAVAILABLE".into()))}
#[tauri::command]
fn reveal_message_path(input:message_media::MediaInput,state:State<'_,RouterState>)->Result<(),String>{message_media::reveal_path(state.inner(),&input)}
#[tauri::command]
fn open_message_directory(input:message_media::MediaInput,containing:bool,state:State<'_,RouterState>)->Result<(),String>{message_media::open_directory(state.inner(),&input,containing)}
#[tauri::command]
async fn bridge_directory_activity(workstream_ids:Vec<String>,state:State<'_,RouterState>)->Result<Vec<serde_json::Value>,String>{
 let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||todo_projection::bridge_activity(&core,&workstream_ids)).await.map_err(|_|"BRIDGE_ACTIVITY_UNAVAILABLE".to_string())?
}
#[tauri::command]
fn role_bridge_state(workstream_id:String,state:State<'_,RouterState>)->Result<role_bridge::BridgeState,String>{role_bridge::state(state.inner(),&workstream_id)}
#[tauri::command]
fn create_bridge_workstream(name:String,state:State<'_,RouterState>)->Result<String,String>{role_bridge::create(state.inner(),&name)}
#[tauri::command]
fn rename_bridge_workstream(workstream_id:String,name:String,state:State<'_,RouterState>)->Result<(),String>{state.store.rename_workstream(&workstream_id,&name).map(|_|())}
#[tauri::command]
async fn sync_role_bridge(workstream_id:String,state:State<'_,RouterState>)->Result<role_bridge::BridgeState,String>{let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||role_bridge::sync_cached(&core,&workstream_id)).await.map_err(|_|"BRIDGE_SYNC_UNAVAILABLE".to_string())?}
#[tauri::command]
fn role_bridge_threads(state:State<'_,RouterState>)->Result<ExistingCodexThreadCatalog,String>{role_bridge::catalog(state.inner())}
#[tauri::command]
fn claude_code_sessions(state:State<'_,RouterState>)->Result<router_core::store::claude_code::Catalog,String>{claude_code::catalog(state.inner())}
#[tauri::command]
fn claude_code_connections(state:State<'_,RouterState>)->Result<Vec<router_core::store::claude_code::ConnectionSummary>,String>{state.store.claude_connections()}
#[tauri::command]
fn claude_code_setup(app:AppHandle,state:State<'_,RouterState>,host:State<'_,HostRuntime>)->Result<serde_json::Value,String>{
    let resources=app.path().resource_dir().map_err(|_|"CLAUDE_PLUGIN_RESOURCE_UNAVAILABLE")?;
    #[cfg(debug_assertions)]
    let resources=if resources.join("starling-plugin/.claude-plugin/plugin.json").is_file(){resources}else{std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tools")};
    claude_code::setup(state.inner(),host.inner(),&resources)
}
#[tauri::command]
async fn claude_code_connect(app:AppHandle,state:State<'_,RouterState>,host:State<'_,HostRuntime>)->Result<claude_code::ConnectionResult,String>{
    let resources=app.path().resource_dir().map_err(|_|"CLAUDE_PLUGIN_RESOURCE_UNAVAILABLE")?;
    #[cfg(debug_assertions)]
    let resources=if resources.join("starling-plugin/.claude-plugin/plugin.json").is_file(){resources}else{std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tools")};
    let core=state.inner().clone();let host=host.inner().clone();
    tauri::async_runtime::spawn_blocking(move||claude_code::connect(&core,&host,&resources,router_core::store::claude_code::ClaudeIssuer::DesktopConnect)).await.map_err(|_|"CLAUDE_CONNECTION_CONFIGURATION_FAILED".to_string())?
}
#[tauri::command]
async fn claude_code_setup_mcp(state:State<'_,RouterState>,host:State<'_,HostRuntime>)->Result<claude_mcp_setup::SetupResult,String>{let core=state.inner().clone();let host=host.inner().clone();tauri::async_runtime::spawn_blocking(move||claude_mcp_setup::start_login(&host,&core)).await.map_err(|_|"CLAUDE_MCP_SETUP_UNAVAILABLE".to_string())?}
#[tauri::command]
async fn claude_code_configure_mcp(host:State<'_,HostRuntime>)->Result<claude_mcp_setup::SetupResult,String>{let host=host.inner().clone();tauri::async_runtime::spawn_blocking(move||claude_mcp_setup::configure(&host)).await.map_err(|_|"CLAUDE_MCP_SETUP_UNAVAILABLE".to_string())?}
#[tauri::command]
fn claude_code_mcp_status()->Result<claude_mcp_setup::LoginStatus,String>{claude_mcp_setup::login_status()}
#[tauri::command]
fn claude_code_authorizations(host:State<'_,HostRuntime>)->Vec<owner_authorization::Pending>{owner_authorization::resource(host.inner()).map(|e|owner_authorization::list(&e)).unwrap_or_default()}
#[tauri::command]
fn claude_code_open_authorization(request_id:String,host:State<'_,HostRuntime>)->Result<(),String>{owner_authorization::open(host.inner(),&request_id)}
#[tauri::command]
fn claude_code_revoke(connection_id:String,state:State<'_,RouterState>)->Result<(),String>{state.store.revoke_claude_connection(&connection_id)}
#[tauri::command]
fn bind_role_bridge(workstream_id:String,revision:i64,decision:router_core::store::role_bridge::RoleBindingInput,execution:router_core::store::role_bridge::RoleBindingInput,state:State<'_,RouterState>)->Result<router_core::store::role_bridge::RoleBridge,String>{role_bridge::bind(state.inner(),&workstream_id,revision,decision,execution)}
#[tauri::command]
fn read_role_bridge(workstream_id:String,role:String,state:State<'_,RouterState>)->Result<role_bridge::BridgeState,String>{role_bridge::read(state.inner(),&workstream_id,&role)}
#[tauri::command]
fn prepare_role_handoff(workstream_id:String,role:String,observation_id:String,text:String,attachment_ids:Option<Vec<String>>,state:State<'_,RouterState>)->Result<persistence::HandoffHistoryItem,String>{role_bridge::prepare(state.inner(),&workstream_id,&role,&observation_id,&text,&attachment_ids.unwrap_or_default())}
#[tauri::command]
fn approve_role_handoff(handoff_id:String,expected_hash:String,state:State<'_,RouterState>)->Result<persistence::HandoffHistoryItem,String>{role_bridge::approve(state.inner(),&handoff_id,&expected_hash)}
#[tauri::command]
fn role_bridge_attachments(workstream_id:String,role:String,observation_id:String,state:State<'_,RouterState>)->Result<Vec<role_bridge::AttachmentOption>,String>{role_bridge::attachments(state.inner(),&workstream_id,&role,&observation_id)}
#[tauri::command]
fn role_bridge_blocks(workstream_id:String,role:String,observation_id:String,state:State<'_,RouterState>)->Result<Vec<crate::relay_model::RelayTextBlock>,String>{role_bridge::blocks(state.inner(),&workstream_id,&role,&observation_id)}
#[tauri::command]
fn edit_role_handoff(handoff_id:String,expected_hash:String,text:String,state:State<'_,RouterState>)->Result<persistence::HandoffHistoryItem,String>{state.store.edit_role_handoff(&handoff_id,&expected_hash,&text)}
#[tauri::command]
fn send_role_handoff(handoff_id:String,state:State<'_,RouterState>)->Result<role_bridge::BridgeState,String>{role_bridge::send_owner(state.inner(),&handoff_id)}

#[cfg(debug_assertions)]
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct HostLifecycleObservation {
    close_requested: bool,
    target_window_label: Option<String>,
    hide_result: Option<String>,
    visible_immediately_after_hide: Option<bool>,
    visible_after_short_delay: Option<bool>,
    direct_close_request_result: Option<String>,
}

impl HostRuntime {
    #[cfg(debug_assertions)]
    fn reset_lifecycle(&self) {
        if let Ok(mut lifecycle) = self.lifecycle.lock() {
            *lifecycle = HostLifecycleObservation::default();
        }
    }

    #[cfg(debug_assertions)]
    fn record_close(
        &self,
        label: String,
        hide: Result<(), tauri::Error>,
        visible: Result<bool, tauri::Error>,
    ) {
        if let Ok(mut lifecycle) = self.lifecycle.lock() {
            lifecycle.close_requested = true;
            lifecycle.target_window_label = Some(label);
            lifecycle.hide_result = Some(match hide {
                Ok(()) => "OK".into(),
                Err(error) => format!("ERR: {error}"),
            });
            lifecycle.visible_immediately_after_hide = visible.ok();
        }
    }

    #[cfg(debug_assertions)]
    fn record_delayed_visibility(&self, visible: Result<bool, tauri::Error>) {
        if let Ok(mut lifecycle) = self.lifecycle.lock() {
            lifecycle.visible_after_short_delay = visible.ok();
        }
    }

    #[cfg(debug_assertions)]
    fn record_direct_close_request(&self, result: Result<(), tauri::Error>) {
        if let Ok(mut lifecycle) = self.lifecycle.lock() {
            lifecycle.direct_close_request_result = Some(match result {
                Ok(()) => "OK".into(),
                Err(error) => format!("ERR: {error}"),
            });
        }
    }

    #[cfg(debug_assertions)]
    fn lifecycle_observation(&self) -> HostLifecycleObservation {
        self.lifecycle
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    #[cfg(debug_assertions)]
    fn record_tray_quit_enabled(&self, enabled: Result<bool, tauri::Error>) {
        if let Ok(mut value) = self.tray_quit_enabled.lock() {
            *value = enabled.ok();
        }
    }

    #[cfg(debug_assertions)]
    fn tray_quit_enabled(&self) -> Option<bool> {
        self.tray_quit_enabled.lock().ok().and_then(|value| *value)
    }
}

#[cfg(debug_assertions)]
#[tauri::command]
fn v0_008_smoke_observation(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<V0_008SmokeObservation, String> {
    host_application::service_v0_008_smoke_observation(workstream_id, state.inner())
}

#[tauri::command]
fn workspace_snapshot(state: State<'_, RouterState>) -> Result<WorkspaceSnapshot, String> {
    state.store.snapshot()
}

/// Returns an exact Workstream projection without changing any persisted
/// selection. This powers independently contextual native Router windows.
#[tauri::command]
fn workstream_snapshot(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<WorkspaceSnapshot, String> {
    state.store.snapshot_for_workstream(&workstream_id)
}

/// Runtime-only native window evidence. The calling WebView is supplied by
/// Tauri, so a Board can never inherit a monitor identity from another view.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NativeWindowMonitorEvidence {
    window_label: String,
    current_monitor: Option<NativeMonitor>,
    available_monitors: Vec<NativeMonitor>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NativeMonitor {
    name: Option<String>,
    width: u32,
    height: u32,
    scale_factor: f64,
}

fn native_monitor(monitor: tauri::Monitor) -> NativeMonitor {
    NativeMonitor {
        name: monitor.name().cloned(),
        width: monitor.size().width,
        height: monitor.size().height,
        scale_factor: monitor.scale_factor(),
    }
}

#[tauri::command]
fn native_window_monitor_evidence(
    window: WebviewWindow,
) -> Result<NativeWindowMonitorEvidence, String> {
    let current_monitor = window
        .current_monitor()
        .map_err(|error| format!("Could not read the current monitor: {error}"))?
        .map(native_monitor);
    let available_monitors = window
        .available_monitors()
        .map_err(|error| format!("Could not list available monitors: {error}"))?
        .into_iter()
        .map(native_monitor)
        .collect();
    Ok(NativeWindowMonitorEvidence {
        window_label: window.label().to_string(),
        current_monitor,
        available_monitors,
    })
}

#[tauri::command]
fn dashboard_projection(state: State<'_, RouterState>) -> Result<DashboardProjection, String> {
    state.store.dashboard_projection()
}

/// Read-only, sanitized state for the local V0-006 WebDriver harness. This is
/// deliberately unavailable from release builds and is never rendered by the
/// product UI.
#[cfg(debug_assertions)]
#[tauri::command]
fn v0_006_smoke_observation(
    state: State<'_, RouterState>,
) -> Result<V0_006SmokeObservation, String> {
    host_application::service_v0_006_smoke_observation(state.inner())
}

#[tauri::command]
fn mark_provider_run_reviewed(run_id: String, state: State<'_, RouterState>) -> Result<(), String> {
    state.store.mark_provider_run_reviewed(&run_id)
}
#[tauri::command]
fn acknowledge_handoff_attention(
    handoff_id: String,
    state: State<'_, RouterState>,
) -> Result<(), String> {
    state.store.acknowledge_handoff_attention(&handoff_id)
}

#[tauri::command]
fn create_project(
    name: String,
    description: Option<String>,
    state: State<'_, RouterState>,
) -> Result<Project, String> {
    let project = state.store.create_project(name, description)?;
    state.store.select_workspace(&project.id, None)?;
    Ok(project)
}

#[tauri::command]
fn update_project(
    project_id: String,
    name: String,
    description: Option<String>,
    state: State<'_, RouterState>,
) -> Result<Project, String> {
    state.store.update_project(&project_id, name, description)
}

#[tauri::command]
fn create_workstream(
    project_id: String,
    name: String,
    state: State<'_, RouterState>,
) -> Result<Workstream, String> {
    state.store.create_workstream(&project_id, name)
}

#[tauri::command]
fn upsert_external_project_link(
    project_id: String,
    input: ExternalProjectLinkInput,
    state: State<'_, RouterState>,
) -> Result<ExternalProjectLink, String> {
    state
        .store
        .upsert_external_project_link(&project_id, external_project_link_from_input(input)?)
}

#[tauri::command]
fn list_external_project_links(
    project_id: String,
    state: State<'_, RouterState>,
) -> Result<Vec<ExternalProjectLink>, String> {
    state.store.external_project_links_for_project(&project_id)
}

#[tauri::command]
fn pair_workstream_endpoints(
    workstream_id: String,
    input: EndpointPairingInput,
    state: State<'_, RouterState>,
) -> Result<persistence::EndpointPairingResult, String> {
    host_application::service_pair_workstream_endpoints(workstream_id, input, state.inner())
}

#[tauri::command]
fn archive_workstream(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<Workstream, String> {
    state.store.archive_workstream(&workstream_id)
}

#[tauri::command]
fn set_workstream_pinned(
    workstream_id: String,
    pinned: bool,
    state: State<'_, RouterState>,
) -> Result<Workstream, String> {
    state.store.set_workstream_pinned(&workstream_id, pinned)
}

#[tauri::command]
fn trash_workstream(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<Workstream, String> {
    state.store.trash_workstream(&workstream_id)
}

#[tauri::command]
fn restore_workstream(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<Workstream, String> {
    state.store.restore_workstream(&workstream_id)
}

#[tauri::command]
fn purge_trashed_workstream(
    workstream_id: String,
    expected_binding_revision: i64,
    confirmation: String,
    state: State<'_, RouterState>,
) -> Result<(), String> {
    state.store.purge_trashed_workstream_confirmed(
        &workstream_id,
        expected_binding_revision,
        &confirmation,
    )
}

/// Creates a consistent local Router database snapshot.  The caller never
/// supplies a path, preventing a UI action from overwriting a project file or
/// exporting provider data; the backup stays under Router-owned local data.
#[tauri::command]
fn create_verified_local_backup(
    state: State<'_, RouterState>,
) -> Result<persistence::VerifiedBackup, String> {
    host_application::service_create_verified_local_backup(state.inner())
}

#[tauri::command]
fn read_workstream_draft(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<Option<persistence::WorkstreamDraft>, String> {
    state.store.workstream_draft(&workstream_id)
}

#[tauri::command]
fn save_workstream_draft(
    workstream_id: String,
    text: String,
    expected_revision: Option<i64>,
    state: State<'_, RouterState>,
) -> Result<persistence::WorkstreamDraft, String> {
    state
        .store
        .save_workstream_draft(&workstream_id, text, expected_revision)
}

#[tauri::command]
fn read_codex_feedback_draft(
    workstream_id: String,
    source_run_id: String,
    state: State<'_, RouterState>,
) -> Result<Option<persistence::CodexFeedbackDraft>, String> {
    state
        .store
        .codex_feedback_draft(&workstream_id, &source_run_id)
}

#[tauri::command]
fn save_codex_feedback_draft(
    workstream_id: String,
    source_run_id: String,
    text: String,
    expected_revision: Option<i64>,
    state: State<'_, RouterState>,
) -> Result<persistence::CodexFeedbackDraft, String> {
    state
        .store
        .save_codex_feedback_draft(&workstream_id, &source_run_id, text, expected_revision)
}

#[tauri::command]
fn select_workspace(
    project_id: String,
    workstream_id: Option<String>,
    state: State<'_, RouterState>,
) -> Result<WorkspaceSnapshot, String> {
    state
        .store
        .select_workspace(&project_id, workstream_id.as_deref())?;
    state.store.snapshot()
}

#[tauri::command]
fn bind_workspace_endpoint(
    workstream_id: String,
    provider: String,
    external_id: String,
    label: String,
    replace: bool,
    state: State<'_, RouterState>,
) -> Result<Endpoint, String> {
    host_application::service_bind_workspace_endpoint(
        workstream_id,
        provider,
        external_id,
        label,
        replace,
        state.inner(),
    )
}







#[tauri::command]
fn begin_codex_rollover(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<RolloverCandidate, String> {
    host_application::service_begin_codex_rollover(workstream_id, state.inner())
}

#[tauri::command]
fn initialize_codex_rollover(
    workstream_id: String,
    text: String,
    state: State<'_, RouterState>,
) -> Result<RolloverCandidate, String> {
    host_application::service_initialize_codex_rollover(workstream_id, text, state.inner())
}

#[tauri::command]
fn verify_codex_rollover(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<RolloverCandidate, String> {
    host_application::service_verify_codex_rollover(workstream_id, state.inner())
}

#[tauri::command]
fn confirm_rollover(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<Endpoint, String> {
    host_application::service_confirm_rollover(workstream_id, state.inner())
}

#[tauri::command]
fn cancel_rollover(workstream_id: String, state: State<'_, RouterState>) -> Result<(), String> {
    host_application::service_cancel_rollover(workstream_id, state.inner())
}

#[tauri::command]
async fn antigravity_quota_read() -> Result<codex_quota::Quota,String> {
 tauri::async_runtime::spawn_blocking(antigravity_quota::read).await.map_err(|_|"QUOTA_UNAVAILABLE".to_string())
}

#[tauri::command]
async fn antigravity_quota_refresh() -> Result<codex_quota::Quota,String> {
 tauri::async_runtime::spawn_blocking(antigravity_quota::refresh).await.map_err(|_|"QUOTA_UNAVAILABLE".to_string())
}

#[tauri::command]
async fn claude_quota_read() -> Result<codex_quota::Quota,String> {
 tauri::async_runtime::spawn_blocking(claude_quota::read).await.map_err(|_|"QUOTA_UNAVAILABLE".to_string())
}

#[tauri::command]
async fn codex_quota_read(state: State<'_, RouterState>) -> Result<codex_quota::Quota,String> {
 let core=state.inner().clone();tauri::async_runtime::spawn_blocking(move||codex_quota::read(&core)).await.map_err(|_|"QUOTA_UNAVAILABLE".to_string())
}

#[tauri::command]
fn codex_status(state: State<'_, RouterState>) -> Result<BackendStatus, String> {
    let session = state
        .session
        .lock()
        .map_err(|_| "Router session is unavailable")?;
    Ok(backend_status(&session))
}

/// Local Host facts only; external login and provider connectivity are separate.
#[tauri::command]
fn host_environment_status(host: State<'_, HostRuntime>) -> HostEnvironmentStatus {
    host.environment_status()
}

#[tauri::command]
fn connect_codex(app: AppHandle, state: State<'_, RouterState>) -> Result<BackendStatus, String> {
    host_application::connect_codex_service(state.inner(), Arc::new(TauriEventSink(app)))
}

#[tauri::command]
fn create_thread(state: State<'_, RouterState>) -> Result<ThreadSummary, String> {
    host_application::service_create_thread(state.inner())
}

/// Starts one explicit no-project Codex conversation. Its directory is a
/// Router-owned scratch directory unless the user supplies an existing path.
/// This calls only `thread/start`: it sends no model input, creates no Codex
/// Project, and does not bind the new thread to a Router Workstream. A
/// non-ephemeral start response is not a fresh-server reopen proof.
#[tauri::command]
fn start_unprojected_codex_thread(
    directory: Option<String>,
    state: State<'_, RouterState>,
) -> Result<UnprojectedThreadStart, String> {
    host_application::service_start_unprojected_codex_thread(directory, state.inner())
}

/// Lists the official app-server catalog without deriving identity from cwd,
/// title, recency, or sidebar state. A cap is fail-closed: an incomplete
/// catalog is not presented as a complete binding selection.
#[tauri::command]
fn list_existing_codex_threads(
    state: State<'_, RouterState>,
) -> Result<ExistingCodexThreadCatalog, String> {
    host_application::service_list_existing_codex_threads(state.inner())
}

/// Fresh exact metadata verification for a selected existing thread. It does
/// not resume, start a turn, read history, mutate a Goal, or claim writer state.
#[tauri::command]
fn verify_existing_codex_thread(
    thread_id: String,
    state: State<'_, RouterState>,
) -> Result<ExistingCodexThreadCandidate, String> {
    host_application::service_verify_existing_codex_thread(thread_id, state.inner())
}

#[tauri::command]
fn resume_thread(thread_id: String, state: State<'_, RouterState>) -> Result<ResumeResult, String> {
    host_application::service_resume_thread(thread_id, state.inner())
}

/// Opens persisted Codex history by exact stable identity only. Navigation
/// must remain observational: it does not resume a thread, create a run, or
/// acquire write ownership.
#[tauri::command]
async fn read_thread_history(
    thread_id: String,
    state: State<'_, RouterState>,
) -> Result<ReadHistoryResult, String> {
    // thread/read is an external app-server request. It must not occupy the
    // native invoke/UI thread while a large or unavailable thread is read.
    let session = Arc::clone(&state.session);
    tauri::async_runtime::spawn_blocking(move || read_thread_history_blocking(thread_id, session))
        .await
        .map_err(|error| format!("Codex history worker ended unexpectedly: {error}"))?
}

#[tauri::command]
fn send_turn(
    thread_id: String,
    text: String,
    state: State<'_, RouterState>,
) -> Result<TurnStartResult, String> {
    host_application::service_send_turn(thread_id, text, state.inner())
}

/// D23 sends a user-authored correction only to the exact Codex endpoint that
/// was current when the user opened the feedback surface. It deliberately
/// rejects a rollover rather than delivering a stale draft to historical work.
#[tauri::command]
fn send_workstream_codex_feedback(
    workstream_id: String,
    expected_endpoint_id: String,
    result_run_id: String,
    text: String,
    state: State<'_, RouterState>,
) -> Result<TurnStartResult, String> {
    host_application::service_send_workstream_codex_feedback(
        workstream_id,
        expected_endpoint_id,
        result_run_id,
        text,
        state.inner(),
    )
}

#[tauri::command]
async fn read_codex_goal(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<Option<MobileCodexGoal>, String> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.mobile_codex_goal(&workstream_id))
        .await
        .map_err(|error| format!("Codex Goal read worker ended unexpectedly: {error}"))?
}

#[tauri::command]
async fn pause_codex_goal(
    workstream_id: String,
    confirmed: bool,
    state: State<'_, RouterState>,
) -> Result<MobileCodexGoal, String> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.pause_mobile_codex_goal(&workstream_id, MobileCodexGoalControlInput { confirmed })
    })
    .await
    .map_err(|error| format!("Codex Goal pause worker ended unexpectedly: {error}"))?
}

#[tauri::command]
async fn resume_codex_goal(
    workstream_id: String,
    confirmed: bool,
    state: State<'_, RouterState>,
) -> Result<MobileCodexGoal, String> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.resume_mobile_codex_goal(&workstream_id, MobileCodexGoalControlInput { confirmed })
    })
    .await
    .map_err(|error| format!("Codex Goal resume worker ended unexpectedly: {error}"))?
}

#[tauri::command]
async fn clear_codex_goal(
    workstream_id: String,
    confirmed: bool,
    state: State<'_, RouterState>,
) -> Result<(), String> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.clear_mobile_codex_goal(&workstream_id, MobileCodexGoalControlInput { confirmed })
    })
    .await
    .map_err(|error| format!("Codex Goal clear worker ended unexpectedly: {error}"))?
}

#[tauri::command]
async fn interrupt_codex_turn(
    workstream_id: String,
    turn_id: String,
    confirmed: bool,
    state: State<'_, RouterState>,
) -> Result<MobileCodexTurnInterruptResult, String> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.interrupt_mobile_codex_turn(
            &workstream_id,
            &turn_id,
            MobileCodexTurnInterruptInput { confirmed },
        )
    })
    .await
    .map_err(|error| format!("Codex turn interrupt worker ended unexpectedly: {error}"))?
}

/// Desktop and mobile deliberately share this exact active-Workstream Core
/// projection. The opaque action ID never becomes a UI routing identity.
#[tauri::command]
async fn codex_requests(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<Vec<MobileCodexRequest>, String> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.mobile_codex_requests(&workstream_id))
        .await
        .map_err(|error| format!("Codex request read worker ended unexpectedly: {error}"))?
}

/// One response for one live official server request. Core validates both the
/// opaque action and the optimistic revision before it speaks to the adapter.
#[tauri::command]
async fn respond_codex_request(
    workstream_id: String,
    request_id: String,
    input: MobileCodexResponseInput,
    state: State<'_, RouterState>,
) -> Result<(), String> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.respond_mobile_codex_request(&workstream_id, &request_id, input)
    })
    .await
    .map_err(|error| format!("Codex request response worker ended unexpectedly: {error}"))?
}

#[tauri::command]
fn review_workstream_results(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<Vec<MobileReviewResult>, String> {
    state.mobile_review_results(&workstream_id)
}

/// Desktop and mobile share the same exact-ID status projection. This never
/// reads a provider page or manufactures a substitute "latest" result.
#[tauri::command]
fn provider_run_status(
    workstream_id: String,
    run_id: String,
    state: State<'_, RouterState>,
) -> Result<MobileProviderRunStatus, String> {
    state.mobile_provider_run_status(&workstream_id, &run_id)
}

/// Desktop receives both provider lanes with their exact endpoint IDs; it
/// remains a bounded observation projection, not a transcript or ProviderRun.
#[tauri::command]
fn reply_observations(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<Vec<MobileReplyObservation>, String> {
    state.desktop_reply_observations(&workstream_id)
}

#[tauri::command]
fn mark_reply_observation_read(
    workstream_id: String,
    observation_id: String,
    state: State<'_, RouterState>,
) -> Result<(), String> {
    state.acknowledge_mobile_reply_observation(&workstream_id, &observation_id, false)
}

#[tauri::command]
fn mark_reply_observation_handled(
    workstream_id: String,
    observation_id: String,
    state: State<'_, RouterState>,
) -> Result<(), String> {
    state.acknowledge_mobile_reply_observation(&workstream_id, &observation_id, true)
}








#[tauri::command]
fn detect_attachments(source_message_id: String, text: String) -> Vec<AttachmentCandidate> {
    detect(&source_message_id, &text)
}



/// One explicit, read-only check against the selected Workstream's exact
/// active Codex endpoint. It does not reconnect, resume, or create a run.
#[tauri::command]
fn check_new_codex_replies(
    workstream_id: String,
    state: State<'_, RouterState>,
) -> Result<CodexManualRefreshResult, String> {
    check_new_codex_replies_with(
        &state.store,
        &state.session,
        &workstream_id,
        &mut |payload| crate::push::send_payload(payload),
    )
}








fn show_dashboard<R: tauri::Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn quit_host<R: tauri::Runtime>(app: &AppHandle<R>) {
    let core = app.state::<RouterCore>();
    let host = app.state::<HostRuntime>();
    host.shutdown(&core);
    app.exit(0);
}

fn on_host_window_event<R: tauri::Runtime>(window: &tauri::Window<R>, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    #[cfg(windows)]
    if let WindowEvent::ScaleFactorChanged { scale_factor, .. } = event {
        app_icon::apply(window, *scale_factor);
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        #[cfg(not(debug_assertions))]
        {
            let _ = window.hide();
        }
        #[cfg(debug_assertions)]
        {
            let host = window.state::<HostRuntime>();
            let hide = window.hide();
            let visible = window.is_visible();
            host.record_close(window.label().to_string(), hide, visible);
            let handle = window.app_handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(125));
                let visible = handle
                    .get_webview_window("main")
                    .ok_or_else(|| tauri::Error::AssetNotFound("main".into()))
                    .and_then(|main| main.is_visible());
                handle
                    .state::<HostRuntime>()
                    .record_delayed_visibility(visible);
            });
        }
    }
}

#[cfg(debug_assertions)]
fn schedule_host_acceptance(app: &tauri::App) {
    let handle = app.handle().clone();
    if host_lifecycle_acceptance_requested() {
        tauri::async_runtime::spawn(async move {
            std::thread::sleep(Duration::from_millis(750));
            let host = handle.state::<HostRuntime>();
            host.reset_lifecycle();
            let close = handle
                .get_webview_window("main")
                .ok_or_else(|| tauri::Error::AssetNotFound("main".into()))
                .and_then(|window| window.close());
            host.record_direct_close_request(close);
            std::thread::sleep(Duration::from_millis(350));
            println!(
                "HOST_LIFECYCLE_ACCEPTANCE={}",
                serde_json::to_string(&host.lifecycle_observation())
                    .unwrap_or_else(|_| "{}".into())
            );
            println!("HOST_TRAY_QUIT_MENU={:?}", host.tray_quit_enabled());
        });
    } else if host_quit_acceptance_requested() {
        tauri::async_runtime::spawn(async move {
            std::thread::sleep(Duration::from_millis(750));
            println!("HOST_QUIT_ACCEPTANCE=DISPATCHED");
            let quit_handle = handle.clone();
            let _ = handle.run_on_main_thread(move || quit_host(&quit_handle));
        });
    } else if host_autostart_acceptance_requested() {
        #[cfg(windows)]
        tauri::async_runtime::spawn(async move {
            use tauri_plugin_autostart::ManagerExt;
            let autostart = handle.autolaunch();
            let original = autostart.is_enabled();
            let enabled = if original.is_ok() {
                autostart.enable()
            } else {
                Ok(())
            };
            let after_enable = autostart.is_enabled();
            println!(
                "HOST_AUTOSTART_ACCEPTANCE_READY=original={:?};enable={:?};afterEnable={:?}",
                original, enabled, after_enable
            );
            std::thread::sleep(Duration::from_secs(12));
            let restore = match original {
                Ok(true) => autostart.enable(),
                Ok(false) => autostart.disable(),
                Err(_) => Ok(()),
            };
            let after_restore = autostart.is_enabled();
            println!(
                "HOST_AUTOSTART_ACCEPTANCE_RESTORED=restore={:?};afterRestore={:?}",
                restore, after_restore
            );
            let quit_handle = handle.clone();
            let _ = handle.run_on_main_thread(move || quit_host(&quit_handle));
        });
    }
}

fn configure_host(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let core = app.state::<RouterCore>().inner().clone();
    // Notification registration affects this application's own Windows identity only.
    let _ = watch_notifications::register_windows();
    #[cfg(target_os="macos")]
    platform::macos_notifications::init(app.handle());
    #[cfg(windows)]
    let _ = notification_activation::register(app.handle());
    #[cfg(windows)]
    let _ = watch_notifications::repair_legacy_toasts(&core.store);
    watch_notifications::start(core.clone());
    watch_chat::start_queue(core.clone());
    app.state::<HostRuntime>().start_patrol(core.clone());
    watch_notifications::navigate(app.handle(),std::env::args());
    let host = app.state::<HostRuntime>();
    let development_dist = || {
        let cwd = std::env::current_dir().unwrap_or_default();
        if cwd.file_name().is_some_and(|name| name == "src-tauri") {
            cwd.parent().unwrap_or(&cwd).join("dist")
        } else {
            cwd.join("dist")
        }
    };
    let packaged_dist = app.path().resource_dir().ok().map(|path| path.join("dist"));
    let static_dir = packaged_dist
        .filter(|path| path.join("index.html").is_file())
        .unwrap_or_else(development_dist);
    let node=std::env::current_exe()?.parent().ok_or("Host directory unavailable")?.join(platform::node_filename());
    #[cfg(debug_assertions)]let node=if node.is_file(){node}else{std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("binaries").join(platform::development_node_filename())};
    let hosted_resources=app.path().resource_dir()?.join("hosted-relay");
    #[cfg(debug_assertions)]let hosted_resources=if hosted_resources.join("connector.mjs").is_file(){hosted_resources}else{std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/hosted-relay")};
    crate::hosted_relay::configure_assets(hosted_resources,node.clone());
    connect_codex_for_resident_host(Arc::new(TauriEventSink(app.handle().clone())), &core);
    host.start_shared_reconnection(core.clone(),Arc::new(TauriEventSink(app.handle().clone())));
    crate::claude_watch::start(core.clone());
    local_control::start(app.handle().clone(),core.clone(),host.inner().clone());
    host.start_mobile(core, static_dir, controlled_host_acceptance_requested());
    desktop_update::start(app.handle().clone());

    let handle = app.handle();
    let mobile_status = host.mobile_status();
    let quit = MenuItem::with_id(app, "quit-router", "Quit", true, None::<&str>)?;
    let menu = MenuBuilder::new(app)
        .text("router-host", "Router: ONLINE")
        .text("mobile-host", format!("Mobile: {mobile_status}"))
        .separator()
        .text("open-dashboard", "Open Dashboard")
        .item(&quit)
        .build()?;
    #[cfg(debug_assertions)]
    host.record_tray_quit_enabled(quit.is_enabled());
    let mut scale = 1.0;
    if let Some(window) = app.get_webview_window("main") {
        scale = window.scale_factor()?;
        #[cfg(windows)]
        app_icon::apply(&window.as_ref().window_ref(), scale);
        #[cfg(not(windows))]
        window.set_icon(app_icon::tray(16.0)?)?;
        #[cfg(windows)]
        notification_activation::install_window_identity(&window)?;
        #[cfg(windows)]
        app_icon::settle_taskbar(window.clone());
    }
    TrayIconBuilder::with_id("ai-work-router-host")
        .icon(app_icon::tray(scale)?)
        .tooltip("Starling · Agent Bridge")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open-dashboard" => show_dashboard(app),
            "quit-router" => quit_host(app),
            _ => {}
        })
        .build(handle)?;
    Ok(())
}

#[cfg(not(any(windows,target_os="macos")))]
#[tauri::command]
fn autostart_enabled(app: AppHandle) -> Result<bool, String> {
    let _ = app;
    Err(platform::UNSUPPORTED.into())
}
#[cfg(not(any(windows,target_os="macos")))]
#[tauri::command]
fn set_autostart_enabled(enabled: bool, app: AppHandle) -> Result<(), String> {
    let _ = (enabled, app);
    Err(platform::UNSUPPORTED.into())
}

#[cfg(windows)]
#[tauri::command]
fn autostart_enabled(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch()
        .is_enabled()
        .map_err(|error| format!("Could not read Windows sign-in startup state: {error}"))
}

#[cfg(target_os="macos")]
#[tauri::command]
fn autostart_enabled()->Result<bool,String>{platform::macos_startup::enabled()}
#[cfg(target_os="macos")]
#[tauri::command]
fn set_autostart_enabled(enabled:bool)->Result<(),String>{platform::macos_startup::set(enabled)}

#[cfg(windows)]
#[tauri::command]
fn set_autostart_enabled(enabled: bool, app: AppHandle) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let autostart = app.autolaunch();
    if enabled {
        autostart.enable()
    } else {
        autostart.disable()
    }
    .map_err(|error| format!("Could not update Windows sign-in startup state: {error}"))
}

pub fn run() {
    #[cfg(debug_assertions)]
    let probe_mode = false;
    #[cfg(not(debug_assertions))]
    let probe_mode = false;
    added_agents::load();
    let store = Arc::new(
        if probe_mode {
            RouterStore::open_at(
                std::env::temp_dir()
                    .join(format!("aiwr-provider-probe-{}", std::process::id()))
                    .join("fixture.db"),
            )
        } else {
            RouterStore::open_default()
        }
        .expect("Could not open Router persistence database"),
    );
    let core = RouterCore {
        
        session: Arc::new(Mutex::new(Session::default())),
        store,
    };
    let builder = tauri::Builder::default()
        .register_uri_scheme_protocol("published-board", |_ctx, _request| {
            let html=published_boards::FRAME_LOADER;
            tauri::http::Response::builder().header("Content-Type","text/html; charset=utf-8").header("Cache-Control","no-store").header("Content-Security-Policy",published_boards::HOST_CSP).body(html.as_bytes().to_vec()).unwrap()
        })
        .register_uri_scheme_protocol("character-board", |_ctx, request| {
            let parsed=url::Url::parse(&request.uri().to_string());
            let result=parsed.ok().filter(|u|u.path()=="/view").and_then(|u|{
                let pairs=u.query_pairs().collect::<std::collections::HashMap<_,_>>();
                Some(character_board::frame(pairs.get("revision")?,pairs.get("channel")?))
            }).unwrap_or_else(||Err("BOARD_UNAVAILABLE".into()));
            let (status,body)=match result {Ok(html)=>(200,html),Err(_)=>(404,"Board unavailable".into())};
            tauri::http::Response::builder().status(status)
                .header("Content-Type","text/html; charset=utf-8").header("Cache-Control","no-store")
                .header("Content-Security-Policy",character_board::FRAME_CSP)
                .body(body.into_bytes()).unwrap()
        })
        .manage(core)
        .manage(desktop_update::UpdateState::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(HostRuntime::default())
        .manage(watch_notifications::NotificationNavigation::default())
        .on_window_event(on_host_window_event);
    #[cfg(any(windows, target_os = "macos"))]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            watch_notifications::navigate(app,args);
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || show_dashboard(&handle));
        }));
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_autostart::init(Default::default(), None));
    #[cfg(debug_assertions)]
    let builder = builder.setup(|app| {
        configure_host(app)?;
        schedule_host_acceptance(app);
        Ok(())
    });
    #[cfg(not(debug_assertions))]
    let builder = builder.setup(|app| configure_host(app));
    #[cfg(debug_assertions)]
    let builder = builder.invoke_handler(tauri::generate_handler![
        pi_settings,pi_prepare_administrator,pi_authorize_directory,pi_authorize_workspace,pi_revoke_directory,resource_monitor_read,resource_monitor_apply,local_safety_status,local_safety_save,app_cache_status,app_cache_cleanup,management_zones_read,management_zones_change,patrol_status,patrol_change,review_board_publish,review_board_desktop_url,published_board_remove,published_boards_list,published_board_publish,published_board_snapshot,published_board_asset,app_capabilities,app_diagnostics,character_board_snapshot,character_board_asset,character_board_review,board_source_read,board_source_write,
        claude_code_sessions,claude_code_connections,claude_code_set_connection_days,claude_code_setup,claude_code_connect,agent_setup_scan,agent_setup_install,agent_setup_open,added_agent_save,added_agent_remove,agent_rules_status,agent_rules_apply,agent_rules_remove,claude_code_setup_mcp,claude_code_configure_mcp,claude_code_mcp_status,claude_code_authorizations,claude_code_open_authorization,claude_code_revoke,
        codex_retire_shared,platform::open_web_link,desktop_update_status,desktop_update_check,desktop_update_download,desktop_update_install,desktop_update_open_release,desktop_update::desktop_update_set_auto_install,hosted_connection_status,hosted_connection_connect,hosted_connection_redeem,hosted_connection_trial,event_keychain::assistant_event_keychain_authorize,event_keychain::assistant_event_keychain_status,assistant_help::assistant_open_help,assistant_settings,assistant_create_grant,assistant_create_instance_grant,assistant_connect_instance,assistant_revoke_grant,assistant_renew_grant,mobile_connection_view,mobile_connection_configure,web_pairing_code, web_paired_devices, web_revoke_device, web_availability_status, web_availability_retry, web_availability_setup, codex_connection_status, read_message_media, inspect_message_file, open_message_directory, reveal_message_path, bridge_directory_activity,role_bridge_state, create_bridge_workstream, rename_bridge_workstream, sync_role_bridge, role_bridge_threads, role_bridge_attachments, role_bridge_blocks, edit_role_handoff, bind_role_bridge, read_role_bridge, prepare_role_handoff, approve_role_handoff, send_role_handoff,
        claude_watch_chat,claude_watch_chat_command,codex_watch_candidates,codex_watch_list, codex_watch_enable, codex_watch_show, codex_watch_pause, codex_watch_remove, codex_watch_archived, antigravity_unload_idle, computer_identity, codex_watch_mark_thread_read, codex_watch_mark_read, codex_watch_mark_seen, codex_watch_feed, codex_watch_event, codex_notifications_web_url,
        codex_delivery_settings, codex_request_desktop_notifications, codex_delivery_command, codex_notification_navigation, codex_watch_chat, codex_watch_chat_command,
        workspace_snapshot,
        workstream_snapshot,
        native_window_monitor_evidence,
        dashboard_projection,
        v0_006_smoke_observation,
        v0_008_smoke_observation,
        mark_provider_run_reviewed,
        acknowledge_handoff_attention,
        create_project,
        update_project,
        create_workstream,
        upsert_external_project_link,
        list_external_project_links,
        pair_workstream_endpoints,
        archive_workstream,
        set_workstream_pinned,
        trash_workstream,
        restore_workstream,
        purge_trashed_workstream,
        create_verified_local_backup,
        read_workstream_draft,
        save_workstream_draft,
        read_codex_feedback_draft,
        save_codex_feedback_draft,
        select_workspace,
        bind_workspace_endpoint,
        begin_codex_rollover,
        initialize_codex_rollover,
        verify_codex_rollover,
        confirm_rollover,
        cancel_rollover,
        codex_status,codex_quota_read,claude_quota_read,antigravity_quota_read,antigravity_quota_refresh,
        host_environment_status,
        connect_codex,
        list_existing_codex_threads,
        verify_existing_codex_thread,
        create_thread,
        owner_conversation_creation,antigravity_permissions,antigravity_permissions_save,antigravity_queued_messages_save,claude_manager_wake_settings,claude_manager_wake_save,
        start_unprojected_codex_thread,
        read_thread_history,
        resume_thread,
        send_turn,
        send_workstream_codex_feedback,
        read_codex_goal,
        pause_codex_goal,
        resume_codex_goal,
        clear_codex_goal,
        interrupt_codex_turn,
        codex_requests,
        respond_codex_request,
        review_workstream_results,
        provider_run_status,
        reply_observations,
        mark_reply_observation_read,
        mark_reply_observation_handled,
        detect_attachments,
        check_new_codex_replies,
        autostart_enabled,
        set_autostart_enabled,
    ]);
    #[cfg(not(debug_assertions))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        pi_settings,pi_prepare_administrator,pi_authorize_directory,pi_authorize_workspace,pi_revoke_directory,resource_monitor_read,resource_monitor_apply,local_safety_status,local_safety_save,app_cache_status,app_cache_cleanup,management_zones_read,management_zones_change,patrol_status,patrol_change,review_board_publish,review_board_desktop_url,published_board_remove,published_boards_list,published_board_publish,published_board_snapshot,published_board_asset,app_capabilities,app_diagnostics,character_board_snapshot,character_board_asset,character_board_review,board_source_read,board_source_write,
        claude_code_sessions,claude_code_connections,claude_code_set_connection_days,claude_code_setup,claude_code_connect,agent_setup_scan,agent_setup_install,agent_setup_open,added_agent_save,added_agent_remove,agent_rules_status,agent_rules_apply,agent_rules_remove,claude_code_setup_mcp,claude_code_configure_mcp,claude_code_mcp_status,claude_code_authorizations,claude_code_open_authorization,claude_code_revoke,
        codex_retire_shared,platform::open_web_link,desktop_update_status,desktop_update_check,desktop_update_download,desktop_update_install,desktop_update_open_release,desktop_update::desktop_update_set_auto_install,hosted_connection_status,hosted_connection_connect,hosted_connection_redeem,hosted_connection_trial,event_keychain::assistant_event_keychain_authorize,event_keychain::assistant_event_keychain_status,assistant_help::assistant_open_help,assistant_settings,assistant_create_grant,assistant_create_instance_grant,assistant_connect_instance,assistant_revoke_grant,assistant_renew_grant,mobile_connection_view,mobile_connection_configure,web_pairing_code, web_paired_devices, web_revoke_device, web_availability_status, web_availability_retry, web_availability_setup, codex_connection_status, codex_delivery_settings, codex_delivery_command, codex_notification_navigation, codex_watch_chat, codex_watch_chat_command,
        read_message_media, inspect_message_file, open_message_directory, reveal_message_path, bridge_directory_activity,role_bridge_state, create_bridge_workstream, rename_bridge_workstream, sync_role_bridge, role_bridge_threads, role_bridge_attachments, role_bridge_blocks, edit_role_handoff, bind_role_bridge, read_role_bridge, prepare_role_handoff, approve_role_handoff, send_role_handoff,
        claude_watch_chat,claude_watch_chat_command,codex_watch_candidates,codex_watch_list, codex_watch_enable, codex_watch_show, codex_watch_pause, codex_watch_remove, codex_watch_archived, antigravity_unload_idle, computer_identity, codex_watch_mark_thread_read, codex_watch_mark_read, codex_watch_mark_seen, codex_watch_feed, codex_watch_event, codex_notifications_web_url,
        workspace_snapshot,
        workstream_snapshot,
        native_window_monitor_evidence,
        dashboard_projection,
        mark_provider_run_reviewed,
        acknowledge_handoff_attention,
        create_project,
        update_project,
        create_workstream,
        upsert_external_project_link,
        list_external_project_links,
        pair_workstream_endpoints,
        archive_workstream,
        set_workstream_pinned,
        trash_workstream,
        restore_workstream,
        purge_trashed_workstream,
        create_verified_local_backup,
        read_workstream_draft,
        save_workstream_draft,
        read_codex_feedback_draft,
        save_codex_feedback_draft,
        select_workspace,
        bind_workspace_endpoint,
        begin_codex_rollover,
        initialize_codex_rollover,
        verify_codex_rollover,
        confirm_rollover,
        cancel_rollover,
        codex_status,codex_quota_read,claude_quota_read,antigravity_quota_read,antigravity_quota_refresh,
        host_environment_status,
        connect_codex,
        list_existing_codex_threads,
        verify_existing_codex_thread,
        create_thread,
        owner_conversation_creation,antigravity_permissions,antigravity_permissions_save,antigravity_queued_messages_save,claude_manager_wake_settings,claude_manager_wake_save,
        start_unprojected_codex_thread,
        read_thread_history,
        resume_thread,
        send_turn,
        send_workstream_codex_feedback,
        read_codex_goal,
        pause_codex_goal,
        resume_codex_goal,
        clear_codex_goal,
        interrupt_codex_turn,
        codex_requests,
        respond_codex_request,
        review_workstream_results,
        provider_run_status,
        reply_observations,
        mark_reply_observation_read,
        mark_reply_observation_handled,
        detect_attachments,
        check_new_codex_replies,
        autostart_enabled,
        set_autostart_enabled
    ]);
    builder
        .build(tauri::generate_context!())
        .expect("error while building AI Work Router")
        .run(|app,event|{
            #[cfg(target_os="macos")]
            match event{
                tauri::RunEvent::Reopen{..}=>show_dashboard(app),
                tauri::RunEvent::ExitRequested{code:None,api,..}=>{api.prevent_exit();quit_host(app);},
                _=>{}
            }
            #[cfg(not(target_os="macos"))]let _=(app,event);
        });
}

#[cfg(test)]
#[path = "host_application_tests.rs"]
mod tests;


mod native_runtime;
