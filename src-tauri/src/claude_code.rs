//! Host seam for the official local Claude Code plugin. Never starts or resumes a Claude model session.
use crate::host_application::RouterCore;
use router_core::store::claude_code::ClaudeIssuer;
use router_core::claude_code::{Event, Session};
use router_core::store::role_bridge::RoleEndpoint;
#[cfg(test)]
#[path="claude_code_tests.rs"]
mod tests;

/// The plugin's own identity. Its MCP neighbour is `starling`, so the two never share a name.
pub(crate) const PLUGIN:&str="starling-agents";
pub(crate) const PLUGIN_ID:&str="starling-agents@starling";
/// Before 0.1.35-rc.285. Claude's own `renames` loses the saved credential, so the new
/// plugin is installed and configured first and this one is then removed.
const EARLIER_PLUGIN_ID:&str="agbrio-bridge@agbrio-observation";
const EARLIER_MARKETPLACE:&str="agbrio-observation";
/// A conversation keeps the plugin it started with until it reloads. The earlier plugin
/// accepts a notice only with its earlier first word.
pub(crate) fn notice_for_plugin(session:&str,mut response:serde_json::Value)->serde_json::Value{
    let renamed=PLUGIN_VERSIONS.get().and_then(|rows|rows.lock().ok()).and_then(|rows|rows.get(session).and_then(|(v,_)|semver::Version::parse(v).ok())).is_some_and(|v|v>=semver::Version::new(0,2,0));
    if !renamed {if let Some(text)=response["notice"]["text"].as_str().and_then(crate::claude_transcript::earlier_wording){response["notice"]["text"]=text.into();}}
    response
}
/// Every unarchived Claude Code conversation on this computer, from all desktop
/// account partitions, plus sessions the plugin registered. A conversation the plugin
/// has not reported yet is `DESKTOP`: selectable by its exact native identity, and
/// observed once it is opened in Claude. Delivery still needs `verified_session`.
pub(crate) fn catalog(core:&RouterCore)->Result<router_core::store::claude_code::Catalog,String>{
    let mut catalog=router_core::claude_code::ClaudeCodeAdapter::new(core.store.as_ref()).sessions()?;
    let names=crate::claude_code_desktop::names(&catalog.sessions);
    for session in &mut catalog.sessions {session.title=names.get(&session.session_id).cloned();}
    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
    let desktop=crate::claude_code_desktop::sessions();
    let listed=|id:&str|desktop.iter().find(|d|d.session_id==id);
    catalog.sessions.retain(|s|s.lease_until>now||!listed(&s.session_id).is_some_and(|d|d.archived));
    // A conversation that began as a desktop "spare" keeps reporting the spare folder;
    // show it under its real project and title. Binding still uses the reported root.
    for s in catalog.sessions.iter_mut().filter(|s|router_core::claude_code::spare_root(&s.cwd)) {
        if let Some(d)=listed(&s.session_id) {s.cwd=d.cwd.clone();if s.title.is_none(){s.title=d.title.clone();}}
    }
    for s in catalog.sessions.iter_mut().filter(|s|s.lease_until<=now) {
        if let Some(d)=listed(&s.session_id).filter(|d|!d.archived) {
            s.state="DESKTOP".into();s.checked_at=s.checked_at.max(d.last_activity);
            if s.title.is_none(){s.title=d.title.clone();}
        }
    }
    for d in desktop.iter().filter(|d|!d.archived) {
        if catalog.sessions.iter().any(|s|s.session_id==d.session_id){continue;}
        catalog.sessions.push(Session{session_id:d.session_id.clone(),instance_id:String::new(),cwd:d.cwd.clone(),version:String::new(),state:"DESKTOP".into(),turn_id:None,checked_at:d.last_activity,lease_until:0,title:d.title.clone(),latest_reply:None});
    }
    for session in &mut catalog.sessions {
        if session.title.as_ref().is_none_or(|title|title.trim().is_empty()) {
            session.title=desktop.iter().find(|d|d.session_id==session.session_id&&!d.archived&&router_core::claude_code::same_root(&d.cwd,&session.cwd)).and_then(|d|d.title.clone())
                .or_else(||crate::claude_titles::title(&session.session_id,&session.cwd));
        }
    }
    Ok(catalog)
}
/// Exact native identity for binding or watching: a live registered session, or an
/// unarchived conversation the Claude desktop app lists.
pub(crate) fn selectable_cwd(core:&RouterCore,external:&str)->Result<String,String>{
    match observed_session(core,external,None) {
        Ok(session)=>Ok(session.cwd),
        Err(error)=>crate::claude_code_desktop::sessions().into_iter().find(|d|d.session_id==external&&!d.archived).map(|d|d.cwd).ok_or(error),
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all="camelCase")]
pub(crate) struct ConnectionResult {pub phase:String,pub writes_enabled:bool,pub authorization:&'static str}
fn connection_result(phase:&str)->ConnectionResult{ConnectionResult{phase:phase.into(),writes_enabled:false,authorization:"PRESERVED"}}
fn compatible_live_publisher(core:&RouterCore,required:&semver::Version)->Result<bool,String>{
    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis()as i64;
    let sessions:Vec<_>=core.store.claude_catalog()?.sessions.into_iter().filter(|s|s.lease_until>now&&s.state!="SESSION_END").collect();
    if sessions.is_empty(){return Ok(false);}
    let Some(versions)=PLUGIN_VERSIONS.get()else{return Ok(false)};let versions=versions.lock().map_err(|_|"CLAUDE_PLUGIN_VERSION_UNCONFIRMED")?;
    Ok(sessions.iter().all(|s|versions.get(&s.session_id).is_some_and(|(v,at)|at.elapsed().as_secs()<90&&semver::Version::parse(v).is_ok_and(|v|v>=*required))))
}

/// Shared explicit desktop and local owner action. No HTTP or delegated invocation.
pub(crate) fn connect(core:&RouterCore,host:&crate::HostRuntime,resources:&std::path::Path,issuer:ClaudeIssuer)->Result<ConnectionResult,String>{
    crate::platform::require_native_desktop()?;

    // Reuse proven registration before discovering or configuring anything.
    let required:serde_json::Value=std::fs::read(resources.join("starling-plugin/.claude-plugin/plugin.json")).ok().and_then(|b|serde_json::from_slice(&b).ok()).ok_or("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED")?;
    let required=required["version"].as_str().and_then(|v|semver::Version::parse(v).ok()).ok_or("CLAUDE_PLUGIN_VERSION_UNCONFIRMED")?;
    if compatible_live_publisher(core,&required)?{return Ok(connection_result("CONNECTED"));}
    static CONFIGURE:std::sync::Mutex<()>=std::sync::Mutex::new(());
    let _guard=CONFIGURE.try_lock().map_err(|_|"CLAUDE_CONNECTION_BUSY")?;
    let executable=crate::claude_code_desktop::engine_at(&crate::claude_code_desktop::engine_roots())?;
    let profile=router_core::platform::user_home().map_err(|_|"CLAUDE_PLUGIN_CACHE_UNAVAILABLE")?;
    connect_admin_as(core,host,resources,&crate::claude_code_desktop::OfficialCli{executable},&profile.join(".claude/plugins/cache"),issuer)
}
/// A loader refusal precedes every hook, including /starling-status. Check both
/// the source and the selected user cache with Desktop's own validator. Do not
/// expose raw CLI output or infer live readiness from valid files.
pub(crate) fn check_plugin(resources:&std::path::Path)->Result<serde_json::Value,String>{
    if !resources.join("starling-plugin/.claude-plugin/plugin.json").is_file(){
        return Err("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED".into());
    }
    let executable=crate::claude_code_desktop::engine_at(&crate::claude_code_desktop::engine_roots())?;
    let profile=std::env::var_os("USERPROFILE").ok_or("CLAUDE_PLUGIN_CACHE_UNAVAILABLE")?;
    check_plugin_at(resources,&crate::claude_code_desktop::OfficialCli{executable},&std::path::PathBuf::from(profile).join(".claude/plugins/cache"))
}
fn check_plugin_at(resources:&std::path::Path,admin:&dyn crate::claude_code_desktop::PluginAdmin,cache:&std::path::Path)->Result<serde_json::Value,String>{
    use serde_json::{json,Value};
    let validate=|dir:&std::path::Path|{
        let version=std::fs::read(dir.join(".claude-plugin/plugin.json")).ok()
            .and_then(|b|serde_json::from_slice::<Value>(&b).ok())
            .filter(|m|m["name"]==PLUGIN)
            .and_then(|m|semver::Version::parse(m["version"].as_str()?).ok());
        let Some(version)=version else{return json!({"state":"INVALID_MANIFEST"})};
        let report=admin.run(&["plugin".into(),"validate".into(),dir.to_string_lossy().into_owned(),"--strict".into(),"--json".into()],None);
        let state=match report{
            Ok(v) if v["success"]==true && v["strict"]==true && v["contents"].as_array().into_iter().flatten()
                .filter(|c|c["type"]=="hooks").flat_map(|c|c["modules"].as_array().into_iter().flatten())
                .any(|m|m["module"]=="./register.mjs" && ["session.start","turn.start","turn.complete","session.end","command.run"]
                    .iter().all(|name|m["hooks"].as_array().into_iter().flatten().filter(|h|h["pattern"]==*name).count()==1))=>"VALIDATED",
            Err(e) if !e.starts_with("CLAUDE_PLUGIN_ADMIN_REFUSED:")=>"UNCONFIRMED",
            _=>"VALIDATION_FAILED"
        };
        json!({"version":version.to_string(),"state":state})
    };
    let package=validate(&resources.join("starling-plugin"));
    let list=admin.run(&["plugin".into(),"list".into(),"--json".into()],None)?;
    let rows=list.as_array().ok_or("CLAUDE_PLUGIN_ADMIN_INVALID_RESULT")?;
    let installed=rows.iter().find(|r|r["id"]==PLUGIN_ID&&r["scope"]=="user");
    let cached=if let Some(row)=installed{
        let root=std::fs::canonicalize(cache).map_err(|_|"CLAUDE_PLUGIN_CACHE_UNAVAILABLE")?;
        let dir=row["installPath"].as_str().and_then(|s|std::fs::canonicalize(s).ok())
            .filter(|d|d.starts_with(&root)&&*d!=root).ok_or("CLAUDE_PLUGIN_CACHE_UNAVAILABLE")?;
        validate(&dir)
    }else{json!({"state":"NOT_INSTALLED"})};
    Ok(json!({"package":package,"cache":cached,"enabled":installed.is_some_and(|r|r["enabled"]==true),
        "configurationChanged":false,"providerMessageSent":false,"liveReadinessVerified":false}))
}

/// Update an already installed bridge only. No install, enable, configuration,
/// token rotation, prompt or reload of a live conversation is permitted here.
pub(crate) fn refresh_plugin_only(resources:&std::path::Path)->Result<serde_json::Value,String>{
    let executable=crate::claude_code_desktop::engine_at(&crate::claude_code_desktop::engine_roots())?;
    let admin=crate::claude_code_desktop::OfficialCli{executable};
    let root=std::path::PathBuf::from(std::env::var_os("USERPROFILE").ok_or("CLAUDE_PLUGIN_CACHE_UNAVAILABLE")?).join(".claude/plugins/cache");
    refresh_plugin_at(resources,&admin,&root)
}
fn refresh_plugin_at(resources:&std::path::Path,admin:&dyn crate::claude_code_desktop::PluginAdmin,cache_root:&std::path::Path)->Result<serde_json::Value,String>{
    let manifest:serde_json::Value=std::fs::read(resources.join("starling-plugin/.claude-plugin/plugin.json")).ok().and_then(|v|serde_json::from_slice(&v).ok()).ok_or("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED")?;
    if manifest["name"]!=PLUGIN{return Err("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED".into())}
    let required=manifest["version"].as_str().and_then(|v|semver::Version::parse(v).ok()).ok_or("CLAUDE_PLUGIN_VERSION_UNCONFIRMED")?;
    let id=PLUGIN_ID;let cache=std::fs::canonicalize(cache_root).map_err(|_|"CLAUDE_PLUGIN_CACHE_UNAVAILABLE")?;
    let args=|v:&[&str]|v.iter().map(|v|v.to_string()).collect::<Vec<_>>();
    for attempt in 0..2{
        let list=admin.run(&args(&["plugin","list","--json"]),None)?;
        let installed=list.as_array().and_then(|rows|rows.iter().find(|r|r["id"]==id&&r["scope"]=="user")).ok_or("CLAUDE_PLUGIN_USER_INSTALL_REQUIRED")?;
        let path=installed["installPath"].as_str().and_then(|p|std::fs::canonicalize(p).ok()).filter(|p|p.starts_with(&cache)).ok_or("CLAUDE_PLUGIN_CACHE_UNAVAILABLE")?;
        let current:serde_json::Value=std::fs::read(path.join(".claude-plugin/plugin.json")).ok().and_then(|v|serde_json::from_slice(&v).ok()).ok_or("CLAUDE_PLUGIN_VERSION_UNCONFIRMED")?;
        if current["name"]!=PLUGIN{return Err("CLAUDE_PLUGIN_VERSION_UNCONFIRMED".into())}
        let version=current["version"].as_str().and_then(|v|semver::Version::parse(v).ok()).ok_or("CLAUDE_PLUGIN_VERSION_UNCONFIRMED")?;
        if version>=required{return Ok(serde_json::json!({"state":"INSTALLED","pluginVersion":version.to_string(),"reloadExistingSessions":true,"configurationChanged":false,"liveSessionsInterrupted":false}))}
        if attempt==0{admin.run(&args(&["plugin","update",id,"--scope","user","--json"]),None)?;}
    }
    Err("CLAUDE_PLUGIN_UPDATE_UNCONFIRMED".into())
}
fn connect_admin_as(core:&RouterCore,host:&crate::HostRuntime,resources:&std::path::Path,admin:&dyn crate::claude_code_desktop::PluginAdmin,cache_root:&std::path::Path,issuer:ClaudeIssuer)->Result<ConnectionResult,String>{
    // The public entry already reuses a proven compatible publisher. A live
    // older publisher must not skip the explicit package-version/update gate.
    let package=resources.join("starling-plugin");
    let manifest:serde_json::Value=std::fs::read(package.join(".claude-plugin/plugin.json")).ok().and_then(|b|serde_json::from_slice(&b).ok()).ok_or("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED")?;
    if manifest["name"]!=PLUGIN||manifest["userConfig"]["token"]["sensitive"]!=true {return Err("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED".into());}
    let required=manifest["version"].as_str().and_then(|v|semver::Version::parse(v).ok()).ok_or("CLAUDE_PLUGIN_VERSION_UNCONFIRMED")?;
    if compatible_live_publisher(core,&required)?{return Ok(connection_result("CONNECTED"));}
    let address=host.mobile_address().filter(|a|a.ip().is_loopback()&&a.port()>0).ok_or("CLAUDE_OBSERVATION_HOST_UNAVAILABLE")?;
    let origin=format!("http://{address}");
    let args=|values:&[&str]|values.iter().map(|s|s.to_string()).collect::<Vec<_>>();
    let id=PLUGIN_ID;
    let mut list=admin.run(&args(&["plugin","list","--json"]),None)?;
    if !list.is_array(){return Err("CLAUDE_PLUGIN_ADMIN_INVALID_RESULT".into());}
    if !list.as_array().unwrap().iter().any(|p|p["id"]==id&&p["scope"]=="user"){
        let path=package.to_string_lossy();
        admin.run(&args(&["plugin","marketplace","add",&path,"--json"]),None)?;
        admin.run(&args(&["plugin","install",id,"--scope","user","--json"]),None)?;
        list=admin.run(&args(&["plugin","list","--json"]),None)?;
    }
    let required=manifest["version"].as_str().and_then(|v|semver::Version::parse(v).ok()).ok_or("CLAUDE_PLUGIN_VERSION_UNCONFIRMED")?;
    let cache=std::fs::canonicalize(cache_root).map_err(|_|"CLAUDE_PLUGIN_CACHE_UNAVAILABLE")?;
    let mut checked=None;
    for attempt in 0..2 {
        let installed=list.as_array().and_then(|a|a.iter().find(|p|p["id"]==id&&p["scope"]=="user")).ok_or("CLAUDE_PLUGIN_USER_INSTALL_REQUIRED")?;
        let path=installed["installPath"].as_str().and_then(|p|std::fs::canonicalize(p).ok()).filter(|p|p.starts_with(&cache)&&p.join(".claude-plugin/plugin.json").is_file()).ok_or("CLAUDE_PLUGIN_CACHE_UNAVAILABLE")?;
        let current:serde_json::Value=std::fs::read(path.join(".claude-plugin/plugin.json")).ok().and_then(|b|serde_json::from_slice(&b).ok()).ok_or("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED")?;
        if current["name"]!=PLUGIN||current["userConfig"]["token"]["sensitive"]!=true{return Err("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED".into());}
        let version=current["version"].as_str().and_then(|v|semver::Version::parse(v).ok()).ok_or("CLAUDE_PLUGIN_VERSION_UNCONFIRMED")?;
        if version<required {
            if attempt==1{return Err("CLAUDE_PLUGIN_UPDATE_REQUIRED".into());}
            admin.run(&args(&["plugin","update",id,"--scope","user","--json"]),None)?;
            list=admin.run(&args(&["plugin","list","--json"]),None)?;
            continue;
        }
        checked=Some((path,installed["enabled"]==true));break;
    }
    let(path,enabled)=checked.ok_or("CLAUDE_PLUGIN_UPDATE_REQUIRED")?;
    if !enabled {
        admin.run(&args(&["plugin","enable",id,"--scope","user","--json"]),None)?;
        let confirmed=admin.run(&args(&["plugin","list","--json"]),None)?;
        if !confirmed.as_array().is_some_and(|rows|rows.iter().any(|p|p["id"]==id&&p["scope"]=="user"&&p["enabled"]==true)){return Err("CLAUDE_PLUGIN_ENABLE_UNCONFIRMED".into());}
    }
    let earlier=list.as_array().is_some_and(|rows|rows.iter().any(is_earlier_plugin));
    let path=path.to_string_lossy();
    let identities=[id,"starling-agents@inline"];
    // Claude 2.1.299+: --plugin-dir shadows the installed identity, so only the inline one uses it.
    let scoped=|identity:&str,rest:&[&str]|{let mut v=if identity==id{vec![]}else{vec!["--plugin-dir".to_string(),path.to_string()]};v.extend(["plugin","configure",identity].iter().chain(rest).map(|s|s.to_string()));v};
    let mut missing_token=false;let mut missing_hosts=Vec::new();let mut same_host=false;
    for identity in identities {
        let config=admin.run(&scoped(identity,&["--json"]),None)?;
        if config["pluginId"]!=identity||!config["configured"].is_array()||!config["unconfigured"].is_array(){return Err("CLAUDE_PLUGIN_ADMIN_INVALID_RESULT".into());}
        if let Some(existing)=config["inputs"]["hostUrl"].as_str().filter(|s|!s.is_empty()) {if existing!=origin {return Err("CLAUDE_PLUGIN_DIFFERENT_HOST".into());}same_host=true;}
        missing_token|=!config["configured"].as_array().unwrap().iter().any(|v|v=="token");
        if !config["configured"].as_array().unwrap().iter().any(|v|v=="hostUrl")||config["inputs"]["hostUrl"].as_str().is_none_or(str::is_empty){missing_hosts.push(identity);}
    }
    // Existing saved credentials remain in their native secure store. Never
    // export them, rotate a valid credential, or claim a live publisher.
    // Only an explicit desktop owner action, with a matching local host and an
    // expired authorization, can replace an otherwise configured credential.
    let renew_expired=same_host&&core.store.claude_connection_needs_renewal()?;
    if !missing_token&&!renew_expired {
        // Repair only the missing non-secret address; never export/copy/rotate
        // a saved native credential merely because hostUrl was absent.
        for identity in missing_hosts {
            let input=serde_json::to_vec(&serde_json::json!({"hostUrl":origin})).map_err(|_|"CLAUDE_CONNECTION_CONFIGURATION_FAILED")?;
            let result=admin.run(&scoped(identity,&["--values-stdin","--json"]),Some(&input))?;
            if result["refused"].is_object()||!result["saved"].as_array().is_some_and(|a|a.iter().any(|v|v=="hostUrl")){return Err("CLAUDE_CONNECTION_CONFIGURATION_FAILED".into());}
            let checked=admin.run(&scoped(identity,&["--json"]),None)?;
            if checked["inputs"]["hostUrl"]!=origin||!checked["configured"].as_array().is_some_and(|a|["hostUrl","token"].iter().all(|k|a.iter().any(|v|v==k))){return Err("CLAUDE_CONNECTION_CONFIGURATION_FAILED".into());}
        }
        if earlier{retire_earlier_plugin(admin)?;}
        return Ok(connection_result("WAITING_SESSION"));
    }
    let pairing=core.store.issue_claude_connection(issuer)?;
    let mut input=serde_json::to_vec(&serde_json::json!({"hostUrl":origin,"token":pairing.token})).map_err(|_|"CLAUDE_CONNECTION_CONFIGURATION_FAILED")?;
    let configured=(||{
        for identity in identities {
            let result=admin.run(&scoped(identity,&["--values-stdin","--json"]),Some(&input))?;
            if result["refused"].is_object()||!result["saved"].as_array().is_some_and(|a|["hostUrl","token"].iter().all(|k|a.iter().any(|v|v==k))){return Err("CLAUDE_CONNECTION_CONFIGURATION_FAILED".to_string());}
            let checked=admin.run(&scoped(identity,&["--json"]),None)?;
            if checked["pluginId"]!=identity||checked["inputs"]["hostUrl"]!=origin||!checked["unconfigured"].as_array().is_some_and(Vec::is_empty)||!checked["configured"].as_array().is_some_and(|a|["hostUrl","token"].iter().all(|k|a.iter().any(|v|v==k))){return Err("CLAUDE_CONNECTION_CONFIGURATION_FAILED".to_string());}
        }
        Ok(ConnectionResult{authorization:if renew_expired{"RENEWED"}else{"ISSUED"},..connection_result("WAITING_SESSION")})
    })();
    input.fill(0);
    if configured.is_err(){let _=core.store.revoke_claude_connection(&pairing.connection_id);}
    let configured=configured?;
    if earlier{retire_earlier_plugin(admin)?;}
    Ok(configured)
}
/// Only after the renamed plugin is installed and configured: a new conversation must load
/// one publisher, not both. Open conversations keep the copy they loaded, and its connection
/// is not revoked.
fn is_earlier_plugin(p:&serde_json::Value)->bool{p["id"]==EARLIER_PLUGIN_ID&&p["scope"]=="user"}
fn retire_earlier_plugin(admin:&dyn crate::claude_code_desktop::PluginAdmin)->Result<(),String>{
    let args=|values:&[&str]|values.iter().map(|s|s.to_string()).collect::<Vec<_>>();
    let present=||Ok::<_,String>(admin.run(&args(&["plugin","list","--json"]),None)?.as_array().ok_or("CLAUDE_PLUGIN_ADMIN_INVALID_RESULT")?.iter().any(is_earlier_plugin));
    let removed=admin.run(&args(&["plugin","uninstall",EARLIER_PLUGIN_ID,"--scope","user","--json"]),None);
    if present()?{return Err(removed.err().unwrap_or_else(||"CLAUDE_EARLIER_PLUGIN_REMAINS".into()));}
    // Its catalog has nothing left to offer; another plugin installed from it keeps it.
    let _=admin.run(&args(&["plugin","marketplace","remove",EARLIER_MARKETPLACE,"--json"]),None);
    Ok(())
}

pub(crate) fn verified_session(core:&RouterCore,external:&str,cwd:Option<&str>)->Result<Session,String> {
    router_core::claude_code::ClaudeCodeAdapter::new(core.store.as_ref()).verify(external,cwd)
}
/// Exact identity for reading and for queuing a delivery; no live plugin lease needed.
pub(crate) fn observed_session(core:&RouterCore,external:&str,cwd:Option<&str>)->Result<Session,String> {
    let mut session=router_core::claude_code::ClaudeCodeAdapter::new(core.store.as_ref()).observe(external,cwd)?;
    // A reader may open a bound conversation outside the resident watch set.
    // Always project its exact native turn, rather than putting an old stored
    // notification below a freshly read transcript. No provider/store write.
    if let Some(status)=crate::claude_transcript::projects_root().and_then(|root|crate::claude_transcript::find(&root,external)).and_then(|path|crate::claude_transcript::status(&path,external)).filter(|s|s.cwd.as_ref().is_some_and(|root|router_core::claude_code::same_root(root,&session.cwd))) {
        let approval=session.state=="WAITING_DECISION"&&session.turn_id.as_deref()==Some(&status.turn);
        session.state=if approval{"WAITING_DECISION".into()}else{status.state.into()};
        session.turn_id=Some(status.turn.clone());
        session.checked_at=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
        session.latest_reply=status.reply.map(|text|router_core::claude_code::CompleteReply{turn_id:status.turn,text,completed_at:status.completed_at.max(1)});
    }
    if core.store.claude_owner_request_pending(external,&session.cwd).unwrap_or(false){session.state="WAITING_DECISION".into();}
    if session.title.as_ref().is_none_or(|title|title.trim().is_empty()) {
        // List projections already merge desktop titles. Avoid scanning every
        // desktop partition again for each observed chat's status poll.
        session.title=crate::claude_titles::title(external,&session.cwd);
    }
    Ok(session)
}
/// The session's own transcript owns state, turn and reply once it exists.
pub(crate) fn transcript_owned(session:&str)->bool {
    crate::claude_transcript::projects_root().and_then(|root|crate::claude_transcript::find(&root,session)).is_some()
}
/// Records a new completed reply for every active Bridge bound to this session.
pub(crate) fn materialize_bound(core:&RouterCore,session:&str)->Result<(),String> {
    for workstream in core.store.active_workstreams()?.into_iter().filter(|w|w.status=="ACTIVE"&&w.trashed_at.is_none()) {
        let bindings=core.store.role_bridge(&workstream.id)?;
        for side in [&bindings.decision,&bindings.execution].into_iter().flatten() {
            if side.endpoint.provider==router_core::claude_code::PROVIDER && side.endpoint.external_id==session {
                if let Err(code)=materialize(core,&workstream.id,side){crate::claude_event_log::record(session,"MATERIALIZE",&code);}
            }
        }
    }
    Ok(())
}

pub(crate) fn materialize(core:&RouterCore,workstream:&str,side:&RoleEndpoint)->Result<(),String> {
    let session=observed_session(core,&side.endpoint.external_id,side.cwd.as_deref())?;
    if session.state!="COMPLETE" {return Err(format!("CLAUDE_REPLY_{}",session.state));}
    let reply=session.latest_reply.ok_or("CLAUDE_COMPLETE_REPLY_UNPROVEN")?;
    let identity=format!("claude_code:{}",reply.turn_id);
    core.store.record_reply_observation(workstream,&side.endpoint.id,Some(&identity),&reply.text,None)?;
    core.store.note_reply_completion(workstream,&side.endpoint.id,&identity,Some(reply.completed_at))?;
    Ok(())
}
pub(crate) fn activity(core:&RouterCore,side:&RoleEndpoint)->crate::role_bridge::RoleActivity {
    let session=observed_session(core,&side.endpoint.external_id,side.cwd.as_deref()).ok();
    let reply=session.as_ref().filter(|s|s.state=="COMPLETE").and_then(|s|s.latest_reply.as_ref());
    let result_observation_id=reply.and_then(|r|core.store.reply_observations_for_workstream(&side.endpoint.workstream_id).ok().and_then(|rows|rows.into_iter().find(|o|o.endpoint_id==side.endpoint.id&&o.assistant_identity.as_deref()==Some(&format!("claude_code:{}",r.turn_id))).map(|o|o.id)));
    let state=session.as_ref().map(|s|match s.state.as_str(){"SESSION_START"=>"UNCONFIRMED","WAITING_DECISION"=>"ACTION_REQUIRED",s=>s}).unwrap_or("UNCONFIRMED");
    let tree=crate::claude_task_tree::read(core,&side.endpoint.external_id,side.cwd.as_deref().unwrap_or_default());
    let state=tree.phase(state);
    crate::role_bridge::RoleActivity {role:side.role.clone(),endpoint_id:side.endpoint.id.clone(),state:state.into(),checked_at:if tree.nodes.is_empty(){session.as_ref().map(|s|s.checked_at as u64).unwrap_or(0)}else{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64},turn_id:session.as_ref().and_then(|s|s.turn_id.clone()),result_observation_id,goal_status:None,turn_active:session.as_ref().is_some_and(|s|matches!(s.state.as_str(),"RUNNING"|"WAITING_DECISION")),latest_turn:None,goal:None,goal_controls:None,task_tree:Some(tree)}
}
pub(crate) fn ingest(core:&RouterCore,token:&str,event:&Event)->Result<bool,String> {
    let adapter=router_core::claude_code::ClaudeCodeAdapter::new(core.store.as_ref());
    // With a transcript, plugin events only prove liveness; the transcript watcher
    // records turns and replies even when the plugin is quiet or an event is lost.
    if transcript_owned(&event.session_id) {return adapter.receive_liveness(token,event);}
    let inserted=adapter.receive(token,event)?;
    if event.kind=="COMPLETE" {
        // An old duplicate acknowledged after a newer turn must not re-read a
        // different current result or block the publisher's serialized queue.
        let current=core.store.claude_session(&event.session_id)?;
        if current.state!="COMPLETE" || current.turn_id!=event.turn_id {return Ok(inserted);}
        materialize_bound(core,&event.session_id)?;
    }
    Ok(inserted)
}

/// Read the already-running listener. Never reparse or rewrite deployment config.
pub(crate) fn setup(core:&RouterCore,host:&crate::HostRuntime,resources:&std::path::Path)->Result<serde_json::Value,String>{
    let plugin=resources.join("starling-plugin");
    if !plugin.join(".claude-plugin/plugin.json").is_file(){return Err("CLAUDE_OBSERVATION_PLUGIN_NOT_PACKAGED".into());}
    let address=host.mobile_address().filter(|a|a.ip().is_loopback()&&a.port()>0).ok_or("CLAUDE_OBSERVATION_HOST_UNAVAILABLE")?;
    let pairing=core.store.create_claude_connection()?;
    Ok(serde_json::json!({"connectionId":pairing.connection_id,"hostUrl":format!("http://{}",address),"token":pairing.token,"pluginDirectory":plugin.to_string_lossy(),"expiresAt":pairing.expires_at,"writesEnabled":false}))
}

// Self-reported version on an authenticated adapter heartbeat; diagnostic only.
static PLUGIN_VERSIONS:std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String,(String,std::time::Instant)>>> =std::sync::OnceLock::new();
pub(crate) fn record_plugin_version(session:&str,version:&str){if version.len()>24||version.split('.').count()!=3||version.split('.').any(|n|n.is_empty()||!n.bytes().all(|b|b.is_ascii_digit())){return;}let Ok(mut rows)=PLUGIN_VERSIONS.get_or_init(Default::default).lock()else{return;};rows.retain(|_,(_,at)|at.elapsed().as_secs()<90);if rows.len()<512||rows.contains_key(session){rows.insert(session.into(),(version.into(),std::time::Instant::now()));}}
pub(crate) fn plugin_versions()->serde_json::Value{let mut versions=std::collections::BTreeMap::<String,usize>::new();if let Ok(rows)=PLUGIN_VERSIONS.get_or_init(Default::default).lock(){for(version,at)in rows.values().filter(|(_,at)|at.elapsed().as_secs()<90){let _=at;*versions.entry(version.clone()).or_default()+=1;}}serde_json::json!({"selfReportedLiveVersions":versions,"requiredForExpandedWaits":"0.1.11","requiredForDurableTaskNotices":"0.1.19","requiredForInlineTaskNotices":"0.1.23","source":"AUTHENTICATED_HEARTBEAT"})}
