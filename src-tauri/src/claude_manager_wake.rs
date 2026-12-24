//! Owner-authorized recovery of a Desktop-reclaimed manager. No prompt, native
//! import, governor patch, receipt acknowledgement or model invocation here.
use crate::host_application::RouterCore;
use chrono::{Local, NaiveDateTime, TimeZone};
use std::{fs::File, io::{Read,Seek,SeekFrom}, path::Path};

fn uri(local:&str)->Option<String>{
    let id=local.strip_prefix("local_")?;
    (uuid::Uuid::parse_str(id).ok()?.to_string()==id).then(||format!("claude://code/continue?session={local}"))
}

fn tail(path:&Path)->Option<String>{
    let mut f=File::open(path).ok()?;let size=f.metadata().ok()?.len();
    let start=size.saturating_sub(1024*1024);f.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes=Vec::new();f.take(1024*1024).read_to_end(&mut bytes).ok()?;
    let value=String::from_utf8_lossy(&bytes);
    Some(if start>0 {value.split_once('\n')?.1.to_owned()}else{value.into_owned()})
}

// Evidence must belong to this exact offline epoch. Unknown pause/stop reasons,
// later activation and ambiguous local timestamps all fail closed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReclaimKind {
    GovernorEvict,
    AutoUpdateStop,
    Blocked,
}

fn contains_exact_token(line: &str, needle: &str) -> bool {
    let mut offset = 0;
    while let Some(pos) = line[offset..].find(needle) {
        let end = offset + pos + needle.len();
        let right_ok = line.as_bytes().get(end).is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_'));
        if right_ok {
            return true;
        }
        offset += pos + 1;
    }
    false
}

fn parse_line_stamp(line: &str) -> Option<i64> {
    line.get(..19)
        .and_then(|v| NaiveDateTime::parse_from_str(v, "%Y-%m-%d %H:%M:%S").ok())
        .and_then(|v| Local.from_local_datetime(&v).single())
        .map(|v| v.timestamp_millis())
}

fn is_auto_update_trigger(line: &str) -> bool {
    line.contains("[stealth-update] Triggering stealth update")
        || line.contains("Session stop before update")
        || line.contains("CLI exit before update")
}

fn reclaimed(log: &str, local: &str, checked: i64, now: i64) -> bool {
    let pause_marker = format!("[CCD] Pausing session {local} (");
    let evict_marker = format!("{pause_marker}governor_evict)");
    let stop_marker = format!("Stopping session {local}");
    let wake = format!("Warming up session {local}");
    let warming = format!("[CCD] Warming session {local}");
    let mut latest: Option<(i64, ReclaimKind)> = None;
    let mut last_auto_update: Option<i64> = None;
    for line in log.lines() {
        if is_auto_update_trigger(line) {
            if let Some(stamp) = parse_line_stamp(line) {
                if last_auto_update.is_none_or(|old| stamp >= old) {
                    last_auto_update = Some(stamp);
                }
            }
            continue;
        }
        let is_pause = line.contains(&pause_marker);
        let is_stop = contains_exact_token(line, &stop_marker);
        let is_wake = contains_exact_token(line, &wake) || contains_exact_token(line, &warming);
        if !(is_pause || is_stop || is_wake) {
            continue;
        }
        let Some(stamp) = parse_line_stamp(line) else {
            return false;
        };
        let kind = if is_pause && line.contains(&evict_marker) {
            ReclaimKind::GovernorEvict
        } else if is_stop && last_auto_update.is_some_and(|u| stamp >= u && stamp - u <= 30_000) {
            ReclaimKind::AutoUpdateStop
        } else {
            ReclaimKind::Blocked
        };
        if latest.is_none_or(|(old, _)| stamp >= old) {
            latest = Some((stamp, kind));
        }
    }
    match latest {
        Some((stamp, ReclaimKind::GovernorEvict)) => {
            (checked - stamp).abs() <= 15_000 && stamp <= now && now - stamp <= 6 * 3_600_000
        }
        Some((stamp, ReclaimKind::AutoUpdateStop)) => {
            (checked - stamp).abs() <= 15_000 && stamp <= now
        }
        _ => false,
    }
}

