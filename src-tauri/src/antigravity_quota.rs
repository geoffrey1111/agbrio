//! Reads immediately return a bounded snapshot and may schedule a low-frequency,
//! low-priority isolated /usage refresh; never a business conversation.
#[path="quota_refresh_policy.rs"]
mod automatic;
use crate::codex_quota::{Quota, Bucket, Window};
use serde_json::{Value, json};
use std::{io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{Mutex, OnceLock}, time::{Duration, Instant}};
use std::time::{SystemTime, UNIX_EPOCH};
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn unavailable(reason: &'static str) -> Quota {
    Quota {
        status: "UNAVAILABLE",
        reason: Some(reason),
        observed_at: now(),
        buckets: vec![],
    }
}
pub(crate) fn project(value: &Value) -> Quota {
    if value["status"] != "SUCCESS"
        || value["command"]["name"] != "usage"
        || value["num_turns"] != 0
        || value["conversation_id"] != ""
    {
        return unavailable("INVALID_USAGE_RESPONSE");
    }
    let Some(groups) = value
        .pointer("/command/data/groups")
        .and_then(Value::as_array)
        .filter(|v| v.len() <= 32)
    else {
        return unavailable("NO_USAGE_WINDOWS");
    };
    let mut buckets = Vec::new();
    for group in groups {
        let Some(name) = group["name"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 100 && !s.chars().any(char::is_control))
        else {
            continue;
        };
        let Some(rows) = group["buckets"].as_array().filter(|v| v.len() <= 8) else {
            continue;
        };
        let mut windows = Vec::new();
        for row in rows {
            let (slot, minutes) = match row["window"].as_str() {
                Some("5h") => ("primary", 300),
                Some("weekly") => ("secondary", 10080),
                _ => continue,
            };
            if row["disabled"] == true {
                continue;
            }
            let Some(fraction) = row["remaining_fraction"]
                .as_f64()
                .filter(|n| n.is_finite() && (0.0..=1.0).contains(n))
            else {
                continue;
            };
            if windows.iter().any(|w: &Window| w.slot == slot) {
                continue;
            }
            let reset = row["reset_time"]
                .as_str()
                .and_then(|s| {
                    time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339)
                        .ok()
                })
                .map(|d| d.unix_timestamp())
                .filter(|n| *n > 0 && *n <= 253402300799);
            windows.push(Window {
                slot: slot.into(),
                used_percent: (1.0 - fraction) * 100.0,
                remaining_percent: fraction * 100.0,
                window_duration_mins: Some(minutes),
                resets_at: reset,
                used_tokens: None,
            });
        }
        windows.sort_by_key(|w| w.window_duration_mins);
        if !windows.is_empty() && !buckets.iter().any(|b: &Bucket| b.id == name) {
            buckets.push(Bucket {
                id: name.into(),
                windows,
            })
        }
    }
    if buckets.is_empty() {
        return unavailable("NO_USAGE_WINDOWS");
    }
    Quota {
        status: "AVAILABLE",
        reason: Some("NATIVE_CLI"),
        observed_at: now(),
        buckets,
    }
}
const MAX_BYTES: u64 = 64 * 1024;
const FRESH_MS: i64 = 300_000;
fn root() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("AIWorkRouter/data"))
}
fn snapshot(path: &Path) -> Quota {
    let result = (|| {
        let file = std::fs::File::open(path).ok()?;
        if !file.metadata().ok()?.is_file() { return None; }
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > MAX_BYTES { return None; }
        let value: Value = serde_json::from_slice(&bytes).ok()?;
        let observed = value["observedAt"].as_i64()?;
        if observed <= 0 || observed > now() + 5_000 || now() - observed > 86_400_000 { return None; }
        let mut quota = project(&value);
        if quota.status != "AVAILABLE" { return None; }
        quota.observed_at = observed;
        if now() - observed > automatic::AUTO_FRESH_MS { quota.reason = Some("CACHED_STALE"); }
        Some(quota)
    })();
    result.unwrap_or_else(|| unavailable("NOT_REFRESHED"))
}
/// No process startup, engine access, credentials, or global lock on this path.
fn read_cached() -> Quota {
    root().map(|p| snapshot(&p.join("antigravity-usage.json")))
        .unwrap_or_else(|| unavailable("NOT_REFRESHED"))
}
/// Read a bounded snapshot immediately. At most one low-priority isolated
/// refresh is admitted per failure cooldown; fresh successes last fifteen minutes.
pub(crate) fn read()->Quota{
 let cached=read_cached();
 static AUTO:OnceLock<Mutex<Option<Instant>>>=OnceLock::new();
 if let Ok(mut previous)=AUTO.get_or_init(||Mutex::new(None)).try_lock(){
  if automatic::due(cached.status=="AVAILABLE",cached.observed_at,now(),previous.as_ref().map(Instant::elapsed)){
   *previous=Some(Instant::now());
   std::thread::spawn(||{let _=refresh();});
  }
 }
 cached
}
fn sanitized(quota: &Quota) -> Value {
    json!({"status":"SUCCESS", "conversation_id":"", "num_turns":0,
        "observedAt":quota.observed_at, "command":{"name":"usage","data":{"groups":
        quota.buckets.iter().map(|b| json!({"name":b.id,"buckets":b.windows.iter().map(|w| {
            let reset = w.resets_at.and_then(|t| time::OffsetDateTime::from_unix_timestamp(t).ok())
                .and_then(|t| t.format(&time::format_description::well_known::Rfc3339).ok());
            json!({"window":if w.slot=="primary" {"5h"} else {"weekly"},
                "remaining_fraction":w.remaining_percent/100.0,"reset_time":reset})
        }).collect::<Vec<_>>()})).collect::<Vec<_>>()}}})
}
fn isolated_command(executable: &Path, profile: &Path) -> Command {
    let mut cmd = Command::new(executable);
    cmd.current_dir(profile).env("USERPROFILE",profile).env("CI","1")
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // Do not change the Host's environment or copy authentication/configuration.
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000 | 0x00004000); // hidden, below normal
    }
    cmd
}
fn output(mut command: Command) -> Result<Vec<u8>, &'static str> {
    let mut child = command.spawn().map_err(|_| "CLI_UNAVAILABLE")?;
    let stdout = child.stdout.take().ok_or("CLI_USAGE_UNAVAILABLE")?;
    let (tx,rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let ok = stdout.take(MAX_BYTES+1).read_to_end(&mut bytes).is_ok() && bytes.len() as u64 <= MAX_BYTES;
        let _ = tx.send(if ok {Some(bytes)} else {None});
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() { return Err("CLI_USAGE_UNAVAILABLE"); }
                return rx.recv_timeout(Duration::from_secs(1)).ok().flatten().ok_or("CLI_USAGE_UNAVAILABLE");
            },
            Ok(None) if started.elapsed() < Duration::from_secs(25) => std::thread::sleep(Duration::from_millis(100)),
            _ => { let _ = child.kill(); let _ = child.wait(); return Err("CLI_USAGE_UNAVAILABLE"); }
        }
    }
}
fn probe(base: &Path) -> Result<Quota, &'static str> {
    let executable = crate::antigravity::executable().map_err(|_| "CLI_UNAVAILABLE")?;
    let profile = base.join("antigravity-quota-profile-v1");
    std::fs::create_dir_all(&profile).map_err(|_| "QUOTA_CACHE_UNAVAILABLE")?;
    // Abort if the isolation root or any existing descendant is a reparse point.
    // Only our empty native profile is used; never visit a business workspace.
    let mut dirs = vec![profile.clone()];
    let mut count = 0;
    while let Some(path) = dirs.pop() {
        count += 1;
        if count > 256 { return Err("QUOTA_PROFILE_UNSAFE"); }
        let meta = std::fs::symlink_metadata(&path).map_err(|_| "QUOTA_PROFILE_UNSAFE")?;
        #[cfg(windows)] {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 { return Err("QUOTA_PROFILE_UNSAFE"); }
        }
        if meta.file_type().is_symlink() { return Err("QUOTA_PROFILE_UNSAFE"); }
        if meta.is_dir() {
            for entry in std::fs::read_dir(path).map_err(|_| "QUOTA_PROFILE_UNSAFE")? {
                dirs.push(entry.map_err(|_| "QUOTA_PROFILE_UNSAFE")?.path());
            }
        }
    }
    // Native preflight is cheap and fail-closed: future discovery changes must
    // not silently reconnect global MCP servers during a quota refresh.
    let mut preflight = isolated_command(&executable,&profile);
    preflight.args(["mcp","list"]);
    let listed = output(preflight)?;
    if String::from_utf8_lossy(&listed).trim() != "No MCP servers configured." {
        return Err("QUOTA_PROFILE_UNSAFE");
    }
    let mut command = isolated_command(&executable,&profile);
    command.args(["--print","/usage","--output-format","json","--print-timeout","20s",
        "--settings",r#"{"disableSlashCommands":false,"historySize":-1}"#,"--log-file"]);
    command.arg(if cfg!(windows) {"NUL"} else {"/dev/null"});
    let bytes = output(command)?;
    let quota = project(&serde_json::from_slice::<Value>(&bytes).map_err(|_| "INVALID_USAGE_RESPONSE")?);
    if quota.status != "AVAILABLE" { return Err("INVALID_USAGE_RESPONSE"); }
    Ok(quota)
}
/// Single-flight, five-minute success cache and one-minute failure cooldown.
/// Concurrent callers return immediately; automatic reads never acquire this lock.
pub(crate) fn refresh() -> Quota {
    static ATTEMPT: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    let Ok(mut attempt) = ATTEMPT.get_or_init(|| Mutex::new(None)).try_lock() else {
        let mut q=read_cached(); q.reason=Some("REFRESH_IN_PROGRESS"); return q;
    };
    let previous = read_cached();
    if previous.status=="AVAILABLE" && now()-previous.observed_at < FRESH_MS { return previous; }
    if attempt.is_some_and(|t| t.elapsed()<Duration::from_secs(60)) {
        let mut q=previous; q.reason=Some("REFRESH_COOLDOWN"); return q;
    }
    *attempt=Some(Instant::now());
    let result = root().ok_or("QUOTA_CACHE_UNAVAILABLE").and_then(|base| {
        let q=probe(&base)?;
        let bytes=serde_json::to_vec(&sanitized(&q)).map_err(|_| "QUOTA_CACHE_UNAVAILABLE")?;
        // A concurrent reader may see a partial write; it fails closed and retains
        // its previous UI reading. Never write raw provider output or credentials.
        std::fs::write(base.join("antigravity-usage.json"),bytes).map_err(|_| "QUOTA_CACHE_UNAVAILABLE")?;
        Ok(q)
    });
    match result {
        Ok(q)=>q,
        Err(reason)=>{let mut q=previous; q.reason=Some(if q.status=="AVAILABLE" {"REFRESH_FAILED"} else {reason}); q}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn sample() -> Value {
        json!({"status":"SUCCESS","conversation_id":"","num_turns":0,"secret":"must not escape","command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"window":"weekly","remaining_fraction":0.87,"reset_time":"2026-12-03T09:41:32Z"},{"window":"5h","remaining_fraction":0.75,"reset_time":"1970-01-01T00:00:00Z"}]}]}}})
    }
    #[test]
    fn sanitized_cache_keeps_real_zero_and_drops_disabled_windows_and_private_fields() {
        let mut v=sample();
        v["command"]["data"]["groups"][0]["buckets"][0]["remaining_fraction"]=json!(0);
        v["command"]["data"]["groups"][0]["buckets"][1]["disabled"]=json!(true);
        let q=project(&v);
        let cached=sanitized(&q);
        assert!(!cached.to_string().contains("secret"));
        let roundtrip=project(&cached);
        assert_eq!(roundtrip.buckets.len(),1);
        assert_eq!(roundtrip.buckets[0].windows.len(),1);
        assert_eq!(roundtrip.buckets[0].windows[0].remaining_percent,0.0);
        assert_eq!(cached["observedAt"],q.observed_at);
    }
    #[test]
    fn automatic_reads_are_bounded_and_do_not_start_native_processes() {
        let dir=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../runtime/quota-test-evidence").join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join("snapshot.json");
        assert_eq!(snapshot(&path).reason,Some("NOT_REFRESHED"));
        let q=project(&sample());
        let mut value=sanitized(&q);
        std::fs::write(&path,serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(snapshot(&path).status,"AVAILABLE");
        value["observedAt"]=json!(now()-FRESH_MS-1000);
        std::fs::write(&path,serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(snapshot(&path).reason,Some("CACHED_STALE"));
        value["observedAt"]=json!(now()+60_000);
        std::fs::write(&path,serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(snapshot(&path).status,"UNAVAILABLE");
        std::fs::write(&path,vec![b' ';MAX_BYTES as usize+1]).unwrap();
        assert_eq!(snapshot(&path).status,"UNAVAILABLE");
        // Retained in ignored runtime evidence; owner cleanup uses exact Move.
    }
    #[test]
    #[ignore = "owner-authorized native quota metadata only; no model turn"]
    fn explicit_isolated_native_usage_refresh() {
        assert_eq!(std::env::var("AGBRIO_READONLY_QUOTA_ACCEPTANCE").as_deref(),Ok("1"));
        let started=Instant::now();
        let q=refresh();
        assert_eq!(q.status,"AVAILABLE","{:?}",q.reason);
        assert!(!q.buckets.is_empty());
        let cached=read();
        assert_eq!(cached.observed_at,q.observed_at);
        let cache_started=Instant::now();
        for _ in 0..100 { assert_eq!(read().observed_at,q.observed_at); }
        let repeated=refresh();
        assert_eq!(repeated.observed_at,q.observed_at);
        println!("QUOTA_CACHE_100_READS_MS={}",cache_started.elapsed().as_millis());
        println!("QUOTA_ISOLATED_NATIVE_PASS groups={} elapsed_ms={} repeat_from_cache=true model_turns=0",q.buckets.len(),started.elapsed().as_millis());
    }
    #[test]
    fn projects_real_fraction_windows_without_tokens_identity_or_epoch_reset() {
        let v = serde_json::to_value(project(&sample())).unwrap();
        assert_eq!(v["status"], "AVAILABLE");
        assert_eq!(v["buckets"][0]["windows"][0]["remainingPercent"], 75.0);
        assert!(v["buckets"][0]["windows"][0]["resetsAt"].is_null());
        assert_eq!(v["buckets"][0]["windows"][1]["windowDurationMins"], 10080);
        assert!(!v.to_string().contains("secret"));
        assert!(!v.to_string().contains("usedTokens"));
    }
    #[test]
    fn rejects_model_results_wrong_commands_invalid_and_disabled_windows() {
        for (key, value) in [
            ("status", json!("ERROR")),
            ("num_turns", json!(1)),
            ("conversation_id", json!("some-business-chat")),
        ] {
            let mut v = sample();
            v[key] = value;
            assert_eq!(project(&v).status, "UNAVAILABLE");
        }
        let mut v = sample();
        v["command"]["name"] = json!("other");
        assert_eq!(project(&v).status, "UNAVAILABLE");
        let mut v = sample();
        let rows = v
            .pointer_mut("/command/data/groups/0/buckets")
            .unwrap()
            .as_array_mut()
            .unwrap();
        rows[0]["remaining_fraction"] = json!(1.5);
        rows[1]["disabled"] = json!(true);
        assert_eq!(project(&v).status, "UNAVAILABLE");
    }
}
