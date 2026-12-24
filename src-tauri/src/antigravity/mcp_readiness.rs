//! Side-effect-free local readiness, before spawning a new native ACP engine.
//! Never reads OAuth credentials or retries tools/actions/prompts.
use serde_json::Value;
use std::time::Duration;
fn origin(server:&Value)->Result<Option<String>,String>{
 let Some(url)=server["url"].as_str()else{return Ok(None)};
 let url=url::Url::parse(url).map_err(|_|"ANTIGRAVITY_AGBRIO_MCP_ENDPOINT_INVALID")?;
 Ok((url.scheme()=="http"&&url.host_str()==Some("127.0.0.1")&&url.path()=="/mcp").then(||url.origin().ascii_serialization()))
}
fn ready(base:&str,get:&dyn Fn(&str)->Option<Value>)->bool{
 let Some(resource)=get(&format!("{base}/.well-known/oauth-protected-resource/mcp"))else{return false};
 if resource["resource"]!=format!("{base}/mcp")||resource["authorization_servers"][0]!=base{return false}
 let Some(auth)=get(&format!("{base}/.well-known/oauth-authorization-server"))else{return false};
 auth["issuer"]==base&&auth["token_endpoint"]==format!("{base}/oauth/token")
}
pub(super) fn check(servers:&Value)->Result<(),String>{
 for server in servers.as_array().into_iter().flatten(){
  let Some(base)=origin(server)?else{continue};
  let client=reqwest::blocking::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(2)).build().map_err(|_|"ANTIGRAVITY_AGBRIO_MCP_WAITING_FOR_HOST")?;
  if !ready(&base,&|url|client.get(url).send().ok()?.error_for_status().ok()?.json().ok()){
   return Err("ANTIGRAVITY_AGBRIO_MCP_WAITING_FOR_HOST".into())
  }
 }Ok(())
}
#[cfg(test)]mod tests{
 use super::*;use serde_json::json;
 #[test]fn readiness_uses_only_local_metadata_and_never_calls_tools_or_oauth(){
  let base="http://127.0.0.1:47114";let paths=std::cell::RefCell::new(Vec::new());
  assert!(ready(base,&|url|{paths.borrow_mut().push(url.to_owned());Some(if url.ends_with("/mcp"){json!({"resource":format!("{base}/mcp"),"authorization_servers":[base]})}else{json!({"issuer":base,"token_endpoint":format!("{base}/oauth/token")})})}));
  assert_eq!(paths.borrow().len(),2);assert!(paths.borrow().iter().all(|p|p.contains("/.well-known/")));
  assert!(!ready(base,&|_|None));assert!(!ready(base,&|_|Some(json!({"authorization_servers":["https://unready-public.invalid"]}))));
 }
}
