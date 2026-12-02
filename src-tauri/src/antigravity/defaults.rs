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
pub(super) fn creation_model()->Result<Option<String>,String>{
 let Some(home)=std::env::var_os("USERPROFILE").or_else(||std::env::var_os("HOME"))else{return Ok(None)};
 let path=PathBuf::from(home).join(".gemini/antigravity-cli/settings.json");
 let file=match std::fs::File::open(path){Ok(f)=>f,Err(e)if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(_)=>return Err("ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE".into())};
 let mut bytes=Vec::new();file.take(LIMIT+1).read_to_end(&mut bytes).map_err(|_|"ANTIGRAVITY_DEFAULT_SETTINGS_UNAVAILABLE")?;
 if bytes.len()as u64>LIMIT{return Err("ANTIGRAVITY_DEFAULT_SETTINGS_INVALID".into())}
 parse(&bytes)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn native_model_default_is_optional_and_does_not_consume_other_settings(){
  assert_eq!(parse(br#"{"trustedWorkspaces":[]}"#).unwrap(),None);
  assert_eq!(parse(br#"{"model":"gemini-pro-orchestrator-neon","orchestrator":{"planner":"gemini-4-neon-high","executor":"gemini-4-hydrogen-high"}}"#).unwrap().as_deref(),Some("gemini-pro-orchestrator-neon"));
 }
 #[test]fn invalid_owner_default_is_not_silently_replaced(){
  for bytes in [b"{".as_slice(),br#"{"model":12}"#,br#"{"model":""}"#]{assert!(parse(bytes).is_err());}
 }
}
