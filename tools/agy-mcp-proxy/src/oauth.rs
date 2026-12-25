use crate::broker::{bounded, Broker};
use base64ct::{Base64UrlUnpadded, Encoding};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};
fn secret() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}
fn callback(stream: &mut TcpStream, path: &str, host: &str, state: &str) -> Result<String, String> {
    stream
        .set_nonblocking(false)
        .map_err(|_| "CALLBACK_UNAVAILABLE")?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|_| "CALLBACK_UNAVAILABLE")?;
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 1024];
    while bytes.len() < 8192 {
        let n = stream.read(&mut buffer).map_err(|_| "CALLBACK_INVALID")?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..n]);
        if bytes.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| "CALLBACK_INVALID")?;
    let mut lines = text.split("\r\n");
    let first = lines.next().ok_or("CALLBACK_INVALID")?;
    let parts: Vec<_> = first.split(' ').collect();
    if parts.len() != 3
        || parts[0] != "GET"
        || parts[2] != "HTTP/1.1"
        || !lines.any(|line| {
            line.split_once(':')
                .is_some_and(|(k, v)| k.eq_ignore_ascii_case("host") && v.trim() == host)
        })
    {
        return Err("CALLBACK_INVALID".into());
    }
    let url =
        url::Url::parse(&format!("http://{host}{}", parts[1])).map_err(|_| "CALLBACK_INVALID")?;
    let params: Vec<_> = url.query_pairs().collect();
    if url.path() != path
        || params.iter().filter(|(k, _)| k == "state").count() != 1
        || !params.iter().any(|(k, v)| k == "state" && v == state)
        || params.iter().filter(|(k, _)| k == "code").count() != 1
    {
        return Err("CALLBACK_INVALID_STATE".into());
    }
    params
        .iter()
        .find(|(k, v)| k == "code" && !v.is_empty() && v.len() <= 2048)
        .map(|(_, v)| v.to_string())
        .ok_or("OWNER_AUTHORIZATION_NOT_GRANTED".into())
}
pub fn begin(broker: Arc<Broker>) -> Result<Value, String> {
    if broker.authorizing.swap(true, Ordering::SeqCst) {
        return Err("AUTHORIZATION_ALREADY_PENDING".into());
    }
    let result = (|| {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|_| "CALLBACK_UNAVAILABLE")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "CALLBACK_UNAVAILABLE")?;
        let host = listener
            .local_addr()
            .map_err(|_| "CALLBACK_UNAVAILABLE")?
            .to_string();
        let path = format!("/callback/{}", secret());
        let redirect = format!("http://{host}{path}");
        let metadata = broker
            .http
            .get(format!(
                "{}/.well-known/oauth-authorization-server",
                broker.base
            ))
            .send()
            .map_err(|_| "HOST_UNAVAILABLE")?;
        if !metadata.status().is_success() {
            return Err("HOST_UNAVAILABLE".into());
        }
        let metadata = bounded(metadata)?;
        if metadata["issuer"] != broker.base
            || metadata["token_endpoint"] != format!("{}/oauth/token", broker.base)
            || metadata["registration_endpoint"] != format!("{}/oauth/register", broker.base)
        {
            return Err("OAUTH_METADATA_INVALID".into());
        }
        let mut authorization = url::Url::parse(
            metadata["authorization_endpoint"]
                .as_str()
                .ok_or("OAUTH_METADATA_INVALID")?,
        )
        .map_err(|_| "OAUTH_METADATA_INVALID")?;
        // Starling's own entrance on this computer is plain http; every other address needs https.
        let own = url::Url::parse(&broker.base)
            .is_ok_and(|base| base.origin() == authorization.origin());
        if !(authorization.scheme() == "https" || own)
            || authorization.path() != "/oauth/authorize"
            || !authorization.username().is_empty()
            || authorization.password().is_some()
            || authorization.query().is_some()
            || authorization.fragment().is_some()
        {
            return Err("CONSENT_ENDPOINT_INVALID".into());
        }
        let registration=broker.http.post(format!("{}/oauth/register",broker.base)).json(&json!({"client_name":"Starling AGY 独立连接代理","redirect_uris":[redirect],"token_endpoint_auth_method":"none","grant_types":["authorization_code","refresh_token"],"response_types":["code"]})).send().map_err(|_|"REGISTRATION_UNCONFIRMED")?;
        if !registration.status().is_success() {
            return Err("REGISTRATION_FAILED".into());
        }
        let registered = bounded(registration)?;
        let client_id = registered["client_id"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() < 512)
            .ok_or("REGISTRATION_INVALID")?
            .to_owned();
        let verifier = secret();
        let challenge = Base64UrlUnpadded::encode_string(&Sha256::digest(verifier.as_bytes()));
        let state = secret();
        let resource = format!("{}/mcp", broker.base);
        authorization.query_pairs_mut().extend_pairs(&[
            ("client_id", client_id.as_str()),
            ("redirect_uri", &redirect),
            ("response_type", "code"),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("state", &state),
            ("resource", &resource),
            ("scope", "agbrio:instance agbrio:handoff"),
        ]);
        let b = broker.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(300) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let validated = callback(&mut stream, &path, &host, &state);
                        let valid_callback = validated.is_ok();
                        let result = validated.and_then(|code| {
                            let response = b
                                .http
                                .post(format!("{}/oauth/token", b.base))
                                .form(&[
                                    ("grant_type", "authorization_code"),
                                    ("client_id", &client_id),
                                    ("redirect_uri", &redirect),
                                    ("code", &code),
                                    ("code_verifier", &verifier),
                                    ("resource", &resource),
                                ])
                                .send()
                                .map_err(|_| "CODE_EXCHANGE_UNCONFIRMED_NO_REPLAY")?;
                            if !response.status().is_success() {
                                return Err("CODE_EXCHANGE_FAILED".into());
                            }
                            b.install(client_id.clone(), bounded(response)?)
                        });
                        let message = if result.is_ok() {
                            "Starling AGY proxy authorized. You may close this page."
                        } else {
                            "Authorization was not completed. Check the proxy status; no task was replayed."
                        };
                        let status = if result.is_ok() {
                            "200 OK"
                        } else {
                            "400 Bad Request"
                        };
                        let _=write!(stream,"HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'none'\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{message}",message.len());
                        // Invalid callbacks do not consume the pending authorization.
                        if valid_callback {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(100))
                    }
                    Err(_) => break,
                }
            }
            b.authorizing.store(false, Ordering::SeqCst);
        });
        Ok(
            json!({"authorizationUrl":authorization.as_str(),"expiresIn":300,"automaticWriteRetry":false}),
        )
    })();
    if result.is_err() {
        broker.authorizing.store(false, Ordering::SeqCst)
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(request: fn(&str) -> String) -> Result<String, String> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let client_host = host.clone();
        let client = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(&client_host).unwrap();
            stream.write_all(request(&client_host).as_bytes()).unwrap();
        });
        let (mut stream, _) = listener.accept().unwrap();
        let result = callback(&mut stream, "/callback/secret", "127.0.0.1:0", "valid");
        client.join().unwrap();
        result
    }
    #[test]
    fn wrong_host_is_rejected() {
        assert!(run(|host| format!(
            "GET /callback/secret?state=valid&code=code HTTP/1.1\r\nHost: {host}\r\n\r\n"
        ))
        .is_err());
    }
    #[test]
    fn valid_state_and_code_are_accepted() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let client_host = host.clone();
        let client = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(&client_host).unwrap();
            write!(stream,"GET /callback/secret?state=valid&code=code HTTP/1.1\r\nHost: {client_host}\r\n\r\n").unwrap();
        });
        let (mut stream, _) = listener.accept().unwrap();
        assert_eq!(
            callback(&mut stream, "/callback/secret", &host, "valid").unwrap(),
            "code"
        );
        client.join().unwrap();
    }
    #[test]
    fn csrf_state_and_duplicate_codes_are_rejected() {
        for query in [
            "state=wrong&code=code",
            "state=valid&state=wrong&code=code",
            "state=valid&code=one&code=two",
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let host = listener.local_addr().unwrap().to_string();
            let client_host = host.clone();
            let query = query.to_owned();
            let client = std::thread::spawn(move || {
                let mut stream = TcpStream::connect(&client_host).unwrap();
                write!(
                    stream,
                    "GET /callback/secret?{query} HTTP/1.1\r\nHost: {client_host}\r\n\r\n"
                )
                .unwrap();
            });
            let (mut stream, _) = listener.accept().unwrap();
            assert!(callback(&mut stream, "/callback/secret", &host, "valid").is_err());
            client.join().unwrap();
        }
    }
}
