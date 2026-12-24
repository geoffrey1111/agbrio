//! Desktop-only signed updates. No PWA/MCP update authority.
use crate::{host::HostRuntime,host_application::RouterCore};
use serde::{Deserialize,Serialize};
use std::{sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}},time::{Duration,Instant}};
use tauri::{AppHandle,Emitter,Manager,State};
use tauri_plugin_updater::{Update,UpdaterExt};
const REPO:&str="geoffrey1111/starling-agents";
const UPDATE_EVENT:&str="agbrio-update-progress";
const MAX_PACKAGE:u64=600*1024*1024;
// Registry/product-name migrations must never redirect an in-app update to a
// different copy. NSIS requires /D= to be the final argument, without quotes.
#[cfg(windows)]
fn pin_install_directory(builder:tauri_plugin_updater::UpdaterBuilder)->Result<tauri_plugin_updater::UpdaterBuilder,String>{
 let exe=std::env::current_exe().map_err(|_|"UPDATE_INSTALL_DIRECTORY")?;
 let directory=exe.parent().ok_or("UPDATE_INSTALL_DIRECTORY")?;
 let mut argument=std::ffi::OsString::from("/D=");argument.push(directory);
 Ok(builder.installer_arg(argument))
}
#[derive(Clone,Serialize)]#[serde(rename_all="camelCase")]
pub(crate) struct UpdateView{pub state:String,pub current_version:String,pub version:Option<String>,pub notes:Option<String>,pub release_url:Option<String>,pub downloaded:u64,pub total:Option<u64>,pub error:Option<String>,pub auto_install:bool}
impl Default for UpdateView{fn default()->Self{Self{state:"IDLE".into(),current_version:env!("CARGO_PKG_VERSION").into(),version:None,notes:None,release_url:None,downloaded:0,total:None,error:None,auto_install:false}}}
#[derive(Default)]struct Cache{view:UpdateView,candidate:Option<Update>,bytes:Option<Vec<u8>>}
#[derive(Default)]pub(crate) struct UpdateState{busy:AtomicBool,auto_install:AtomicBool,cache:Arc<Mutex<Cache>>}
struct Busy<'a>(&'a AtomicBool);impl Drop for Busy<'_>{fn drop(&mut self){self.0.store(false,Ordering::Release);}}
fn guard(s:&UpdateState)->Result<Busy<'_>,String>{s.busy.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).map_err(|_|"UPDATE_BUSY")?;Ok(Busy(&s.busy))}
fn fault(s:&UpdateState,code:&str)->String{if let Ok(mut c)=s.cache.lock(){c.view.state="FAILED".into();c.view.error=Some(code.into());}code.into()}
#[derive(Deserialize)]struct Asset{name:String,browser_download_url:String,size:u64}
#[derive(Deserialize)]struct Release{tag_name:String,draft:bool,body:Option<String>,assets:Vec<Asset>}
fn release_version(r:&Release)->Option<semver::Version>{if r.draft{return None;}semver::Version::parse(r.tag_name.strip_prefix('v').unwrap_or(&r.tag_name)).ok()}
fn release_asset_url(tag:&str,url:&url::Url)->bool{
 url.scheme()=="https"&&url.host_str()==Some("github.com")&&url.username().is_empty()&&url.password().is_none()&&url.port().is_none()&&url.query().is_none()&&url.fragment().is_none()&&url.path().starts_with(&format!("/{REPO}/releases/download/{tag}/"))
}
fn choose_release(rows:&[Release])->Option<&Release>{rows.iter().filter(|r|release_version(r).is_some()).max_by_key(|r|release_version(r).unwrap())}
// GitHub's anonymous API quota is shared by an egress IP. Its exhaustion
// must not disable the publisher's independent, fixed latest-manifest endpoint.
const LATEST_MANIFEST:&str="https://github.com/geoffrey1111/starling-agents/releases/latest/download/latest.json";
const MAX_MANIFEST:usize=1024*1024;
struct PublishedManifest{version:semver::Version,url:url::Url,notes:Option<String>}
enum Discovery{Index(Vec<Release>),Manifest(PublishedManifest)}
fn manifest_metadata(bytes:&[u8])->Result<PublishedManifest,String>{
 if bytes.len()>MAX_MANIFEST{return Err("UPDATE_MANIFEST_INVALID".into())}
 let v:serde_json::Value=serde_json::from_slice(bytes).map_err(|_|"UPDATE_MANIFEST_INVALID")?;
 let version=semver::Version::parse(v["version"].as_str().ok_or("UPDATE_MANIFEST_INVALID")?).map_err(|_|"UPDATE_MANIFEST_INVALID")?;
 let platform=&v["platforms"]["windows-x86_64"];
 let signature=platform["signature"].as_str().ok_or("UPDATE_MANIFEST_INVALID")?;
 if signature.trim().is_empty()||signature.len()>8192{return Err("UPDATE_MANIFEST_INVALID".into())}
 let url=url::Url::parse(platform["url"].as_str().ok_or("UPDATE_PACKAGE_INVALID")?).map_err(|_|"UPDATE_PACKAGE_INVALID")?;
 // Releases before the rename are still listed under the earlier file name.
 let expected=["Starling","Agbrio"].map(|name|format!("https://github.com/{REPO}/releases/download/v{version}/{name}_{version}_x64-setup.exe"));
 if !expected.iter().any(|expected|url.as_str()==expected)||!release_asset_url(&format!("v{version}"),&url){return Err("UPDATE_PACKAGE_INVALID".into())}
 Ok(PublishedManifest{version,url,notes:v["notes"].as_str().map(str::to_owned)})
}
async fn discover(client:&reqwest::Client,index:&str,manifest:&str)->Result<Discovery,String>{
 if let Ok(response)=client.get(index).send().await{
  if response.status().is_success(){return response.json().await.map(Discovery::Index).map_err(|_|"UPDATE_MANIFEST_INVALID".into())}
 }
 let mut response=client.get(manifest).send().await.map_err(|_|"UPDATE_NETWORK")?;
 if !response.status().is_success(){return Err("UPDATE_NETWORK".into())}
 if response.content_length().is_some_and(|n|n>MAX_MANIFEST as u64){return Err("UPDATE_MANIFEST_INVALID".into())}
 let mut bytes=Vec::new();
 while let Some(chunk)=response.chunk().await.map_err(|_|"UPDATE_NETWORK")?{
  if bytes.len()+chunk.len()>MAX_MANIFEST{return Err("UPDATE_MANIFEST_INVALID".into())}bytes.extend_from_slice(&chunk);
 }
 manifest_metadata(&bytes).map(Discovery::Manifest)
}
fn package_size(length:Option<u64>)->Result<u64,String>{length.filter(|n|*n>0&&*n<=MAX_PACKAGE).ok_or_else(||"UPDATE_PACKAGE_INVALID".into())}
async fn check_manifest(app:&AppHandle,state:&UpdateState,client:&reqwest::Client,published:PublishedManifest)->Result<(),String>{
 let tag=format!("v{}",published.version);
 {let mut c=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?;c.view.version=Some(published.version.to_string());c.view.release_url=Some(format!("https://github.com/{REPO}/releases/tag/{tag}"));c.view.notes=published.notes;
  if published.version<=app.package_info().version{c.view.state="UP_TO_DATE".into();return Ok(())}}
 // Keep the original pre-download size fence without requiring the API.
 let head=client.head(published.url.clone()).send().await.map_err(|_|"UPDATE_NETWORK")?;
 if !head.status().is_success(){return Err("UPDATE_PACKAGE_INVALID".into())}let size=package_size(head.headers().get(reqwest::header::CONTENT_LENGTH).and_then(|h|h.to_str().ok()).and_then(|s|s.parse().ok()))?;
 let handle=app.clone();let builder=app.updater_builder().timeout(Duration::from_secs(15)).endpoints(vec![url::Url::parse(LATEST_MANIFEST).unwrap()]).map_err(|_|"UPDATE_MANIFEST_INVALID")?;
 #[cfg(windows)]let builder=builder.on_before_exit(move||{let host=handle.state::<HostRuntime>();let core=handle.state::<RouterCore>();host.shutdown(&core);});
 #[cfg(windows)]let builder=pin_install_directory(builder)?;
 let mut update=builder.build().map_err(|_|"UPDATE_CONFIGURATION")?.check().await.map_err(|_|"UPDATE_MANIFEST_INVALID")?.ok_or("UPDATE_CHANGED")?;
 if update.version!=published.version.to_string()||update.download_url!=published.url{return Err("UPDATE_CHANGED".into())}
 update.timeout=Some(Duration::from_secs(600));let mut c=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?;c.view.state="AVAILABLE".into();c.view.total=Some(size);c.candidate=Some(update);Ok(())
}
fn view(app:&AppHandle,state:&UpdateState)->Result<UpdateView,String>{
 let mut value=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?.view.clone();
 value.current_version=app.package_info().version.to_string();
 value.auto_install=state.auto_install.load(Ordering::Acquire);Ok(value)
}
fn publish(app:&AppHandle,state:&UpdateState){if let Ok(value)=view(app,state){let _=app.emit(UPDATE_EVENT,value);}}
#[tauri::command]
pub(crate) fn desktop_update_status(app:AppHandle,state:State<'_,UpdateState>)->Result<UpdateView,String>{
 let mut v=view(&app,&state)?;
 if !cfg!(windows){v.state="UNSUPPORTED".into();v.error=Some(crate::platform::UNSUPPORTED.into());}
 Ok(v)
}
#[tauri::command]
pub(crate) async fn desktop_update_check(app:AppHandle,state:State<'_,UpdateState>)->Result<UpdateView,String>{
 crate::platform::require_windows()?;
 let _busy=guard(&state)?;check(&app,&state).await
}
async fn check(app:&AppHandle,state:&UpdateState)->Result<UpdateView,String>{
 {let mut c=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?;if c.view.state=="READY"{drop(c);return view(app,state);}*c=Cache::default();c.view.state="CHECKING".into();c.view.current_version=app.package_info().version.to_string();}
 publish(app,state);
 let result:Result<(),String>=async{
  let client=reqwest::Client::builder().timeout(Duration::from_secs(15)).user_agent("Starling-update-check").build().map_err(|_|"UPDATE_NETWORK")?;
  let rows=match discover(&client,&format!("https://api.github.com/repos/{REPO}/releases?per_page=20"),LATEST_MANIFEST).await?{
   Discovery::Index(rows)=>rows,
   Discovery::Manifest(published)=>return check_manifest(&app,&state,&client,published).await,
  };
  let selected=choose_release(&rows);let current=app.package_info().version.clone();
  let Some(r)=selected else{state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?.view.state="NO_SIGNED_RELEASE".into();return Ok(());};
  let remote=release_version(r).unwrap();let signed=r.assets.iter().find(|a|a.name=="latest.json");
  {let mut c=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?;c.view.release_url=Some(format!("https://github.com/{REPO}/releases/tag/{}",r.tag_name));c.view.notes=r.body.clone();c.view.version=Some(remote.to_string());
   if remote<=current{c.view.state=if signed.is_some(){"UP_TO_DATE"}else{"NO_SIGNED_RELEASE"}.into();return Ok(());}
   if signed.is_none(){c.view.state="MANUAL_AVAILABLE".into();return Ok(());}}
  let url=url::Url::parse(&signed.unwrap().browser_download_url).map_err(|_|"UPDATE_MANIFEST_INVALID")?;
  if !release_asset_url(&r.tag_name,&url)||signed.unwrap().size>1024*1024{return Err("UPDATE_MANIFEST_INVALID".into());}
  let handle=app.clone();let builder=app.updater_builder().timeout(Duration::from_secs(15)).endpoints(vec![url]).map_err(|_|"UPDATE_MANIFEST_INVALID")?;
  #[cfg(windows)]let builder=builder.on_before_exit(move||{let host=handle.state::<HostRuntime>();let core=handle.state::<RouterCore>();host.shutdown(&core);});
  #[cfg(windows)]let builder=pin_install_directory(builder)?;
  let mut update=builder.build().map_err(|_|"UPDATE_CONFIGURATION")?.check().await.map_err(|_|"UPDATE_MANIFEST_INVALID")?.ok_or("UPDATE_MANIFEST_INVALID")?;
  let asset=r.assets.iter().find(|a|a.browser_download_url==update.download_url.as_str()).ok_or("UPDATE_PACKAGE_INVALID")?;
  if update.version!=remote.to_string()||!release_asset_url(&r.tag_name,&update.download_url)||!asset.name.ends_with(".exe")||asset.size==0||asset.size>MAX_PACKAGE{return Err("UPDATE_PACKAGE_INVALID".into());}
  update.timeout=Some(Duration::from_secs(600));let mut c=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?;c.view.state="AVAILABLE".into();c.view.total=Some(asset.size);c.candidate=Some(update);Ok(())
 }.await;
 if let Err(e)=result{let error=fault(state,&e);publish(app,state);return Err(error);}publish(app,state);view(app,state)
}
#[tauri::command]
pub(crate) async fn desktop_update_download(app:AppHandle,version:String,state:State<'_,UpdateState>)->Result<UpdateView,String>{
 crate::platform::require_windows()?;
 let _busy=guard(&state)?;download(&app,&state,&version).await
}
async fn download(app:&AppHandle,state:&UpdateState,version:&str)->Result<UpdateView,String>{
 let update={let mut c=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?;if c.view.version.as_deref()!=Some(version)||c.view.state!="AVAILABLE"{return Err("UPDATE_CHANGED".into());}let update=c.candidate.clone().ok_or("UPDATE_CHANGED")?;c.view.state="DOWNLOADING".into();c.view.downloaded=0;c.view.error=None;update};
 publish(app,state);
 let cache=state.cache.clone();let handle=app.clone();let mut emitted=Instant::now();
 let data=update.download(move|length,total|{
  let mut notify=false;
  if let Ok(mut c)=cache.lock(){c.view.downloaded+=length as u64;if total.is_some(){c.view.total=total;}if emitted.elapsed()>Duration::from_millis(150){notify=true;emitted=Instant::now();}}
  if notify{publish(&handle,&handle.state::<UpdateState>());}
 },||{}).await;
 let data=match data{
  Ok(bytes) if (bytes.len() as u64)<=MAX_PACKAGE=>bytes,
  result=>{let error=fault(state,if result.is_ok(){"UPDATE_PACKAGE_INVALID"}else{"UPDATE_DOWNLOAD_OR_SIGNATURE_FAILED"});publish(app,state);return Err(error);}
 };
 {let mut c=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?;c.view.state="READY".into();c.view.downloaded=data.len() as u64;c.bytes=Some(data);}
 publish(app,state);view(app,state)
}
#[tauri::command]
pub(crate) async fn desktop_update_install(app:AppHandle,version:String,confirm_restart:Option<bool>)->Result<(),String>{
 crate::platform::require_windows()?;
 tauri::async_runtime::spawn_blocking(move||{
  let state=app.state::<UpdateState>();let _busy=guard(&state)?;let core=app.state::<RouterCore>();
  let result=install(&app,&state,&core,&version,confirm_restart.unwrap_or(false),false);publish(&app,&state);result
 }).await.map_err(|_|"UPDATE_INSTALL_FAILED")?
}
fn install(app:&AppHandle,state:&UpdateState,core:&RouterCore,version:&str,confirmed:bool,automatic:bool)->Result<(),String>{
 if confirmed{audit_install(version,"OWNER_RESTART_CONFIRMATION_REQUEST")?;}
 if automatic{audit_install(version,"AUTOMATIC_IDLE_INSTALL")?;}
 audit_install(version,"REQUESTED")?;
 let pi=core.session.lock().map_err(|_|"UPDATE_ACTIVITY_UNAVAILABLE")?.pi.clone();
 let _pi_update=match pi.reserve_update_confirmed(&core.store,false){Ok(g)=>g,Err(e)=>{audit_install(version,"BLOCKED_ACTIVITY")?;return Err(e);}};
 let active=update_tasks_active(&core)?;
 if active{audit_install(version,"BLOCKED_TASK_RUNNING")?;}
 let (update,data)={let mut c=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?;install_gate(version,c.view.version.as_deref(),&c.view.state,c.candidate.is_some()&&c.bytes.is_some(),active,confirmed)?;let update=c.candidate.clone().ok_or("UPDATE_CHANGED")?;let data=c.bytes.take().ok_or("UPDATE_CHANGED")?;c.view.state="INSTALLING".into();(update,data)};
 if core.store.backup_before_application_update().is_err(){if let Ok(mut c)=state.cache.lock(){c.bytes=Some(data);c.view.state="READY".into();}return Err("UPDATE_BACKUP_FAILED".into());}
 // Recheck after the potentially slow backup; never consume a stale idle check.
 match update_tasks_active(&core){Ok(false)=>{},result=>{if let Ok(mut c)=state.cache.lock(){c.bytes=Some(data);c.view.state="READY".into();}return Err(match result{Ok(true)=>"UPDATE_TASK_RUNNING".into(),Err(e)=>e,_=>unreachable!()});}}
 if automatic&&!dashboard_hidden(app){if let Ok(mut c)=state.cache.lock(){c.bytes=Some(data);c.view.state="READY".into();}return Err("UPDATE_DEFERRED".into());}
 if let Err(e)=audit_install(version,"INSTALLER_DISPATCH"){if let Ok(mut c)=state.cache.lock(){c.bytes=Some(data);c.view.state="READY".into();}return Err(e);}
 if let Err(e)=crate::update_safety::seal(core){if let Ok(mut c)=state.cache.lock(){c.bytes=Some(data);c.view.state="READY".into();}return Err(e);}
 if update.install(&data).is_err(){crate::update_safety::unseal_after_receipt_failure(core);if let Ok(mut c)=state.cache.lock(){c.bytes=Some(data);c.view.state="READY".into();}return Err("UPDATE_INSTALL_FAILED".into());}Ok(())
}
// Owner confirmation never overrides active/uncertain native execution.
fn install_gate(version:&str,cached_version:Option<&str>,state:&str,verified:bool,active:bool,_confirmed:bool)->Result<(),String>{
 if cached_version!=Some(version)||state!="READY"||!verified{return Err("UPDATE_CHANGED".into());}
 if active{return Err("UPDATE_TASK_RUNNING".into());}Ok(())
}
fn audit_install(version:&str,phase:&str)->Result<(),String>{
 use std::io::Write;
 let root=std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("UPDATE_AUDIT_FAILED")?).join("AIWorkRouter/logs");
 std::fs::create_dir_all(&root).map_err(|_|"UPDATE_AUDIT_FAILED")?;
 let path=root.join("desktop-updates.jsonl");
 if std::fs::symlink_metadata(&path).is_ok_and(|m|m.file_type().is_symlink()){return Err("UPDATE_AUDIT_FAILED".into());}
 if std::fs::metadata(&path).is_ok_and(|m|m.len()>1024*1024){std::fs::rename(&path,root.join("desktop-updates.previous.jsonl")).map_err(|_|"UPDATE_AUDIT_FAILED")?;}
 let mut file=std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|_|"UPDATE_AUDIT_FAILED")?;
 writeln!(file,"{}",serde_json::json!({"at":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|"UPDATE_AUDIT_FAILED")?.as_millis(),"channel":"DESKTOP_TAURI","actorAttestation":"UNAVAILABLE","pid":std::process::id(),"currentVersion":crate::app_control::version(),"targetVersion":version,"phase":phase})).map_err(|_|"UPDATE_AUDIT_FAILED")?;
 file.sync_data().map_err(|_|"UPDATE_AUDIT_FAILED".into())
}
fn update_tasks_active(core:&RouterCore)->Result<bool,String>{
 let claude=core.store.claude_catalog().map_err(|_|"UPDATE_ACTIVITY_UNAVAILABLE")?;
 if !claude.complete{return Err("UPDATE_ACTIVITY_UNAVAILABLE".into());}
 let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|"UPDATE_ACTIVITY_UNAVAILABLE")?.as_millis() as i64;
 if claude.sessions.iter().any(|session|session.lease_until>now&&matches!(session.state.as_str(),"RUNNING"|"THINKING")){return Ok(true);}
 if core.store.pi_tasks()?.iter().any(|p|pi_state_busy(&p.state)){return Ok(true);}
 let mut s=core.session.lock().map_err(|_|"UPDATE_ACTIVITY_UNAVAILABLE")?;
 if s.codex_adapter_borrowed||s.connecting{return Ok(true);}
 let Some(adapter)=s.adapter.as_mut()else{
  return if core.store.codex_watches()?.iter().any(|w|!w.thread_id.starts_with("pi:")&&!w.thread_id.starts_with("claude_code:")){Err("UPDATE_ACTIVITY_UNAVAILABLE".into())}else{Ok(false)};
 };
 if adapter.has_owned_active_turns()||adapter.has_observed_active_turns(){return Ok(true);}
 let mut cursor=serde_json::Value::Null;
 for _ in 0..20 {
  let page=adapter.request_with_timeout("thread/list",serde_json::json!({"limit":100,"cursor":cursor,"archived":false}),Duration::from_secs(12)).map_err(|_|"UPDATE_ACTIVITY_UNAVAILABLE")?;
  let threads=page["data"].as_array().ok_or("UPDATE_ACTIVITY_UNAVAILABLE")?;
  if codex_page_busy(threads)?{return Ok(true);}

  cursor=page["nextCursor"].clone();if cursor.is_null(){return Ok(false);}
 }
 Err("UPDATE_ACTIVITY_UNAVAILABLE".into())
}
fn pi_state_busy(state:&str)->bool{matches!(state,"CREATING"|"RUNNING"|"UNKNOWN")}
fn codex_page_busy(threads:&[serde_json::Value])->Result<bool,String>{
 for thread in threads{match thread["status"]["type"].as_str(){Some("active")=>return Ok(true),Some("idle"|"notLoaded")=>{},_=>return Err("UPDATE_ACTIVITY_UNAVAILABLE".into())}}Ok(false)
}

