use super::*;
use crate::broker::{Broker, Credentials};
use std::{
    io::Read,
    net::TcpListener,
    sync::atomic::{AtomicUsize, Ordering},
};
#[path = "../../../src-tauri/src/antigravity/proxy_config.rs"]
mod proxy_config;
fn folder() -> std::path::PathBuf {
    let p =
        std::path::PathBuf::from("D:/desktop/临时处理/Agbrio_模型与额度诊断_1202/proxy-fixtures")
            .join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&p).unwrap();
    p
}
fn pair() -> Value {
    json!({"access_token":"fixture-access-new","refresh_token":"fixture-refresh-new","token_type":"Bearer","expires_in":3600,"scope":"agbrio:instance"})
}
fn fixture(replies: Vec<(u16, Value)>) -> (String, Arc<AtomicUsize>, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    fixture_at(listener, replies)
}
fn fixture_at(
    listener: TcpListener,
    replies: Vec<(u16, Value)>,
) -> (String, Arc<AtomicUsize>, std::thread::JoinHandle<()>) {
    listener.set_nonblocking(true).unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let count = Arc::new(AtomicUsize::new(0));
    let hits = count.clone();
    let task = std::thread::spawn(move || {
        for (status, mut v) in replies {
            let start = std::time::Instant::now();
            let (mut stream, _) = loop {
                match listener.accept() {
                    Ok(v) => break v,
                    Err(_) => {
                        assert!(
                            start.elapsed() < Duration::from_secs(8),
                            "missing fixture request"
                        );
                        std::thread::sleep(Duration::from_millis(10))
                    }
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let n = stream.read(&mut buffer).unwrap();
                assert!(n > 0);
                bytes.extend_from_slice(&buffer[..n]);
                if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&bytes[..at]).to_lowercase();
                    let size = head
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:"))
                        .map(|s| s.trim().parse::<usize>().unwrap())
                        .unwrap_or(0);
                    if bytes.len() >= at + 4 + size {
                        break;
                    }
                }
            }
            if let Some(expected) = v
                .as_object_mut()
                .and_then(|v| v.remove("__expectedProtocol"))
            {
                let request = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
                assert!(request.lines().any(|line| line.trim_end()
                    == format!("mcp-protocol-version: {}", expected.as_str().unwrap())));
            }
            hits.fetch_add(1, Ordering::SeqCst);
            let body = v.to_string();
            write!(stream,"HTTP/1.1 {status} fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    (base, count, task)
}
fn seeded(base: String) -> Arc<Broker> {
    let broker = Arc::new(Broker::open(base, folder().join("oauth.dpapi")).unwrap());
    let c = Credentials {
        client_id: "fixture-client".into(),
        access_token: "fixture-access-old".into(),
        refresh_token: "fixture-refresh-old".into(),
        expires_at: 1,
        inflight: false,
        scope: "agbrio:instance".into(),
    };
    broker.persist(&c).unwrap();
    *broker.credentials.lock().unwrap() = c;
    broker
}
#[test]
fn concurrent_clients_rotate_once_and_restart_uses_persisted_pair() {
    let (base, count, server) = fixture(vec![(200, pair())]);
    let b = seeded(base.clone());
    let mut clients = Vec::new();
    for _ in 0..12 {
        let b = b.clone();
        clients.push(std::thread::spawn(move || b.token().unwrap()));
    }
    for c in clients {
        assert_eq!(c.join().unwrap(), "fixture-access-new")
    }
    server.join().unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 1);
    let reopened = Broker::open(base, b.path.clone()).unwrap();
    assert_eq!(reopened.token().unwrap(), "fixture-access-new");
    assert!(
        !String::from_utf8_lossy(&std::fs::read(&b.path).unwrap()).contains("fixture-refresh-new")
    );
}
#[test]
fn crash_during_refresh_never_reuses_old_token() {
    let b = seeded("http://127.0.0.1:1".into());
    {
        let mut c = b.credentials.lock().unwrap();
        c.inflight = true;
        b.persist(&c).unwrap();
    }
    let reopened = Broker::open(b.base.clone(), b.path.clone()).unwrap();
    assert_eq!(
        reopened.token().unwrap_err(),
        "REFRESH_UNCONFIRMED_REAUTHORIZE_NO_REPLAY"
    );
}
#[test]
fn invalid_grant_keeps_fence_and_never_retries() {
    let (base, count, server) = fixture(vec![(400, json!({"error":"invalid_grant"}))]);
    let b = seeded(base);
    assert!(b.token().is_err());
    assert!(b.token().unwrap_err().contains("NO_REPLAY"));
    server.join().unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
#[test]
fn explicit_retryable_refresh_failure_keeps_credentials_and_cools_down() {
    let (base, count, server) = fixture(vec![(503, json!({"error":"temporarily_unavailable"}))]);
    let b = seeded(base);
    assert_eq!(b.token().unwrap_err(), "UPSTREAM_COOLDOWN");
    assert_eq!(b.token().unwrap_err(), "UPSTREAM_COOLDOWN");
    assert!(!b.credentials.lock().unwrap().inflight);
    server.join().unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
#[test]
fn unauthorized_tool_call_is_not_replayed_and_does_not_erase_refresh() {
    let (base, count, server) = fixture(vec![(401, json!({"error":"invalid_token"}))]);
    let b = seeded(base);
    b.credentials.lock().unwrap().expires_at = broker::now() + 3600;
    let call =
        json!({"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"fixture_write"}});
    assert_eq!(b.rpc(call).unwrap_err(), "MCP_UNAUTHORIZED_NOT_REPLAYED");
    assert_eq!(
        b.credentials.lock().unwrap().refresh_token,
        "fixture-refresh-old"
    );
    server.join().unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
#[test]
fn upstream_service_failure_does_not_touch_or_rotate_auth() {
    let (base, count, server) = fixture(vec![(503, json!({"error":"unavailable"}))]);
    let b = seeded(base);
    b.credentials.lock().unwrap().expires_at = broker::now() + 3600;
    let call = json!({"jsonrpc":"2.0","id":1,"method":"tools/call"});
    assert!(b.rpc(call.clone()).is_err());
    assert_eq!(b.rpc(call).unwrap_err(), "UPSTREAM_COOLDOWN_NOT_SENT");
    assert!(!b.credentials.lock().unwrap().inflight);
    server.join().unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
#[test]
fn mismatch_response_ids_are_unconfirmed_and_never_retried() {
    let (base, count, server) = fixture(vec![(200, json!({"jsonrpc":"2.0","id":999,"result":{}}))]);
    let b = seeded(base);
    b.credentials.lock().unwrap().expires_at = broker::now() + 3600;
    assert!(b
        .rpc(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
        .unwrap_err()
        .contains("UNCONFIRMED"));
    server.join().unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
#[test]
fn tampered_dpapi_storage_is_rejected() {
    let p = folder().join("oauth.dpapi");
    std::fs::write(&p, b"not encrypted credentials").unwrap();
    assert!(Broker::open("http://127.0.0.1:1".into(), p).is_err());
}
#[test]
fn windows_lease_excludes_second_daemon() {
    use std::os::windows::fs::OpenOptionsExt;
    let p = folder().join("broker.lock");
    let _a = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .share_mode(0)
        .open(&p)
        .unwrap();
    assert!(std::fs::OpenOptions::new()
        .write(true)
        .share_mode(0)
        .open(p)
        .is_err());
}
#[test]
fn pipe_name_is_scoped_to_current_user() {
    let sid = platform::sid().unwrap();
    assert!(sid.starts_with("S-1-5-"));
    assert!(platform::pipe()
        .unwrap()
        .starts_with(r"\\.\pipe\agbrio-agy-oauth-v1-"));
}
#[test]
fn adapter_only_accepts_owner_pinned_stdio_and_rejects_changed_binary() {
    use sha2::{Digest, Sha256};
    let root = folder();
    let bin = root.join("versions/v1/agy-mcp-proxy.exe");
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    std::fs::write(&bin, b"fixture executable").unwrap();
    let manifest = root.join("bridge.json");
    std::fs::write(&manifest,json!({"enabled":true,"executable":bin,"sha256":format!("{:x}",Sha256::digest(b"fixture executable"))}).to_string()).unwrap();
    let entry = json!({"command":bin,"args":["stdio"],"env":{}});
    let result = proxy_config::configured(&entry, &manifest).unwrap();
    assert_eq!(result[0]["env"], json!([]));
    assert_eq!(result[0]["args"], json!(["stdio"]));
    let mut other = entry.clone();
    other["args"] = json!(["serve"]);
    assert!(proxy_config::configured(&other, &manifest).is_err());
    other = entry.clone();
    other["env"] = json!({"TOKEN":"forbidden"});
    assert!(proxy_config::configured(&other, &manifest).is_err());
    std::fs::write(&bin, b"changed executable").unwrap();
    assert!(proxy_config::configured(&entry, &manifest)
        .unwrap_err()
        .contains("CHANGED"));
}

#[test]
fn host_offline_does_not_consume_refresh_or_require_new_consent() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let b = seeded(base);
    assert_eq!(b.token().unwrap_err(), "HOST_OFFLINE_REFRESH_NOT_SENT");
    assert!(!b.credentials.lock().unwrap().inflight);
    let reopened = Broker::open(b.base.clone(), b.path.clone()).unwrap();
    assert!(!reopened.credentials.lock().unwrap().inflight);
    assert_eq!(
        reopened.credentials.lock().unwrap().refresh_token,
        "fixture-refresh-old"
    );
}

#[test]
fn standard_oauth_registration_pkce_callback_and_exchange_persist_one_pair() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let metadata = json!({"issuer":origin,"authorization_endpoint":"https://consent.fixture.invalid/oauth/authorize","registration_endpoint":format!("{origin}/oauth/register"),"token_endpoint":format!("{origin}/oauth/token")});
    let (base, count, server) = fixture_at(
        listener,
        vec![
            (200, metadata),
            (201, json!({"client_id":"new-fixture-client"})),
            (200, pair()),
        ],
    );
    let b = seeded(base);
    let result = oauth::begin(b.clone()).unwrap();
    let url = url::Url::parse(result["authorizationUrl"].as_str().unwrap()).unwrap();
    let params: std::collections::HashMap<_, _> = url
        .query_pairs()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    assert_eq!(params["code_challenge_method"], "S256");
    assert_eq!(params["code_challenge"].len(), 43);
    let redirect = url::Url::parse(&params["redirect_uri"]).unwrap();
    let host = format!("127.0.0.1:{}", redirect.port().unwrap());
    let mut stream = std::net::TcpStream::connect(&host).unwrap();
    write!(
        stream,
        "GET {}?code=fixture-code&state={} HTTP/1.1\r\nHost: {host}\r\n\r\n",
        redirect.path(),
        params["state"]
    )
    .unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"));
    server.join().unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 3);
    assert_eq!(
        b.credentials.lock().unwrap().client_id,
        "new-fixture-client"
    );
    assert_eq!(b.token().unwrap(), "fixture-access-new");
}

#[test]
fn sign_in_may_use_the_hosts_own_local_page_but_no_other_plain_http() {
    let ask = |page: &dyn Fn(&str) -> String, replies: usize| {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let metadata = json!({"issuer":origin,"authorization_endpoint":page(&origin),"registration_endpoint":format!("{origin}/oauth/register"),"token_endpoint":format!("{origin}/oauth/token")});
        let mut all = vec![
            (200, metadata),
            (201, json!({"client_id":"new-fixture-client"})),
        ];
        all.truncate(replies);
        let (base, _, server) = fixture_at(listener, all);
        let result = oauth::begin(seeded(base.clone()));
        server.join().unwrap();
        (base, result)
    };
    let (base, own) = ask(&|origin| format!("{origin}/oauth/authorize"), 2);
    assert!(own.unwrap()["authorizationUrl"]
        .as_str()
        .unwrap()
        .starts_with(&format!("{base}/oauth/authorize?")));
    for other in [
        "http://127.0.0.1:1/oauth/authorize",
        "http://consent.fixture.invalid/oauth/authorize",
    ] {
        let (_, refused) = ask(&|_| other.to_owned(), 1);
        assert_eq!(refused.unwrap_err(), "CONSENT_ENDPOINT_INVALID", "{other}");
    }
}

#[test]
fn negotiated_modern_protocol_can_forward_events_without_replay() {
    let (base, count, server) = fixture(vec![(
        200,
        json!({"jsonrpc":"2.0","id":8,"result":{"accepted":true},"__expectedProtocol":"2026-07-28"}),
    )]);
    let b = seeded(base);
    b.credentials.lock().unwrap().expires_at = broker::now() + 3600;
    let result = b
        .rpc_with_protocol(
            json!({"jsonrpc":"2.0","id":8,"method":"events/subscribe","params":{}}),
            "2026-07-28",
        )
        .unwrap();
    assert_eq!(result["result"]["accepted"], true);
    server.join().unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(
        b.rpc_with_protocol(
            json!({"jsonrpc":"2.0","id":9,"method":"tools/list"}),
            "bad\r\nheader"
        )
        .unwrap_err(),
        "UNSUPPORTED_MCP_PROTOCOL_NOT_SENT"
    );
}
