//! Resident Router Host services shared by desktop IPC and authenticated HTTP.
//! This module has no Tauri handle/window/protocol dependency. Desktop lifecycle
//! observations are presentation DTOs; service clones share the same resources.
#[cfg(debug_assertions)]
use crate::HostLifecycleObservation;
use crate::{mobile_http, HostEnvironmentStatus, RouterCore};
use std::sync::{Arc, Mutex};

/// Resident service resources. A hidden dashboard has no bearing on Core,
/// persistence, adapters, or the loopback listener.
#[derive(Clone)]
pub(crate) struct HostRuntime {
    runtime: Arc<tokio::runtime::Runtime>,
    instance:Arc<String>,
    pub(crate) web:Arc<crate::web_availability::Watchdog>,
    shared_stop:Arc<std::sync::atomic::AtomicBool>,
    shared_worker:Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
    patrol_worker:Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
    setup_worker:Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
    events_worker:Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
    pub(crate) hosted_child:Arc<Mutex<Option<std::process::Child>>>,
    /// Serializes only exact Host browser operations, preventing concurrent
    /// reads/opens from creating competing Router-owned tabs or roots.
    pub(super) exact_host_operation: Arc<Mutex<()>>,
    mobile: Arc<Mutex<Option<mobile_http::MobileHttpHandle>>>,
    mobile_config:Arc<Mutex<Option<mobile_http::MobileHttpConfig>>>,
    #[cfg(test)] pub(crate) test_web_auth:Arc<Mutex<Option<Arc<crate::web_auth::WebAuth>>>>,
    pub(crate) mobile_probe:Arc<Mutex<Option<crate::mobile_connection::ProbeGrant>>>,
    mobile_detail: Arc<Mutex<String>>,
    #[cfg(debug_assertions)]
    pub(super) lifecycle: Arc<Mutex<HostLifecycleObservation>>,
    #[cfg(debug_assertions)]
    pub(super) tray_quit_enabled: Arc<Mutex<Option<bool>>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RouterStore, Session};
    use std::collections::HashMap;

    #[test]
    fn failed_local_listener_recovers_using_the_same_host_store_and_identity() {
        let directory=tempfile::tempdir().unwrap();std::fs::write(directory.path().join("index.html"),"recovery-shell").unwrap();
        let core=RouterCore{store:Arc::new(RouterStore::open_at(directory.path().join("router.db")).unwrap()),session:Arc::new(Mutex::new(Session::default())),};
        let host=HostRuntime::default();let mut config=mobile_http::MobileHttpConfig::controlled_host_acceptance(directory.path().into());config.port=0;
        host.ensure_mobile(core.clone(),config.clone());let first=host.mobile.lock().unwrap().as_ref().unwrap().address;
        let client=reqwest::blocking::Client::new();let verify=|address|client.get(format!("http://{address}/v1/mobile/auth/session")).header("host","router.local.test").send().unwrap();
        let first_reply=verify(first);assert_eq!(first_reply.headers()["x-aiwr-host-instance"],host.instance_id());
        host.ensure_mobile(core.clone(),config.clone());assert_eq!(host.mobile.lock().unwrap().as_ref().unwrap().address,first);
        host.mobile.lock().unwrap().as_ref().unwrap().task.abort();std::thread::sleep(std::time::Duration::from_millis(20));
        host.ensure_mobile(core.clone(),config);let next=host.mobile.lock().unwrap().as_ref().unwrap().address;assert_eq!(verify(next).headers()["x-aiwr-host-instance"],host.instance_id());assert!(core.session.lock().unwrap().adapter.is_none());
        host.shutdown(&core);assert!(client.get(format!("http://{next}/mobile")).send().is_err());
    }

    #[test]
    fn mobile_host_starts_and_stops_without_a_tauri_window_or_handle() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("index.html"), "headless-host-fixture").unwrap();
        let core = RouterCore {
            
            store: Arc::new(RouterStore::open_at(directory.path().join("router.db")).unwrap()),
            session: Arc::new(Mutex::new(Session::default())),
        };
        let host = HostRuntime::default();
        let clone = host.clone();
        assert!(Arc::ptr_eq(&host.mobile, &clone.mobile));
        assert!(Arc::ptr_eq(
            &host.exact_host_operation,
            &clone.exact_host_operation
        ));
        let mut config =
            mobile_http::MobileHttpConfig::controlled_host_acceptance(directory.path().into());
        config.port = 0;
        let handle = host
            .runtime
            .block_on(mobile_http::start(core.clone(), config, clone))
            .unwrap();
        assert!(handle.address.ip().is_loopback());
        let origin = format!("http://{}", handle.address);
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(3))
            .build()
            .unwrap();
        let page = client.get(format!("{origin}/mobile")).send().unwrap();
        assert_eq!(page.status(), reqwest::StatusCode::OK);
        assert_eq!(page.text().unwrap(), "headless-host-fixture");
        let protected = client
            .get(format!("{origin}/v1/mobile/workstreams"))
            .header("host", "router.local.test")
            .send()
            .unwrap();
        assert_eq!(protected.status(), reqwest::StatusCode::UNAUTHORIZED);
        // No JWT bypass, second Store or provider process is introduced by startup.
        assert!(core.session.lock().unwrap().adapter.is_none());
        host.runtime.block_on(handle.shutdown());
        assert!(client.get(format!("{origin}/mobile")).send().is_err());
    }
}