#[cfg(windows)]
fn desktop_running()->bool{
    use windows::Win32::{Foundation::{CloseHandle,INVALID_HANDLE_VALUE},System::{Diagnostics::ToolHelp::{CreateToolhelp32Snapshot,Process32FirstW,Process32NextW,PROCESSENTRY32W,TH32CS_SNAPPROCESS},Threading::{OpenProcess,QueryFullProcessImageNameW,PROCESS_NAME_WIN32,PROCESS_QUERY_LIMITED_INFORMATION}}};
    unsafe{
        let Ok(snapshot)=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0)else{return false};
        if snapshot==INVALID_HANDLE_VALUE{return false}
        let mut entry=PROCESSENTRY32W{dwSize:std::mem::size_of::<PROCESSENTRY32W>() as u32,..Default::default()};
        let mut more=Process32FirstW(snapshot,&mut entry).is_ok();let mut found=false;
        while more {
            let end=entry.szExeFile.iter().position(|v|*v==0).unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case("claude.exe"){
                if let Ok(handle)=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,false,entry.th32ProcessID){
                    let mut buffer=[0u16;32768];let mut size=buffer.len() as u32;
                    if QueryFullProcessImageNameW(handle,PROCESS_NAME_WIN32,windows::core::PWSTR(buffer.as_mut_ptr()),&mut size).is_ok(){
                        let path=std::path::PathBuf::from(String::from_utf16_lossy(&buffer[..size as usize]));
                        found=path.parent().is_some_and(|p|p.join("resources/app.asar").is_file());
                    }
                    let _=CloseHandle(handle);
                }
            }
            if found{break}more=Process32NextW(snapshot,&mut entry).is_ok();
        }
        let _=CloseHandle(snapshot);found
    }
}
#[cfg(windows)]
fn open(target:&str)->bool{
    use windows::{core::PCWSTR,Win32::UI::{Shell::ShellExecuteW,WindowsAndMessaging::SW_SHOWNORMAL}};
    let target:Vec<u16>=target.encode_utf16().chain(Some(0)).collect();
    // Native continue selects an existing unarchived Desktop local ID. A shell
    // success is merely an open request; only a new plugin lease proves recovery.
    unsafe{ShellExecuteW(None,PCWSTR::null(),PCWSTR(target.as_ptr()),PCWSTR::null(),PCWSTR::null(),SW_SHOWNORMAL).0 as isize>32}
}

