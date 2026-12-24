//! Stalled execution detection (60m notify manager) and guarded auto-recovery
//! (120m stop + confirm stopped + single recovery or existing-queue drain) on
//! the existing Host patrol clock. No extra resident process or thread.
use crate::{host_application::RouterCore, watch_chat::ChatCommand};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    sync::atomic::{AtomicI64, Ordering},
};

pub(crate) const QUIET_NOTIFY_MS: i64 = 60 * 60_000;
pub(crate) const QUIET_RECOVER_MS: i64 = 120 * 60_000;
const STOP_CONFIRM_TIMEOUT_MS: i64 = 60_000;
const TICK_INTERVAL_MS: i64 = 30_000;
const MAX_EXEMPTION_MS: i64 = 24 * 60 * 60_000;
const MAX_AUDIT_EVENTS: usize = 32;
const STATE_KEY: &str = "state";
const EXEMPTIONS_KEY: &str = "exemptions";

pub(crate) const RECOVERY_PROMPT: &str = "【Starling 自动恢复】上一回合超过 2 小时没有任何动静，已被自动停掉。先核对半成品（已产出的文件、后台任务是否还在），等外部任务的那一步单独重跑，接着做原任务；重跑还不出就首行写【卡住】结束本回合。";

static LAST_SCAN_AT: AtomicI64 = AtomicI64::new(0);

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Exemption {
    pub until: i64,
    pub reason: String,
    pub set_at: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TurnTrack {
    pub turn_key: String,
    pub stage: String,
    pub first_observed_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notified_60m_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_requested_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_confirmed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovered_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_reply_id: Option<String>,
    #[serde(default)]
    pub had_queued_before_stop: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ThreadTrack {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<TurnTrack>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_auto_recovery_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_auto_recovery_reply_id: Option<String>,
    #[serde(default)]
    pub awaiting_post_recovery_completion: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_recovery_turn_key: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Document {
    #[serde(default)]
    pub threads: BTreeMap<String, ThreadTrack>,
    #[serde(default)]
    pub events: Vec<Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExemptionsDoc {
    #[serde(default)]
    items: BTreeMap<String, Exemption>,
}

#[derive(Clone, Debug)]
pub(crate) struct ObservedMember {
    pub zone_id: String,
    pub zone_name: String,
    pub manager_id: String,
    pub thread_id: String,
    pub label: String,
    pub generation: i64,
    pub running: bool,
    pub controllable_turn_id: Option<String>,
    pub active_reply_id: Option<String>,
    pub last_native_event_at: Option<i64>,
    pub has_pending_request: bool,
    pub has_unknown_reply: bool,
    pub has_queued_reply: bool,
    pub terminal_state: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RecoveryMode {
    ExistingQueue,
    ResumeGoal,
    SendAuto,
    SkipGoalPolicy(String),
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn stable_uuid(key: &str) -> String {
    let bytes = Sha256::digest(key.as_bytes());
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&bytes[..16]);
    raw[6] = (raw[6] & 0x0f) | 0x40;
    raw[8] = (raw[8] & 0x3f) | 0x80;
    uuid::Uuid::from_bytes(raw).to_string()
}

fn format_utc_hm(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
        .unwrap_or_else(|| ms.to_string())
}

fn load_doc(core: &RouterCore) -> Result<Document, String> {
    match core.store.stalled_runs_read(STATE_KEY)? {
        Some(v) => serde_json::from_value(v).map_err(|_| "STALLED_RUNS_STATE_INVALID".into()),
        None => Ok(Document::default()),
    }
}

fn save_doc(core: &RouterCore, doc: &Document) -> Result<(), String> {
    let v = serde_json::to_value(doc).map_err(|_| "STALLED_RUNS_STATE_INVALID")?;
    core.store.stalled_runs_save(STATE_KEY, &v)
}

fn load_exemptions(core: &RouterCore) -> Result<ExemptionsDoc, String> {
    match core.store.stalled_runs_read(EXEMPTIONS_KEY)? {
        Some(v) => serde_json::from_value(v).map_err(|_| "STALLED_EXEMPTIONS_INVALID".into()),
        None => Ok(ExemptionsDoc::default()),
    }
}

fn save_exemptions(core: &RouterCore, doc: &ExemptionsDoc) -> Result<(), String> {
    let v = serde_json::to_value(doc).map_err(|_| "STALLED_EXEMPTIONS_INVALID")?;
    core.store.stalled_runs_save(EXEMPTIONS_KEY, &v)
}

fn active_exemption(exemptions: &ExemptionsDoc, thread_id: &str, at: i64) -> Option<Exemption> {
    exemptions
        .items
        .get(thread_id)
        .filter(|e| e.until > at)
        .cloned()
}

fn push_event(events: &mut Vec<Value>, event: Value) {
    events.push(event);
    if events.len() > MAX_AUDIT_EVENTS {
        let drop_n = events.len() - MAX_AUDIT_EVENTS;
        events.drain(0..drop_n);
    }
}

fn parse_until_ms(value: &Value, at: i64) -> Result<i64, String> {
    if let Some(ms) = value.as_i64() {
        return Ok(ms);
    }
    if let Some(s) = value.as_str() {
        let trimmed = s.trim();
        if let Ok(ms) = trimmed.parse::<i64>() {
            return Ok(ms);
        }
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
            return Ok(dt.timestamp_millis());
        }
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M") {
            if let Some(local) = chrono::Local::now().offset().clone().from_local_datetime(&naive).single() {
                return Ok(local.timestamp_millis());
            }
        }
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S") {
            if let Some(local) = chrono::Local::now().offset().clone().from_local_datetime(&naive).single() {
                return Ok(local.timestamp_millis());
            }
        }
        let _ = at;
    }
    Err("STALL_EXEMPTION_UNTIL_INVALID".into())
}

use chrono::TimeZone;

pub(crate) fn set_exemption(core: &RouterCore, input: Value) -> Result<Value, String> {
    let thread_id = input["threadId"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 256)
        .ok_or("STALL_EXEMPTION_THREAD_REQUIRED")?
        .to_string();
    core.store.codex_chat_context(&thread_id)?;
    let clear = input["clear"].as_bool().unwrap_or(false);
    let at = now();
    let mut exemptions = load_exemptions(core)?;
    // Prune already-expired entries opportunistically on write.
    exemptions.items.retain(|_, e| e.until > at);
    if clear {
        let removed = exemptions.items.remove(&thread_id).is_some();
        save_exemptions(core, &exemptions)?;
        return Ok(json!({
            "threadId": thread_id,
            "cleared": true,
            "hadExemption": removed,
            "exemption": Value::Null
        }));
    }
    let until = if let Some(mins) = input["minutes"].as_i64() {
        if !(1..=1440).contains(&mins) {
            return Err("STALL_EXEMPTION_MINUTES_OUT_OF_RANGE".into());
        }
        at.saturating_add(mins * 60_000)
    } else if !input["until"].is_null() {
        let parsed = parse_until_ms(&input["until"], at)?;
        if parsed <= at || parsed - at > MAX_EXEMPTION_MS {
            return Err("STALL_EXEMPTION_WINDOW_INVALID".into());
        }
        parsed
    } else {
        return Err("STALL_EXEMPTION_UNTIL_OR_MINUTES_REQUIRED".into());
    };
    let reason = input["reason"]
        .as_str()
        .unwrap_or("登记长耗时无输出任务")
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect::<String>();
    let reason = if reason.is_empty() {
        "登记长耗时无输出任务".to_string()
    } else {
        reason
    };
    let ex = Exemption {
        until,
        reason,
        set_at: at,
    };
    exemptions.items.insert(thread_id.clone(), ex.clone());
    save_exemptions(core, &exemptions)?;
    Ok(json!({
        "threadId": thread_id,
        "cleared": false,
        "exemption": {
            "until": ex.until,
            "untilUtc": format_utc_hm(ex.until),
            "reason": ex.reason,
            "setAt": ex.set_at
        }
    }))
}

pub(crate) fn status(core: &RouterCore) -> Result<Value, String> {
    let at = now();
    let doc = load_doc(core)?;
    let exemptions = load_exemptions(core)?;
    let active_exemptions: Vec<Value> = exemptions
        .items
        .iter()
        .filter(|(_, e)| e.until > at)
        .map(|(tid, e)| {
            json!({
                "threadId": tid,
                "until": e.until,
                "untilUtc": format_utc_hm(e.until),
                "remainingMinutes": ((e.until - at) / 60_000).max(0),
                "reason": e.reason,
                "setAt": e.set_at
            })
        })
        .collect();
    Ok(json!({
        "checkedAt": at,
        "thresholds": {
            "notifyMinutes": QUIET_NOTIFY_MS / 60_000,
            "autoRecoverMinutes": QUIET_RECOVER_MS / 60_000
        },
        "activeExemptions": active_exemptions,
        "trackedThreads": doc.threads,
        "recentEvents": doc.events
    }))
}

/// Zero-IO-to-provider projection used by WatchStatus so the production chain
/// board can display stalled running lines without extra CLI commands.
pub(crate) fn running_projection(
    core: &RouterCore,
    thread_id: &str,
    last_native_event_at: Option<i64>,
    at: i64,
) -> Value {
    let quiet_minutes = last_native_event_at
        .filter(|t| *t > 0 && at >= *t)
        .map(|t| (at - t) / 60_000);
    let stalled = quiet_minutes.is_some_and(|m| m >= QUIET_NOTIFY_MS / 60_000);
    let exemption = load_exemptions(core)
        .ok()
        .and_then(|e| active_exemption(&e, thread_id, at));
    let track = load_doc(core)
        .ok()
        .and_then(|d| d.threads.get(thread_id).cloned());
    let stall_status = if let Some(stage) = track
        .as_ref()
        .and_then(|t| t.current.as_ref())
        .map(|c| c.stage.as_str())
    {
        match stage {
            "RECURRING_STALL" => "RECURRING_STALL",
            "STOP_REQUESTED" => "STOP_REQUESTED",
            "STOP_UNCONFIRMED" => "STOP_UNCONFIRMED",
            _ if stalled && exemption.is_some() => "EXEMPTED",
            _ if stalled => "STALLED_60M",
            _ => "RUNNING",
        }
    } else if stalled && exemption.is_some() {
        "EXEMPTED"
    } else if stalled {
        "STALLED_60M"
    } else {
        "RUNNING"
    };
    json!({
        "lastNativeEventAt": last_native_event_at,
        "quietMinutes": quiet_minutes,
        "stalled": stalled,
        "stallStatus": stall_status,
        "quietExemption": exemption.map(|e| json!({
            "until": e.until,
            "untilUtc": format_utc_hm(e.until),
            "reason": e.reason
        }))
    })
}

fn observe_members(core: &RouterCore) -> Result<Vec<ObservedMember>, String> {
    let zones = core.store.management_zones()?;
    let all_zones = zones["zones"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let manager_ids: HashSet<String> = all_zones
        .iter()
        .filter_map(|z| z["managerId"].as_str().map(str::to_owned))
        .collect();
    let Ok(session) = core.session.try_lock() else {
        return Ok(Vec::new());
    };
    let codex_turns = session
        .adapter
        .as_ref()
        .filter(|a| !a.is_closed())
        .and_then(|a| a.active_turns_with_activity().ok())
        .unwrap_or_default();
    let pending_codex_requests: HashSet<String> = session
        .pending_codex_requests
        .values()
        .filter(|p| !p.responded)
        .map(|p| p.thread_id.clone())
        .collect();
    let agy = session.antigravity.clone();
    drop(session);

    let mut result = Vec::new();
    for z in all_zones {
        let Some(zone_id) = z["id"].as_str() else {
            continue;
        };
        let zone_name = z["name"].as_str().unwrap_or(zone_id);
        let Some(manager_id) = z["managerId"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        for m in z["members"].as_array().into_iter().flatten() {
            let Some(thread_id) = m["threadId"]
                .as_str()
                .or_else(|| m["conversation"]["threadId"].as_str())
            else {
                continue;
            };
            if manager_ids.contains(thread_id) {
                continue;
            }
            if thread_id.starts_with("claude_code:") || thread_id.starts_with("pi:") {
                continue;
            }
            let Ok(watch) = core.store.registered_codex_watch(thread_id) else {
                continue;
            };
            if !watch.enabled {
                continue;
            }
            let replies = core.store.watch_replies(thread_id).unwrap_or_default();
            let has_unknown_reply = replies.iter().any(|r| r.status == "UNKNOWN");
            let has_queued_reply = replies.iter().any(|r| r.status == "QUEUED");
            let (running, controllable_turn_id, active_reply_id, last_native_event_at, has_pending_request) =
                if crate::antigravity::owns(&thread_id) {
                    if let Some(info) = crate::antigravity::active_info_in(&agy, thread_id) {
                        (
                            true,
                            info.control_token,
                            info.reply_id,
                            info.last_native_event_at,
                            info.has_pending_permission,
                        )
                    } else {
                        (false, None, None, None, false)
                    }
                } else if let Some((_, turn, last_ev)) =
                    codex_turns.iter().find(|(id, _, _)| id == thread_id)
                {
                    (
                        true,
                        Some(turn.clone()),
                        None,
                        *last_ev,
                        pending_codex_requests.contains(thread_id),
                    )
                } else {
                    (false, None, None, None, false)
                };
            result.push(ObservedMember {
                zone_id: zone_id.to_string(),
                zone_name: zone_name.to_string(),
                manager_id: manager_id.to_string(),
                thread_id: thread_id.to_string(),
                label: watch.label,
                generation: watch.generation,
                running,
                controllable_turn_id,
                active_reply_id,
                last_native_event_at,
                has_pending_request,
                has_unknown_reply,
                has_queued_reply,
                terminal_state: watch.snapshot.state,
            });
        }
    }
    Ok(result)
}

fn send_manager_notice(
    core: &RouterCore,
    key: &str,
    manager_id: &str,
    title: &str,
    text: String,
    at: i64,
    alert_owner: bool,
) -> Result<(), String> {
    let request = stable_uuid(key);
    if core.store.production_monitor_event(&request)?.is_some() {
        return Ok(());
    }
    if manager_id.starts_with("claude_code:") {
        let event = json!({
            "id": request,
            "key": key,
            "target": manager_id,
            "text": text,
            "at": at,
            "kind": "STALLED_RUN_ALERT",
            "state": "RECORDED_AND_ALERTED"
        });
        let _ = core.store.production_monitor_claim(&request, &event);
        if core
            .store
            .patrol_alert_once(&format!("stalled:{request}"), at, &event)
            .unwrap_or(false)
        {
            let res = crate::watch_notifications::show_patrol_and_push(title, &text, key);
            let _ = core.store.patrol_alert_delivery(
                &format!("stalled:{request}"),
                if res.is_ok() {
                    "ACCEPTED_BY_OS"
                } else {
                    "UNAVAILABLE_SEE_PATROL_STATUS"
                },
            );
        }
        return Ok(());
    }
    if core.store.watch_failure_breaker_tripped(manager_id) == Ok(true) {
        let _ = crate::watch_notifications::show_patrol_and_push(title, &text, key);
        return Err("TARGET_FAILURE_BREAKER_TRIPPED".into());
    }
    let watch = core.store.codex_chat_context(manager_id)?;
    if !watch.enabled {
        let _ = crate::watch_notifications::show_patrol_and_push(title, &text, key);
        return Err("STALL_NOTICE_MANAGER_PAUSED".into());
    }
    let mut event = json!({
        "id": request,
        "key": key,
        "target": manager_id,
        "text": text,
        "at": at,
        "kind": "STALLED_RUN_ALERT",
        "state": "CLAIMED_NO_REPLAY"
    });
    if !core.store.production_monitor_claim(&request, &event)? {
        return Ok(());
    }
    let expected_turn_id = if crate::antigravity::owns(&manager_id) {
        None
    } else {
        watch.snapshot.turn_id
    };
    let cmd = ChatCommand::Send {
        thread_id: manager_id.into(),
        id: request.clone(),
        generation: watch.generation,
        source_sequence: None,
        expected_turn_id,
        mode: "QUEUE".into(),
        queue_requested: true,
        text: text.clone(),
        options: Default::default(),
    };
    let res = crate::watch_chat::command(core, cmd);
    event["result"] = match &res {
        Ok(v) => v.clone(),
        Err(e) => json!({"errorCode": e, "automaticRetry": false}),
    };
    let _ = core.store.production_monitor_record(&request, &event);
    if alert_owner {
        let owner_key = format!("stalled-owner:{request}");
        if core
            .store
            .patrol_alert_once(&owner_key, at, &event)
            .unwrap_or(false)
        {
            let d = crate::watch_notifications::show_patrol_and_push(title, &text, &owner_key);
            let _ = core.store.patrol_alert_delivery(
                &owner_key,
                if d.is_ok() {
                    "ACCEPTED_BY_OS"
                } else {
                    "UNAVAILABLE_SEE_PATROL_STATUS"
                },
            );
        }
    }
    res.map(|_| ())
}

fn live_stop(core: &RouterCore, thread_id: &str, turn_id: &str) -> Result<Value, String> {
    crate::watch_chat::command(
        core,
        ChatCommand::Stop {
            thread_id: thread_id.to_string(),
            turn_id: turn_id.to_string(),
        },
    )
}

/// The native clock keeps moving while a Goal's own turn runs, so a paused Goal last touched
/// before the turn began belongs to earlier work. Codex turn ids carry their start time.
fn goal_older_than_turn(goal: &Value, turn_key: &str) -> bool {
    let started = uuid::Uuid::parse_str(turn_key)
        .ok()
        .and_then(|id| id.get_timestamp())
        .map(|time| time.to_unix().0 as i64);
    let touched = goal["updatedAt"]
        .as_i64()
        .map(|at| if at > 100_000_000_000 { at / 1000 } else { at });
    matches!((touched, started), (Some(touched), Some(started)) if touched < started)
}

fn live_recover(
    core: &RouterCore,
    member: &ObservedMember,
    turn_key: &str,
    had_queued_before_stop: bool,
) -> Result<(RecoveryMode, Option<String>), String> {
    let replies = core.store.watch_replies(&member.thread_id)?;
    let has_queued_now = replies.iter().any(|r| r.status == "QUEUED");
    let has_sending_now = replies.iter().any(|r| r.status == "SENDING");
    if had_queued_before_stop || has_queued_now || has_sending_now {
        if has_queued_now && crate::antigravity::owns(&member.thread_id) {
            if let Some(first_queued) = replies.iter().find(|r| r.status == "QUEUED") {
                let _ = crate::antigravity::submit_prepared(core, first_queued);
            }
        }
        return Ok((RecoveryMode::ExistingQueue, None));
    }
    if !crate::antigravity::owns(&member.thread_id) {
        if let Ok(goal_view) = crate::goal_control::read_owner(core, &member.thread_id) {
            if !goal_view["goal"].is_null() {
                let status = goal_view["goal"]["status"].as_str().unwrap_or("");
                if status == "paused" && goal_older_than_turn(&goal_view["goal"], turn_key) {
                    // Left over from earlier work: the stopped turn goes on, the old Goal stays paused.
                } else if matches!(status, "paused" | "blocked" | "active") {
                    if !goal_view["goal"]["tokenBudget"].is_null() {
                        return Ok((
                            RecoveryMode::SkipGoalPolicy("GOAL_FINITE_BUDGET".into()),
                            None,
                        ));
                    }
                    let target = crate::goal_control::target(core, &member.thread_id)?;
                    let fp = goal_view["goal"]["fingerprint"]
                        .as_str()
                        .ok_or("GOAL_FINGERPRINT_MISSING")?;
                    let req_id = stable_uuid(&format!(
                        "stall-resume-goal:{}:{}:{}",
                        member.thread_id, member.generation, turn_key
                    ));
                    crate::conversation_control::command(
                        core,
                        &req_id,
                        json!({
                            "action": "RESUME_GOAL",
                            "threadId": member.thread_id,
                            "input": {
                                "target": target,
                                "expectedGoalFingerprint": fp
                            }
                        }),
                    )?;
                    return Ok((RecoveryMode::ResumeGoal, Some(req_id)));
                } else if matches!(status, "usageLimited" | "budgetLimited") {
                    return Ok((RecoveryMode::SkipGoalPolicy(status.into()), None));
                }
            }
        }
    }
    let req_id = stable_uuid(&format!(
        "stall-recover-send:{}:{}:{}",
        member.thread_id, member.generation, turn_key
    ));
    let expected_turn_id = if crate::antigravity::owns(&member.thread_id) {
        None
    } else {
        core.store
            .codex_chat_context(&member.thread_id)?
            .snapshot
            .turn_id
    };
    crate::watch_chat::command(
        core,
        ChatCommand::Send {
            thread_id: member.thread_id.clone(),
            id: req_id.clone(),
            generation: member.generation,
            source_sequence: None,
            expected_turn_id,
            mode: "SEND".into(),
            queue_requested: false,
            text: RECOVERY_PROMPT.into(),
            options: Default::default(),
        },
    )?;
    Ok((RecoveryMode::SendAuto, Some(req_id)))
}

fn evaluate_with<FNotify, FStop, FRecover, FChainLog>(
    core: &RouterCore,
    at: i64,
    members: &[ObservedMember],
    notify_manager: &FNotify,
    stop_turn: &FStop,
    recover_member: &FRecover,
    write_chain_log: &FChainLog,
) -> Result<(), String>
where
    FNotify: Fn(&str, &str, &str, String, i64, bool) -> Result<(), String>,
    FStop: Fn(&str, &str) -> Result<Value, String>,
    FRecover: Fn(&ObservedMember, &str, bool) -> Result<(RecoveryMode, Option<String>), String>,
    FChainLog: Fn(&str, &str) -> Result<Value, String>,
{
    let mut doc = load_doc(core)?;
    let exemptions = load_exemptions(core)?;
    let mut dirty = false;

    for m in members {
        let entry = doc.threads.entry(m.thread_id.clone()).or_default();

        // Phase A: if we previously requested STOP, confirm whether the native turn actually stopped.
        if let Some(cur) = entry.current.as_mut().filter(|c| c.stage == "STOP_REQUESTED") {
            let still_same_turn = m.running
                && m.controllable_turn_id.as_deref() == Some(cur.turn_key.as_str());
            if !still_same_turn {
                cur.stop_confirmed_at = Some(at);
                let turn_key = cur.turn_key.clone();
                let had_queued = cur.had_queued_before_stop;
                let res = recover_member(m, &turn_key, had_queued);
                match res {
                    Ok((RecoveryMode::ExistingQueue, _)) => {
                        cur.stage = "RECOVERED".into();
                        cur.recovered_at = Some(at);
                        cur.recovery_kind = Some("EXISTING_QUEUE_DISPATCHED".into());
                        entry.last_auto_recovery_at = Some(at);
                        entry.last_auto_recovery_reply_id = None;
                        entry.awaiting_post_recovery_completion = true;
                        entry.post_recovery_turn_key = None;
                        let log_text = format!(
                            "Starling 自动恢复：回合 {} 超过 120 分钟无动静，已自动停掉并确认停止；停前已有排队消息，已放行原排队消息出队（未另发续做）。",
                            turn_key
                        );
                        let _ = write_chain_log(&m.thread_id, &log_text);
                        let notice = format!(
                            "Starling 停滞自动恢复通知：区内执行线 {}（{}）原回合 {} 超过 120 分钟无进展，已自动停掉并确认停止；因停前已有排队消息，已放行原排队消息出队，未重复发送续做。{}",
                            m.label, m.thread_id, turn_key, router_core::progress_nodes::PM_SWEEP_REMINDER
                        );
                        let key = format!("stall-recovered:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
                        let _ = notify_manager(&key, &m.manager_id, "Starling 执行线已自动停滞恢复", notice, at, false);
                        push_event(
                            &mut doc.events,
                            json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "RECOVERED_EXISTING_QUEUE"}),
                        );
                    }
                    Ok((RecoveryMode::ResumeGoal, reply_id)) => {
                        cur.stage = "RECOVERED".into();
                        cur.recovered_at = Some(at);
                        cur.recovery_kind = Some("RESUME_CODEX_GOAL".into());
                        cur.recovery_reply_id = reply_id.clone();
                        entry.last_auto_recovery_at = Some(at);
                        entry.last_auto_recovery_reply_id = reply_id.clone();
                        entry.awaiting_post_recovery_completion = true;
                        entry.post_recovery_turn_key = None;
                        let log_text = format!(
                            "Starling 自动恢复：回合 {} 超过 120 分钟无动静，已自动停掉并确认停止，已调用 ResumeCodexGoal 续做。",
                            turn_key
                        );
                        let _ = write_chain_log(&m.thread_id, &log_text);
                        let notice = format!(
                            "Starling 停滞自动恢复通知：区内执行线 {}（{}）原回合 {} 超过 120 分钟无进展，已自动停掉并确认停止，已按当前 Codex Goal 触发 ResumeCodexGoal 续做。{}",
                            m.label, m.thread_id, turn_key, router_core::progress_nodes::PM_SWEEP_REMINDER
                        );
                        let key = format!("stall-recovered:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
                        let _ = notify_manager(&key, &m.manager_id, "Starling 执行线已自动停滞恢复", notice, at, false);
                        push_event(
                            &mut doc.events,
                            json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "RECOVERED_RESUME_GOAL", "requestId": reply_id}),
                        );
                    }
                    Ok((RecoveryMode::SendAuto, reply_id)) => {
                        cur.stage = "RECOVERED".into();
                        cur.recovered_at = Some(at);
                        cur.recovery_kind = Some("SEND_CHAT_AUTO".into());
                        cur.recovery_reply_id = reply_id.clone();
                        entry.last_auto_recovery_at = Some(at);
                        entry.last_auto_recovery_reply_id = reply_id.clone();
                        entry.awaiting_post_recovery_completion = true;
                        entry.post_recovery_turn_key = None;
                        let log_text = format!(
                            "Starling 自动恢复：回合 {} 超过 120 分钟无动静，已自动停掉并确认停止，已发送自动恢复续做消息（replyId={}）。",
                            turn_key,
                            reply_id.as_deref().unwrap_or("?")
                        );
                        let _ = write_chain_log(&m.thread_id, &log_text);
                        let notice = format!(
                            "Starling 停滞自动恢复通知：区内执行线 {}（{}）原回合 {} 超过 120 分钟无进展，已自动停掉并确认停止，已自动发送续做指令（replyId={}）。若续做回合再次超过 2 小时无进展，将只通知不再循环停。{}",
                            m.label,
                            m.thread_id,
                            turn_key,
                            reply_id.as_deref().unwrap_or("?"),
                            router_core::progress_nodes::PM_SWEEP_REMINDER
                        );
                        let key = format!("stall-recovered:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
                        let _ = notify_manager(&key, &m.manager_id, "Starling 执行线已自动停滞恢复", notice, at, false);
                        push_event(
                            &mut doc.events,
                            json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "RECOVERED_SEND_AUTO", "replyId": reply_id}),
                        );
                    }
                    Ok((RecoveryMode::SkipGoalPolicy(reason), _)) => {
                        cur.stage = "SKIPPED_GOAL_POLICY".into();
                        cur.last_error = Some(reason.clone());
                        let notice = format!(
                            "Starling 停滞恢复需人工核对：执行线 {}（{}）原回合 {} 已停止，但当前 Codex Goal 状态为 {}，未自动续做，请区经理与总管理核对。",
                            m.label, m.thread_id, turn_key, reason
                        );
                        let key = format!("stall-goal-policy:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
                        let _ = notify_manager(&key, &m.manager_id, "Starling 停滞恢复需人工核对", notice, at, true);
                        push_event(
                            &mut doc.events,
                            json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "SKIPPED_GOAL_POLICY", "reason": reason}),
                        );
                    }
                    Err(err) => {
                        cur.stage = "RECOVER_FAILED".into();
                        cur.last_error = Some(err.clone());
                        let notice = format!(
                            "Starling 停滞恢复失败需人工介入：执行线 {}（{}）原回合 {} 已停止，但自动续做返回 {}，不再自动重试，请区经理与总管理处理。",
                            m.label, m.thread_id, turn_key, err
                        );
                        let key = format!("stall-recover-failed:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
                        let _ = notify_manager(&key, &m.manager_id, "Starling 停滞自动续做失败", notice, at, true);
                        push_event(
                            &mut doc.events,
                            json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "RECOVER_FAILED", "errorCode": err}),
                        );
                    }
                }
                dirty = true;
                continue;
            } else if cur
                .stop_requested_at
                .is_some_and(|t| at >= t && at - t >= STOP_CONFIRM_TIMEOUT_MS)
            {
                let turn_key = cur.turn_key.clone();
                cur.stage = "STOP_UNCONFIRMED".into();
                cur.last_error = Some("STOP_CONFIRM_TIMEOUT_60S".into());
                let notice = format!(
                    "Starling 自动停机未确认：区内执行线 {}（{}）原回合 {} 超过 120 分钟无进展，已发出 STOP 但 60 秒内未确认停止，未发送续做消息，请区经理与总管理人工处理。",
                    m.label, m.thread_id, turn_key
                );
                let key = format!("stall-stop-unconfirmed:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
                let _ = notify_manager(&key, &m.manager_id, "Starling 执行线自动停机未确认", notice, at, true);
                push_event(
                    &mut doc.events,
                    json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "STOP_UNCONFIRMED"}),
                );
                dirty = true;
                continue;
            } else {
                continue;
            }
        }

        // Phase B: if not running, clear post-recovery loop-guard once a turn cleanly finishes.
        if !m.running {
            if entry.awaiting_post_recovery_completion
                && matches!(m.terminal_state.as_str(), "RESULT_READY" | "IDLE")
                && entry
                    .last_auto_recovery_at
                    .is_some_and(|t| at > t + 5_000)
                && entry
                    .post_recovery_turn_key
                    .is_some()
            {
                entry.awaiting_post_recovery_completion = false;
                entry.post_recovery_turn_key = None;
                dirty = true;
            }
            continue;
        }

        // Phase C: member is RUNNING. Skip if waiting for user permission/question or missing anchor.
        if m.has_pending_request {
            continue;
        }
        let Some(turn_key) = m.controllable_turn_id.as_deref().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(last_ev) = m.last_native_event_at.filter(|t| *t > 0 && at >= *t) else {
            continue;
        };

        // Track the first new running turn observed after an auto-recovery.
        if entry.awaiting_post_recovery_completion
            && entry.post_recovery_turn_key.is_none()
            && entry
                .current
                .as_ref()
                .is_none_or(|c| c.turn_key != turn_key)
        {
            entry.post_recovery_turn_key = Some(turn_key.to_string());
            dirty = true;
        }

        let quiet_ms = at - last_ev;
        if quiet_ms < QUIET_NOTIFY_MS {
            continue;
        }

        let quiet_min = quiet_ms / 60_000;
        let exemption = active_exemption(&exemptions, &m.thread_id, at);

        let is_new_turn = entry
            .current
            .as_ref()
            .is_none_or(|c| c.turn_key != turn_key);
        if is_new_turn {
            entry.current = Some(TurnTrack {
                turn_key: turn_key.to_string(),
                stage: "NONE".into(),
                first_observed_at: at,
                ..TurnTrack::default()
            });
            dirty = true;
        }

        let cur = entry.current.as_mut().unwrap();

        // 60-minute manager notification (once per stalled turn).
        if cur.notified_60m_at.is_none() {
            cur.notified_60m_at = Some(at);
            if cur.stage == "NONE" {
                cur.stage = "NOTIFIED_60M".into();
            }
            let exempt_note = match &exemption {
                Some(ex) => format!(
                    "（已登记长任务豁免至 {}，原因：{}；豁免期内仅提醒、不自动停机）",
                    format_utc_hm(ex.until),
                    ex.reason
                ),
                None => "（若超过 120 分钟仍无任何动静且未登记豁免，Starling 将自动停掉该回合并续做；若属正常长耗时任务请用 control.ps1 -Command SetStallExemption 登记预计截止时间）".into(),
            };
            let notice = format!(
                "Starling 停滞提醒（{}）：区内执行线 {}（{}）当前回合 {} 已连续 {} 分钟无任何原生事件（lastNativeEventAt={}）。{}{}",
                m.zone_name,
                m.label,
                m.thread_id,
                turn_key,
                quiet_min,
                format_utc_hm(last_ev),
                exempt_note,
                router_core::progress_nodes::PM_SWEEP_REMINDER
            );
            let key = format!("stall-60m:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
            let _ = notify_manager(&key, &m.manager_id, "Starling 执行线超过 60 分钟无进展", notice, at, false);
            push_event(
                &mut doc.events,
                json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "NOTIFIED_60M", "quietMinutes": quiet_min, "exempted": exemption.is_some()}),
            );
            dirty = true;
        }

        // 120-minute auto stop & recover (once per turn; disabled while exempted or on recurring recovery stall).
        if quiet_ms < QUIET_RECOVER_MS {
            continue;
        }
        if exemption.is_some() {
            continue;
        }
        if !matches!(cur.stage.as_str(), "NONE" | "NOTIFIED_60M") {
            continue;
        }

        // Guard 1: recurring stall right after an auto-recovery -> notify manager + owner only, never loop-stop.
        let is_post_recovery_turn = entry.awaiting_post_recovery_completion
            && (entry.post_recovery_turn_key.as_deref() == Some(turn_key)
                || entry
                    .last_auto_recovery_reply_id
                    .as_deref()
                    .is_some_and(|rid| m.active_reply_id.as_deref() == Some(rid)));
        if is_post_recovery_turn {
            cur.stage = "RECURRING_STALL".into();
            let log_text = format!(
                "Starling 停滞告警：自动恢复后的续做回合 {} 再次超过 120 分钟无动静，已停止自动循环停机，转交区经理与总管理人工介入。",
                turn_key
            );
            let _ = write_chain_log(&m.thread_id, &log_text);
            let notice = format!(
                "Starling 连续停滞告警（不再自动停）：区内执行线 {}（{}）在自动恢复后的续做回合 {} 再次超过 {} 分钟无动静。为防循环停机，已停止自动处理，请区经理与总管理人工排查。",
                m.label, m.thread_id, turn_key, quiet_min
            );
            let key = format!("stall-recurring:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
            let _ = notify_manager(&key, &m.manager_id, "Starling 执行线续做后再次停滞", notice, at, true);
            push_event(
                &mut doc.events,
                json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "RECURRING_STALL_ALERT_ONLY", "quietMinutes": quiet_min}),
            );
            dirty = true;
            continue;
        }

        // Guard 2: unsettled UNKNOWN reply -> fail-closed, never bypass UNKNOWN fence.
        if m.has_unknown_reply {
            cur.stage = "SKIPPED_UNKNOWN".into();
            let notice = format!(
                "Starling 停滞暂停自动恢复：执行线 {}（{}）回合 {} 超过 {} 分钟无进展，但存在未确认 UNKNOWN 回执，按安全红线未自动停机重发，请区经理与总管理先核对原回执。",
                m.label, m.thread_id, turn_key, quiet_min
            );
            let key = format!("stall-unknown:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
            let _ = notify_manager(&key, &m.manager_id, "Starling 执行线停滞且有 UNKNOWN 回执", notice, at, true);
            push_event(
                &mut doc.events,
                json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "SKIPPED_UNKNOWN"}),
            );
            dirty = true;
            continue;
        }

        // Issue native STOP using exact controllableTurnId and persist STOP_REQUESTED before returning.
        cur.had_queued_before_stop = m.has_queued_reply;
        match stop_turn(&m.thread_id, turn_key) {
            Ok(_) => {
                cur.stage = "STOP_REQUESTED".into();
                cur.stop_requested_at = Some(at);
                let log_text = format!(
                    "Starling 自动停机：回合 {} 超过 {} 分钟无动静，已用 controllableTurnId={} 发起 STOP，等待回读确认停止后执行续做。",
                    turn_key, quiet_min, turn_key
                );
                let _ = write_chain_log(&m.thread_id, &log_text);
                push_event(
                    &mut doc.events,
                    json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "STOP_REQUESTED", "quietMinutes": quiet_min, "hadQueuedBeforeStop": m.has_queued_reply}),
                );
            }
            Err(err) => {
                cur.stage = "STOP_FAILED".into();
                cur.last_error = Some(err.clone());
                let notice = format!(
                    "Starling 自动停机失败：执行线 {}（{}）回合 {} 超过 {} 分钟无进展，调用 STOP 返回 {}，请区经理与总管理人工介入。",
                    m.label, m.thread_id, turn_key, quiet_min, err
                );
                let key = format!("stall-stop-failed:{}:{}:{}", m.zone_id, m.thread_id, turn_key);
                let _ = notify_manager(&key, &m.manager_id, "Starling 执行线自动停机失败", notice, at, true);
                push_event(
                    &mut doc.events,
                    json!({"at": at, "threadId": m.thread_id, "turnKey": turn_key, "action": "STOP_FAILED", "errorCode": err}),
                );
            }
        }
        dirty = true;
    }

    if dirty {
        save_doc(core, &doc)?;
    }
    Ok(())
}