impl Default for HostRuntime {
    fn default() -> Self {
        Self {
            hosted_child:Default::default(),
            runtime: Arc::new(
                tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                    .expect("Router Host Tokio runtime"),
            ),
            instance:Arc::new(uuid::Uuid::new_v4().to_string()),
            web:Default::default(),
            patrol_worker:Default::default(),
            shared_stop:Default::default(),shared_worker:Default::default(),setup_worker:Default::default(),events_worker:Default::default(),
            exact_host_operation: Default::default(),
            mobile: Default::default(),mobile_config:Default::default(),mobile_probe:Default::default(),
            #[cfg(test)] test_web_auth:Default::default(),
            mobile_detail: Default::default(),
            #[cfg(debug_assertions)]
            lifecycle: Default::default(),
            #[cfg(debug_assertions)]
            tray_quit_enabled: Default::default(),
        }
    }
}

fn sleep_stop(stop: &std::sync::atomic::AtomicBool, secs: u64) -> bool {
    let steps = secs.saturating_mul(2).max(1);
    for _ in 0..steps {
        if stop.load(std::sync::atomic::Ordering::Acquire) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    stop.load(std::sync::atomic::Ordering::Acquire)
}

impl HostRuntime {
    pub(crate) fn start_patrol(&self,core:RouterCore){
        let Ok(mut worker)=self.patrol_worker.lock()else{return;};if worker.is_some(){return;}
        let stop=self.shared_stop.clone();*worker=Some(std::thread::spawn(move||{while !stop.load(std::sync::atomic::Ordering::Acquire){crate::patrol::tick(&core);if sleep_stop(&stop, 5){return;}}}));
    }

    pub(crate) fn start_shared_reconnection(&self,core:RouterCore,sink:Arc<dyn router_core::events::EventSink>){
        let Ok(mut worker)=self.shared_worker.lock()else{return;};if worker.is_some(){return;}
        let stop=self.shared_stop.clone();*worker=Some(std::thread::spawn(move||{
            let mut delay: u64=5;while !stop.load(std::sync::atomic::Ordering::Acquire){
                if sleep_stop(&stop, delay){return;}
                crate::local_safety::maintain(&core);
                #[cfg(windows)]crate::codex_light::retirement::advance();
                if !crate::codex_light::enabled(){delay=5;continue;}
                let disconnected=core.session.lock().is_ok_and(|s|!s.connecting&&!s.codex_adapter_borrowed&&s.adapter.as_ref().is_none_or(|a|a.is_closed()));
                if disconnected{crate::host_application::connect_codex_for_resident_host(sink.clone(),&core);delay=(delay*2).min(60);}else{delay=5;}
            }
        }));
    }
    pub(crate) fn start_event_delivery(&self,core:RouterCore){
        let Ok(mut worker)=self.events_worker.lock()else{return;};if worker.is_some(){return;}
        let stop=self.shared_stop.clone();let runtime=self.runtime.clone();
        *worker=Some(std::thread::spawn(move||{while !stop.load(std::sync::atomic::Ordering::Acquire){runtime.block_on(async{tokio::join!(crate::assistant_events::dispatch_one(&core),crate::assistant_events::dispatch_one(&core));});if sleep_stop(&stop, 2){return;}}}));
    }
    fn start_setup_requests(&self,core:RouterCore){
        let Ok(mut worker)=self.setup_worker.lock()else{return;};if worker.is_some(){return;}
        let stop=self.shared_stop.clone();let host=self.clone();*worker=Some(std::thread::spawn(move||{
            let journal_interval=std::time::Duration::from_secs(24*60*60);
            let cache_interval=std::time::Duration::from_secs(60);
            let mut journal_maintenance=std::time::Instant::now()-journal_interval;
            let mut cache_maintenance=std::time::Instant::now()-cache_interval;
            while !stop.load(std::sync::atomic::Ordering::Acquire){
                crate::mobile_connection::process_setup_request(&core,&host);crate::hosted_relay::ensure(&host);
                if cache_maintenance.elapsed()>=cache_interval{
                    cache_maintenance=std::time::Instant::now();
                    crate::attachment_cache::maintain(&core);
                }
                if journal_maintenance.elapsed()>=journal_interval{
                    journal_maintenance=std::time::Instant::now();
                    if let Err(error)=core.store.maintain_claude_event_journal(){eprintln!("Claude journal maintenance failed: {error}");}
                }
                if sleep_stop(&stop, 2){return;}
            }
        }));
    }


    pub(crate) fn environment_status(&self) -> HostEnvironmentStatus {
        HostEnvironmentStatus {
            host: "ONLINE".into(),
            mobile: self.mobile_status(),
        }
    }

    pub(crate) fn start_mobile(
        &self,
        core: RouterCore,
        static_dir: std::path::PathBuf,
        _controlled_acceptance: bool,
    ) {
        #[cfg(debug_assertions)]
        let config = if _controlled_acceptance {
            Ok(mobile_http::MobileHttpConfig::controlled_host_acceptance(
                static_dir,
            ))
        } else {
            mobile_http::MobileHttpConfig::from_env(static_dir)
        };
        #[cfg(not(debug_assertions))]
        let config = mobile_http::MobileHttpConfig::from_env(static_dir);
        if let Ok(config)=config {self.ensure_mobile(core.clone(),config.clone());self.web.start(self.clone(),core.clone(),config);self.start_event_delivery(core.clone());self.start_setup_requests(core);}else if let Err(error)=config {if let Ok(mut current)=self.mobile_detail.lock(){*current=format!("UNAVAILABLE: {error}");}}
    }
    pub(crate) fn instance_id(&self)->&str {self.instance.as_str()}
    pub(crate) fn ensure_mobile(&self,core:RouterCore,config:mobile_http::MobileHttpConfig){
        let Ok(mut mobile)=self.mobile.lock() else{return;};
        let same=self.mobile_config.lock().is_ok_and(|c|c.as_ref()==Some(&config));
        if same&&mobile.as_ref().is_some_and(|handle|!handle.is_finished()){return;}
        if let Some(handle)=mobile.take(){self.runtime.block_on(handle.shutdown());}
        if let Ok(mut c)=self.mobile_config.lock(){*c=Some(config.clone());}
        #[cfg(test)] let custom=self.test_web_auth.lock().ok().and_then(|a|a.clone());
        #[cfg(test)] let result=if let Some(auth)=custom{self.runtime.block_on(mobile_http::start_with_web_auth(core,config,self.clone(),auth))}else{self.runtime.block_on(mobile_http::start(core,config,self.clone()))};
        #[cfg(not(test))] let result=self.runtime.block_on(mobile_http::start(core,config,self.clone()));
        match result {
            Ok(handle)=>{if let Ok(mut current)=self.mobile_detail.lock(){*current=format!("AVAILABLE on {}",handle.address);}*mobile=Some(handle);}
            Err(error)=>{if let Ok(mut current)=self.mobile_detail.lock(){*current=format!("UNAVAILABLE: {error}");}}
        }
    }

    pub(crate) fn restart_mobile_listener(&self,core:RouterCore,config:mobile_http::MobileHttpConfig){
        if let Ok(mut mobile)=self.mobile.lock(){if let Some(handle)=mobile.take(){self.runtime.block_on(handle.shutdown());}}
        self.ensure_mobile(core,config);
    }
    pub(crate) fn mobile_configuration(&self)->Option<mobile_http::MobileHttpConfig>{self.mobile_config.lock().ok()?.clone()}
    /// See `OwnerSignIn`: only for a sign-in the owner started in this desktop app.
    pub(crate) fn finish_owner_sign_in(&self,core:&RouterCore,since:u64)->Result<Option<url::Url>,String>{let sign_in=self.mobile.lock().map_err(|_|"ASSISTANT_AUTH_UNAVAILABLE")?.as_ref().map(|h|h.sign_in.clone());sign_in.map_or(Ok(None),|s|s.finish(core,since))}
    pub(crate) fn mobile_address(&self)->Option<std::net::SocketAddr>{self.mobile.lock().ok()?.as_ref().map(|h|h.address)}
    pub(crate) fn verify_mobile_probe(&self,host:&str,nonce:&str)->Result<serde_json::Value,String>{let lock=self.mobile_probe.lock().map_err(|_|"MOBILE_PROBE_INVALID")?;let p=lock.as_ref().ok_or("MOBILE_PROBE_INVALID")?;if p.host!=host||p.nonce!=nonce||p.expires<std::time::Instant::now(){return Err("MOBILE_PROBE_INVALID".into());}Ok(serde_json::json!({"nonce":nonce,"instance":self.instance_id()}))}
    pub(crate) fn mobile_status(&self) -> String {
        self.mobile_detail
            .lock()
            .map(|detail| detail.clone())
            .unwrap_or_else(|_| "UNKNOWN".into())
    }

    pub(crate) fn shutdown(&self, core: &RouterCore) {
        self.shared_stop.store(true,std::sync::atomic::Ordering::Release);
        if let Ok(mut worker)=self.patrol_worker.lock(){if let Some(worker)=worker.take(){let _=worker.join();}}
        if let Ok(mut worker)=self.shared_worker.lock(){if let Some(worker)=worker.take(){let _=worker.join();}}
        if let Ok(mut worker)=self.setup_worker.lock(){if let Some(worker)=worker.take(){let _=worker.join();}}
        if let Ok(mut worker)=self.events_worker.lock(){if let Some(worker)=worker.take(){let _=worker.join();}}
        self.web.stop();
        crate::hosted_relay::stop(self);
        if let Ok(mut mobile) = self.mobile.lock() {
            if let Some(handle) = mobile.take() {
                self.runtime.block_on(handle.shutdown());
            }
        }
        core.shutdown_owned_adapter();
    }
}
