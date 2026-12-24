//! Optional hosted entrance. Credentials never leave owner IPC/status DTOs.
use crate::{HostRuntime,RouterCore,mobile_connection::{self,ConnectionInput}};
use serde::{Deserialize,Serialize};
use std::{fs,path::PathBuf,process::{Command,Stdio},sync::{Mutex,OnceLock},time::Duration};
static ASSETS:OnceLock<(PathBuf,PathBuf)>=OnceLock::new();
static CHANGE:Mutex<()>=Mutex::new(());
#[derive(Clone,Serialize,Deserialize)]#[serde(rename_all="camelCase")]
struct Saved {device_key:String,#[serde(default)] lease:Option<Lease>,#[serde(default)] enabled:bool,#[serde(default)] prior:Option<Vec<u8>>}
#[derive(Clone,Serialize,Deserialize)]#[serde(rename_all="camelCase")]
struct Lease{tenant_id:String,origin:String,expires_at:u64,host_token:String,#[serde(default)] kind:Option<String>,#[serde(default)] server_now:Option<u64>,#[serde(default)] received_at:Option<u64>}
#[derive(Serialize)]#[serde(rename_all="camelCase")]
pub(crate) struct Status{pub available:bool,pub enabled:bool,pub state:String,pub origin:Option<String>,pub expires_at:Option<u64>,pub kind:Option<String>,pub server_now:u64,pub trial_available:bool}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]pub(crate) struct RedeemInput{pub code:String}
pub(crate) fn configure_assets(source:PathBuf,node:PathBuf){fn normal(p:PathBuf)->PathBuf{let s=p.to_string_lossy();if let Some(d)=s.strip_prefix(r"\\?\"){if d.as_bytes().get(1)==Some(&b':'){return PathBuf::from(d);}}p}let _=ASSETS.set((normal(source),normal(node)));}
fn path()->Result<PathBuf,String>{Ok(crate::mobile_http::mobile_runtime_config_path()?.with_file_name("hosted-connection.json"))}
fn read()->Result<Option<Saved>,String>{let p=path()?;if !p.exists(){return Ok(None);}serde_json::from_slice(&fs::read(p).map_err(|_|"HOSTED_STORAGE_UNAVAILABLE")?).map(Some).map_err(|_|"HOSTED_STORAGE_INVALID".into())}
fn save(s:&Saved)->Result<(),String>{let p=path()?;fs::create_dir_all(p.parent().unwrap()).map_err(|_|"HOSTED_STORAGE_UNAVAILABLE")?;let tmp=p.with_extension("pending");fs::write(&tmp,serde_json::to_vec(s).map_err(|_|"HOSTED_STORAGE_INVALID")?).map_err(|_|"HOSTED_STORAGE_UNAVAILABLE")?;fs::rename(tmp,p).map_err(|_|"HOSTED_STORAGE_UNAVAILABLE".into())}
fn control()->Result<String,String>{let v=option_env!("AGBRIO_HOSTED_CONTROL_ORIGIN").ok_or("HOSTED_SERVICE_UNCONFIGURED")?;mobile_connection::validate(&ConnectionInput{method:"CUSTOM_HTTPS".into(),origin:v.into()}).map(|v|v.0)}
fn validate_lease(l:&Lease)->Result<(),String>{let u=url::Url::parse(&l.origin).map_err(|_|"HOSTED_LEASE_INVALID")?;if u.scheme()!="https"||u.username()!=""||u.password().is_some()||u.path()!="/"||u.query().is_some()||u.fragment().is_some()||l.tenant_id.len()!=32||!l.tenant_id.bytes().all(|b|b.is_ascii_hexdigit()&& !b.is_ascii_uppercase())||!u.host_str().is_some_and(|h|h.starts_with(&format!("ag-{}.",l.tenant_id)))||l.host_token.len()!=64||!l.host_token.bytes().all(|b|b.is_ascii_hexdigit()&& !b.is_ascii_uppercase()) {return Err("HOSTED_LEASE_INVALID".into());}Ok(())}
pub(crate) fn status(host:&HostRuntime)->Status{
 let saved=read().ok().flatten();let l=saved.as_ref().and_then(|s|s.lease.as_ref());let enabled=saved.as_ref().is_some_and(|s|s.enabled)&&host.mobile_configuration().is_some_and(|c|l.is_some_and(|l|l.origin==c.allowed_origin));
 let state=if !enabled{"SELF_HOSTED"}else{
  let v=path().ok().and_then(|p|fs::read(p.with_file_name("hosted-status.json")).ok()).and_then(|b|serde_json::from_slice::<serde_json::Value>(&b).ok());
  if v.as_ref().is_some_and(|v|l.is_some_and(|l|v["tenantId"]==l.tenant_id)&&v["state"]=="REVOKED"){"REVOKED"}else if v.as_ref().is_some_and(|v|l.is_some_and(|l|v["tenantId"]==l.tenant_id)&&v["state"]=="EXPIRED"){"EXPIRED"}else if v.is_some_and(|v|v["state"]=="READY"&&l.is_some_and(|l|v["tenantId"]==l.tenant_id)&&host.hosted_child.lock().is_ok_and(|mut p|p.as_mut().is_some_and(|p|p.try_wait().is_ok_and(|v|v.is_none())))){"READY"}else{"CONNECTING"}
 };Status{available:control().is_ok(),enabled,state:state.into(),origin:l.map(|l|l.origin.clone()),expires_at:None,kind:l.map(|_|"FREE".into()),server_now:l.map_or_else(now_ms,lease_now),trial_available:cfg!(windows)&&control().is_ok()}
}
fn now_ms()->u64{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64}
fn lease_now(l:&Lease)->u64{match(l.server_now,l.received_at){(Some(server),Some(received))=>server.saturating_add(now_ms().saturating_sub(received)),_=>now_ms()}}
fn connector_binding_matches(bytes:&[u8],lease:&Lease,port:u16)->bool{
 serde_json::from_slice::<serde_json::Value>(bytes).is_ok_and(|v|
  v["port"].as_u64()==Some(port as u64)&&v["origin"]==lease.origin&&v["tenantId"]==lease.tenant_id&&v["hostToken"]==lease.host_token)
}
pub(crate) fn stop(host:&HostRuntime){if let Ok(mut p)=host.hosted_child.lock(){if let Some(mut p)=p.take(){let _=p.kill();let _=p.wait();}}}
fn spawn(host:&HostRuntime,s:&Saved)->Result<(),String>{
 let l=s.lease.as_ref().ok_or("HOSTED_LEASE_MISSING")?;validate_lease(l)?;let (source,node)=ASSETS.get().ok_or("HOSTED_RUNTIME_UNAVAILABLE")?;let address=host.mobile_address().ok_or("MOBILE_LISTENER_UNAVAILABLE")?;
 let config=path()?.with_file_name("hosted-connector.json");let status=path()?.with_file_name("hosted-status.json");
 let mut p=host.hosted_child.lock().map_err(|_|"HOSTED_BUSY")?;
 if p.as_mut().is_some_and(|p|p.try_wait().is_ok_and(|state|state.is_none())){
  if fs::read(&config).is_ok_and(|bytes|connector_binding_matches(&bytes,l,address.port())){return Ok(());}
  // A recovered listener can get another port. Rebind only our owned relay;
  // never leave a live WebSocket forwarding forever to the previous listener.
  if let Some(mut previous)=p.take(){let _=previous.kill();let _=previous.wait();}
 }
 let _=fs::remove_file(&status);
 fs::write(&config,serde_json::to_vec(&serde_json::json!({"origin":l.origin,"hostToken":l.host_token,"tenantId":l.tenant_id,"port":address.port(),"statusPath":status})).unwrap()).map_err(|_|"HOSTED_STORAGE_UNAVAILABLE")?;
 let mut command=Command::new(node);command.arg(source.join("connector.mjs")).arg(config).env("NODE_USE_SYSTEM_CA","1").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
 #[cfg(windows)]{use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
 *p=Some(command.spawn().map_err(|_|"HOSTED_RUNTIME_UNAVAILABLE")?);Ok(())
}
pub(crate) fn ensure(host:&HostRuntime){let Ok(_lock)=CHANGE.try_lock()else{return;};let Ok(Some(s))=read()else{return;};if !s.enabled||s.lease.is_none() {stop(host);return;}if host.mobile_configuration().is_some_and(|c|s.lease.as_ref().is_some_and(|l|l.origin==c.allowed_origin)){let _=spawn(host,&s);}else{stop(host);}}
fn identity()->Result<Saved,String>{let saved=read()?.unwrap_or(Saved{device_key:format!("{}{}",uuid::Uuid::new_v4().simple(),uuid::Uuid::new_v4().simple()),lease:None,enabled:false,prior:None});save(&saved)?;Ok(saved)}
fn client()->Result<reqwest::blocking::Client,String>{reqwest::blocking::Client::builder().timeout(Duration::from_secs(20)).redirect(reqwest::redirect::Policy::none()).build().map_err(|_|"HOSTED_SERVICE_UNAVAILABLE".into())}
fn request_lease(client:&reqwest::blocking::Client,control:&str,path:&str,input:serde_json::Value)->Result<Lease,String>{
 let response=client.post(format!("{control}{path}")).json(&input).send().map_err(|_|"HOSTED_CONNECTION_UNCERTAIN")?;
 if !response.status().is_success(){let status=response.status().as_u16();let body:serde_json::Value=response.json().unwrap_or_default();let code=body["error"].as_str().unwrap_or("");return Err(match code{
 "FREE_CAPACITY_REACHED"|"FREE_LIMIT_REACHED"=>"HOSTED_CAPACITY",
 "CONNECTION_REVOKED"=>"HOSTED_CONNECTION_REVOKED",
 _=>match status{503=>"HOSTED_SERVICE_NOT_READY",_=>"HOSTED_CONNECTION_FAILED"}}.into());}
 let mut lease:Lease=response.json().map_err(|_|"HOSTED_LEASE_INVALID")?;lease.received_at=Some(now_ms());validate_lease(&lease)?;
 if lease.kind.as_deref()!=Some("FREE"){return Err("HOSTED_LEASE_INVALID".into());}Ok(lease)
}
fn activate(core:&RouterCore,host:&HostRuntime,mut saved:Saved,lease:Lease)->Result<Status,String>{
 let before=saved.clone();if saved.prior.is_none(){saved.prior=fs::read(crate::mobile_http::mobile_runtime_config_path()?).ok();}
 saved.lease=Some(lease.clone());saved.enabled=true;save(&saved)?;
 if let Err(e)=spawn(host,&saved){save(&before)?;ensure_after_failure(host,&before);return Err(e);}
 let mut result=Err("HOSTED_CONNECTION_FAILED".to_string());for _ in 0..4{result=mobile_connection::configure(core,host,ConnectionInput{method:"HOSTED".into(),origin:lease.origin.clone()});if result.is_ok(){break;}std::thread::sleep(Duration::from_secs(1));}
 if let Err(error)=result{stop(host);save(&before)?;ensure_after_failure(host,&before);return Err(error);}Ok(status(host))
}
pub(crate) fn connect(core:&RouterCore,host:&HostRuntime)->Result<Status,String>{
 let _lock=CHANGE.lock().map_err(|_|"HOSTED_BUSY")?;let control=control()?;let saved=identity()?;
 let lease=request_lease(&client()?,&control,"/v1/connect",serde_json::json!({"deviceKey":saved.device_key}))?;
 if lease.kind.as_deref()!=Some("FREE"){return Err("HOSTED_LEASE_INVALID".into());}
 activate(core,host,saved,lease)
}
// Old installed frontends may still invoke these; both now mean free connection.
pub(crate) fn redeem(core:&RouterCore,host:&HostRuntime,_input:RedeemInput)->Result<Status,String>{connect(core,host)}
pub(crate) fn start_trial(core:&RouterCore,host:&HostRuntime)->Result<Status,String>{connect(core,host)}
fn ensure_after_failure(host:&HostRuntime,s:&Saved){if s.enabled{let _=spawn(host,s);}}
#[cfg(test)]mod tests{use super::*;#[test]fn listener_recovery_invalidates_only_the_changed_connector_binding(){let l=Lease{tenant_id:"a".repeat(32),origin:format!("https://ag-{}.example.invalid","a".repeat(32)),expires_at:u64::MAX,host_token:"b".repeat(64),kind:None,server_now:None,received_at:None};let bytes=serde_json::to_vec(&serde_json::json!({"port":47114,"origin":l.origin,"tenantId":l.tenant_id,"hostToken":l.host_token})).unwrap();assert!(connector_binding_matches(&bytes,&l,47114));assert!(!connector_binding_matches(&bytes,&l,47115));assert!(!connector_binding_matches(&bytes,&Lease{host_token:"c".repeat(64),..l.clone()},47114));assert!(!connector_binding_matches(b"{}",&l,47114));}#[test]fn lease_identity_never_accepts_path_credentials_or_foreign_tenant(){let l=Lease{tenant_id:"a".repeat(32),origin:format!("https://ag-{}.example.invalid","a".repeat(32)),expires_at:u64::MAX,host_token:"b".repeat(64),kind:None,server_now:None,received_at:None};assert!(validate_lease(&l).is_ok());for origin in ["https://other.example.invalid","https://user@ag-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.example.invalid","https://ag-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.example.invalid/path","http://ag-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.example.invalid"]{assert!(validate_lease(&Lease{origin:origin.into(),..l.clone()}).is_err());}}}
