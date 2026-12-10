use crate::platform;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::Read,
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|_| "HTTP_UNAVAILABLE".into())
}
pub fn bounded(response: reqwest::blocking::Response) -> Result<Value, String> {
    let mut bytes = Vec::new();
    response
        .take(1048577)
        .read_to_end(&mut bytes)
        .map_err(|_| "HTTP_RESULT_UNCONFIRMED")?;
    if bytes.len() > 1048576 {
        return Err("RESPONSE_TOO_LARGE_UNCONFIRMED".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "INVALID_RESPONSE_UNCONFIRMED".into())
}
#[derive(Serialize, Deserialize, Default)]
pub struct Credentials {
    pub client_id: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
    pub inflight: bool,
    pub scope: String,
}
pub struct Broker {
    pub base: String,
    pub path: PathBuf,
    pub credentials: Mutex<Credentials>,
    pub http: reqwest::blocking::Client,
    pub cooldown: Mutex<u64>,
    pub authorizing: std::sync::atomic::AtomicBool,
}
impl Broker {
    pub fn open(base: String, path: PathBuf) -> Result<Self, String> {
        let credentials = if path.exists() {
            serde_json::from_slice(&platform::protect(&platform::read(&path)?, true)?)
                .map_err(|_| "SECRET_STORE_INVALID")?
        } else {
            Credentials::default()
        };
        Ok(Self {
            base,
            path,
            credentials: Mutex::new(credentials),
            http: client()?,
            cooldown: Mutex::new(0),
            authorizing: false.into(),
        })
    }
    pub fn persist(&self, c: &Credentials) -> Result<(), String> {
        platform::save(
            &self.path,
            &platform::protect(
                &serde_json::to_vec(c).map_err(|_| "SECRET_STORE_INVALID")?,
                false,
            )?,
        )
    }
    pub fn install(&self, client_id: String, v: Value) -> Result<(), String> {
        let next = pair(client_id, &v)?;
        let mut c = self.credentials.lock().map_err(|_| "AUTH_UNAVAILABLE")?;
        self.persist(&next)?;
        *c = next;
        Ok(())
    }
    pub fn token(&self) -> Result<String, String> {
        let mut c = self.credentials.lock().map_err(|_| "AUTH_UNAVAILABLE")?;
        if c.inflight {
            return Err("REFRESH_UNCONFIRMED_REAUTHORIZE_NO_REPLAY".into());
        }
        if c.access_token.is_empty() || c.refresh_token.is_empty() {
            return Err("OWNER_AUTHORIZATION_REQUIRED".into());
        }
        if c.expires_at > now() + 30 {
            return Ok(c.access_token.clone());
        }
        if *self.cooldown.lock().map_err(|_| "AUTH_UNAVAILABLE")? > now() {
            return Err("UPSTREAM_COOLDOWN".into());
        }
        // Persist the spend fence BEFORE network I/O. A lost token response or crash
        // requires new consent, never reuse of the previous refresh token.
        c.inflight = true;
        self.persist(&c)?;
        let result = self
            .http
            .post(format!("{}/oauth/token", self.base))
            .form(&[
                ("grant_type", "refresh_token"),
                ("client_id", &c.client_id),
                ("refresh_token", &c.refresh_token),
                ("resource", &format!("{}/mcp", self.base)),
            ])
            .send();
        let result = match result {
            Ok(response) => response,
            Err(error) if error.is_connect() => {
                // Connection establishment failed: no OAuth request was sent.
                // Host downtime during an update must not erase authorization.
                c.inflight = false;
                self.persist(&c)?;
                *self.cooldown.lock().map_err(|_| "AUTH_UNAVAILABLE")? = now() + 10;
                return Err("HOST_OFFLINE_REFRESH_NOT_SENT".into());
            }
            Err(_) => return Err("REFRESH_UNCONFIRMED_REAUTHORIZE_NO_REPLAY".into()),
        };
        let status = result.status();
        if !status.is_success() {
            let error = bounded(result).unwrap_or(Value::Null);
            // The server explicitly promises these responses leave the old token valid.
            if (status.as_u16() == 429 || status.as_u16() == 503)
                && matches!(
                    error["error"].as_str(),
                    Some("temporarily_unavailable" | "slow_down")
                )
            {
                c.inflight = false;
                self.persist(&c)?;
                *self.cooldown.lock().map_err(|_| "AUTH_UNAVAILABLE")? = now() + 60;
                return Err("UPSTREAM_COOLDOWN".into());
            }
            return Err("AUTHORIZATION_REJECTED_OR_REFRESH_UNCONFIRMED".into());
        }
        let next = pair(c.client_id.clone(), &bounded(result)?)?;
        self.persist(&next)?;
        *c = next;
        Ok(c.access_token.clone())
    }
    pub fn status(&self) -> Value {
        let c = self.credentials.lock().unwrap();
        json!({"state":if c.inflight{"REFRESH_UNCONFIRMED"}else if c.refresh_token.is_empty(){"OWNER_AUTHORIZATION_REQUIRED"}else{"AUTHORIZED"},"expiresAt":c.expires_at,"scope":c.scope,"upstream":self.base,"automaticWriteRetry":false})
    }
    pub fn rpc(&self, input: Value) -> Result<Value, String> {
        self.rpc_with_protocol(input, "2025-03-26")
    }
    pub fn rpc_with_protocol(&self, input: Value, protocol: &str) -> Result<Value, String> {
        if !matches!(
            protocol,
            "2025-03-26" | "2025-06-18" | "2025-11-25" | "2026-07-28"
        ) {
            return Err("UNSUPPORTED_MCP_PROTOCOL_NOT_SENT".into());
        }
        if input["jsonrpc"] != "2.0" || !input["method"].is_string() {
            return Err("INVALID_JSON_RPC".into());
        }
        if *self.cooldown.lock().map_err(|_| "AUTH_UNAVAILABLE")? > now() {
            return Err("UPSTREAM_COOLDOWN_NOT_SENT".into());
        }
        let token = self.token()?;
        // Exactly ONE HTTP attempt. Never replay tools/call, even after 401 or timeout.
        let response = self
            .http
            .post(format!("{}/mcp", self.base))
            .bearer_auth(token)
            .header("Accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", protocol)
            .json(&input)
            .send()
            .map_err(|_| "MCP_RESULT_UNCONFIRMED_READ_ORIGINAL_RECEIPT")?;
        let status = response.status();
        if status.as_u16() == 401 {
            let mut c = self.credentials.lock().map_err(|_| "AUTH_UNAVAILABLE")?;
            c.expires_at = 0;
            self.persist(&c)?;
            return Err("MCP_UNAUTHORIZED_NOT_REPLAYED".into());
        }
        if status.as_u16() == 429 || status.as_u16() == 503 {
            *self.cooldown.lock().map_err(|_| "AUTH_UNAVAILABLE")? = now() + 60;
            return Err("MCP_UPSTREAM_COOLDOWN_NOT_REPLAYED".into());
        }
        if status.as_u16() == 202 && input.get("id").is_none() {
            return Ok(Value::Null);
        }
        if !status.is_success() {
            return Err("MCP_HTTP_ERROR_NOT_REPLAYED".into());
        }
        // Agbrio's streamable HTTP server returns JSON and is stateless; do not
        // fabricate support for arbitrary third-party SSE/session transports.
        let output = bounded(response)?;
        if input.get("id") != output.get("id") {
            return Err("MCP_RESPONSE_ID_MISMATCH_UNCONFIRMED".into());
        }
        Ok(output)
    }
}
fn pair(client_id: String, v: &Value) -> Result<Credentials, String> {
    let access = v["access_token"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() < 16384)
        .ok_or("INVALID_TOKEN_RESPONSE")?;
    let refresh = v["refresh_token"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() < 16384)
        .ok_or("INVALID_TOKEN_RESPONSE")?;
    let expires = v["expires_in"]
        .as_u64()
        .filter(|n| *n > 0 && *n <= 86400 * 365)
        .ok_or("INVALID_TOKEN_RESPONSE")?;
    if v["token_type"].as_str() != Some("Bearer")
        || !matches!(
            v["scope"].as_str(),
            Some("agbrio:instance" | "agbrio:handoff")
        )
    {
        return Err("INVALID_TOKEN_SCOPE_OR_TYPE".into());
    }
    Ok(Credentials {
        client_id,
        access_token: access.into(),
        refresh_token: refresh.into(),
        expires_at: now() + expires,
        inflight: false,
        scope: v["scope"].as_str().unwrap().into(),
    })
}
