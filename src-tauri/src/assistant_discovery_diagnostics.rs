//! Bounded listener-local protocol metadata, never request bodies or credentials.
use axum::http::HeaderMap;
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::{BTreeMap, VecDeque}, sync::Mutex};

const LIMIT: usize = 64;
fn now() -> i64 { time::OffsetDateTime::now_utc().unix_timestamp_nanos().div_euclid(1_000_000) as i64 }
fn version(raw: Option<&str>) -> &'static str {
    match raw {
        None => "MISSING",
        Some("2026-07-28") => "2026-07-28",
        Some("2025-11-25") => "2025-11-25",
        Some("2025-06-18") => "2025-06-18",
        Some("2025-03-26") => "2025-03-26",
        _ => "OTHER",
    }
}
fn shape(value:Option<&Value>)->&'static str {match value{None=>"MISSING",Some(Value::Null)=>"NULL",Some(Value::Object(_))=>"OBJECT",Some(Value::Array(_))=>"ARRAY",Some(Value::String(v)) if v.is_empty()=>"EMPTY_STRING",Some(Value::String(_))=>"STRING",Some(Value::Bool(_))=>"BOOLEAN",Some(Value::Number(_))=>"NUMBER"}}
// Retain only known internal labels, never an arbitrary error message or URL.
fn callback_failure(message: Option<&str>) -> (Option<&'static str>, Option<&'static str>) {
    let (code, phase) = match message {
        Some("MCP_EVENT_CALLBACK_INVALID") => ("MCP_EVENT_CALLBACK_INVALID", "URL_VALIDATION"),
        Some("MCP_EVENT_CALLBACK_ADDRESS_BLOCKED") => ("MCP_EVENT_CALLBACK_ADDRESS_BLOCKED", "ADDRESS_VALIDATION"),
        Some("MCP_EVENT_CALLBACK_LITERAL_NONPUBLIC_IP") => ("MCP_EVENT_CALLBACK_LITERAL_NONPUBLIC_IP", "LITERAL_ADDRESS_VALIDATION"),
        Some("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_ADDRESS") => ("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_ADDRESS", "DNS_ADDRESS_VALIDATION"),
        Some("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_BENCHMARK") => ("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_BENCHMARK", "DNS_ADDRESS_VALIDATION"),
        Some("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_MIXED") => ("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_MIXED", "DNS_ADDRESS_VALIDATION"),
        Some("MCP_EVENT_CALLBACK_DNS_EMPTY") => ("MCP_EVENT_CALLBACK_DNS_EMPTY", "DNS_RESOLUTION"),
        Some("MCP_EVENT_CALLBACK_DNS_FAILED") => ("MCP_EVENT_CALLBACK_DNS_FAILED", "DNS_RESOLUTION"),
        Some("MCP_EVENT_CALLBACK_DNS_TIMEOUT") => ("MCP_EVENT_CALLBACK_DNS_TIMEOUT", "DNS_RESOLUTION"),
        Some("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_FAILED") => ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_FAILED", "PUBLIC_DNS_RESOLUTION"),
        Some("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_INVALID") => ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_INVALID", "PUBLIC_DNS_RESPONSE_VALIDATION"),
        Some("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_TIMEOUT") => ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_TIMEOUT", "PUBLIC_DNS_RESOLUTION"),
        Some("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_EMPTY") => ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_EMPTY", "PUBLIC_DNS_RESOLUTION"),
        Some("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_NONPUBLIC") => ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_NONPUBLIC", "PUBLIC_DNS_ADDRESS_VALIDATION"),
        Some("MCP_EVENT_CALLBACK_DNS") => ("MCP_EVENT_CALLBACK_DNS", "DNS_RESOLUTION"),
        Some("MCP_EVENT_CALLBACK_CLIENT") => ("MCP_EVENT_CALLBACK_CLIENT", "CLIENT_SETUP"),
        Some("MCP_EVENT_CALLBACK_NETWORK") => ("MCP_EVENT_CALLBACK_NETWORK", "HTTPS_REQUEST"),
        Some("MCP_EVENT_CALLBACK_CHALLENGE_FAILED") => ("MCP_EVENT_CALLBACK_CHALLENGE_FAILED", "CHALLENGE_VALIDATION"),
        // The existing timeout error spans DNS, request and body-read deadlines.
        Some("MCP_EVENT_CALLBACK_TIMEOUT") => ("MCP_EVENT_CALLBACK_TIMEOUT", "TIMEOUT_STAGE_UNSPECIFIED"),
        _ => return (None, None),
    };
    (Some(code), Some(phase))
}
fn callback_resolution(message: Option<&str>) -> (Option<&'static str>, Option<&'static str>) {
    match message {
        Some("MCP_EVENT_CALLBACK_LITERAL_NONPUBLIC_IP") => (Some("URL_IP_LITERAL"),Some("NONPUBLIC")),
        Some("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_ADDRESS") => (Some("TOKIO_OS_SYSTEM_GETADDRINFO"),Some("NONPUBLIC_OTHER")),
        Some("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_BENCHMARK") => (Some("TOKIO_OS_SYSTEM_GETADDRINFO"),Some("BENCHMARK_RANGE")),
        Some("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_MIXED") => (Some("TOKIO_OS_SYSTEM_GETADDRINFO"),Some("MIXED_NONPUBLIC")),
        Some("MCP_EVENT_CALLBACK_DNS_EMPTY") => (Some("TOKIO_OS_SYSTEM_GETADDRINFO"),Some("EMPTY")),
        Some("MCP_EVENT_CALLBACK_DNS_FAILED"|"MCP_EVENT_CALLBACK_DNS_TIMEOUT") => (Some("TOKIO_OS_SYSTEM_GETADDRINFO"),None),
        Some("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_FAILED"|"MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_INVALID"|"MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_TIMEOUT") => (Some("OS_SYSTEM_THEN_PINNED_PUBLIC_DOH"),Some("BENCHMARK_INITIAL")),
        Some("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_EMPTY") => (Some("OS_SYSTEM_THEN_PINNED_PUBLIC_DOH"),Some("EMPTY_AFTER_BENCHMARK")),
        Some("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_NONPUBLIC") => (Some("OS_SYSTEM_THEN_PINNED_PUBLIC_DOH"),Some("NONPUBLIC_AFTER_BENCHMARK")),
        _ => (None,None),
    }
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
struct Entry {
    sequence: u64, started_at: i64, finished_at: Option<i64>, method: &'static str,
    header_version: &'static str, requested_version: &'static str,
    accepts_json: bool, accepts_event_stream: bool, authenticated: bool,
    http_status: Option<u16>, rpc_error_code: Option<i64>,
    callback_error: Option<&'static str>, callback_failure_phase: Option<&'static str>,
    callback_resolver_path: Option<&'static str>, callback_address_class: Option<&'static str>,
    advertised_events: Option<bool>, event_count: Option<usize>,
    params_kind: &'static str, request_meta_kind: &'static str, cursor_kind: &'static str, extra_parameter_count: usize,
}
struct State { tool_responses:VecDeque<Value>, file_responses: VecDeque<Value>, entries: VecDeque<Entry>, counts: BTreeMap<&'static str,u64>, sequence: u64, authorization: VecDeque<Value> }
pub(super) struct DiscoveryDiagnostics { listener_id: String, started_at: i64, state: Mutex<State> }
impl Default for DiscoveryDiagnostics {
    fn default() -> Self { Self {listener_id:uuid::Uuid::new_v4().to_string(),started_at:now(),state:Mutex::new(State{tool_responses:VecDeque::new(),file_responses:VecDeque::new(),entries:VecDeque::new(),counts:BTreeMap::new(),sequence:0,authorization:VecDeque::new()})} }
}
impl DiscoveryDiagnostics {
    // Record only fixed categories. No client IDs, token hashes, URL or DB errors.
    pub(super) fn authorization(&self, stage:&'static str, error:Option<&str>) {
        let stage=match stage{"REFRESH"=>"REFRESH","MCP"=>"MCP",_=>return};
        let outcome=match error {
            None=>"SUCCESS",
            Some("ASSISTANT_OAUTH_REFRESH_REPLAY")=>"REFRESH_REPLAY",
            Some("ASSISTANT_OAUTH_INVALID_GRANT")=>"INVALID_GRANT",
            Some("ASSISTANT_OAUTH_SCOPE_INVALID")=>"INVALID_SCOPE",
            Some("ASSISTANT_UNAUTHORIZED")=>"INVALID_ACCESS",
            Some("ASSISTANT_GRANT_REVOKED_OR_EXPIRED")=>"GRANT_REVOKED_OR_EXPIRED",
            Some("ASSISTANT_GRANT_UNAVAILABLE")=>"GRANT_MISSING",
            Some("ASSISTANT_BRIDGE_CHANGED_OR_REMOVED")=>"BRIDGE_CHANGED_OR_REMOVED",
            _=>"SERVICE_UNAVAILABLE",
        };
        let Ok(mut state)=self.state.lock()else{return};
        if state.authorization.len()==LIMIT{state.authorization.pop_front();}
        state.authorization.push_back(json!({"at":now(),"stage":stage,"outcome":outcome}));
    }
    pub(super) fn begin(&self, headers: &HeaderMap, input: &Value) -> Option<u64> {
        let method=match input["method"].as_str() {
            Some("server/discover")=>"server/discover",Some("initialize")=>"initialize",
            Some("events/list")=>"events/list",Some("events/subscribe")=>"events/subscribe",
            Some("events/unsubscribe")=>"events/unsubscribe",Some("tools/list")=>"tools/list",
            Some("tools/call")=>"tools/call",_=>"OTHER",
        };
        let mut s=self.state.lock().ok()?;
        *s.counts.entry(method).or_default()+=1;
        // Tool calls and arbitrary methods cannot evict the discovery evidence.
        if matches!(method,"tools/call"|"OTHER") {return None;}
        s.sequence=s.sequence.saturating_add(1);let sequence=s.sequence;
        let accept=headers.get("accept").and_then(|v|v.to_str().ok()).unwrap_or("");
        if s.entries.len()==LIMIT{s.entries.pop_front();}
        s.entries.push_back(Entry{sequence,started_at:now(),finished_at:None,method,
            header_version:version(headers.get("mcp-protocol-version").and_then(|v|v.to_str().ok())),
            requested_version:version(input.pointer("/params/protocolVersion").and_then(Value::as_str)),
            accepts_json:accept.contains("application/json"),accepts_event_stream:accept.contains("text/event-stream"),
            authenticated:false,http_status:None,rpc_error_code:None,callback_error:None,callback_failure_phase:None,callback_resolver_path:None,callback_address_class:None,advertised_events:None,event_count:None,
            params_kind:shape(input.get("params")),request_meta_kind:shape(input.pointer("/params/_meta")),cursor_kind:shape(input.pointer("/params/cursor")),
            extra_parameter_count:input.get("params").and_then(Value::as_object).map(|m|m.keys().filter(|k|!matches!(k.as_str(),"_meta"|"cursor")).count()).unwrap_or(0)});
        Some(sequence)
    }
    fn edit(&self,id:Option<u64>,edit:impl FnOnce(&mut Entry)) {
        let Some(id)=id else{return};let Ok(mut s)=self.state.lock()else{return};
        if let Some(e)=s.entries.iter_mut().find(|e|e.sequence==id){edit(e);}
    }
    pub(super) fn authorized(&self,id:Option<u64>){self.edit(id,|e|e.authenticated=true);}
    pub(super) fn rpc(&self,id:Option<u64>,result:&Value){self.edit(id,|e|{
        e.rpc_error_code=result.pointer("/error/code").and_then(Value::as_i64);
        (e.callback_error, e.callback_failure_phase) = if e.rpc_error_code == Some(-32015) {
            callback_failure(result.pointer("/error/message").and_then(Value::as_str))
        } else { (None, None) };
        (e.callback_resolver_path,e.callback_address_class) = if e.callback_error.is_some() {
            callback_resolution(result.pointer("/error/message").and_then(Value::as_str))
        } else { (None,None) };
        e.advertised_events=result.pointer("/result/capabilities").map(|c|c.get("events").is_some());
        e.event_count=result.pointer("/result/events").and_then(Value::as_array).map(Vec::len);
    });}
    pub(super) fn finish(&self,id:Option<u64>,status:u16){self.edit(id,|e|{e.http_status=Some(status);e.finished_at=Some(now());});}
    pub(super) fn tool_response(&self,name:&str,result:&Value){
        let name=match name{"starling_read_chat"=>"starling_read_chat","starling_read_app"=>"starling_read_app","starling_capabilities"=>"starling_capabilities","starling_prepare_action"=>"starling_prepare_action","starling_execute_action"=>"starling_execute_action","starling_action_receipt"=>"starling_action_receipt",_=>"OTHER"};
        let summary=json!({"at":now(),"tool":name,"phase":"HTTP_JSON_RESPONSE_BUILT_NOT_CLIENT_ACK","rpcErrorCode":result.pointer("/error/code").and_then(Value::as_i64),"toolIsError":result.pointer("/result/isError").and_then(Value::as_bool)});
        if let Ok(mut s)=self.state.lock(){if s.tool_responses.len()==16{s.tool_responses.pop_front();}s.tool_responses.push_back(summary);}
    }
    pub(super) fn file_response(&self,result:&Value){
        let Some(blocks)=result.pointer("/result/content").and_then(Value::as_array)else{return};
        let images:Vec<_>=blocks.iter().filter(|v|v["type"]=="image").map(|v|json!({"mimeType":v["mimeType"],"base64Characters":v["data"].as_str().map(str::len),"hasDataUrlPrefix":v["data"].as_str().is_some_and(|v|v.starts_with("data:"))})).collect();
        let summary=json!({"at":now(),"phase":"HTTP_JSON_RESPONSE_BUILT_NOT_CLIENT_ACK","responseBytes":serde_json::to_vec(result).ok().map(|v|v.len()),"isError":result.pointer("/result/isError"),"imageBlocks":images,"structuredContentPresent":result.pointer("/result/structuredContent").is_some()});
        if let Ok(mut s)=self.state.lock(){if s.file_responses.len()==16{s.file_responses.pop_front();}s.file_responses.push_back(summary);}
    }
    pub(super) fn snapshot(&self)->Value {
        let Ok(s)=self.state.lock()else{return json!({"available":false})};
        json!({"listenerId":self.listener_id,"startedAt":self.started_at,"serverVersion":crate::assistant_mcp::SERVER_VERSION,
            "retention":"LAST_64_DISCOVERY_REQUESTS_SINCE_LISTENER_START","requestCounts":s.counts,"recentRequests":s.entries,
            "recentToolResponses":s.tool_responses,"recentFileResponses":s.file_responses,"recentAuthorization":s.authorization,"recordsPrivateContent":false,"platformDiscoveryProven":false})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn tool_evidence_is_bounded_and_omits_names_arguments_and_errors(){
        let d=DiscoveryDiagnostics::default();for _ in 0..24{d.tool_response("private-tool-name",&json!({"error":{"code":-32603,"message":"private-error"},"result":{"isError":true,"content":[{"text":"private-body"}]}}));}
        let v=d.snapshot();assert_eq!(v["recentToolResponses"].as_array().unwrap().len(),16);assert_eq!(v["recentToolResponses"][0]["rpcErrorCode"],-32603);assert!(!v.to_string().contains("private-"));
    }
    #[test]
    fn file_response_diagnostics_are_bounded_and_never_retain_pixels_or_paths(){
        let d=DiscoveryDiagnostics::default();let value=json!({"result":{"isError":false,"structuredContent":{"file":{"filename":"private-name.png"}},"content":[{"type":"image","mimeType":"image/png","data":"PRIVATE_BASE64_SENTINEL"}]}});
        for _ in 0..20{d.file_response(&value);}
        let v=d.snapshot();assert_eq!(v["recentFileResponses"].as_array().unwrap().len(),16);
        assert_eq!(v["recentFileResponses"][0]["imageBlocks"][0]["base64Characters"],23);
        assert!(!v.to_string().contains("PRIVATE_BASE64_SENTINEL"));assert!(!v.to_string().contains("private-name"));
    }
    #[test]
    fn authorization_evidence_is_bounded_and_never_retains_private_errors() {
        let d=DiscoveryDiagnostics::default();
        for _ in 0..80 { d.authorization("REFRESH",Some("database locked: private-path private-token")); }
        d.authorization("REFRESH",Some("ASSISTANT_OAUTH_REFRESH_REPLAY"));
        let v=d.snapshot();let entries=v["recentAuthorization"].as_array().unwrap();
        assert_eq!(entries.len(),64);assert_eq!(entries[0]["outcome"],"SERVICE_UNAVAILABLE");
        assert_eq!(entries.last().unwrap()["outcome"],"REFRESH_REPLAY");
        assert!(!v.to_string().contains("private-"));
    }
    #[test]
    fn callback_failure_records_known_categories_without_private_error_text() {
        let d = DiscoveryDiagnostics::default();
        let headers = HeaderMap::new();
        for (message, phase) in [
            ("MCP_EVENT_CALLBACK_INVALID", "URL_VALIDATION"),
            ("MCP_EVENT_CALLBACK_ADDRESS_BLOCKED", "ADDRESS_VALIDATION"),
            ("MCP_EVENT_CALLBACK_LITERAL_NONPUBLIC_IP", "LITERAL_ADDRESS_VALIDATION"),
            ("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_ADDRESS", "DNS_ADDRESS_VALIDATION"),
            ("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_BENCHMARK", "DNS_ADDRESS_VALIDATION"),
            ("MCP_EVENT_CALLBACK_DNS_NONPUBLIC_MIXED", "DNS_ADDRESS_VALIDATION"),
            ("MCP_EVENT_CALLBACK_DNS_EMPTY", "DNS_RESOLUTION"),
            ("MCP_EVENT_CALLBACK_DNS_FAILED", "DNS_RESOLUTION"),
            ("MCP_EVENT_CALLBACK_DNS_TIMEOUT", "DNS_RESOLUTION"),
            ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_FAILED", "PUBLIC_DNS_RESOLUTION"),
            ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_INVALID", "PUBLIC_DNS_RESPONSE_VALIDATION"),
            ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_TIMEOUT", "PUBLIC_DNS_RESOLUTION"),
            ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_EMPTY", "PUBLIC_DNS_RESOLUTION"),
            ("MCP_EVENT_CALLBACK_BENCHMARK_PUBLIC_DNS_NONPUBLIC", "PUBLIC_DNS_ADDRESS_VALIDATION"),
            ("MCP_EVENT_CALLBACK_DNS", "DNS_RESOLUTION"),
            ("MCP_EVENT_CALLBACK_CLIENT", "CLIENT_SETUP"),
            ("MCP_EVENT_CALLBACK_NETWORK", "HTTPS_REQUEST"),
            ("MCP_EVENT_CALLBACK_CHALLENGE_FAILED", "CHALLENGE_VALIDATION"),
            ("MCP_EVENT_CALLBACK_TIMEOUT", "TIMEOUT_STAGE_UNSPECIFIED"),
        ] {
            let id = d.begin(&headers, &json!({"method":"events/subscribe"}));
            d.rpc(id, &json!({"error":{"code":-32015,"message":message}}));
            let v = d.snapshot();
            let last = v["recentRequests"].as_array().unwrap().last().unwrap();
            assert_eq!(last["callbackError"], message);
            assert_eq!(last["callbackFailurePhase"], phase);
            let (path,class)=callback_resolution(Some(message));
            assert_eq!(last["callbackResolverPath"],serde_json::to_value(path).unwrap());
            assert_eq!(last["callbackAddressClass"],serde_json::to_value(class).unwrap());
        }
        for code in [-32015, -32602] {
            let id = d.begin(&headers, &json!({"method":"events/subscribe"}));
            d.rpc(id, &json!({"error":{"code":code,"message":"MCP_EVENT_CALLBACK_NETWORK https://private.invalid/secret whsec_private","data":{"reason":"private-body"}}}));
            let v = d.snapshot();
            let last = v["recentRequests"].as_array().unwrap().last().unwrap();
            assert!(last["callbackError"].is_null());
            assert!(last["callbackFailurePhase"].is_null());
            assert!(last["callbackResolverPath"].is_null());
            assert!(last["callbackAddressClass"].is_null());
            assert!(!v.to_string().contains("private"));
        }
        let id = d.begin(&headers, &json!({"method":"events/subscribe"}));
        d.rpc(id, &json!({"error":{"code":-32602,"message":"MCP_EVENT_CALLBACK_NETWORK"}}));
        let v = d.snapshot();
        assert!(v["recentRequests"].as_array().unwrap().last().unwrap()["callbackError"].is_null());
    }
    #[test]
    fn metadata_is_bounded_sanitized_and_listener_local() {
        let d=DiscoveryDiagnostics::default();let other=DiscoveryDiagnostics::default();
        let mut headers=HeaderMap::new();headers.insert("authorization","Bearer private-token".parse().unwrap());
        headers.insert("mcp-protocol-version","private-secret".parse().unwrap());
        for _ in 0..80 {let id=d.begin(&headers,&json!({"method":"events/list","params":{"secret":"private-body"}}));d.authorized(id);d.rpc(id,&json!({"result":{"events":[{},{}]}}));d.finish(id,200);}
        for _ in 0..80 {d.begin(&headers,&json!({"method":"private-method"}));d.begin(&headers,&json!({"method":"tools/call","params":{"arguments":{"text":"private-text"}}}));}
        let v=d.snapshot();assert_eq!(v["recentRequests"].as_array().unwrap().len(),64);
        assert_eq!(v["recentRequests"][0]["sequence"],17);assert_eq!(v["recentRequests"][0]["headerVersion"],"OTHER");
        assert_eq!(v["recentRequests"][0]["eventCount"],2);assert_eq!(v["requestCounts"]["tools/call"],80);
        assert!(!v.to_string().contains("private-"));assert!(other.snapshot()["recentRequests"].as_array().unwrap().is_empty());
    }
}
