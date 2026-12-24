//! Only the owner-activated, pinned independent broker may replace native HTTP.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path};
pub(super) fn configured(entry: &Value, manifest: &Path) -> Result<Value, String> {
    let file = std::fs::File::open(manifest).map_err(|_| "ANTIGRAVITY_PROXY_NOT_ACTIVATED")?;
    let mut bytes = Vec::new();
    file.take(16385)
        .read_to_end(&mut bytes)
        .map_err(|_| "ANTIGRAVITY_PROXY_MANIFEST_INVALID")?;
    if bytes.len() > 16384 {
        return Err("ANTIGRAVITY_PROXY_MANIFEST_INVALID".into());
    }
    let approved: Value =
        serde_json::from_slice(&bytes).map_err(|_| "ANTIGRAVITY_PROXY_MANIFEST_INVALID")?;
    if approved["enabled"] != true
        || entry["command"] != approved["executable"]
        || entry["args"] != json!(["stdio"])
        || entry.get("env").is_some_and(|v| v != &json!({}))
    {
        return Err("ANTIGRAVITY_PROXY_APPROVAL_CHANGED".into());
    }
    let command = approved["executable"]
        .as_str()
        .ok_or("ANTIGRAVITY_PROXY_MANIFEST_INVALID")?;
    let path = Path::new(command);
    let physical =
        std::fs::canonicalize(path).map_err(|_| "ANTIGRAVITY_PROXY_EXECUTABLE_UNAVAILABLE")?;
    let home = std::fs::canonicalize(
        manifest
            .parent()
            .ok_or("ANTIGRAVITY_PROXY_MANIFEST_INVALID")?
            .join("versions"),
    )
    .map_err(|_| "ANTIGRAVITY_PROXY_EXECUTABLE_UNAVAILABLE")?;
    if !physical.starts_with(home)
        || physical.file_name().and_then(|v| v.to_str()) != Some("agy-mcp-proxy.exe")
    {
        return Err("ANTIGRAVITY_PROXY_PATH_NOT_APPROVED".into());
    }
    let mut file =
        std::fs::File::open(&physical).map_err(|_| "ANTIGRAVITY_PROXY_EXECUTABLE_UNAVAILABLE")?;
    if file
        .metadata()
        .map_err(|_| "ANTIGRAVITY_PROXY_EXECUTABLE_UNAVAILABLE")?
        .len()
        > 64 * 1024 * 1024
    {
        return Err("ANTIGRAVITY_PROXY_EXECUTABLE_INVALID".into());
    }
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|_| "ANTIGRAVITY_PROXY_EXECUTABLE_UNAVAILABLE")?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    if approved["sha256"].as_str() != Some(format!("{:x}", digest.finalize()).as_str()) {
        return Err("ANTIGRAVITY_PROXY_EXECUTABLE_CHANGED".into());
    }
    Ok(json!([{"name":"starling","command":command,"args":["stdio"],"env":[]}]))
}