#[cfg(windows)]
fn preference_path(app:&AppHandle)->Result<std::path::PathBuf,String>{
 Ok(app.path().app_local_data_dir().map_err(|_|"UPDATE_PREFERENCE_FAILED")?.join("silent-update.enabled"))
}
#[tauri::command]
pub(crate) fn desktop_update_set_auto_install(app:AppHandle,enabled:bool,state:State<'_,UpdateState>)->Result<UpdateView,String>{
 #[cfg(not(windows))]{let _=(app,enabled,state);Err("UPDATE_PLATFORM_UNSUPPORTED".into())}
 #[cfg(windows)]{
  let _busy=guard(&state)?;
  let path=preference_path(&app)?;
  if enabled{
   std::fs::create_dir_all(path.parent().ok_or("UPDATE_PREFERENCE_FAILED")?).map_err(|_|"UPDATE_PREFERENCE_FAILED")?;
   std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(&path).map_err(|_|"UPDATE_PREFERENCE_FAILED")?;
  }else if let Err(error)=std::fs::remove_file(&path){if error.kind()!=std::io::ErrorKind::NotFound{return Err("UPDATE_PREFERENCE_FAILED".into());}}
  state.auto_install.store(enabled,Ordering::Release);
  publish(&app,&state);view(&app,&state)
 }
}
fn dashboard_hidden(app:&AppHandle)->bool{app.get_webview_window("main").and_then(|w|w.is_visible().ok())==Some(false)}
#[cfg(any(test,all(windows,not(debug_assertions))))]
fn automatic_install_allowed(opted_in:bool,window_hidden:bool)->bool{opted_in&&window_hidden}
#[cfg(all(windows,not(debug_assertions)))]
pub(crate) fn start(app:AppHandle){
 let state=app.state::<UpdateState>();
 state.auto_install.store(preference_path(&app).is_ok_and(|path|path.is_file()),Ordering::Release);
 tauri::async_runtime::spawn(async move{
  tokio::time::sleep(Duration::from_secs(30)).await;
  let mut next_check=Instant::now();
  let mut quiet_since=None;
  let mut failed_install=None;
  loop{
   let state=app.state::<UpdateState>();
   if let Ok(_busy)=guard(&state){
    if let Ok(current)=view(&app,&state){
     match current.state.as_str(){
      "READY"=>{
       let hidden=dashboard_hidden(&app);
       if automatic_install_allowed(current.auto_install,hidden)&&failed_install.as_ref()!=current.version.as_ref(){
        let since=*quiet_since.get_or_insert_with(Instant::now);
        if since.elapsed()>=Duration::from_secs(60){
         if let Some(version)=current.version{
          // Drop the async reservation before acquiring it in the blocking worker.
          drop(_busy);
          let handle=app.clone();let target=version.clone();
          let result=tauri::async_runtime::spawn_blocking(move||{
           let state=handle.state::<UpdateState>();let _busy=guard(&state)?;
           let hidden=dashboard_hidden(&handle);
           if !automatic_install_allowed(state.auto_install.load(Ordering::Acquire),hidden){return Err("UPDATE_DEFERRED".into());}
           let core=handle.state::<RouterCore>();install(&handle,&state,&core,&target,false,true)
          }).await;
          if let Ok(Err(code))=result{
           if !matches!(code.as_str(),"UPDATE_TASK_RUNNING"|"UPDATE_ACTIVITY_UNAVAILABLE"|"UPDATE_DEFERRED"|"UPDATE_BUSY"){
            failed_install=Some(version);
            if let Ok(mut cache)=state.cache.lock(){cache.view.error=Some(code);}
           }
          }
          publish(&app,&state);
         }
        }
       }else{quiet_since=None;}
      },
      "AVAILABLE"=>{
       quiet_since=None;
       if let Some(version)=current.version{if download(&app,&state,&version).await.is_err(){next_check=Instant::now()+Duration::from_secs(15*60);}}
      },
      _=>{
       quiet_since=None;
       if Instant::now()>=next_check{
        next_check=Instant::now()+Duration::from_secs(4*60*60);
        match check(&app,&state).await{
         Ok(found) if found.state=="AVAILABLE"=>{
          if let Some(version)=found.version{if download(&app,&state,&version).await.is_err(){next_check=Instant::now()+Duration::from_secs(15*60);}}
         },
         Err(_)=>next_check=Instant::now()+Duration::from_secs(15*60),
         _=>{},
        }
       }
      }
     }
    }
   }
   tokio::time::sleep(Duration::from_secs(60)).await;
  }
 });
}
#[cfg(not(all(windows,not(debug_assertions))))]
pub(crate) fn start(_app:AppHandle){}
#[tauri::command]
pub(crate) fn desktop_update_open_release(state:State<'_,UpdateState>)->Result<(),String>{
 let url=state.cache.lock().map_err(|_|"UPDATE_STATE_UNAVAILABLE")?.view.release_url.clone().unwrap_or_else(||format!("https://github.com/{REPO}/releases"));
 let parsed=url::Url::parse(&url).map_err(|_|"UPDATE_RELEASE_URL_INVALID")?;
 if parsed.scheme()!="https"||parsed.host_str()!=Some("github.com")||!parsed.path().starts_with(&format!("/{REPO}/releases")){return Err("UPDATE_RELEASE_URL_INVALID".into());}
 crate::platform::open_web_url(&url).map_err(|_|"UPDATE_OPEN_FAILED".into())
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn update_reservation_blocks_new_pi_launch_and_send_without_creating_inputs(){
  let dir=tempfile::tempdir().unwrap();let store=Arc::new(router_core::store::RouterStore::open_at(dir.path().join("router.db")).unwrap());let pi=crate::pi::PiService::default();
  let lease=pi.reserve_update(&store).unwrap();assert!(pi.reserve_update(&store).is_err());
  assert_eq!(pi.start(store.clone(),"not-a-real-task",false).err().as_deref(),Some("PI_LOCAL_REQUEST_NOT_QUEUED"));
  assert_eq!(pi.send(store.clone(),"not-a-real-task","not-an-input".into(),1,"AUTO".into(),"never submit".into(),vec![]).err().as_deref(),Some("PI_LOCAL_REQUEST_NOT_QUEUED"));
  assert!(store.pi_tasks().unwrap().is_empty());drop(lease);assert!(pi.reserve_update(&store).is_ok());
 }
 #[test]fn pi_and_external_codex_activity_cannot_be_overridden_or_assumed_idle(){
  for state in ["CREATING","RUNNING","UNKNOWN"]{assert!(pi_state_busy(state));}
  for state in ["RESULT_READY","CANCELLED","FAILED","IDLE"]{assert!(!pi_state_busy(state));}
  assert!(codex_page_busy(&[serde_json::json!({"id":"external-not-owned","status":{"type":"active"}})]).unwrap());
  assert!(!codex_page_busy(&[serde_json::json!({"status":{"type":"idle"}}),serde_json::json!({"status":{"type":"notLoaded"}})]).unwrap());
  assert!(codex_page_busy(&[serde_json::json!({"status":{"type":"futureUnknown"}})]).is_err());
 }

 fn manifest_fixture()->serde_json::Value{serde_json::json!({"version":"0.1.35-rc.54","notes":"update","platforms":{"windows-x86_64":{"signature":"fixture-signature","url":"https://github.com/geoffrey1111/starling-agents/releases/download/v0.1.35-rc.54/Starling_0.1.35-rc.54_x64-setup.exe"}}})}
 #[test]fn independent_manifest_retains_exact_repository_version_filename_and_size_fences(){
  let v=manifest_fixture();assert_eq!(manifest_metadata(&serde_json::to_vec(&v).unwrap()).unwrap().version.to_string(),"0.1.35-rc.54");
  let mut earlier=v.clone();earlier["platforms"]["windows-x86_64"]["url"]="https://github.com/geoffrey1111/starling-agents/releases/download/v0.1.35-rc.54/Agbrio_0.1.35-rc.54_x64-setup.exe".into();assert!(manifest_metadata(&serde_json::to_vec(&earlier).unwrap()).is_ok());
  for bad in ["https://example.test/a.exe","https://github.com/other/repo/releases/download/v0.1.35-rc.54/a.exe","https://github.com/geoffrey1111/starling-agents/releases/download/v0.1.35-rc.53/Starling_0.1.35-rc.54_x64-setup.exe","https://github.com/geoffrey1111/starling-agents/releases/download/v0.1.35-rc.54/other.exe"]{let mut wrong=v.clone();wrong["platforms"]["windows-x86_64"]["url"]=bad.into();assert!(manifest_metadata(&serde_json::to_vec(&wrong).unwrap()).is_err())}
  let mut no_signature=v;no_signature["platforms"]["windows-x86_64"]["signature"]=" ".into();assert!(manifest_metadata(&serde_json::to_vec(&no_signature).unwrap()).is_err());assert!(manifest_metadata(&vec![b' ';MAX_MANIFEST+1]).is_err());
  for n in [None,Some(0),Some(MAX_PACKAGE+1)]{assert!(package_size(n).is_err())}assert_eq!(package_size(Some(MAX_PACKAGE)).unwrap(),MAX_PACKAGE);
 }
 #[tokio::test]async fn anonymous_api_failure_uses_only_the_fixed_manifest_transport(){
  use axum::{Router,routing::get,http::StatusCode,Json};use std::sync::atomic::{AtomicUsize,Ordering};
  let hits=Arc::new(AtomicUsize::new(0));let count=hits.clone();
  let server=Router::new().route("/rate",get(||async{(StatusCode::FORBIDDEN,[("x-ratelimit-remaining","0")],"rate limit")})).route("/down",get(||async{StatusCode::SERVICE_UNAVAILABLE})).route("/invalid",get(||async{"not json"})).route("/index",get(||async{Json(serde_json::json!([]))})).route("/latest",get(move||{let count=count.clone();async move{count.fetch_add(1,Ordering::SeqCst);Json(manifest_fixture())}})).route("/oversize",get(||async{vec![b' ';MAX_MANIFEST+1]}));
  let listener=tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();let origin=format!("http://{}",listener.local_addr().unwrap());let task=tokio::spawn(async move{axum::serve(listener,server).await.unwrap()});
  let client=reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(5)).build().unwrap();
  for path in ["/rate","/down"]{let found=discover(&client,&format!("{origin}{path}"),&format!("{origin}/latest")).await.unwrap();assert!(matches!(found,Discovery::Manifest(p) if p.version.to_string()=="0.1.35-rc.54"));}
  assert!(matches!(discover(&client,&format!("{origin}/index"),&format!("{origin}/latest")).await.unwrap(),Discovery::Index(_)));
  assert!(discover(&client,&format!("{origin}/invalid"),&format!("{origin}/latest")).await.is_err());assert_eq!(hits.load(Ordering::SeqCst),2);
  assert!(discover(&client,&format!("{origin}/rate"),&format!("{origin}/oversize")).await.is_err());task.abort();
 }
 #[tokio::test]#[ignore="explicit read-only public GitHub quota fallback; no app/provider/installation"]
 async fn real_public_manifest_discovery_without_api_quota(){
  let client=reqwest::Client::builder().timeout(Duration::from_secs(15)).user_agent("Starling-update-check").build().unwrap();
  let found=discover(&client,&format!("https://api.github.com/repos/{REPO}/releases?per_page=20"),LATEST_MANIFEST).await.unwrap();
  let Discovery::Manifest(published)=found else{panic!("This explicit counterexample requires an exhausted anonymous API quota")};
  let response=client.head(published.url).send().await.unwrap();assert!(response.status().is_success());let size=package_size(response.headers().get(reqwest::header::CONTENT_LENGTH).and_then(|h|h.to_str().ok()).and_then(|s|s.parse().ok())).unwrap();
  println!("apiFallback=true version={} packageBytes={} providerCalls=0 installs=0",published.version,size);
 }
 #[test]fn silent_install_requires_opt_in_and_hidden_window(){for (enabled,hidden,expected) in [(false,false,false),(false,true,false),(true,false,false),(true,true,true)]{assert_eq!(automatic_install_allowed(enabled,hidden),expected);}}
 #[test]fn active_restart_stays_blocked_even_for_a_confirmed_verified_candidate(){
  assert_eq!(install_gate("0.1.3",Some("0.1.3"),"READY",true,true,false),Err("UPDATE_TASK_RUNNING".into()));
  assert_eq!(install_gate("0.1.3",Some("0.1.3"),"READY",true,true,true),Err("UPDATE_TASK_RUNNING".into()));
  assert!(install_gate("0.1.3",Some("0.1.3"),"READY",true,false,false).is_ok());
  for (version,state,verified) in [(Some("0.1.4"),"READY",true),(Some("0.1.3"),"DOWNLOADING",true),(Some("0.1.3"),"READY",false),(None,"READY",true)]{assert_eq!(install_gate("0.1.3",version,state,verified,true,true),Err("UPDATE_CHANGED".into()));}
 }
 fn release(tag:&str,draft:bool)->Release{Release{tag_name:tag.into(),draft,body:None,assets:vec![]}}
 #[test]fn version_selection_ignores_drafts_and_preserves_prerelease_order(){let rows=vec![release("v0.1.0-preview.16",false),release("v0.1.1",false),release("v9.0.0",true),release("invalid",false)];assert_eq!(choose_release(&rows).unwrap().tag_name,"v0.1.1");}
 #[test]fn only_the_pinned_release_can_supply_an_installer(){for u in ["http://github.com/geoffrey1111/starling-agents/releases/download/v0.1.1/a.exe","https://example.test/a.exe","https://github.com/other/repo/releases/download/v0.1.1/a.exe","https://github.com/geoffrey1111/starling-agents/releases/download/v0.1.0/a.exe","https://github.com/geoffrey1111/starling-agents/releases/download/v0.1.1/a.exe?x=1"]{assert!(!release_asset_url("v0.1.1",&url::Url::parse(u).unwrap()));}assert!(release_asset_url("v0.1.1",&url::Url::parse("https://github.com/geoffrey1111/starling-agents/releases/download/v0.1.1/Agbrio.exe").unwrap()));}
 #[test]fn publisher_signature_is_verified_and_changed_bytes_are_rejected(){
  use base64ct::{Base64,Encoding};
  let config:serde_json::Value=serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
  let public=String::from_utf8(Base64::decode_vec(config["plugins"]["updater"]["pubkey"].as_str().unwrap()).unwrap()).unwrap();
  let raw=String::from_utf8(Base64::decode_vec(include_str!("../test-fixtures/updater-signature-sample.txt.sig").trim()).unwrap()).unwrap();
  let key=minisign_verify::PublicKey::decode(&public).unwrap();let signature=minisign_verify::Signature::decode(&raw).unwrap();
  assert!(key.verify(include_bytes!("../test-fixtures/updater-signature-sample.txt"),&signature,true).is_ok());assert!(key.verify(b"changed fixture bytes",&signature,true).is_err());
 }
 #[test]fn mutation_guard_cannot_reenter_and_is_released_on_failure(){let state=UpdateState::default();{let _guard=guard(&state).unwrap();assert!(guard(&state).is_err());}assert!(guard(&state).is_ok());}
 #[test]#[ignore="Publisher-local Mac archive signature gate; never publishes, launches or installs"]
 fn actual_macos_updater_signature(){
  use base64ct::{Base64,Encoding};use sha2::{Digest,Sha256};
  let path=std::path::PathBuf::from(std::env::var("AGBRIO_MAC_SIGNED_ARCHIVE").expect("explicit local Mac archive"));
  assert!(!std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink());
  assert!(path.file_name().unwrap().to_str().unwrap().ends_with("_aarch64.app.tar.gz"));
  let mut bytes=std::fs::read(&path).unwrap();assert!(!bytes.is_empty()&&bytes.len() as u64<=MAX_PACKAGE);
  let expected=std::env::var("AGBRIO_MAC_EXPECTED_ARCHIVE_SHA256").expect("exact approved archive hash");
  assert_eq!(format!("{:x}",Sha256::digest(&bytes)),expected);
  let config:serde_json::Value=serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
  let public=String::from_utf8(Base64::decode_vec(config["plugins"]["updater"]["pubkey"].as_str().unwrap()).unwrap()).unwrap();
  let raw=String::from_utf8(Base64::decode_vec(std::fs::read_to_string(format!("{}.sig",path.display())).unwrap().trim()).unwrap()).unwrap();
  let key=minisign_verify::PublicKey::decode(&public).unwrap();let signature=minisign_verify::Signature::decode(&raw).unwrap();
  assert!(key.verify(&bytes,&signature,true).is_ok());let last=bytes.len()-1;bytes[last]^=1;assert!(key.verify(&bytes,&signature,true).is_err());
  println!("AGBRIO_MAC_SIGNATURE_GATE_PASS:{expected}");
 }
 #[test]#[ignore="Explicit local installer signing gate; never publishes or installs"]
 fn actual_installer_signature_accepts_original_and_rejects_tampering(){
  use base64ct::{Base64,Encoding};
  let path=std::path::PathBuf::from(std::env::var("AGBRIO_SIGNED_CANDIDATE").expect("local candidate path"));
  let allowed=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("runtime/demo-expanded-20261008/signing-proof").canonicalize().unwrap();
  let path=path.canonicalize().unwrap();assert_eq!(path.parent(),Some(allowed.as_path()));
  let config:serde_json::Value=serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
  let public=String::from_utf8(Base64::decode_vec(config["plugins"]["updater"]["pubkey"].as_str().unwrap()).unwrap()).unwrap();
  let raw=String::from_utf8(Base64::decode_vec(std::fs::read_to_string(path.with_extension("exe.sig")).unwrap().trim()).unwrap()).unwrap();
  let key=minisign_verify::PublicKey::decode(&public).unwrap();let signature=minisign_verify::Signature::decode(&raw).unwrap();let mut bytes=std::fs::read(path).unwrap();
  assert!(bytes.len()>1024*1024);assert!(key.verify(&bytes,&signature,true).is_ok());let end=bytes.len()-1;bytes[end]^=1;assert!(key.verify(&bytes,&signature,true).is_err());
 }
 #[test]#[ignore="Explicit local signed-release gate; never publishes, launches or installs"]
 fn actual_signed_release_manifest_matches_verified_installer(){
  use base64ct::{Base64,Encoding};
  let runtime=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("runtime").canonicalize().unwrap();
  let directory=std::path::PathBuf::from(std::env::var("AGBRIO_SIGNED_RELEASE_DIR").expect("local signed release directory")).canonicalize().unwrap();
  assert_eq!(directory.parent(),Some(runtime.as_path()));
  let name=directory.file_name().unwrap().to_str().unwrap();
  let version=semver::Version::parse(name.strip_prefix("signed-release-").expect("signed release directory")).unwrap();
  assert!(version>=semver::Version::parse("0.1.1").unwrap());
  let manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(directory.join("latest.json")).unwrap()).unwrap();
  assert_eq!(manifest["version"].as_str(),Some(version.to_string().as_str()));
  let filename=format!("Starling_{version}_x64-setup.exe");
  let installer=directory.join(&filename).canonicalize().unwrap();assert_eq!(installer.parent(),Some(directory.as_path()));
  let platform=&manifest["platforms"]["windows-x86_64"];
  assert_eq!(platform["url"].as_str(),Some(format!("https://github.com/{REPO}/releases/download/v{version}/{filename}").as_str()));
  let encoded=std::fs::read_to_string(directory.join(format!("{filename}.sig"))).unwrap();
  assert_eq!(platform["signature"].as_str(),Some(encoded.trim()));
  let config:serde_json::Value=serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
  let public=String::from_utf8(Base64::decode_vec(config["plugins"]["updater"]["pubkey"].as_str().unwrap()).unwrap()).unwrap();
  let raw=String::from_utf8(Base64::decode_vec(encoded.trim()).unwrap()).unwrap();
  let key=minisign_verify::PublicKey::decode(&public).unwrap();let signature=minisign_verify::Signature::decode(&raw).unwrap();
  let mut bytes=std::fs::read(installer).unwrap();assert!(bytes.len()>1024*1024&&bytes.len() as u64<=MAX_PACKAGE);
  assert!(key.verify(&bytes,&signature,true).is_ok());bytes[0]^=1;assert!(key.verify(&bytes,&signature,true).is_err());
 }
}
