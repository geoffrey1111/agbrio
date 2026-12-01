//! Quota projection. Full-engine CLI usage probing is disabled: it initializes
//! native MCP authentication and can interfere with existing session clients.
use crate::codex_quota::Quota;
#[cfg(test)]use crate::codex_quota::{Bucket, Window};
#[cfg(test)]use serde_json::Value;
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
#[cfg(test)]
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
pub(crate) fn read() -> Quota {
    // --print /usage initializes a full native engine and MCP authentication.
    // It must not share/rotate the live sessions' credentials for a quota read.
    // Keep unavailable until the native CLI offers a metadata-only entrance.
    unavailable("NATIVE_USAGE_PROBE_DISABLED")
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn sample() -> Value {
        json!({"status":"SUCCESS","conversation_id":"","num_turns":0,"secret":"must not escape","command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"window":"weekly","remaining_fraction":0.87,"reset_time":"2026-12-03T09:41:32Z"},{"window":"5h","remaining_fraction":0.75,"reset_time":"1970-01-01T00:00:00Z"}]}]}}})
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
