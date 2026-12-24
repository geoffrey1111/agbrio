//! Explicit disposable WebView2 UI acceptance: no Host, port, provider or account.
use std::sync::{Arc,Mutex};
use crate::host_application::{RouterCore,Session};
use tauri::{Manager,State};
struct Probe{evidence:std::path::PathBuf,calls:Mutex<Vec<serde_json::Value>>}
#[tauri::command]
fn reveal_message_path(input:super::MediaInput,state:State<'_,RouterCore>,probe:State<'_,Probe>)->Result<(),String>{
 let source=input.source.clone();let result=crate::reveal_message_path(input,state);
 let mut calls=probe.calls.lock().unwrap();calls.push(serde_json::json!({"source":source,"result":result.clone(),"actualExplorer":result.is_ok()}));
 std::fs::write(probe.evidence.join("native-path-calls.json"),serde_json::to_vec_pretty(&*calls).unwrap()).unwrap();result
}
#[tauri::command]
fn finish_path_acceptance(app:tauri::AppHandle){app.exit(0);}
#[test]
#[ignore="explicit interactive native path menu acceptance, no Host"]
fn native_path_menu_window(){
 let evidence=std::path::PathBuf::from(std::env::var("AGBRIO_PATH_EVIDENCE").unwrap());std::fs::create_dir_all(&evidence).unwrap();let root=evidence.join("fixtures");std::fs::create_dir_all(root.join("中文目录")).unwrap();std::fs::write(root.join("中文 空格.txt"),"fixture only").unwrap();
 let frontend=std::path::PathBuf::from(std::env::var("AGBRIO_PATH_FRONTEND").unwrap());
 let text=format!("[中文 空格文件](<{}>)\n\n{}:12\n\n`./中文目录`\n\n`./不存在.txt`",root.join("中文 空格.txt").display(),root.join("中文 空格.txt").display());
 let core=RouterCore{store:Arc::new(router_core::store::RouterStore::open_at(evidence.join("fixture.db")).unwrap()),session:Arc::new(Mutex::new(Session::default()))};
 core.store.enable_codex_watch("11111111-1111-4111-8111-111111111111","path fixture",root.to_str().unwrap(),&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:text.clone()}).unwrap();
 let payload=serde_json::to_vec(&serde_json::json!({"text":text})).unwrap();let proof_path=evidence.join("host-not-started.json");std::fs::write(proof_path,b"{\"hostStarted\":false,\"providerConnections\":0,\"listenerPorts\":0}").unwrap();
 let mut context=tauri::generate_context!();context.config_mut().app.windows.clear();context.config_mut().build.dev_url=None;context.config_mut().identifier="cc.agbrio.path-menu-check".into();
 let profile=evidence.join("webview-profile");let probe=Probe{evidence:evidence.clone(),calls:Mutex::new(Vec::new())};
 let app=tauri::Builder::default().any_thread().manage(core).manage(probe).invoke_handler(tauri::generate_handler![reveal_message_path,finish_path_acceptance])
 .register_uri_scheme_protocol("tauri",move|_,req|{
  let url=url::Url::parse(&req.uri().to_string()).unwrap();let rel=url.path().trim_start_matches('/');
  let(mime,bytes)=if rel=="fixture.json"{("application/json",payload.clone())}else if rel==""||rel=="index.html"{("text/html",std::fs::read(frontend.join("index.html")).unwrap())}else if rel.starts_with("assets/")&&!rel.contains(".."){(if rel.ends_with(".js"){"text/javascript"}else{"text/css"},std::fs::read(frontend.join(rel)).unwrap_or_default())}else{("text/plain",Vec::new())};
  tauri::http::Response::builder().header("Content-Type",format!("{mime}; charset=utf-8")).body(bytes).unwrap()
 }).setup(move|app|{
  tauri::WebviewWindowBuilder::new(app,"main",tauri::WebviewUrl::External(url::Url::parse("http://tauri.localhost/index.html").unwrap())).title("Starling rc279 路径右键验收（无 Host）").data_directory(profile).focused(false).inner_size(1000.,740.).build()?;
  let handle=app.handle().clone();std::thread::spawn(move||{std::thread::sleep(std::time::Duration::from_secs(300));handle.exit(1);});Ok(())
 }).build(context).unwrap();
 let code=app.run_return(|_,_|{});assert_eq!(code,0,"interactive acceptance must finish explicitly");
}
