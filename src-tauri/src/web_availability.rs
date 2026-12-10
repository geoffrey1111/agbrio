//! Desktop-owned availability watchdog. Reuses one Host and the installed
//! Cloudflared service; never reads credentials or changes tunnel routes.
use serde::Serialize;
use std::io::Read;
use std::sync::{atomic::{AtomicBool,Ordering},Arc,Mutex};
use std::time::{Duration,Instant,SystemTime,UNIX_EPOCH};
static SETUP_PENDING:AtomicBool=AtomicBool::new(false);
#[derive(Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub(crate) struct Status {pub state:String,pub local_ready:bool,pub tunnel_ready:bool,pub public_ready:bool,pub recovery_allowed:bool,pub checked_at:u64,pub recovery_count:u32,pub setup_pending:bool}
impl Default for Status {fn default()->Self{Self{state:"CHECKING".into(),local_ready:false,tunnel_ready:false,public_ready:false,recovery_allowed:false,checked_at:0,recovery_count:0,setup_pending:false}}}
#[derive(Default)]
pub(crate) struct Watchdog {status:Mutex<Status>,stop:AtomicBool,wake:AtomicBool,started:AtomicBool,worker:Mutex<Option<std::thread::JoinHandle<()>>>,recovery:Mutex<std::collections::VecDeque<serde_json::Value>>}
#[derive(Default)]
struct RecoveryPolicy {failures:u32,last:Option<u64>,attempts:u32}
impl RecoveryPolicy {
 fn tick(&mut self,eligible:bool,elapsed:u64)->bool {
  if !eligible {self.failures=0;return false;}
  self.failures+=1;
  let delay=(60u64.saturating_mul(1u64<<self.attempts.min(4))).min(600);
  if self.failures<3 || self.last.is_some_and(|last|elapsed.saturating_sub(last)<delay){return false;}
  self.last=Some(elapsed);self.attempts+=1;self.failures=0;true
 }
 fn healthy(&mut self){self.failures=0;self.attempts=0;}
}
// An edge outage never authorizes stopping a running tunnel. Only start a service
// that is already stopped; failed starts use bounded short backoff, not an hour.
const TUNNEL_DOWN_SECS:u64=15;
#[derive(Default)]
struct TunnelPolicy {down_since:Option<u64>,next_attempt:u64,failures:u32}
impl TunnelPolicy {
 fn tick(&mut self,eligible:bool,elapsed:u64)->bool {
  if !eligible {self.down_since=None;return false;}
  let since=*self.down_since.get_or_insert(elapsed);
  if elapsed.saturating_sub(since)<TUNNEL_DOWN_SECS||elapsed<self.next_attempt{return false;}
  self.next_attempt=elapsed.saturating_add(15);true
 }
 fn outcome(&mut self,success:bool,elapsed:u64){
  self.failures=if success{0}else{self.failures.saturating_add(1)};
  let delay=if success{60}else{(15u64<<self.failures.saturating_sub(1).min(2)).min(60)};
  self.next_attempt=elapsed.saturating_add(delay);
 }
 fn healthy(&mut self){self.down_since=None;self.failures=0;self.next_attempt=0;}
}
#[derive(Clone,Copy,Debug,PartialEq)]
enum ServiceStep{Start,Running,Wait,Timeout}
fn service_step(state:u32,elapsed:u64)->ServiceStep{
 match state {1=>ServiceStep::Start,4=>ServiceStep::Running,2|3 if elapsed<90=>ServiceStep::Wait,_=>ServiceStep::Timeout}
}
#[derive(Default)]
struct DeadPolicy{connector:Option<String>,since:Option<u64>,last:Option<u64>,attempts:std::collections::VecDeque<u64>}
impl DeadPolicy{
 fn tick(&mut self,eligible:bool,connector:Option<&str>,now:u64)->bool{
  self.attempts.retain(|at|now.saturating_sub(*at)<3600);
  let Some(id)=connector.filter(|_|eligible)else{self.connector=None;self.since=None;return false};
  if self.connector.as_deref()!=Some(id){self.connector=Some(id.into());self.since=Some(now);return false}
  if now.saturating_sub(self.since.unwrap_or(now))<120||self.last.is_some_and(|at|now.saturating_sub(at)<600)||self.attempts.len()>=2{return false}
  self.last=Some(now);self.attempts.push_back(now);true
 }
}
#[derive(Default)]struct TunnelProbe{ready:bool,zero:bool,connector:Option<String>}
fn tunnel_probe(status:u16,body:&str)->TunnelProbe{
 let value:serde_json::Value=serde_json::from_str(body).unwrap_or_default();
 let count=value["readyConnections"].as_u64();
 let connector=value["connectorId"].as_str().filter(|s|uuid::Uuid::parse_str(s).is_ok()).map(str::to_owned);
 TunnelProbe{ready:status==200&&count.is_some_and(|n|n>0),zero:status==503&&value["status"]==503&&count==Some(0)&&connector.is_some(),connector}
}
fn inspect_tunnel(response:reqwest::blocking::Response)->TunnelProbe{
 let status=response.status().as_u16();let mut body=String::new();if response.take(4096).read_to_string(&mut body).is_err(){return TunnelProbe::default()}tunnel_probe(status,&body)
}
fn confirmed_dead(local:bool,tunnel:&TunnelProbe,public:&PublicProbe)->bool{
 // HTTP2 frame readers may remain blocked after the edge has discarded the
 // connection. /ready can still be 200; exact public Cloudflare 1033 is decisive.
 local&&(tunnel.zero||(tunnel.ready&&tunnel.connector.is_some()))&&!public.ready&&public.tunnel_missing
}
#[derive(Debug,PartialEq)]enum DeadRecovery{Started,Unchanged}
trait DeadService{fn identity(&mut self)->Result<(u32,u32),()>;fn stop(&mut self)->Result<(),()>;fn start(&mut self)->Result<(),()>;fn wait(&mut self);}
// No stop unless the exact service instance is still Running and a fresh
// exact public-1033/local-healthy/same-connector check agrees. Never kills a process.
fn restart_dead(service:&mut impl DeadService,cancel:&AtomicBool,fresh:impl FnOnce()->bool)->Result<DeadRecovery,()>{
 if cancel.load(Ordering::Acquire){return Err(())}
 let identity=service.identity()?;if identity.0!=4||identity.1==0||!fresh(){return Ok(DeadRecovery::Unchanged)}
 if cancel.load(Ordering::Acquire){return Err(())}if service.identity()?!=identity{return Ok(DeadRecovery::Unchanged)}
 service.stop()?;
 for elapsed in 0..=90{
  if cancel.load(Ordering::Acquire){return Err(())}
  let current=service.identity()?;
  if current.0==1{service.start()?;return Ok(DeadRecovery::Started)}
  if current.0==4&&current.1!=identity.1{return Ok(DeadRecovery::Unchanged)}
  if elapsed==90{return Err(())}service.wait();
 }Err(())
}
#[derive(Clone,Copy,Debug,PartialEq)]
enum ServiceRecovery{Started,Running}
#[derive(Default)]
struct PublicProbe {ready:bool,tunnel_missing:bool}
fn cloudflare_tunnel_missing(status:u16,server:Option<&str>,body:&str)->bool {
 status==530 && server.is_some_and(|s|s.eq_ignore_ascii_case("cloudflare"))
  && (body.trim().eq_ignore_ascii_case("error code: 1033") || body.contains("Error 1033"))
}
fn inspect_public(response:reqwest::blocking::Response,instance:&str)->PublicProbe {
 let ready=response.status().is_success()&&response.headers().get("x-aiwr-host-instance").and_then(|v|v.to_str().ok())==Some(instance);
 if response.status().as_u16()!=530{return PublicProbe{ready,tunnel_missing:false};}
 let server=response.headers().get("server").and_then(|v|v.to_str().ok()).map(str::to_owned);
 let mut body=String::new();let read=response.take(8192).read_to_string(&mut body).is_ok();
 PublicProbe{ready,tunnel_missing:read&&cloudflare_tunnel_missing(530,server.as_deref(),&body)}
}
fn tunnel_recovery_eligible(local:bool,tunnel:bool,public:&PublicProbe,allowed:bool)->bool {
 local&&!public.ready&&(!tunnel||public.tunnel_missing)&&allowed
}
impl Watchdog {
 pub(crate) fn status(&self)->Status {let mut status=self.status.lock().map(|s|s.clone()).unwrap_or_default();status.setup_pending=SETUP_PENDING.load(Ordering::Acquire);status}
 pub(crate) fn recovery_history(&self)->serde_json::Value{self.recovery.lock().map(|r|serde_json::json!(r.iter().cloned().collect::<Vec<_>>())).unwrap_or_default()}
 fn record_recovery(&self,outcome:&str){if let Ok(mut rows)=self.recovery.lock(){if outcome=="RUNNING_LEFT_UNCHANGED"&&rows.back().is_some_and(|r|r["outcome"]==outcome){return;}if rows.len()>=16{rows.pop_front();}rows.push_back(serde_json::json!({"at":SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),"operation":if outcome.contains("DEAD_TUNNEL")||outcome.contains("ZERO_CONNECTION")||outcome.contains("SERVICE_INSTANCE"){"RECOVER_CONFIRMED_DEAD_TUNNEL"}else{"START_STOPPED_SERVICE_ONLY"},"outcome":outcome}));}}
 pub(crate) fn retry(&self){self.wake.store(true,Ordering::Release);}
 pub(crate) fn stop(&self){self.stop.store(true,Ordering::Release);if let Ok(mut slot)=self.worker.lock(){if let Some(t)=slot.take(){let _=t.join();}}}
 pub(crate) fn start(self:&Arc<Self>,host:crate::HostRuntime,core:crate::RouterCore,config:crate::mobile_http::MobileHttpConfig){
  if self.started.swap(true,Ordering::AcqRel){return;}
  let guard=self.clone();let task=std::thread::spawn(move||{
   let client=match reqwest::blocking::Client::builder().timeout(Duration::from_secs(5)).redirect(reqwest::redirect::Policy::none()).build(){Ok(c)=>c,Err(_)=>return};
   let local_client=match reqwest::blocking::Client::builder().no_proxy().timeout(Duration::from_secs(2)).build(){Ok(c)=>c,Err(_)=>return};
   let private_client=match reqwest::blocking::Client::builder().no_proxy().timeout(Duration::from_secs(5)).redirect(reqwest::redirect::Policy::none()).build(){Ok(c)=>c,Err(_)=>return};
   let since=Instant::now();let mut dead_policy=DeadPolicy::default();let mut policy=TunnelPolicy::default();let mut local_policy=RecoveryPolicy::default();let mut count=0;
   while !guard.stop.load(Ordering::Acquire){
    let config=crate::mobile_http::managed_config(&config);
    host.ensure_mobile(core.clone(),config.clone());
    let local=local_client.get(format!("http://127.0.0.1:{}/v1/mobile/auth/session",config.port)).header("host",&config.allowed_host).send().is_ok_and(|r|r.status().is_success()&&r.headers().get("x-aiwr-host-instance").and_then(|v|v.to_str().ok())==Some(host.instance_id()));
    let legacy=crate::mobile_http::legacy_cloudflare_recovery(&config);
    let tunnel_probe=if legacy{local_client.get("http://127.0.0.1:20241/ready").send().map(inspect_tunnel).unwrap_or_default()}else{TunnelProbe::default()};let tunnel=tunnel_probe.ready;
    let allowed=legacy&&service::can_recover();
    let external_client=if crate::mobile_http::config_method(&config)=="TAILSCALE_SERVE"{&private_client}else{&client};
    let configured=config.allowed_origin.starts_with("https://");
    let public_probe=if configured {external_client.get(format!("{}/v1/mobile/auth/session",config.allowed_origin.trim_end_matches('/'))).header("cache-control","no-cache").send().map(|r|inspect_public(r,host.instance_id())).unwrap_or_default()}else{PublicProbe::default()};
    let public=public_probe.ready;
    let missing=!tunnel||public_probe.tunnel_missing;
    let mut state=if !configured{"CONFIG_REQUIRED"}else if public{"ONLINE"}else if !local{"LOCAL_RECOVERING"}else if legacy&&missing && !allowed{"ADMIN_SETUP_REQUIRED"}else if legacy&&missing{"TUNNEL_RECONNECTING"}else{"PUBLIC_UNREACHABLE"}.to_string();
    if local {local_policy.healthy();}if public{policy.healthy();}
    if local_policy.tick(!local,since.elapsed().as_secs()) && !guard.stop.load(Ordering::Acquire){host.restart_mobile_listener(core.clone(),config.clone());}
    // A positive /ready can outlive a usable edge connection. Only explicit
    // Cloudflare 1033 overrides it; Access/DNS/origin errors do not.
    let restart=dead_policy.tick(legacy&&confirmed_dead(local,&tunnel_probe,&public_probe)&&service::can_restart(),tunnel_probe.connector.as_deref(),since.elapsed().as_secs());
    if restart&&!guard.stop.load(Ordering::Acquire){
     let expected=tunnel_probe.connector.as_deref();
     let result=service::recover_dead(&guard.stop,||{
      // Public/local checks first; the final connector probe is adjacent
      // to the service PID recheck and Stop, rather than several network waits old.
      let fresh_public=external_client.get(format!("{}/v1/mobile/auth/session",config.allowed_origin.trim_end_matches('/'))).header("cache-control","no-cache").send().map(|r|inspect_public(r,host.instance_id())).unwrap_or_default();
      if fresh_public.ready||!fresh_public.tunnel_missing{return false}
      let fresh_local=local_client.get(format!("http://127.0.0.1:{}/v1/mobile/auth/session",config.port)).header("host",&config.allowed_host).send().is_ok_and(|r|r.status().is_success()&&r.headers().get("x-aiwr-host-instance").and_then(|v|v.to_str().ok())==Some(host.instance_id()));
      if !fresh_local{return false}
      let fresh_tunnel=local_client.get("http://127.0.0.1:20241/ready").send().map(inspect_tunnel).unwrap_or_default();
      fresh_tunnel.connector.as_deref()==expected&&confirmed_dead(fresh_local,&fresh_tunnel,&fresh_public)
     });
     match result{Ok(DeadRecovery::Started)=>{count+=1;state="TUNNEL_RECOVERING".into();guard.record_recovery(if tunnel_probe.zero{"CONFIRMED_ZERO_CONNECTION_RESTART_REQUESTED"}else{"CONFIRMED_DEAD_TUNNEL_FALSE_READY_RESTART_REQUESTED"});},Ok(DeadRecovery::Unchanged)=>guard.record_recovery("RECOVERED_OR_SERVICE_INSTANCE_CHANGED_NO_STOP"),Err(_)=>guard.record_recovery("DEAD_TUNNEL_RESTART_UNCONFIRMED_COOLDOWN")}
    }else if policy.tick(tunnel_recovery_eligible(local,tunnel,&public_probe,allowed),since.elapsed().as_secs()) && !guard.stop.load(Ordering::Acquire){
     let result=service::recover(&guard.stop);let elapsed=since.elapsed().as_secs();
     match result{Ok(ServiceRecovery::Started)=>{count+=1;state="TUNNEL_RECOVERING".into();guard.record_recovery("START_REQUESTED");policy.outcome(true,elapsed);},Ok(ServiceRecovery::Running)=>{guard.record_recovery("RUNNING_LEFT_UNCHANGED");policy.outcome(true,elapsed);},Err(_)=>{guard.record_recovery("START_UNCONFIRMED_OR_WAIT_TIMEOUT");policy.outcome(false,elapsed);}}
    }
    if let Ok(mut status)=guard.status.lock(){*status=Status{state,local_ready:local,tunnel_ready:tunnel,public_ready:public,recovery_allowed:allowed,checked_at:SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),recovery_count:count,setup_pending:SETUP_PENDING.load(Ordering::Acquire)};}
    for _ in 0..15 {if guard.stop.load(Ordering::Acquire)||guard.wake.swap(false,Ordering::AcqRel){break;}std::thread::sleep(Duration::from_secs(1));}
   }
  });if let Ok(mut slot)=self.worker.lock(){*slot=Some(task);}
 }
}
#[cfg(windows)]
mod service {
 use super::*;use std::ffi::c_void;
 type Handle=*mut c_void;
 #[repr(C)] #[derive(Default)] struct ServiceStatus {kind:u32,state:u32,controls:u32,exit:u32,specific_exit:u32,checkpoint:u32,hint:u32}
 #[repr(C)] #[derive(Default)] struct ProcessStatus {status:ServiceStatus,pid:u32,flags:u32}
 #[link(name="advapi32")] unsafe extern "system" {
  fn OpenSCManagerW(machine:*const u16,database:*const u16,access:u32)->Handle;
  fn OpenServiceW(manager:Handle,name:*const u16,access:u32)->Handle;
  fn CloseServiceHandle(handle:Handle)->i32;
  fn QueryServiceStatusEx(handle:Handle,level:u32,buffer:*mut u8,size:u32,needed:*mut u32)->i32;
  fn StartServiceW(handle:Handle,count:u32,args:*const *const u16)->i32;
  fn ControlService(handle:Handle,control:u32,status:*mut ServiceStatus)->i32;
 }
 struct Owned(Handle);impl Drop for Owned{fn drop(&mut self){unsafe{CloseServiceHandle(self.0);}}}
 fn open_access(access:u32)->Result<Owned,()> {unsafe{let manager=Owned(OpenSCManagerW(std::ptr::null(),std::ptr::null(),1));if manager.0.is_null(){return Err(());}let name:Vec<u16>="Cloudflared\0".encode_utf16().collect();let handle=OpenServiceW(manager.0,name.as_ptr(),access);if handle.is_null(){Err(())}else{Ok(Owned(handle))}}}
 fn open()->Result<Owned,()>{open_access(0x14)}
 fn state(handle:&Owned)->Result<u32,()> {let mut s=ProcessStatus::default();let mut needed=0;unsafe{if QueryServiceStatusEx(handle.0,0,(&mut s as *mut ProcessStatus).cast(),std::mem::size_of::<ProcessStatus>() as u32,&mut needed)==0{Err(())}else{Ok(s.status.state)}}}
 struct NativeDead(Owned);
 impl DeadService for NativeDead{
  fn identity(&mut self)->Result<(u32,u32),()>{let mut value=ProcessStatus::default();let mut needed=0;unsafe{if QueryServiceStatusEx(self.0.0,0,(&mut value as *mut ProcessStatus).cast(),std::mem::size_of::<ProcessStatus>()as u32,&mut needed)==0{Err(())}else{Ok((value.status.state,value.pid))}}}
  fn stop(&mut self)->Result<(),()>{let mut value=ServiceStatus::default();unsafe{if ControlService(self.0.0,1,&mut value)==0{Err(())}else{Ok(())}}}
  fn start(&mut self)->Result<(),()>{unsafe{if StartServiceW(self.0.0,0,std::ptr::null())==0{Err(())}else{Ok(())}}}
  fn wait(&mut self){std::thread::sleep(Duration::from_secs(1));}
 }
 pub(super) fn can_restart()->bool{open_access(0x34).is_ok()}
 pub(super) fn recover_dead(cancel:&AtomicBool,fresh:impl FnOnce()->bool)->Result<DeadRecovery,()>{restart_dead(&mut NativeDead(open_access(0x34)?),cancel,fresh)}
 pub(super) fn can_recover()->bool{open().is_ok()}
 pub(super) fn recover(stop:&AtomicBool)->Result<ServiceRecovery,()> {
  let handle=open()?;let since=Instant::now();
  loop {
   if stop.load(Ordering::Acquire){return Err(());}
   // Query even at the deadline: STOP_PENDING at 89s may be STOPPED at 90s.
   match service_step(state(&handle)?,since.elapsed().as_secs()){
    ServiceStep::Start=>return unsafe{if StartServiceW(handle.0,0,std::ptr::null())!=0{Ok(ServiceRecovery::Started)}else{if state(&handle).ok()==Some(4){Ok(ServiceRecovery::Running)}else{Err(())}}},
    ServiceStep::Running=>return Ok(ServiceRecovery::Running),
    ServiceStep::Wait=>std::thread::sleep(Duration::from_secs(1)),
    ServiceStep::Timeout=>return Err(())
   }
  }
 }
}
#[cfg(target_os="macos")]mod service{use super::*;pub(super)fn can_restart()->bool{false}pub(super)fn recover_dead(_:&AtomicBool,_:impl FnOnce()->bool)->Result<DeadRecovery,()>{Err(())}pub(super)fn can_recover()->bool{crate::platform::macos_web_recovery::can_recover()}pub(super)fn recover(stop:&AtomicBool)->Result<ServiceRecovery,()>{crate::platform::macos_web_recovery::recover(stop).map(|_|ServiceRecovery::default()).map_err(|_|())}}
#[cfg(not(any(windows,target_os="macos")))] mod service {use super::*;pub(super) fn can_restart()->bool{false}pub(super) fn recover_dead(_: &AtomicBool,_:impl FnOnce()->bool)->Result<DeadRecovery,()>{Err(())}pub(super) fn can_recover()->bool{false}pub(super) fn recover(_: &AtomicBool)->Result<ServiceRecovery,()>{Err(())}}
#[cfg(test)] mod tests {
 use super::*;
 #[test]fn rc224_restart_requires_continuous_same_connector_and_keeps_budget_after_recovery(){
  let mut p=DeadPolicy::default();assert!(!p.tick(true,Some("one"),0));assert!(!p.tick(true,Some("one"),119));assert!(p.tick(true,Some("one"),120));assert!(!p.tick(true,Some("one"),719));assert!(p.tick(true,Some("one"),720));assert!(!p.tick(true,Some("one"),1800));
  assert!(!p.tick(false,None,1900));assert!(!p.tick(true,Some("two"),2000));assert!(!p.tick(true,Some("two"),2120));assert!(p.tick(true,Some("two"),3721));
  let mut p=DeadPolicy::default();assert!(!p.tick(true,Some("old"),0));assert!(!p.tick(true,Some("new"),119));assert!(!p.tick(true,Some("new"),238));assert!(p.tick(true,Some("new"),239));assert!(!p.tick(false,None,240));assert!(!p.tick(true,Some("new"),1000));assert!(!p.tick(true,Some("new"),1119));
 }
 #[test]fn rc224_only_exact_zero_and_public_1033_with_healthy_host_can_restart(){
  let body=r#"{"status":503,"readyConnections":0,"connectorId":"00000000-0000-4000-8000-000000000001"}"#;
  let zero=tunnel_probe(503,body);assert!(zero.zero);let missing=PublicProbe{ready:false,tunnel_missing:true};assert!(confirmed_dead(true,&zero,&missing));assert!(!confirmed_dead(false,&zero,&missing));assert!(!confirmed_dead(true,&zero,&PublicProbe::default()));assert!(!confirmed_dead(true,&zero,&PublicProbe{ready:true,tunnel_missing:true}));
  for(status,body)in[(503,"{}"),(503,"not json"),(200,body),(503,r#"{"status":503,"readyConnections":0,"connectorId":"unverified"}"#),(503,r#"{"status":503,"readyConnections":1,"connectorId":"00000000-0000-4000-8000-000000000001"}"#)]{assert!(!tunnel_probe(status,body).zero);}
  assert!(tunnel_probe(200,r#"{"status":200,"readyConnections":2}"#).ready);
 }
 #[test]fn rc228_false_ready_requires_exact_connector_public_1033_and_fresh_healthy_origin(){
  let ready=tunnel_probe(200,r#"{"status":200,"readyConnections":2,"connectorId":"00000000-0000-4000-8000-000000000001"}"#);
  let missing=PublicProbe{ready:false,tunnel_missing:true};assert!(confirmed_dead(true,&ready,&missing));
  assert!(!confirmed_dead(false,&ready,&missing));assert!(!confirmed_dead(true,&ready,&PublicProbe::default()));assert!(!confirmed_dead(true,&ready,&PublicProbe{ready:true,tunnel_missing:false}));
  assert!(!confirmed_dead(true,&tunnel_probe(200,r#"{"status":200,"readyConnections":2}"#),&missing));
  let mut policy=DeadPolicy::default();let id=ready.connector.as_deref();assert!(!policy.tick(confirmed_dead(true,&ready,&missing),id,0));assert!(!policy.tick(true,id,119));assert!(policy.tick(true,id,120));assert!(!policy.tick(true,id,121));
 }
 struct FakeDead{states:std::collections::VecDeque<(u32,u32)>,stops:usize,starts:usize,waits:usize}
 impl FakeDead{fn new(states:&[(u32,u32)])->Self{Self{states:states.iter().copied().collect(),stops:0,starts:0,waits:0}}}
 impl DeadService for FakeDead{
  fn identity(&mut self)->Result<(u32,u32),()>{if self.states.len()>1{Ok(self.states.pop_front().unwrap())}else{self.states.front().copied().ok_or(())}}
  fn stop(&mut self)->Result<(),()>{self.stops+=1;Ok(())}fn start(&mut self)->Result<(),()>{self.starts+=1;Ok(())}fn wait(&mut self){self.waits+=1;}
 }
 #[test]fn rc224_recovery_rechecks_live_health_and_exact_service_before_any_stop(){
  let cancel=AtomicBool::new(false);
  let mut healthy=FakeDead::new(&[(4,42)]);assert_eq!(restart_dead(&mut healthy,&cancel,||false),Ok(DeadRecovery::Unchanged));assert_eq!((healthy.stops,healthy.starts),(0,0));
  let mut replaced=FakeDead::new(&[(4,42),(4,43)]);assert_eq!(restart_dead(&mut replaced,&cancel,||true),Ok(DeadRecovery::Unchanged));assert_eq!((replaced.stops,replaced.starts),(0,0));
  let mut pending=FakeDead::new(&[(3,42)]);assert_eq!(restart_dead(&mut pending,&cancel,||panic!("not a running instance")),Ok(DeadRecovery::Unchanged));assert_eq!((pending.stops,pending.starts),(0,0));
  let mut cancelled=FakeDead::new(&[(4,42)]);assert!(restart_dead(&mut cancelled,&AtomicBool::new(true),||true).is_err());assert_eq!((cancelled.stops,cancelled.starts),(0,0));
 }
 #[test]fn rc224_graceful_dead_restart_starts_once_only_after_stopped_and_waits_are_bounded(){
  let cancel=AtomicBool::new(false);let mut states=vec![(4,42),(4,42)];states.extend(std::iter::repeat_n((3,42),30));states.push((1,0));let mut service=FakeDead::new(&states);assert_eq!(restart_dead(&mut service,&cancel,||true),Ok(DeadRecovery::Started));assert_eq!((service.stops,service.starts,service.waits),(1,1,30));
  let mut stuck=FakeDead::new(&[(4,42)]);assert!(restart_dead(&mut stuck,&cancel,||true).is_err());assert_eq!((stuck.stops,stuck.starts,stuck.waits),(1,0,90));
  let mut externally_restarted=FakeDead::new(&[(4,42),(4,42),(4,43)]);assert_eq!(restart_dead(&mut externally_restarted,&cancel,||true),Ok(DeadRecovery::Unchanged));assert_eq!((externally_restarted.stops,externally_restarted.starts),(1,0));
 }
 #[test]fn loopback_bootstrap_is_local_ready_but_never_public_ready(){
  let d=tempfile::tempdir().unwrap();std::fs::write(d.path().join("index.html"),"fixture").unwrap();let core=crate::RouterCore{store:Arc::new(crate::RouterStore::open_at(d.path().join("db")).unwrap()),session:Arc::default(),};let host=crate::HostRuntime::default();let mut c=crate::mobile_http::MobileHttpConfig::controlled_host_acceptance(d.path().into());c.port=0;c.access_issuer.clear();c.access_audience.clear();c.access_jwks_url.clear();host.ensure_mobile(core.clone(),c.clone());c.port=host.mobile_address().unwrap().port();c.allowed_origin=format!("http://127.0.0.1:{}",c.port);c.allowed_host=format!("127.0.0.1:{}",c.port);host.ensure_mobile(core.clone(),c.clone());host.web.start(host.clone(),core.clone(),c);let until=Instant::now()+Duration::from_secs(5);while host.web.status().checked_at==0&&Instant::now()<until{std::thread::sleep(Duration::from_millis(50));}let s=host.web.status();host.shutdown(&core);assert!(s.local_ready);assert!(!s.public_ready);assert_eq!(s.state,"CONFIG_REQUIRED");
 }
 #[test]fn rc222_stopped_service_retry_is_short_and_failure_does_not_consume_hourly_cooldown(){let mut p=TunnelPolicy::default();assert!(!p.tick(true,0));assert!(p.tick(true,15));p.outcome(false,15);assert!(!p.tick(true,29));assert!(p.tick(true,30));p.outcome(false,30);assert!(!p.tick(true,59));assert!(p.tick(true,60));p.outcome(false,60);assert!(!p.tick(true,119));assert!(p.tick(true,120));p.outcome(false,120);assert!(p.tick(true,180));p.healthy();assert!(!p.tick(true,181));assert!(p.tick(true,196));}
 #[test]fn rc222_recovery_never_stops_running_and_checks_stopped_at_deadline(){assert_eq!(service_step(4,0),ServiceStep::Running);assert_eq!(service_step(4,91),ServiceStep::Running);assert_eq!(service_step(3,30),ServiceStep::Wait);assert_eq!(service_step(3,89),ServiceStep::Wait);assert_eq!(service_step(3,90),ServiceStep::Timeout);assert_eq!(service_step(1,90),ServiceStep::Start);assert_eq!(service_step(2,90),ServiceStep::Timeout);}
 #[test]fn public_1033_triggers_start_check_with_short_backoff(){
  let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();let address=listener.local_addr().unwrap();
  let server=std::thread::spawn(move||{use std::io::Write;let(mut socket,_)=listener.accept().unwrap();socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();let mut request=[0;2048];let _=socket.read(&mut request).unwrap();let body="error code: 1033";write!(socket,"HTTP/1.1 530 Unknown\r\nServer: cloudflare\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();});
  let response=reqwest::blocking::Client::builder().no_proxy().timeout(Duration::from_secs(2)).build().unwrap().get(format!("http://{address}/v1/mobile/auth/session")).send().unwrap();
  let public=inspect_public(response,"fixture");server.join().unwrap();assert!(!public.ready);assert!(public.tunnel_missing);
  assert!(!tunnel_recovery_eligible(false,true,&public,true));assert!(!tunnel_recovery_eligible(true,true,&public,false));
  let mut policy=TunnelPolicy::default();assert!(!policy.tick(tunnel_recovery_eligible(true,true,&public,true),0));assert!(policy.tick(tunnel_recovery_eligible(true,true,&public,true),15));policy.outcome(false,15);assert!(policy.tick(true,30));
 }
 #[test]fn generic_public_failures_never_override_ready_or_a_live_origin(){
  for(status,server,body)in[(403,Some("cloudflare"),"Error 1033"),(502,Some("cloudflare"),"Bad gateway"),(530,Some("cloudflare"),"error code: 1016"),(530,Some("origin"),"error code: 1033"),(530,None,"Error 1033")]{assert!(!cloudflare_tunnel_missing(status,server,body));}
  assert!(!tunnel_recovery_eligible(true,true,&PublicProbe::default(),true));assert!(!tunnel_recovery_eligible(true,false,&PublicProbe{ready:true,tunnel_missing:false},true));
  assert!(cloudflare_tunnel_missing(530,Some("Cloudflare"),"<h1>Error 1033</h1>"));
 }
 #[test]fn transient_failure_and_public_only_failure_never_restart(){let mut p=RecoveryPolicy::default();assert!(!p.tick(true,0));assert!(!p.tick(true,15));assert!(!p.tick(false,30));for n in 0..20{assert!(!p.tick(false,n*15));}}
 #[test]fn recovery_is_bounded_and_healthy_connection_resets_backoff(){let mut p=RecoveryPolicy::default();assert!(!p.tick(true,0));assert!(!p.tick(true,15));assert!(p.tick(true,30));for t in [45,60,90,120]{assert!(!p.tick(true,t));}assert!(p.tick(true,150));p.healthy();assert!(!p.tick(true,165));assert!(!p.tick(true,180));assert!(!p.tick(true,195));assert!(p.tick(true,210));}
}

/// Explicit desktop button only. Windows shows one UAC prompt; the resident
/// watchdog never elevates and receives only the existing service's query/start rights (0x14).
#[cfg(windows)]
pub(crate) fn request_setup(resource_dir:std::path::PathBuf)->Result<(),String>{
 use windows::{core::PCWSTR,Win32::{Foundation::{CloseHandle,HANDLE},UI::{Shell::{ShellExecuteExW,SHELLEXECUTEINFOW,SEE_MASK_NOCLOSEPROCESS},WindowsAndMessaging::SW_HIDE},System::{Com::{CoInitializeEx,CoUninitialize,COINIT_APARTMENTTHREADED,COINIT_DISABLE_OLE1DDE},Threading::{GetCurrentProcess,GetExitCodeProcess,WaitForSingleObject,INFINITE}}}};
 let script=resource_dir.join("web-availability/setup-service-recovery.ps1");
 verify_setup_script(&script)?;
 let evidence=crate::storage_layout::app_root()?.join("data/web-recovery");
 std::fs::create_dir_all(&evidence).map_err(|_|"WEB_RECOVERY_SETUP_UNAVAILABLE")?;
 let owner=crate::local_control::process_owner_sid(unsafe{GetCurrentProcess()})?;
 let parameters=setup_parameters(&script,&evidence,&owner);
 let executable=std::path::PathBuf::from(std::env::var_os("WINDIR").ok_or("WEB_RECOVERY_SETUP_UNAVAILABLE")?).join("System32/WindowsPowerShell/v1.0/powershell.exe");
 if SETUP_PENDING.swap(true,Ordering::AcqRel){return Err("WEB_RECOVERY_SETUP_ALREADY_PENDING".into());}
 // An explicit UI setup request uses normal Windows UAC and -File. No inline
 // command, encoded payload or execution-policy override. Never block the UI.
 std::thread::spawn(move||{
  let com=unsafe{CoInitializeEx(None,COINIT_APARTMENTTHREADED|COINIT_DISABLE_OLE1DDE)}.is_ok();
  let wide=|s:&str|s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
  let verb=wide("runas");let file=wide(&executable.to_string_lossy());let args=wide(&parameters);
  let mut launch=SHELLEXECUTEINFOW{cbSize:std::mem::size_of::<SHELLEXECUTEINFOW>()as u32,fMask:SEE_MASK_NOCLOSEPROCESS,lpVerb:PCWSTR(verb.as_ptr()),lpFile:PCWSTR(file.as_ptr()),lpParameters:PCWSTR(args.as_ptr()),nShow:SW_HIDE.0,..Default::default()};
  let success=unsafe{ShellExecuteExW(&mut launch)}.is_ok();
  if success&&!launch.hProcess.is_invalid(){let mut code=1;unsafe{WaitForSingleObject(HANDLE(launch.hProcess.0),INFINITE);let _=GetExitCodeProcess(launch.hProcess,&mut code);let _=CloseHandle(launch.hProcess);}if code!=0{let _=std::fs::write(evidence.join("setup-result.json"),br#"{"status":"ADMIN_SETUP_NOT_COMPLETED","reason":"CHILD_EXIT_FAILED_CHECK_EXECUTION_POLICY"}"#);}}
  else{let _=std::fs::write(evidence.join("setup-result.json"),br#"{"status":"ADMIN_SETUP_NOT_COMPLETED"}"#);}
  if com{unsafe{CoUninitialize()}}
  SETUP_PENDING.store(false,Ordering::Release);
 });Ok(())
}
fn verify_setup_script(script:&std::path::Path)->Result<(),String>{
 if std::fs::read(script).map_err(|_|"WEB_RECOVERY_SETUP_MISSING")?.as_slice()!=include_bytes!("../resources/web-availability/setup-service-recovery.ps1"){return Err("WEB_RECOVERY_SETUP_CHANGED".into())}Ok(())
}
fn setup_parameters(script:&std::path::Path,evidence:&std::path::Path,owner:&str)->String{
 format!("-NoProfile -NonInteractive -File \"{}\" -OwnerSid \"{}\" -EvidenceDirectory \"{}\"",script.display(),owner,evidence.display())
}
#[cfg(target_os="macos")]pub(crate)fn request_setup(_:std::path::PathBuf)->Result<(),String>{crate::platform::macos_web_recovery::setup()}
#[cfg(not(any(windows,target_os="macos")))]pub(crate) fn request_setup(_:std::path::PathBuf)->Result<(),String>{Err("WEB_RECOVERY_SETUP_UNAVAILABLE".into())}

#[cfg(test)]mod setup_launch_tests{
 use super::*;
 #[test]fn plaintext_setup_arguments_keep_paths_literal_and_do_not_override_policy(){let args=setup_parameters(std::path::Path::new("D:/Owner's Apps/Agbrio/setup.ps1"),std::path::Path::new("D:/data/诊断"),"S-1-5-21-123-1001");assert!(args.contains("-File \"D:/Owner's Apps/Agbrio/setup.ps1\""));assert!(args.contains("-EvidenceDirectory \"D:/data/诊断\""));assert!(!args.to_ascii_lowercase().contains("encodedcommand"));assert!(!args.to_ascii_lowercase().contains("executionpolicy"));}
 #[test]fn altered_setup_resource_is_rejected_before_elevation(){let d=tempfile::tempdir().unwrap();let path=d.path().join("setup.ps1");std::fs::write(&path,include_bytes!("../resources/web-availability/setup-service-recovery.ps1")).unwrap();assert!(verify_setup_script(&path).is_ok());std::fs::write(&path,b"changed").unwrap();assert_eq!(verify_setup_script(&path).unwrap_err(),"WEB_RECOVERY_SETUP_CHANGED");}
}
