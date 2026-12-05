//! A local updater must not destroy an app-server that still owns native work.
use crate::host_application::{RouterCore,Session};
use serde_json::{json,Value};

fn blockers(core:&RouterCore,session:&Session)->Result<Vec<Value>,String>{
 let mut result=Vec::new();
 if session.update_shutdown{result.push(json!({"reason":"SHUTDOWN_ALREADY_ACCEPTED"}));}
 if session.connecting{result.push(json!({"reason":"CODEX_CONNECTING"}));}
 if session.codex_adapter_borrowed{result.push(json!({"reason":"CODEX_WRITER_BORROWED"}));}
 if let Some(adapter)=&session.adapter{
  for(thread,turn)in adapter.active_turns_for_update()?{result.push(json!({"provider":"CODEX","threadId":thread,"turnId":turn,"reason":"NATIVE_TURN_ACTIVE"}));}
 }
 for request in session.pending_codex_requests.values().filter(|r|!r.responded){result.push(json!({"provider":"CODEX","threadId":request.thread_id,"turnId":request.turn_id,"reason":"NATIVE_DECISION_PENDING"}));}
 // Other adapters' cached active states are conservative vetoes, never evidence
 // that a provider is idle. No Claude requests/inference or transcript polling.
 for w in core.store.codex_watches()?{
  if w.enabled&&matches!(w.snapshot.state.as_str(),"RUNNING"|"ACTION_REQUIRED")&&!result.iter().any(|v|v["threadId"]==w.thread_id){result.push(json!({"threadId":w.thread_id,"turnId":w.snapshot.turn_id,"reason":"WATCH_NOT_QUIESCENT"}));}
 }
 Ok(result)
}
pub(crate) fn readiness(core:&RouterCore)->Result<Value,String>{
 let session=core.session.try_lock().map_err(|_|"APP_CONTROL_UPDATE_WRITER_BUSY")?;
 let busy=blockers(core,&session)?;
 let conversations:Vec<_>=core.store.codex_watches()?.into_iter().map(|w|json!({"threadId":w.thread_id,"generation":w.generation,"turnId":w.snapshot.turn_id,"state":w.snapshot.state,"enabled":w.enabled})).collect();
 Ok(json!({"ready":busy.is_empty(),"blockers":busy,"conversations":conversations,"guardMode":"NATIVE_ATOMIC_SHUTDOWN","providerPolling":false}))
}
pub(crate) fn seal(core:&RouterCore)->Result<(),String>{
 let mut session=core.session.try_lock().map_err(|_|"APP_CONTROL_UPDATE_WRITER_BUSY")?;
 if !blockers(core,&session)?.is_empty(){return Err("APP_CONTROL_BUSY_TURNS".into())}
 if let Some(adapter)=session.adapter.as_mut(){adapter.prepare_idle_shutdown()?;}
 session.update_shutdown=true;
 Ok(())
}
pub(crate) fn unseal_after_receipt_failure(core:&RouterCore){
 if let Ok(mut session)=core.session.lock(){session.update_shutdown=false;if let Some(adapter)=session.adapter.as_mut(){adapter.cancel_idle_shutdown();}}
}

#[cfg(test)]mod tests{
 use super::*;
 use router_core::store::{RouterStore,codex_watch::WatchSnapshot};
 use std::sync::{Arc,Mutex};
 #[test]fn active_cached_watch_vetoes_shutdown_without_touching_processes(){
  let d=tempfile::tempdir().unwrap();let store=Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap());
  let snapshot=WatchSnapshot{state:"RUNNING".into(),turn_id:Some("active".into()),item_id:None,text:String::new()};
  store.enable_codex_watch("exact","fixture",&d.path().to_string_lossy(),&snapshot).unwrap();
  let core=RouterCore{store,session:Arc::new(Mutex::new(Default::default()))};
  assert_eq!(readiness(&core).unwrap()["ready"],false);assert_eq!(seal(&core).unwrap_err(),"APP_CONTROL_BUSY_TURNS");
  assert!(core.session.lock().unwrap().adapter.is_none());
 }
 #[test]fn connecting_or_locked_writer_is_not_idle(){
  let d=tempfile::tempdir().unwrap();let core=RouterCore{store:Arc::new(RouterStore::open_at(d.path().join("router.db")).unwrap()),session:Arc::new(Mutex::new(Default::default()))};
  assert_eq!(readiness(&core).unwrap()["ready"],true);
  seal(&core).unwrap();assert!(core.session.lock().unwrap().update_shutdown);unseal_after_receipt_failure(&core);assert_eq!(readiness(&core).unwrap()["ready"],true);
  core.session.lock().unwrap().connecting=true;assert_eq!(readiness(&core).unwrap()["ready"],false);
  let _held=core.session.lock().unwrap();assert_eq!(seal(&core).unwrap_err(),"APP_CONTROL_UPDATE_WRITER_BUSY");
 }
 #[test]fn native_active_veto_and_idle_seal_block_later_writes(){
  let script=r#"require('node:readline').createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id!==undefined)process.stdout.write(JSON.stringify({id:q.id,result:{}})+'\n')});"#;
  let mut command=std::process::Command::new("node");command.args(["-e",script]);#[cfg(windows)]{use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
  let mut a=crate::codex::adapter::CodexAdapter::start_shared_validation(command,Arc::new(|_|{})).unwrap();a.initialize().unwrap();
  a.mark_turn_started("unwatched-native","active");assert_eq!(a.prepare_idle_shutdown().unwrap_err(),"APP_CONTROL_BUSY_TURNS");assert!(a.request("thread/read",json!({})).is_ok(),"veto must not close the adapter");
  // A second independent idle adapter proves the accepted stop admission seal.
  let mut command=std::process::Command::new("node");command.args(["-e",script]);#[cfg(windows)]{use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
  let mut idle=crate::codex::adapter::CodexAdapter::start_shared_validation(command,Arc::new(|_|{})).unwrap();idle.initialize().unwrap();idle.prepare_idle_shutdown().unwrap();assert_eq!(idle.request("turn/start",json!({"threadId":"late"})).unwrap_err(),"CODEX_ADAPTER_CLOSING_NO_WRITE");
  idle.cancel_idle_shutdown();assert!(idle.request("thread/read",json!({})).is_ok(),"failed receipt must restore admission without restarting anything");
 }
}
