mod broker;
mod oauth;
mod platform;
#[cfg(test)]
mod tests;
use serde_json::{json, Value};
use std::{
    io::{BufRead, Write},
    sync::Arc,
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
const LIMIT: u64 = 1048576;
async fn exchange(value: Value) -> Result<Value, String> {
    let mut pipe = tokio::net::windows::named_pipe::ClientOptions::new()
        .open(platform::pipe()?)
        .map_err(|_| "PROXY_NOT_RUNNING_NOT_SENT")?;
    let mut bytes = serde_json::to_vec(&value).map_err(|_| "INVALID_REQUEST")?;
    if bytes.len() > LIMIT as usize {
        return Err("REQUEST_TOO_LARGE_NOT_SENT".into());
    }
    bytes.push(b'\n');
    pipe.write_all(&bytes)
        .await
        .map_err(|_| "IPC_WRITE_UNCONFIRMED_NO_REPLAY")?;
    let mut line = Vec::new();
    use tokio::io::AsyncReadExt;
    BufReader::new(pipe)
        .take(LIMIT + 1)
        .read_until(b'\n', &mut line)
        .await
        .map_err(|_| "IPC_RESPONSE_UNCONFIRMED_NO_REPLAY")?;
    if line.len() > LIMIT as usize || !line.ends_with(b"\n") {
        return Err("IPC_RESPONSE_UNCONFIRMED_NO_REPLAY".into());
    }
    serde_json::from_slice(&line).map_err(|_| "IPC_RESPONSE_INVALID_UNCONFIRMED".into())
}
async fn serve() -> Result<(), String> {
    let root = platform::root()?;
    if !root.is_dir() {
        return Err("RUN_OWNER_SETUP_FIRST".into());
    }
    let config: Value = serde_json::from_slice(&platform::read(&root.join("upstream.json"))?)
        .map_err(|_| "INVALID_UPSTREAM")?;
    let base = config["upstream"]
        .as_str()
        .ok_or("INVALID_UPSTREAM")?
        .to_owned();
    let url = url::Url::parse(&base).map_err(|_| "INVALID_UPSTREAM")?;
    if url.scheme() != "http"
        || url.host_str() != Some("127.0.0.1")
        || url.port().is_none()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("ONLY_LOCAL_AGBRIO_UPSTREAM_ALLOWED".into());
    }
    // Exclusive file sharing protects auth storage even between authorization and
    // daemon processes; first_pipe_instance protects against listener replacement.
    use std::os::windows::fs::OpenOptionsExt;
    let _lease = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .share_mode(0)
        .open(root.join("broker.lock"))
        .map_err(|_| "PROXY_ALREADY_RUNNING")?;
    let broker = Arc::new(
        tokio::task::spawn_blocking(move || {
            broker::Broker::open(base.trim_end_matches('/').into(), root.join("oauth.dpapi"))
        })
        .await
        .map_err(|_| "BROKER_UNAVAILABLE")??,
    );
    let mut listener = platform::listener(true)?;
    let slots = Arc::new(tokio::sync::Semaphore::new(16));
    loop {
        listener.connect().await.map_err(|_| "PIPE_UNAVAILABLE")?;
        let current = listener;
        listener = platform::listener(false)?;
        let b = broker.clone();
        let slots = slots.clone();
        tokio::spawn(async move {
            let Ok(_permit) = slots.try_acquire_owned() else {
                return;
            };
            let mut io = BufReader::new(current);
            let mut line = Vec::new();
            use tokio::io::AsyncReadExt;
            let read = tokio::time::timeout(
                Duration::from_secs(10),
                (&mut io).take(LIMIT + 1).read_until(b'\n', &mut line),
            )
            .await;
            if !matches!(read, Ok(Ok(_))) || line.len() > LIMIT as usize || !line.ends_with(b"\n") {
                return;
            }
            let request: Value = match serde_json::from_slice(&line) {
                Ok(v) => v,
                Err(_) => return,
            };
            let response=tokio::task::spawn_blocking(move||{let result=match request["operation"].as_str(){Some("status")=>Ok(b.status()),Some("authorize")=>oauth::begin(b),Some("check")=>(||{
 let initialized=b.rpc(json!({"jsonrpc":"2.0","id":"proxy-check-init","method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"Agbrio AGY proxy readiness","version":"0.1.0"}}}))?;
 if initialized.get("error").is_some(){return Err("INITIALIZE_FAILED".into())}
 let tools=b.rpc(json!({"jsonrpc":"2.0","id":"proxy-check-tools","method":"tools/list","params":{}}))?;
 let count=tools.pointer("/result/tools").and_then(Value::as_array).filter(|v|!v.is_empty()).ok_or("TOOLS_DISCOVERY_FAILED")?.len();Ok(json!({"state":"CONNECTED","toolCount":count,"businessMessagesSent":0,"automaticWriteRetry":false}))
 })(),Some("rpc")=>b.rpc_with_protocol(request["message"].clone(),request["protocolVersion"].as_str().unwrap_or("2025-03-26")),_=>Err("INVALID_OPERATION".into())};match result{Ok(v)=>json!({"ok":true,"value":v}),Err(e)=>json!({"ok":false,"error":e,"automaticWriteRetry":false})}}).await;
            if let Ok(value) = response {
                if let Ok(mut bytes) = serde_json::to_vec(&value) {
                    if bytes.len() <= LIMIT as usize {
                        bytes.push(b'\n');
                        let _ = io.get_mut().write_all(&bytes).await;
                    }
                }
            }
        });
    }
}
fn error(input: &Value, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":input["id"],"error":{"code":-32001,"message":message,"data":{"automaticWriteRetry":false}}})
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let operation = std::env::args().nth(1).unwrap_or_default();
    let result = match operation.as_str() {
        "serve" => serve().await,
        "status" | "authorize" | "check" => match exchange(json!({"operation":operation})).await {
            Ok(v) => {
                println!("{v}");
                if v["ok"] == true {
                    Ok(())
                } else {
                    Err("PROXY_OPERATION_FAILED".into())
                }
            }
            Err(e) => Err(e),
        },
        "stdio" => {
            let runtime = tokio::runtime::Handle::current();
            tokio::task::spawn_blocking(move || {
                let stdin = std::io::stdin();
                let mut input = std::io::BufReader::new(stdin.lock());
                let mut protocol = String::from("2025-03-26");
                loop {
                    let mut line = Vec::new();
                    use std::io::Read;
                    let count = (&mut input)
                        .take(LIMIT + 1)
                        .read_until(b'\n', &mut line)
                        .map_err(|_| "STDIO_UNAVAILABLE")?;
                    if count == 0 {
                        break;
                    }
                    if line.len() > LIMIT as usize {
                        return Err("REQUEST_TOO_LARGE_NOT_SENT".into());
                    }
                    let v: Value = serde_json::from_slice(&line).map_err(|_| "INVALID_JSON_RPC")?;
                    let proposed = if v["method"] == "server/discover" {
                        "2026-07-28".to_owned()
                    } else if v["method"] == "initialize" {
                        v.pointer("/params/protocolVersion")
                            .and_then(Value::as_str)
                            .unwrap_or(&protocol)
                            .to_owned()
                    } else {
                        protocol.clone()
                    };
                    let result = runtime.block_on(async {
                        tokio::time::timeout(
                            Duration::from_secs(95),
                            exchange(
                                json!({"operation":"rpc","message":v,"protocolVersion":proposed}),
                            ),
                        )
                        .await
                    });
                    if v.get("id").is_some() {
                        let output = match result {
                            Ok(Ok(r)) if r["ok"] == true => r["value"].clone(),
                            Ok(Ok(r)) => error(&v, r["error"].as_str().unwrap_or("PROXY_ERROR")),
                            _ => error(&v, "PROXY_RESULT_UNCONFIRMED_NO_REPLAY"),
                        };
                        if matches!(v["method"].as_str(), Some("initialize" | "server/discover"))
                            && output.get("error").is_none()
                        {
                            protocol = output
                                .pointer("/result/protocolVersion")
                                .and_then(Value::as_str)
                                .unwrap_or(&proposed)
                                .to_owned();
                        }
                        let mut stdout = std::io::stdout().lock();
                        writeln!(stdout, "{output}")
                            .and_then(|_| stdout.flush())
                            .map_err(|_| "STDIO_UNAVAILABLE")?;
                    }
                }
                Ok(())
            })
            .await
            .unwrap_or_else(|_| Err("STDIO_UNAVAILABLE".into()))
        }
        _ => Err("USAGE: agy-mcp-proxy serve|status|authorize|stdio".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