pub(crate) fn tick(core: &RouterCore) {
    let at = now();
    let has_pending_stop = load_doc(core)
        .ok()
        .is_some_and(|d| d.threads.values().any(|t| t.current.as_ref().is_some_and(|c| c.stage == "STOP_REQUESTED")));
    let last = LAST_SCAN_AT.load(Ordering::Relaxed);
    if !has_pending_stop && at >= last && at - last < TICK_INTERVAL_MS {
        return;
    }
    LAST_SCAN_AT.store(at, Ordering::Relaxed);
    let Ok(members) = observe_members(core) else {
        return;
    };
    let _ = evaluate_with(
        core,
        at,
        &members,
        &|key, mgr, title, text, t, alert_owner| {
            send_manager_notice(core, key, mgr, title, text, t, alert_owner)
        },
        &|tid, turn| live_stop(core, tid, turn),
        &|member, turn, had_q| live_recover(core, member, turn, had_q),
        &|tid, text| crate::chain_autosync::record_stall_log(core, tid, text),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::Arc;

    fn fixture() -> (tempfile::TempDir, RouterCore) {
        let d = tempfile::tempdir().unwrap();
        let store = Arc::new(router_core::store::RouterStore::open_at(d.path().join("router.db")).unwrap());
        let core = RouterCore {
            session: Arc::default(),
            store,
        };
        let snap = router_core::store::codex_watch::WatchSnapshot {
            state: "RUNNING".into(),
            turn_id: Some("t-1".into()),
            item_id: None,
            text: String::new(),
        };
        core.store
            .enable_codex_watch("antigravity:788e6434-c411-4759-9907-d4f5b052782a", "AGY 生图线", &d.path().to_string_lossy(), &snap)
            .unwrap();
        (d, core)
    }

    fn member(running: bool, turn: Option<&str>, last_ev: Option<i64>) -> ObservedMember {
        ObservedMember {
            zone_id: "zone-art".into(),
            zone_name: "美术内容区".into(),
            manager_id: "antigravity:535dd1eb-a14f-452a-8c3c-7a0890145f39".into(),
            thread_id: "antigravity:788e6434-c411-4759-9907-d4f5b052782a".into(),
            label: "AGY 生图线".into(),
            generation: 1,
            running,
            controllable_turn_id: turn.map(str::to_owned),
            active_reply_id: None,
            last_native_event_at: last_ev,
            has_pending_request: false,
            has_unknown_reply: false,
            has_queued_reply: false,
            terminal_state: if running { "RUNNING".into() } else { "RESULT_READY".into() },
        }
    }

    #[test]
    fn notifies_manager_once_at_60m_and_auto_stops_confirms_recovers_once_at_120m_without_looping() {
        let (_d, core) = fixture();
        let notices = RefCell::new(Vec::<(String, bool)>::new());
        let stops = RefCell::new(Vec::<(String, String)>::new());
        let recovers = RefCell::new(Vec::<(String, bool)>::new());
        let logs = RefCell::new(Vec::<String>::new());
        let t0 = 1_800_000_000_000i64;

        let run = |at: i64, m: &ObservedMember, mode: RecoveryMode| {
            evaluate_with(
                &core,
                at,
                std::slice::from_ref(m),
                &|key, _mgr, _title, _text, _t, alert_owner| {
                    notices.borrow_mut().push((key.to_string(), alert_owner));
                    Ok(())
                },
                &|tid, turn| {
                    stops.borrow_mut().push((tid.to_string(), turn.to_string()));
                    Ok(json!({"requested": true}))
                },
                &|_m, turn, had_q| {
                    recovers.borrow_mut().push((turn.to_string(), had_q));
                    Ok((mode.clone(), Some("recover-reply-1".into())))
                },
                &|_tid, text| {
                    logs.borrow_mut().push(text.to_string());
                    Ok(json!({"outcome": "APPLIED"}))
                },
            )
            .unwrap();
        };

        // At 61m: notifies manager once, does not stop.
        let m61 = member(true, Some("ctrl-1"), Some(t0));
        run(t0 + 61 * 60_000, &m61, RecoveryMode::SendAuto);
        run(t0 + 70 * 60_000, &m61, RecoveryMode::SendAuto);
        assert_eq!(notices.borrow().len(), 1);
        assert!(notices.borrow()[0].0.starts_with("stall-60m:"));
        assert!(stops.borrow().is_empty());

        // At 121m: issues STOP once with controllableTurnId, writes chain log, does not send recovery before stop confirmed.
        run(t0 + 121 * 60_000, &m61, RecoveryMode::SendAuto);
        assert_eq!(stops.borrow().len(), 1);
        assert_eq!(stops.borrow()[0].1, "ctrl-1");
        assert!(recovers.borrow().is_empty());

        // Still running 10s later: waits without second STOP.
        run(t0 + 121 * 60_000 + 10_000, &m61, RecoveryMode::SendAuto);
        assert_eq!(stops.borrow().len(), 1);
        assert!(recovers.borrow().is_empty());

        // Confirmed stopped 15s later: sends single recovery, writes chain log, notifies manager.
        let m_stopped = member(false, None, None);
        run(t0 + 121 * 60_000 + 15_000, &m_stopped, RecoveryMode::SendAuto);
        assert_eq!(recovers.borrow().len(), 1);
        assert_eq!(recovers.borrow()[0], ("ctrl-1".into(), false));
        assert_eq!(logs.borrow().len(), 2);
        assert_eq!(notices.borrow().len(), 2);

        // Recovery turn (ctrl-2) starts and stalls for 125m: must NOT stop again, alerts manager AND owner.
        let t_rec = t0 + 122 * 60_000;
        let m_rec_stalled = member(true, Some("ctrl-2"), Some(t_rec));
        run(t_rec + 125 * 60_000, &m_rec_stalled, RecoveryMode::SendAuto);
        assert_eq!(stops.borrow().len(), 1, "recurring recovery stall must never loop-stop");
        assert_eq!(recovers.borrow().len(), 1);
        assert!(notices.borrow().iter().any(|(k, owner)| k.starts_with("stall-recurring:") && *owner));
    }

    #[test]
    fn exemption_blocks_auto_stop_until_expiry_and_existing_queue_suppresses_extra_send() {
        let (_d, core) = fixture();
        let tid = "antigravity:788e6434-c411-4759-9907-d4f5b052782a";
        let t0 = now();
        set_exemption(&core, json!({"threadId": tid, "minutes": 180, "reason": "Unity 长回归"})).unwrap();
        let stops = RefCell::new(Vec::<String>::new());
        let recovers = RefCell::new(Vec::<(String, bool)>::new());

        let mut m = member(true, Some("ctrl-exempt"), Some(t0 - 130 * 60_000));
        m.has_queued_reply = true;
        // During active exemption (now < until): 60m notify fires, 120m auto-stop MUST NOT fire.
        evaluate_with(
            &core,
            t0,
            std::slice::from_ref(&m),
            &|_, _, _, _, _, _| Ok(()),
            &|_, turn| {
                stops.borrow_mut().push(turn.to_string());
                Ok(json!({"requested": true}))
            },
            &|_, turn, had_q| {
                recovers.borrow_mut().push((turn.to_string(), had_q));
                Ok((RecoveryMode::ExistingQueue, None))
            },
            &|_, _| Ok(json!({"outcome": "APPLIED"})),
        )
        .unwrap();
        assert!(stops.borrow().is_empty(), "active exemption must prevent auto stop");
        let proj = running_projection(&core, tid, Some(t0 - 130 * 60_000), t0);
        assert_eq!(proj["stalled"], true);
        assert_eq!(proj["stallStatus"], "EXEMPTED");

        // After exemption expires: auto-stop fires and preserves had_queued_before_stop=true.
        let after_exp = t0 + 185 * 60_000;
        evaluate_with(
            &core,
            after_exp,
            std::slice::from_ref(&m),
            &|_, _, _, _, _, _| Ok(()),
            &|_, turn| {
                stops.borrow_mut().push(turn.to_string());
                Ok(json!({"requested": true}))
            },
            &|_, turn, had_q| {
                recovers.borrow_mut().push((turn.to_string(), had_q));
                Ok((RecoveryMode::ExistingQueue, None))
            },
            &|_, _| Ok(json!({"outcome": "APPLIED"})),
        )
        .unwrap();
        assert_eq!(stops.borrow().len(), 1);
        let stopped = member(false, None, None);
        evaluate_with(
            &core,
            after_exp + 10_000,
            std::slice::from_ref(&stopped),
            &|_, _, _, _, _, _| Ok(()),
            &|_, _| Ok(json!({})),
            &|_, turn, had_q| {
                recovers.borrow_mut().push((turn.to_string(), had_q));
                Ok((RecoveryMode::ExistingQueue, None))
            },
            &|_, _| Ok(json!({"outcome": "APPLIED"})),
        )
        .unwrap();
        assert_eq!(recovers.borrow().len(), 1);
        assert_eq!(recovers.borrow()[0], ("ctrl-exempt".into(), true));
    }

    #[test]
    fn pending_permission_and_unknown_reply_fail_closed_without_stopping() {
        let (_d, core) = fixture();
        let t0 = 1_800_000_000_000i64;
        let stops = RefCell::new(Vec::<String>::new());

        let mut perm = member(true, Some("ctrl-perm"), Some(t0));
        perm.has_pending_request = true;
        evaluate_with(
            &core,
            t0 + 130 * 60_000,
            std::slice::from_ref(&perm),
            &|_, _, _, _, _, _| Ok(()),
            &|_, turn| {
                stops.borrow_mut().push(turn.to_string());
                Ok(json!({}))
            },
            &|_, _, _| Ok((RecoveryMode::SendAuto, None)),
            &|_, _| Ok(json!({})),
        )
        .unwrap();
        assert!(stops.borrow().is_empty(), "pending permission must not be stopped");

        let mut unk = member(true, Some("ctrl-unk"), Some(t0));
        unk.has_unknown_reply = true;
        let owner_alerts = RefCell::new(0usize);
        evaluate_with(
            &core,
            t0 + 130 * 60_000,
            std::slice::from_ref(&unk),
            &|key, _, _, _, _, owner| {
                if key.starts_with("stall-unknown:") && owner {
                    *owner_alerts.borrow_mut() += 1;
                }
                Ok(())
            },
            &|_, turn| {
                stops.borrow_mut().push(turn.to_string());
                Ok(json!({}))
            },
            &|_, _, _| Ok((RecoveryMode::SendAuto, None)),
            &|_, _| Ok(json!({})),
        )
        .unwrap();
        assert!(stops.borrow().is_empty(), "UNKNOWN reply must block auto stop");
        assert_eq!(*owner_alerts.borrow(), 1);
    }

    #[test]
    fn only_a_goal_the_stopped_turn_was_working_on_is_resumed() {
        // 2026-12-24T00:00:00Z as a version 7 id.
        let started = 1_798_070_400_i64;
        let turn = "01a2a558-f400-7000-8000-000000000001";
        assert!(goal_older_than_turn(&json!({"updatedAt": started - 86_400}), turn));
        assert!(goal_older_than_turn(&json!({"updatedAt": (started - 60) * 1000}), turn));
        assert!(!goal_older_than_turn(&json!({"updatedAt": started + 60}), turn));
        assert!(!goal_older_than_turn(&json!({"updatedAt": started - 86_400}), "turn-without-a-time"));
        assert!(!goal_older_than_turn(&json!({}), turn));
    }

    #[test]
    fn codex_goal_branch_records_resume_goal_and_skips_goal_policy_without_looping() {
        let (_d, core) = fixture();
        let t0 = 1_800_000_000_000i64;
        let m_codex = ObservedMember {
            zone_id: "zone-eng".into(),
            zone_name: "工程区".into(),
            manager_id: "01a28541-d8b7-7e63-a335-bf8a9fec8573".into(),
            thread_id: "01a27dad-0000-4000-8000-000000000001".into(),
            label: "Codex 执行线".into(),
            generation: 1,
            running: true,
            controllable_turn_id: Some("codex-turn-1".into()),
            active_reply_id: None,
            last_native_event_at: Some(t0),
            has_pending_request: false,
            has_unknown_reply: false,
            has_queued_reply: false,
            terminal_state: "RUNNING".into(),
        };
        let mut stopped = m_codex.clone();
        stopped.running = false;
        stopped.controllable_turn_id = None;
        stopped.terminal_state = "INTERRUPTED".into();

        let logs = RefCell::new(Vec::<String>::new());
        evaluate_with(
            &core,
            t0 + 125 * 60_000,
            std::slice::from_ref(&m_codex),
            &|_, _, _, _, _, _| Ok(()),
            &|_, _| Ok(json!({"ok": true})),
            &|_, _, _| Ok((RecoveryMode::ResumeGoal, Some("goal-req-1".into()))),
            &|_, text| {
                logs.borrow_mut().push(text.to_string());
                Ok(json!({"outcome": "APPLIED"}))
            },
        )
        .unwrap();
        evaluate_with(
            &core,
            t0 + 125 * 60_000 + 5_000,
            std::slice::from_ref(&stopped),
            &|_, _, _, _, _, _| Ok(()),
            &|_, _| Ok(json!({})),
            &|_, _, _| Ok((RecoveryMode::ResumeGoal, Some("goal-req-1".into()))),
            &|_, text| {
                logs.borrow_mut().push(text.to_string());
                Ok(json!({"outcome": "APPLIED"}))
            },
        )
        .unwrap();
        let doc = load_doc(&core).unwrap();
        let track = doc.threads.get(&m_codex.thread_id).unwrap();
        assert_eq!(track.current.as_ref().unwrap().recovery_kind.as_deref(), Some("RESUME_CODEX_GOAL"));
        assert!(logs.borrow().iter().any(|l| l.contains("ResumeCodexGoal")));
    }

    #[test]
    #[ignore = "explicit isolated overhead benchmark for rc.272 stalled run detector"]
    fn stalled_runs_overhead_benchmark_isolated() {
        use std::time::Instant;
        let (_d, core) = fixture();
        let t0 = now();
        // 20 active running members under normal steady-state (quiet < 60m)
        let members: Vec<ObservedMember> = (0..20)
            .map(|i| ObservedMember {
                zone_id: format!("zone-{}", i % 4),
                zone_name: format!("区{}", i % 4),
                manager_id: "antigravity:535dd1eb-a14f-452a-8c3c-7a0890145f39".into(),
                thread_id: format!("antigravity:788e6434-c411-4759-9907-d4f5b052{:04}", i),
                label: format!("执行线-{i}"),
                generation: 1,
                running: true,
                controllable_turn_id: Some(format!("turn-{i}")),
                active_reply_id: None,
                last_native_event_at: Some(t0 - 5 * 60_000),
                has_pending_request: false,
                has_unknown_reply: false,
                has_queued_reply: false,
                terminal_state: "RUNNING".into(),
            })
            .collect();
        let iters = 200u32;
        let start = Instant::now();
        for _ in 0..iters {
            evaluate_with(
                &core,
                t0,
                &members,
                &|_, _, _, _, _, _| Ok(()),
                &|_, _| Ok(json!({})),
                &|_, _, _| Ok((RecoveryMode::SendAuto, None)),
                &|_, _| Ok(json!({})),
            )
            .unwrap();
        }
        let scan_us = start.elapsed().as_secs_f64() * 1_000_000.0 / (iters as f64);
        let start_proj = Instant::now();
        for _ in 0..iters {
            for m in &members {
                let _ = running_projection(&core, &m.thread_id, m.last_native_event_at, t0);
            }
        }
        let proj_20_us = start_proj.elapsed().as_secs_f64() * 1_000_000.0 / (iters as f64);
        let out = json!({
            "stalledScan20MembersAvgUs": scan_us,
            "stalledScanIntervalMs": TICK_INTERVAL_MS,
            "stalledScanCpuPct": (scan_us / ((TICK_INTERVAL_MS as f64) * 1000.0)) * 100.0,
            "watchStatusProjection20MembersAvgUs": proj_20_us,
            "newResidentProcesses": 0,
            "newResidentThreads": 0
        });
        println!("STALLED_RUNS_OVERHEAD_JSON={}", out);
    }
}
