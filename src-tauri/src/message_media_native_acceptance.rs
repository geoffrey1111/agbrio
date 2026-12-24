//! Disposable native WebView2 playback check. No live Host, provider or model.
use std::sync::{Arc,Mutex};use tauri::Manager;
#[test]
#[ignore="Explicit native WebView2 file playback gate; isolated profile and no Host"]
fn native_desktop_videos_load_seek_and_reject_unadmitted_files(){
 let paths:Vec<String>=serde_json::from_str(&std::env::var("AGBRIO_NATIVE_MEDIA_FILES").expect("exact owner-reported read-only video paths")).unwrap();assert_eq!(paths.len(),2);
 let evidence=std::path::PathBuf::from(std::env::var("AGBRIO_NATIVE_MEDIA_EVIDENCE").unwrap());std::fs::create_dir_all(&evidence).unwrap();let profile=tempfile::tempdir_in(&evidence).unwrap();let profile_path=profile.path().to_owned();
 let denied=profile.path().join("not-admitted.txt");std::fs::write(&denied,b"must remain inaccessible").unwrap();
 let normalize=|p:&std::path::Path|{let raw=p.to_string_lossy();raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()};
 let files=paths.iter().map(|p|std::fs::canonicalize(p).unwrap()).collect::<Vec<_>>();let urls=files.iter().map(|p|normalize(p)).collect::<Vec<_>>();let forbidden=normalize(&denied);
 let proof=Arc::new(Mutex::new(None::<serde_json::Value>));let result=proof.clone();let script=format!(r#"
(async()=>{{const results=[];try{{
 for(const path of {paths}){{const url=window.__TAURI_INTERNALS__.convertFileSrc(path,'asset');const range=await fetch(url,{{headers:{{Range:'bytes=0-15'}}}});const count=(await range.arrayBuffer()).byteLength;
 const row={{rangeStatus:range.status,rangeBytes:count,mime:range.headers.get('content-type'),url}};results.push(row);const v=document.createElement('video');v.muted=true;v.playsInline=true;v.controls=true;document.body.append(v);
 const wait=(event)=>new Promise((resolve,reject)=>{{const timer=setTimeout(()=>reject(Error('VIDEO_TIMEOUT_'+event)),12000);v.addEventListener(event,()=>{{clearTimeout(timer);resolve()}},{{once:true}});v.addEventListener('error',()=>{{clearTimeout(timer);reject(Error('VIDEO_ERROR_'+v.error?.code))}},{{once:true}})}});
 let loaded=wait('loadeddata');v.src=url;v.load();await loaded;const duration=v.duration;await v.play();await new Promise(r=>setTimeout(r,400));const advanced=v.currentTime>0;
 const sought=wait('seeked');v.currentTime=Math.min(duration*.6,2);await sought;v.pause();Object.assign(row,{{duration,advanced,seeked:v.currentTime>0,readyState:v.readyState}});v.remove();}}
 const blocked=await fetch(window.__TAURI_INTERNALS__.convertFileSrc({denied},'asset'),{{headers:{{Range:'bytes=0-1'}}}});await fetch('/proof?value='+encodeURIComponent(JSON.stringify({{results,deniedStatus:blocked.status}})));
 }}catch(e){{await fetch('/proof?value='+encodeURIComponent(JSON.stringify({{results,error:String(e)}})))}}}})();
"#,paths=serde_json::to_string(&urls).unwrap(),denied=serde_json::to_string(&forbidden).unwrap());
 let mut context=tauri::generate_context!();context.config_mut().app.windows.clear();context.config_mut().build.dev_url=None;context.config_mut().identifier="cc.agbrio.native-file-check".into();
 let csp=context.config().app.security.csp.as_ref().unwrap().to_string();
 let app=tauri::Builder::default().any_thread().register_uri_scheme_protocol("tauri",move|ctx,req|{
 let u=url::Url::parse(&req.uri().to_string()).unwrap();let(mime,body)=match u.path(){"/parent"=>("text/html","<html><meta charset='UTF-8'><body><script src='/probe.js'></script></body></html>".to_string()),"/probe.js"=>("text/javascript",script.clone()),"/proof"=>{let value=u.query_pairs().find(|(k,_)|k=="value").unwrap().1.into_owned();*result.lock().unwrap()=Some(serde_json::from_str(&value).unwrap());ctx.app_handle().exit(0);("text/plain","ok".into())},_=>("text/plain","not found".into())};tauri::http::Response::builder().header("Content-Type",format!("{mime}; charset=utf-8")).header("Content-Security-Policy",&csp).body(body.into_bytes()).unwrap()
 }).setup(move|app|{for file in &files{app.asset_protocol_scope().allow_file(file)?;}
 tauri::WebviewWindowBuilder::new(app,"main",tauri::WebviewUrl::External(url::Url::parse("http://tauri.localhost/parent").unwrap())).title("Starling isolated file acceptance").data_directory(profile_path).visible(false).focused(false).build()?;
 let handle=app.handle().clone();std::thread::spawn(move||{std::thread::sleep(std::time::Duration::from_secs(40));handle.exit(1);});Ok(())}).build(context).unwrap();
 let code=app.run_return(|_,_|{});let guard=proof.lock().unwrap();let p=guard.as_ref().expect("native playback proof");std::fs::write(evidence.join("native-webview2-proof.json"),serde_json::to_vec_pretty(p).unwrap()).unwrap();assert_eq!(code,0);assert!(p.get("error").is_none(),"{p}");assert_eq!(p["deniedStatus"],403);assert_eq!(p["results"].as_array().unwrap().len(),2);
 for r in p["results"].as_array().unwrap(){assert_eq!(r["rangeStatus"],206);assert_eq!(r["rangeBytes"],16);assert_eq!(r["advanced"],true);assert_eq!(r["seeked"],true);assert!(r["duration"].as_f64().unwrap()>0.);}
 println!("NATIVE_DESKTOP_VIDEO_PASS videos=2 range=206 playback=true seek=true unauthorized=403 host_started=false");
}
