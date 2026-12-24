//! Owner native CLI default, used only for new conversations without an explicit model.
use std::{io::Read,path::PathBuf};
const LIMIT:u64=65536;
fn parse(bytes:&[u8])->Result<Option<String>,String>{
 let v:serde_json::Value=serde_json::from_slice(bytes).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_INVALID")?;
 match v.get("model") {
  None|Some(serde_json::Value::Null)=>Ok(None),
  Some(serde_json::Value::String(s)) if !s.is_empty()&&s.len()<=128&&!s.chars().any(char::is_control)=>Ok(Some(s.clone())),
  _=>Err("ANTIGRAVITY_DEFAULT_SETTINGS_INVALID".into())
 }
}
fn settings_path() -> Option<PathBuf> {
 std::env::var_os("USERPROFILE").or_else(||std::env::var_os("HOME")).map(|h|PathBuf::from(h).join(".gemini/antigravity-cli/settings.json"))
}
fn parse_queued_messages(bytes:&[u8])->Result<String,String>{
 let v:serde_json::Value=serde_json::from_slice(bytes).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_INVALID")?;
 match v.get("queuedMessages") {
  None|Some(serde_json::Value::Null)=>Ok("queue".into()),
  Some(serde_json::Value::String(s)) if matches!(s.as_str(),"queue"|"send-immediately")=>Ok(s.clone()),
  _=>Err("ANTIGRAVITY_DEFAULT_SETTINGS_INVALID".into())
 }
}
fn write_queued_messages_at(path:&std::path::Path,mode:&str)->Result<String,String>{
 if !matches!(mode,"queue"|"send-immediately"){return Err("ANTIGRAVITY_QUEUED_MESSAGES_INVALID".into());}
 let mut obj=match std::fs::File::open(path){
  Ok(file)=>{
   let mut bytes=Vec::new();
   file.take(LIMIT+1).read_to_end(&mut bytes).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE")?;
   if bytes.len()as u64>LIMIT{return Err("ANTIGRAVITY_DEFAULT_SETTINGS_INVALID".into())}
   serde_json::from_slice::<serde_json::Value>(&bytes).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_INVALID")?
  }
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>serde_json::json!({}),
  Err(_)=>return Err("ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE".into())
 };
 let Some(map)=obj.as_object_mut()else{return Err("ANTIGRAVITY_DEFAULT_SETTINGS_INVALID".into())};
 map.insert("queuedMessages".into(),serde_json::Value::String(mode.into()));
 let out=serde_json::to_vec_pretty(&obj).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE")?;
 if out.len()as u64>LIMIT{return Err("ANTIGRAVITY_DEFAULT_SETTINGS_INVALID".into())}
 if let Some(parent)=path.parent(){std::fs::create_dir_all(parent).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE")?;}
 let tmp=path.with_extension(format!("json.{}.tmp",uuid::Uuid::new_v4()));
 std::fs::write(&tmp,&out).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE")?;
 if std::fs::rename(&tmp,path).is_err(){
  let _=std::fs::remove_file(&tmp);
  std::fs::write(path,&out).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE")?;
 }
 Ok(mode.into())
}
fn settings()->Result<Vec<u8>,String>{
 let Some(path)=settings_path()else{return Ok(b"{}".to_vec())};
 let file=match std::fs::File::open(path){Ok(f)=>f,Err(e)if e.kind()==std::io::ErrorKind::NotFound=>return Ok(b"{}".to_vec()),Err(_)=>return Err("ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE".into())};
 let mut bytes=Vec::new();file.take(LIMIT+1).read_to_end(&mut bytes).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE")?;
 if bytes.len()as u64>LIMIT{return Err("ANTIGRAVITY_DEFAULT_SETTINGS_INVALID".into())}
 Ok(bytes)
}
pub(super) fn creation_model()->Result<Option<String>,String>{parse(&settings()?)}
pub(super) fn queued_messages()->Result<String,String>{parse_queued_messages(&settings()?)}
pub(super) fn set_queued_messages(mode:&str)->Result<String,String>{
 let path=settings_path().ok_or("ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE")?;
 write_queued_messages_at(&path,mode)
}
fn describe(bytes:&[u8])->Result<serde_json::Value,String>{
 let model=parse(bytes)?;
 let v:serde_json::Value=serde_json::from_slice(bytes).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_INVALID")?;
 let role=|key:&str|v.pointer(key).and_then(serde_json::Value::as_str).filter(|s|!s.is_empty()&&s.len()<=128&&!s.chars().any(char::is_control));
 let queued=parse_queued_messages(bytes).unwrap_or_else(|_|"queue".into());
 Ok(serde_json::json!({"defaultModel":model,"queuedMessages":queued,"onOmittedModel":"USE_OWNER_NATIVE_DEFAULT","canOverride":true,"scope":"NEW_CONVERSATIONS_ONLY","orchestrator":{"plannerModel":role("/orchestrator/planner"),"executorModel":role("/orchestrator/executor"),"enabledByModelSelection":true},"selectionGuidance":{"orchestrator":"Use for multi-stage planning and execution when appropriate; it is optional, not mandatory.","directModel":"For judgment-only tasks choose a regular model explicitly, e.g. gemini-4-neon-high; this does not use orchestrator."},"directExample":{"provider":"ANTIGRAVITY","model":"gemini-4-neon-high"},"existingConversationPolicy":"KEEP_ORIGINAL_MODEL_UNLESS_OWNER_REQUESTS_CHANGE"}))
}
pub(super) fn discovery()->Result<serde_json::Value,String>{describe(&settings()?)}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn discovery_teaches_override_without_exposing_other_native_settings(){
  let v=describe(br#"{"model":"gemini-pro-orchestrator-neon","orchestrator":{"planner":"gemini-4-neon-high","executor":"gemini-4-hydrogen-high"},"private":"SECRET"}"#).unwrap();
  assert_eq!(v["defaultModel"],"gemini-pro-orchestrator-neon");assert_eq!(v["directExample"]["model"],"gemini-4-neon-high");assert_eq!(v["canOverride"],true);
  assert!(!v.to_string().contains("SECRET"));
 }

 #[test]fn native_model_default_is_optional_and_does_not_consume_other_settings(){
  assert_eq!(parse(br#"{"trustedWorkspaces":[]}"#).unwrap(),None);
  assert_eq!(parse(br#"{"model":"gemini-pro-orchestrator-neon","orchestrator":{"planner":"gemini-4-neon-high","executor":"gemini-4-hydrogen-high"}}"#).unwrap().as_deref(),Some("gemini-pro-orchestrator-neon"));
 }
 #[test]fn invalid_owner_default_is_not_silently_replaced(){
  for bytes in [b"{".as_slice(),br#"{"model":12}"#,br#"{"model":""}"#]{assert!(parse(bytes).is_err());}
 }
 #[test]fn queued_messages_roundtrips_and_preserves_other_settings(){
  let dir=tempfile::tempdir().unwrap();
  let path=dir.path().join("settings.json");
  std::fs::write(&path,br#"{"model":"gemini-pro-orchestrator-neon","trustedWorkspaces":["C:\\Users\\owner"]}"#).unwrap();
  assert_eq!(parse_queued_messages(&std::fs::read(&path).unwrap()).unwrap(),"queue");
  assert_eq!(write_queued_messages_at(&path,"send-immediately").unwrap(),"send-immediately");
  let saved:serde_json::Value=serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
  assert_eq!(saved["queuedMessages"],"send-immediately");
  assert_eq!(saved["model"],"gemini-pro-orchestrator-neon");
  assert_eq!(saved["trustedWorkspaces"][0],"C:\\Users\\owner");
  assert!(write_queued_messages_at(&path,"invalid-mode").is_err());
 }
}