fn unavailable(core:&RouterCore,row:&serde_json::Value,at:i64,reason:&str)->Result<(),String>{
 let key=format!("claude-reopen-unavailable:{}:{}",row["receiverId"],row["checkedAt"]);
 let text="总管理不在线：无法确认并重新打开原 Claude 会话，原通知尚未确认。请在 Claude 桌面检查原会话；未重发原消息。";
 if core.store.patrol_alert_once(&key,at,&serde_json::json!({"at":at,"kind":"CLAUDE_MANAGER_REOPEN_UNAVAILABLE","receiverId":row["receiverId"],"reason":reason,"line":text}))?{
  #[cfg(not(test))] let _=crate::watch_notifications::show_patrol_and_push("Starling 总管理不在线",text,&key);
 }
 Ok(())
}
pub(crate) fn tick(core:&RouterCore)->Result<(),String>{
    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|"CLAUDE_WAKE_CLOCK")?.as_millis() as i64;
    core.store.reconcile_claude_manager_wakes(now)?;
    for row in core.store.claude_manager_wake_settings()?["attempts"].as_array().into_iter().flatten().filter(|r|r["status"]=="WAKE_FAILED_NOT_ONLINE"){
        let key=format!("claude-wake-offline:{}:{}",row["receiverId"],row["checkedAt"]);
        let text="总管理不在线：已请求重新打开原会话三次，仍没有激活后的新心跳和原通知确认。请在 Claude 桌面检查原会话；原通知未重发。";
        if core.store.patrol_alert_once(&key,now,&serde_json::json!({"at":now,"kind":"CLAUDE_MANAGER_OFFLINE","receiverId":row["receiverId"],"line":text}))?{
            #[cfg(not(test))] let _=crate::watch_notifications::show_patrol_and_push("Starling 总管理不在线",text,&key);
        }
    }
    let candidates=core.store.claude_manager_wake_candidates(now)?;
    if candidates.is_empty(){return Ok(())}
    #[cfg(not(windows))] {return Ok(())}
    #[cfg(windows)] {
        if !desktop_running(){for row in &candidates{unavailable(core,row,now,"CLAUDE_DESKTOP_NOT_RUNNING")?;}return Ok(())}
        let Some(root)=std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)else{for row in &candidates{unavailable(core,row,now,"CLAUDE_DESKTOP_LOG_ROOT_UNAVAILABLE")?;}return Ok(())};
        let log=root.join("Claude/logs");
        let text=["main2.log","main1.log","main.log"].into_iter().filter_map(|n|tail(&log.join(n))).collect::<Vec<_>>().join("\n");
        for row in candidates {
            let Some(native)=row["receiverId"].as_str().and_then(|v|v.strip_prefix("claude_code:"))else{continue};
            let Some(cwd)=row["cwd"].as_str()else{continue};
            let Some(local)=crate::claude_code_desktop::activation_local_id(native,cwd)else{unavailable(core,&row,now,"CLAUDE_REOPEN_EXACT_LOCAL_ID_UNAVAILABLE")?;continue};
            let Some(target)=uri(&local)else{unavailable(core,&row,now,"CLAUDE_REOPEN_URI_UNAVAILABLE")?;continue};
            if !reclaimed(&text,&local,row["checkedAt"].as_i64().unwrap_or(0),now){unavailable(core,&row,now,"CLAUDE_AUTOMATIC_RECLAIM_UNPROVEN_NO_ACTIVATION")?;continue}
            if !core.store.claim_claude_manager_wake(&row,now)?{continue}
            let result=if open(&target){"OPEN_REQUESTED"}else{"LAUNCH_FAILED"};
            core.store.finish_claude_manager_wake(&row,result)?;
            break;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn resume_1222_reopen_unavailable_is_visible_once_without_forging_activation_or_delivery(){
        use std::sync::{Arc,Mutex};let dir=tempfile::tempdir().unwrap();let core=RouterCore{store:Arc::new(crate::RouterStore::open_at(dir.path().join("router.db")).unwrap()),session:Arc::new(Mutex::new(Default::default()))};
        let row=serde_json::json!({"receiverId":"claude_code:test-only","checkedAt":100});
        unavailable(&core,&row,200,"CLAUDE_AUTOMATIC_RECLAIM_UNPROVEN_NO_ACTIVATION").unwrap();unavailable(&core,&row,300,"CLAUDE_AUTOMATIC_RECLAIM_UNPROVEN_NO_ACTIVATION").unwrap();
        let history=core.store.patrol_history(true).unwrap();let alerts:Vec<_>=history.iter().filter(|v|v["kind"]=="CLAUDE_MANAGER_REOPEN_UNAVAILABLE").collect();assert_eq!(alerts.len(),1);assert!(alerts[0]["line"].as_str().unwrap().contains("总管理不在线"));assert!(core.store.claude_manager_wake_settings().unwrap()["attempts"].as_array().unwrap().is_empty());
    }
    /// Explicit owner-authorized native acceptance only. Read the real store,
    /// exercise production activation against a minimal isolated snapshot, then
    /// observe the real original lease/notice. Never inserts into the live store.
    #[test]#[ignore]
    fn native_recover_original_manager_without_prompt(){
        use rusqlite::{Connection,OpenFlags,params};use serde_json::json;use std::sync::{Arc,Mutex};
        let native=std::env::var("AGBRIO_WAKE_NATIVE_ID").expect("explicit acceptance native UUID required");
        assert!(uuid::Uuid::parse_str(&native).is_ok());
        let path=std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("AIWorkRouter/data/router.db");
        let live=Connection::open_with_flags(&path,OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let at=chrono::Utc::now().timestamp_millis();
        let (zone,cwd,checked,lease,instance,notice):(String,String,i64,i64,String,String)=live.query_row("SELECT z.id,cs.cwd,cs.checked_at,cs.lease_until,cs.instance_id,n.id FROM management_zones z JOIN claude_sessions cs ON z.manager_id='claude_code:'||cs.session_id JOIN claude_connections a ON a.id=cs.connection_id JOIN claude_codex_subscriptions s ON s.receiver_sid=cs.session_id AND s.receiver_provider='CLAUDE_CODE' AND s.management_zone_id=z.id JOIN claude_codex_notices n ON n.subscription_id=s.id WHERE cs.session_id=?1 AND cs.lease_until<?2 AND a.revoked_at IS NULL AND a.expires_at>?2 AND s.status='ACTIVE' AND s.expires_at>?2 AND n.status='READY' AND NOT EXISTS(SELECT 1 FROM claude_codex_notices u JOIN claude_codex_subscriptions us ON us.id=u.subscription_id WHERE us.receiver_sid=cs.session_id AND us.status='ACTIVE' AND u.status='UNKNOWN') ORDER BY n.created_at DESC LIMIT 1",params![native,at],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).expect("exact current manager must be offline with an original READY notice and no UNKNOWN");
        assert!(lease<=at);
        let dir=tempfile::tempdir().unwrap();let test_path=dir.path().join("snapshot.db");
        let store=Arc::new(router_core::store::RouterStore::open_at(&test_path).unwrap());
        let c=Connection::open(&test_path).unwrap();
        c.execute("INSERT INTO claude_connections VALUES('snapshot','hash',?1,NULL)",[at+600000]).unwrap();
        c.execute("INSERT INTO claude_sessions(session_id,connection_id,instance_id,sequence,cwd,version,state,checked_at,lease_until) VALUES(?1,'snapshot',?2,1,?3,'snapshot','SESSION_END',?4,?5)",params![native,instance,cwd,checked,lease]).unwrap();
        c.execute("INSERT INTO management_zones(id,name,manager_id,created_at,updated_at) VALUES(?1,'Snapshot',?2,1,1)",params![zone,format!("claude_code:{native}")]).unwrap();
        c.execute("INSERT INTO claude_codex_subscriptions(id,receiver_sid,receiver_cwd,thread_id,generation,source_cwd,anchor_turn,mode,expires_at,created_at,management_zone_id) VALUES('snapshot',?1,?2,'source',1,?2,'turn','TASK',?3,1,?4)",params![native,cwd,at+600000,zone]).unwrap();
        c.execute("INSERT INTO claude_codex_notices(id,subscription_id,turn_id,kind,source_state,text,created_at) VALUES(?1,'snapshot','turn','TURN_RESULT','completed','Snapshot only; never submitted',1)",[&notice]).unwrap();drop(c);
        store.set_claude_manager_wake(true).unwrap();
        *crate::claude_code_desktop::TEST_ROOTS.lock().unwrap()=crate::claude_code_desktop::data_roots();
        let core=RouterCore{store,session:Arc::new(Mutex::new(Default::default()))};
        tick(&core).unwrap();*crate::claude_code_desktop::TEST_ROOTS.lock().unwrap()=vec![];
        let attempts=core.store.claude_manager_wake_settings().unwrap();assert_eq!(attempts["attempts"][0]["status"],"OPEN_REQUESTED","{attempts}");
        let until=std::time::Instant::now()+std::time::Duration::from_secs(30);
        let mut restored=false;let mut after_instance=instance.clone();let mut status=String::new();
        while std::time::Instant::now()<until{
            let row:(String,i64,i64)=live.query_row("SELECT instance_id,checked_at,lease_until FROM claude_sessions WHERE session_id=?1",[&native],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
            restored=row.0!=instance&&row.1>checked&&row.2>chrono::Utc::now().timestamp_millis();after_instance=row.0;
            status=live.query_row("SELECT status FROM claude_codex_notices WHERE id=?1",[&notice],|r|r.get(0)).unwrap();
            if restored&&status=="DELIVERED"{break}std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let result=json!({"nativeId":native,"zoneId":zone,"noticeId":notice,"beforeInstance":instance,"afterInstance":after_instance,"nativeLeaseRestored":restored,"originalNoticeStatus":status,"promptSentByTest":false,"hostRestarted":false,"productionTick":true});
        std::fs::write(std::env::var("AGBRIO_WAKE_PROOF_PATH").unwrap(),serde_json::to_vec_pretty(&result).unwrap()).unwrap();assert!(restored,"{result}");
    }
    #[test]fn automatic_update_shutdown_requires_exact_epoch_and_never_overrides_manual_stop(){
        let local="local_exact";
        let stamp=Local.from_local_datetime(&NaiveDateTime::parse_from_str("2026-12-18 03:27:08","%Y-%m-%d %H:%M:%S").unwrap()).single().unwrap().timestamp_millis();
        let log=format!("2026-12-18 03:27:08 [info] [stealth-update] Triggering stealth update after idle timeout\n2026-12-18 03:27:08 [info] Stopping session {local}");
        assert!(reclaimed(&log,local,stamp,stamp+60_000),"an automatic Desktop update must recover the original manager");
        assert!(reclaimed(&log,local,stamp,stamp+9*3_600_000),"a delayed check does not turn an automatic update into a manual stop");
        assert!(!reclaimed(&log.replace("[stealth-update] Triggering stealth update after idle timeout","ordinary stop"),local,stamp,stamp+60_000));
        assert!(!reclaimed(&log.replace("local_exact","local_other"),local,stamp,stamp+60_000));
        assert!(!reclaimed(&log,local,stamp+60_000,stamp+120_000),"another offline epoch is not authorized");
        for later in [format!("{log}\n2026-12-18 03:28:08 [info] Stopping session {local}"),format!("{log}\n2026-12-18 03:28:08 [info] [WarmLifecycle:session] Warming up session {local}")]{assert!(!reclaimed(&later,local,stamp,stamp+120_000));}
    }
    #[test]fn activation_never_uses_last_or_imports(){assert!(uri("last").is_none());assert!(uri("local_bad&session=last").is_none());assert_eq!(uri("local_c539be87-b5a5-472a-9a8e-d55975a62f7c").unwrap(),"claude://code/continue?session=local_c539be87-b5a5-472a-9a8e-d55975a62f7c");}
    #[test]fn only_matching_governor_epoch_is_recoverable(){
        let local="local_exact";let stamp=Local.from_local_datetime(&NaiveDateTime::parse_from_str("2026-11-30 22:17:20","%Y-%m-%d %H:%M:%S").unwrap()).single().unwrap().timestamp_millis();
        let log=format!("2026-11-30 22:17:20 [info] [CCD] Pausing session {local} (governor_evict)");
        assert!(reclaimed(&log,local,stamp+1000,stamp+60000));
        for invalid in [log.replace("governor_evict","user_pause"),log.replace("local_exact","local_other"),format!("{log}\n2026-11-30 22:18:20 [info] [WarmLifecycle:session] Warming up session {local}")]{assert!(!reclaimed(&invalid,local,stamp+1000,stamp+60000));}
        assert!(!reclaimed(&log,local,stamp+60_000,stamp+60_000));assert!(!reclaimed(&log,local,stamp,stamp+7*3_600_000));
    }
}
