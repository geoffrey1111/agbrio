//! Native IDs are exact. Writable projects must be the same existing directory.
use serde_json::Value;
pub fn same_project(a:&str,b:&str)->bool{
 let a=std::path::Path::new(a);let b=std::path::Path::new(b);
 a.is_absolute()&&b.is_absolute()&&a.is_dir()&&b.is_dir()&&a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a,b)|a==b)
}
pub fn matches_thread(thread:&Value,id:&str,cwd:&str)->bool{
 thread["id"].as_str()==Some(id)&&thread["cwd"].as_str().is_some_and(|native|same_project(native,cwd))
}
#[cfg(test)]mod tests{
 use super::*;use serde_json::json;
 #[test]fn equivalent_existing_paths_keep_exact_native_id(){
  let d=tempfile::tempdir().unwrap();let cwd=d.path().to_str().unwrap();let alias=d.path().join(".");
  assert!(matches_thread(&json!({"id":"one","cwd":alias}),"one",cwd));
  assert!(!matches_thread(&json!({"id":"other","cwd":cwd}),"one",cwd));
  let other=tempfile::tempdir().unwrap();assert!(!matches_thread(&json!({"id":"one","cwd":other.path()}),"one",cwd));
  assert!(!same_project("missing-directory","missing-directory"));
  assert!(!same_project(".","."));
  #[cfg(windows)]{let canonical=d.path().canonicalize().unwrap();assert!(same_project(canonical.to_str().unwrap(),cwd));}
 }
 #[test]
 #[ignore = "requires explicitly authorized self-created native test thread"]
 fn real_cold_codex_send_before_install(){
  use std::{sync::Arc,time::{Duration,Instant},process::Command};
  let engine=std::env::var("AGBRIO_RC284_CODEX_ENGINE").unwrap();
  let id=std::env::var("AGBRIO_RC284_NATIVE_THREAD").unwrap();
  let cwd=super::super::source_index::direct_cwd(&id).unwrap();
  let proof=std::path::PathBuf::from(std::env::var("AGBRIO_RC284_PROOF").unwrap());
  assert!(!proof.exists(),"Never replay a native test after an uncertain result");
  let mut command=Command::new(engine);command.current_dir(&cwd);
  let mut adapter=super::super::adapter::CodexAdapter::start(Arc::new(crate::events::NullEventSink),Arc::new(|_|{}),command).unwrap();
  adapter.initialize().unwrap();
  let before=adapter.request("thread/read",json!({"threadId":id,"includeTurns":false})).unwrap();
  assert_eq!(before.pointer("/thread/status/type").and_then(Value::as_str),Some("notLoaded"));
  assert!(matches_thread(&before["thread"],&id,&cwd));
  adapter.resume_unloaded_for_send(&id,&cwd).unwrap();
  // Durable test fence precedes the one physical turn/start. It is never reused.
  std::fs::write(&proof,json!({"threadId":id,"state":"SEND_INTENT_NO_REPLAY","cwd":cwd,"before":before}).to_string()).unwrap();
  let sent=adapter.request("turn/start",json!({"threadId":id,"input":[{"type":"text","text":"只回复 RC284_REAL_COLD_DELIVERED。不要调用工具，不读写文件，不创建Goal，不进行后续操作。"}],"approvalPolicy":"never","sandboxPolicy":{"type":"readOnly"}})).unwrap();
  let turn=sent.pointer("/turn/id").and_then(Value::as_str).unwrap().to_owned();
  let until=Instant::now()+Duration::from_secs(120);
  loop{
   let after=adapter.request("thread/read",json!({"threadId":id,"includeTurns":true})).unwrap();
   if after["thread"]["turns"].as_array().is_some_and(|turns|turns.iter().any(|t|t["id"]==turn&&t["status"]=="completed"&&t["items"].as_array().is_some_and(|items|items.iter().any(|v|v["type"]=="agentMessage"&&v["text"]=="RC284_REAL_COLD_DELIVERED")))){
    std::fs::write(&proof,json!({"threadId":id,"turnId":turn,"state":"NATIVE_COMPLETED","coldBefore":true,"cwd":cwd,"after":after,"nativeStartCount":1}).to_string()).unwrap();break
   }
   assert!(Instant::now()<until,"UNKNOWN native test; inspect original turn, never resend");std::thread::sleep(Duration::from_secs(1));
  }
 }
}
