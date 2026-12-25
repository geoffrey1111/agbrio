//! Independent MCP bearer audience and owner-consented OAuth/PKCE.
//! Temporary OAuth exchanges are bounded and fail closed on Host restart.
use super::*;
use axum::{extract::Form,response::{Response,Html,Redirect}};
use base64ct::{Base64UrlUnpadded,Encoding};
use sha2::{Digest,Sha256};
use std::collections::HashMap;

const SCOPE:&str="agbrio:handoff";
const INSTANCE_SCOPE:&str="agbrio:instance";
// OAuth scope is a space-delimited set, not one enum value. A client may
// request both advertised scopes; owner consent still selects one existing
// grant, and the token returns only that grant's scope (never their union).
fn valid_scope_request(scope:&str)->bool{
 !scope.is_empty()&&scope.len()<=128&&scope.split(' ').all(|s|s==SCOPE||s==INSTANCE_SCOPE)
}
fn scope_allows_grant(scope:&str,grant_scope:&str)->bool{
 let required=match grant_scope{"INSTANCE"=>INSTANCE_SCOPE,"BRIDGE"=>SCOPE,_=>return false};
 scope.is_empty()||scope.split(' ').any(|s|s==required)
}
fn clock()->u64{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()}
fn secret()->String{format!("{}{}",uuid::Uuid::new_v4().simple(),uuid::Uuid::new_v4().simple())}
fn digest(s:&str)->String{format!("{:x}",Sha256::digest(s.as_bytes()))}
/// `local` marks a registration through this computer's own entrance, which no web page can use.
#[derive(Clone,Serialize,Deserialize)]struct Client{name:String,redirects:Vec<String>,expires:u64,#[serde(default)]refresh:bool,#[serde(default)]local:bool}
const INTENT_SECONDS:u64=300;
#[derive(Clone)]struct Intent{client:Client,client_id:String,redirect:String,challenge:String,state:String,resource:String,scope:String,expires:u64,local:bool}
struct Code{intent:Intent,grant_id:String}
#[derive(Default)]pub(super) struct AssistantOAuth{clients:HashMap<String,Client>,intents:HashMap<String,Intent>,codes:HashMap<String,Code>,path:Option<PathBuf>,fault:bool}
impl AssistantOAuth{
 pub(super) fn open(path:PathBuf)->Self{
    let mut auth=Self{path:Some(path.clone()),..Self::default()};
    if path.exists(){match fs::read(&path).ok().and_then(|b|serde_json::from_slice::<HashMap<String,Client>>(&b).ok()){
        Some(clients) if clients.len()<=128&&clients.values().all(|c|!c.name.is_empty()&&c.name.len()<=120&&!c.redirects.is_empty()&&c.redirects.len()<=8&&c.redirects.iter().all(|r|redirect_allowed(r)))=>auth.clients=clients,
        _=>auth.fault=true,
    }}auth.prune();auth
 }
 fn save(&self)->Result<(),ApiError>{if let Some(path)=&self.path{
    fs::create_dir_all(path.parent().ok_or_else(bad)?).map_err(|_|ApiError(StatusCode::SERVICE_UNAVAILABLE,"ASSISTANT_AUTH_STORE_UNAVAILABLE".into()))?;
    let temporary=path.with_extension("pending");let bytes=serde_json::to_vec(&self.clients).map_err(|_|bad())?;
    fs::write(&temporary,bytes).and_then(|_|fs::rename(temporary,path)).map_err(|_|ApiError(StatusCode::SERVICE_UNAVAILABLE,"ASSISTANT_AUTH_STORE_UNAVAILABLE".into()))?;
 }Ok(())}
 fn prune(&mut self){let time=clock();self.clients.retain(|_,c|c.expires>time);self.intents.retain(|_,v|v.expires>time);self.codes.retain(|_,c|c.intent.expires>time);}
}
fn oauth(state:&MobileHttpState)->Result<std::sync::MutexGuard<'_,AssistantOAuth>,ApiError>{let auth=state.assistant_oauth.lock().map_err(|_|ApiError(StatusCode::SERVICE_UNAVAILABLE,"ASSISTANT_AUTH_UNAVAILABLE".into()))?;if auth.fault{return Err(ApiError(StatusCode::SERVICE_UNAVAILABLE,"ASSISTANT_AUTH_STORE_INVALID".into()));}Ok(auth)}
fn boundary(headers:&HeaderMap,state:&MobileHttpState)->Result<(),ApiError>{
 pairing_boundary(headers,state,false)?;
 if headers.get("origin").is_some_and(|v|v.to_str().ok()!=Some(state.config.allowed_origin.as_str())){return Err(ApiError(StatusCode::FORBIDDEN,"Origin is not allowed".into()));}Ok(())
}
fn bad()->ApiError{ApiError(StatusCode::BAD_REQUEST,"ASSISTANT_OAUTH_REQUEST_INVALID".into())}
fn resource(state:&MobileHttpState)->String{format!("{}/mcp",state.config.allowed_origin.trim_end_matches('/'))}
/// This computer's own entrance, so a local assistant does not depend on the public path.
/// Only /mcp and its metadata use it. A browser sends Origin on any POST that could carry a
/// token, so requiring none keeps web pages out, and a bearer token is still required.
fn local_origin(state:&MobileHttpState)->String{format!("http://127.0.0.1:{}",state.config.port)}
fn local_resource(state:&MobileHttpState)->String{format!("{}/mcp",local_origin(state))}
fn local_caller(headers:&HeaderMap,state:&MobileHttpState)->bool{headers.get("host").and_then(|v|v.to_str().ok())==Some(format!("127.0.0.1:{}",state.config.port).as_str())&&!headers.contains_key("origin")}
/// True for the local entrance. Everything else keeps the exact public boundary.
fn resource_boundary(headers:&HeaderMap,state:&MobileHttpState)->Result<bool,ApiError>{if local_caller(headers,state){return Ok(true);}boundary(headers,state)?;Ok(false)}
/// Sign-ins made before a public address was added carry the local audience. They keep working,
/// but only through this computer's own entrance.
fn earlier_audience(state:&MobileHttpState,local:bool)->Option<String>{let own=local_resource(state);(local&&own!=resource(state)).then_some(own)}
/// One grant, one audience: both entrances reach the same resource.
fn canonical_resource(state:&MobileHttpState,value:&str)->String{if value==local_resource(state){resource(state)}else{value.to_owned()}}
pub(super) async fn metadata(State(state):State<MobileHttpState>,headers:HeaderMap)->ApiResult<serde_json::Value>{
 let local=resource_boundary(&headers,&state)?;let origin=&state.config.allowed_origin;
 Ok(Json(serde_json::json!({"resource":if local{local_resource(&state)}else{resource(&state)},"authorization_servers":[if local{local_origin(&state)}else{origin.clone()}],"scopes_supported":[SCOPE,INSTANCE_SCOPE],"bearer_methods_supported":["header"]})))
}
pub(super) async fn authorization_metadata(State(state):State<MobileHttpState>,headers:HeaderMap)->ApiResult<serde_json::Value>{
 let local=resource_boundary(&headers,&state)?;let origin=if local{local_origin(&state)}else{state.config.allowed_origin.clone()};
 Ok(Json(serde_json::json!({"issuer":origin,"authorization_endpoint":format!("{origin}/oauth/authorize"),"token_endpoint":format!("{origin}/oauth/token"),"registration_endpoint":format!("{origin}/oauth/register"),"response_types_supported":["code"],"grant_types_supported":["authorization_code","refresh_token"],"code_challenge_methods_supported":["S256"],"token_endpoint_auth_methods_supported":["none"],"scopes_supported":[SCOPE,INSTANCE_SCOPE],"client_id_metadata_document_supported":false})))
}
fn default_client_name()->String{"MCP client".into()}
#[derive(Deserialize)]pub(super) struct Registration{#[serde(default="default_client_name")]client_name:String,redirect_uris:Vec<String>,token_endpoint_auth_method:Option<String>,grant_types:Option<Vec<String>>,response_types:Option<Vec<String>>}
fn redirect_allowed(value:&str)->bool{
 let Ok(u)=url::Url::parse(value)else{return false};
 u.username().is_empty()&&u.password().is_none()&&u.fragment().is_none()&&u.host_str().is_some()&&value.len()<2048&&
 (u.scheme()=="https"||(u.scheme()=="http"&&matches!(u.host_str(),Some("127.0.0.1"|"[::1]"|"localhost")))||workbuddy_redirect_allowed(value,&u))
}
// This is an OAuth native-app redirect, NOT an event webhook. Keep callback
// delivery's HTTPS/public-address checks separate and unchanged. Validate the
// raw canonical path too: URL normalization must not admit traversal/escapes.
fn workbuddy_redirect_allowed(value:&str,u:&url::Url)->bool{
 let Some(source)=value.strip_prefix("workbuddy://workbuddy/mcp/connector%3A").or_else(||value.strip_prefix("workbuddy://workbuddy/mcp/connector%3a")).and_then(|s|s.strip_suffix("/oauth/callback"))else{return false};
 u.scheme()=="workbuddy"&&u.host_str()==Some("workbuddy")&&u.port().is_none()&&u.query().is_none()&&
 !source.is_empty()&&source.len()<=128&&source.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')&&source.as_bytes()[0].is_ascii_alphanumeric()
}
pub(super) async fn register(State(state):State<MobileHttpState>,headers:HeaderMap,Json(input):Json<Registration>)->Result<(StatusCode,Json<serde_json::Value>),ApiError>{
 let local=resource_boundary(&headers,&state)?;
 // Refresh is opt-in at registration. Legacy clients deserialize refresh=false;
 // their existing authorization/token semantics and credentials are preserved.
 if input.client_name.trim().is_empty()||input.client_name.len()>120||input.redirect_uris.is_empty()||input.redirect_uris.len()>8||!input.redirect_uris.iter().all(|v|redirect_allowed(v))||input.token_endpoint_auth_method.as_deref().is_some_and(|m|m!="none")||input.grant_types.as_ref().is_some_and(|g|!g.iter().any(|v|v=="authorization_code")||g.len()>2||g.iter().any(|v|v!="authorization_code"&&v!="refresh_token")||(g.len()==2&&g[0]==g[1]))||input.response_types.as_ref().is_some_and(|g|g!=&["code"]){return Err(bad());}
 let mut auth=oauth(&state)?;auth.prune();if auth.clients.len()>=128{return Err(ApiError(StatusCode::TOO_MANY_REQUESTS,"ASSISTANT_CLIENT_LIMIT".into()));}
 let refresh=input.grant_types.as_ref().is_some_and(|g|g.iter().any(|v|v=="refresh_token"));
 let id=uuid::Uuid::new_v4().to_string();auth.clients.insert(id.clone(),Client{name:input.client_name.clone(),redirects:input.redirect_uris.clone(),expires:clock()+3600,refresh,local});
 if let Err(e)=auth.save(){auth.clients.remove(&id);return Err(e);}
 Ok((StatusCode::CREATED,Json(serde_json::json!({"client_id":id,"client_id_issued_at":clock(),"client_name":input.client_name,"redirect_uris":input.redirect_uris,"token_endpoint_auth_method":"none","grant_types":if refresh{vec!["authorization_code","refresh_token"]}else{vec!["authorization_code"]},"response_types":["code"]}))))
}
#[derive(Deserialize)]pub(super) struct Authorization{client_id:String,redirect_uri:String,response_type:String,code_challenge:String,code_challenge_method:String,state:String,resource:String,scope:Option<String>}
pub(super) async fn authorize(State(state):State<MobileHttpState>,headers:HeaderMap,Query(input):Query<Authorization>)->Result<Redirect,ApiError>{
 let local=resource_boundary(&headers,&state)?;let mut auth=oauth(&state)?;auth.prune();let client=auth.clients.get(&input.client_id).cloned().ok_or_else(bad)?;
 let requested=canonical_resource(&state,&input.resource);
 if input.response_type!="code"||input.code_challenge_method!="S256"||input.code_challenge.len()!=43||!input.code_challenge.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')||!client.redirects.contains(&input.redirect_uri)||requested!=resource(&state)||input.scope.as_deref().is_some_and(|s|!valid_scope_request(s))||input.state.is_empty()||input.state.len()>2048{return Err(bad());}
 if auth.intents.len()>=128{return Err(ApiError(StatusCode::TOO_MANY_REQUESTS,"ASSISTANT_AUTHORIZATION_LIMIT".into()));}
 let id=secret();crate::owner_authorization::observed(&id,&client.name,&input.redirect_uri,&requested,clock()+INTENT_SECONDS);auth.intents.insert(id.clone(),Intent{client,client_id:input.client_id,redirect:input.redirect_uri,challenge:input.code_challenge,state:input.state,resource:requested,scope:input.scope.unwrap_or_default(),expires:clock()+INTENT_SECONDS,local});
 // The consent page needs the owner's own signed-in address, so a local request continues there.
 Ok(Redirect::to(&format!("{}/assistant/connect?request={id}",if local{state.config.allowed_origin.trim_end_matches('/')}else{""})))
}
pub(super) async fn page(State(state):State<MobileHttpState>,headers:HeaderMap)->Result<Response,ApiError>{
 boundary(&headers,&state)?;let nonce=secret();let html=include_str!("assistant_consent.html").replace("{{NONCE}}",&nonce);
 let mut response=Html(html).into_response();
 response.headers_mut().insert("content-security-policy",format!("default-src 'none'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'").parse().unwrap());
 response.headers_mut().insert("referrer-policy",HeaderValue::from_static("no-referrer"));
 response.headers_mut().insert("cache-control",HeaderValue::from_static("no-store"));Ok(response)
}
#[derive(Deserialize)]pub(super) struct IntentQuery{request:String}
pub(super) async fn consent_info(State(state):State<MobileHttpState>,headers:HeaderMap,Query(input):Query<IntentQuery>)->ApiResult<serde_json::Value>{
 authenticated(&headers,&state,false).await?;
 let intent={let mut auth=oauth(&state)?;auth.prune();auth.intents.get(&input.request).cloned().ok_or_else(bad)?};
 let grants=state.core.store.assistant_grants().map_err(core_error)?.into_iter().filter(|g|state.core.store.assistant_grant(&g.id).is_ok()).filter(|g|scope_allows_grant(&intent.scope,&g.scope)).map(|g|{
    let b=if g.scope=="INSTANCE"{None}else{Some(state.core.store.role_bridge(&g.workstream_id)?)};
    Ok(serde_json::json!({"grant":g,"bindings":b,"scope":g.scope}))
 }).collect::<Result<Vec<_>,String>>().map_err(core_error)?;
 Ok(Json(serde_json::json!({"clientName":intent.client.name,"redirectUri":intent.redirect,"grants":grants})))
}
#[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]pub(super) struct Consent{request:String,grant_id:Option<String>,allow:bool}
pub(super) async fn consent(State(state):State<MobileHttpState>,headers:HeaderMap,Json(input):Json<Consent>)->ApiResult<serde_json::Value>{
 authenticated(&headers,&state,true).await?;let mut auth=oauth(&state)?;auth.prune();
 let intent=auth.intents.get(&input.request).cloned().ok_or_else(bad)?;
 let redirect=if input.allow{
    let gid=input.grant_id.ok_or_else(bad)?;let g=state.core.store.assistant_grant(&gid).map_err(core_error)?;
    allow(&mut auth,&input.request,intent,&g)?
 }else{
    let mut redirect=url::Url::parse(&intent.redirect).map_err(|_|bad())?;redirect.query_pairs_mut().append_pair("error","access_denied").append_pair("state",&intent.state);
    auth.intents.remove(&input.request);crate::owner_authorization::consumed(&input.request);redirect
 };
 Ok(Json(serde_json::json!({"redirect":redirect.as_str()})))
}
/// Turns one pending request into a one-use code for the client that asked.
fn allow(auth:&mut AssistantOAuth,request:&str,intent:Intent,grant:&router_core::store::assistant::AssistantGrant)->Result<url::Url,ApiError>{
 if !scope_allows_grant(&intent.scope,&grant.scope){return Err(bad());}
 let mut redirect=url::Url::parse(&intent.redirect).map_err(|_|bad())?;
 if let Some(c)=auth.clients.get_mut(&intent.client_id){c.expires=clock()+90*86400;}auth.save()?;
 let code=secret();redirect.query_pairs_mut().append_pair("code",&code).append_pair("state",&intent.state);
 let mut code_intent=intent;code_intent.expires=clock()+60;
 auth.codes.insert(digest(&code),Code{intent:code_intent,grant_id:grant.id.clone()});
 auth.intents.remove(request);crate::owner_authorization::consumed(request);Ok(redirect)
}
/// Finishes the sign-in the owner just started with "connect" in the desktop app, without a second
/// confirmation in a browser. Not reachable over HTTP. It only accepts a request that registered and
/// asked through this computer's own entrance after that click and returns to this computer, and
/// nothing when more than one qualifies; those still go to the consent page.
#[derive(Clone)]pub(crate) struct OwnerSignIn(pub(super) Arc<Mutex<AssistantOAuth>>);
impl OwnerSignIn{
 pub(crate) fn finish(&self,core:&RouterCore,since:u64)->Result<Option<url::Url>,String>{
    let mut auth=self.0.lock().map_err(|_|"ASSISTANT_AUTH_UNAVAILABLE")?;if auth.fault{return Err("ASSISTANT_AUTH_STORE_INVALID".into());}auth.prune();
    let mut waiting=auth.intents.iter().filter(|(_,i)|i.local&&i.client.local&&i.expires>=since+INTENT_SECONDS&&crate::owner_authorization::local_callback(&i.redirect)).map(|(id,i)|(id.clone(),i.clone()));
    let Some((id,intent))=waiting.next()else{return Ok(None)};if waiting.next().is_some(){return Err("CLAUDE_AUTH_REQUEST_AMBIGUOUS".into());}drop(waiting);
    let grant=core.store.assistant_grants()?.into_iter().filter(|g|g.scope=="INSTANCE"&&g.approval_mode=="CONVERSATION_REVIEW"&&core.store.assistant_grant(&g.id).is_ok()).max_by_key(|g|g.expires_at).ok_or("CLAUDE_AUTH_GRANT_MISSING")?;
    allow(&mut auth,&id,intent,&grant).map(Some).map_err(|error|error.1)
 }
}
#[derive(Deserialize)]pub(super) struct Exchange{grant_type:String,#[serde(default)]code:String,client_id:String,#[serde(default)]redirect_uri:String,#[serde(default)]code_verifier:String,#[serde(default)]resource:String,#[serde(default)]refresh_token:String,scope:Option<String>}
pub(super) async fn token(State(state):State<MobileHttpState>,headers:HeaderMap,Form(input):Form<Exchange>)->Result<Response,ApiError>{
 let local=resource_boundary(&headers,&state)?;
 if input.grant_type=="refresh_token"{
  let audience=if input.resource.is_empty(){resource(&state)}else{canonical_resource(&state,&input.resource)};
  let result=if audience!=resource(&state){Err("ASSISTANT_OAUTH_INVALID_GRANT".into())}else{
   let store=state.core.store.clone();let earlier=earlier_audience(&state,local);
   match tokio::task::spawn_blocking(move||{let refresh=|audience:&str|store.refresh_assistant_oauth_tokens(&input.refresh_token,&input.client_id,audience,input.scope.as_deref());match(refresh(&audience),earlier){(Err(code),Some(earlier))if code=="ASSISTANT_OAUTH_INVALID_GRANT"=>refresh(&earlier),(result,_)=>result}}).await{
    Ok(result)=>result,Err(_)=>Err("ASSISTANT_AUTH_WORKER_UNAVAILABLE".into()),
   }
  };
  state.assistant_discovery.authorization("REFRESH",result.as_ref().err().map(String::as_str));
  return Ok(match result{Ok(pair)=>oauth_token_response(serde_json::json!({"access_token":pair.access_token,"refresh_token":pair.refresh_token,"token_type":"Bearer","expires_in":(pair.expires_at/1000-clock() as i64).max(0),"scope":pair.scope})),Err(code)=>oauth_refresh_error(&code)});
 }
 let mut auth=oauth(&state)?;auth.prune();
 let requested=canonical_resource(&state,&input.resource);
 let code=auth.codes.get(&digest(&input.code)).ok_or_else(bad)?;
 if input.grant_type!="authorization_code"||input.client_id!=code.intent.client_id||input.redirect_uri!=code.intent.redirect||requested!=code.intent.resource||requested!=resource(&state)||!(43..=128).contains(&input.code_verifier.len())||!input.code_verifier.bytes().all(|b|b.is_ascii_alphanumeric()||b"-._~".contains(&b))||Base64UrlUnpadded::encode_string(&Sha256::digest(input.code_verifier.as_bytes()))!=code.intent.challenge{return Err(bad());}
 let grant=state.core.store.assistant_grant(&code.grant_id).map_err(core_error)?;
 // Tokens are revocable via the owner grant, expire no later than it, and never
 // authenticate human/device routes. Only their one-way hashes are persisted.
 let result=if code.intent.client.refresh{
  let pair=state.core.store.issue_assistant_oauth_tokens(&grant.id,&input.client_id,&requested).map_err(core_error)?;
  serde_json::json!({"access_token":pair.access_token,"refresh_token":pair.refresh_token,"token_type":"Bearer","expires_in":(pair.expires_at/1000-clock() as i64).max(0),"scope":pair.scope})
 }else{
  let access=state.core.store.issue_assistant_access(&grant.id,&requested,grant.expires_at).map_err(core_error)?;
  serde_json::json!({"access_token":access,"token_type":"Bearer","expires_in":(grant.expires_at/1000-clock() as i64).max(0),"scope":if grant.scope=="INSTANCE"{INSTANCE_SCOPE}else{SCOPE}})
 };
 auth.codes.remove(&digest(&input.code));
 Ok(oauth_token_response(result))
}
// Only known credential failures ask a client to abandon its cached login.
// Persistence/service failures retain credentials and remain retryable.
fn auth_unavailable()->Response{
 let mut response=(StatusCode::SERVICE_UNAVAILABLE,Json(serde_json::json!({"error":"temporarily_unavailable"}))).into_response();
 response.headers_mut().insert("retry-after",HeaderValue::from_static("1"));
 response.headers_mut().insert("cache-control",HeaderValue::from_static("no-store"));response
}
fn oauth_refresh_error(code:&str)->Response{
 let error=match code{
  "ASSISTANT_OAUTH_INVALID_GRANT"|"ASSISTANT_OAUTH_REFRESH_REPLAY"|"ASSISTANT_GRANT_REVOKED_OR_EXPIRED"|"ASSISTANT_GRANT_UNAVAILABLE"|"ASSISTANT_BRIDGE_CHANGED_OR_REMOVED"=>"invalid_grant",
  "ASSISTANT_OAUTH_SCOPE_INVALID"=>"invalid_scope",
  _=>return auth_unavailable(),
 };
 let mut response=oauth_token_response(serde_json::json!({"error":error}));*response.status_mut()=StatusCode::BAD_REQUEST;response
}
fn oauth_token_response(value:serde_json::Value)->Response{
 let mut response=Json(value).into_response();
 response.headers_mut().insert("cache-control",HeaderValue::from_static("no-store"));response.headers_mut().insert("pragma",HeaderValue::from_static("no-cache"));response
}
pub(super) async fn mcp(State(state):State<MobileHttpState>,headers:HeaderMap,Json(input):Json<serde_json::Value>)->Result<Response,ApiError>{
 let trace=state.assistant_discovery.begin(&headers,&input);
 let result=mcp_response(&state,headers,input,trace).await;
 state.assistant_discovery.finish(trace,match &result{Ok(r)=>r.status().as_u16(),Err(e)=>e.0.as_u16()});
 result
}
async fn mcp_response(state:&MobileHttpState,headers:HeaderMap,mut input:serde_json::Value,trace:Option<u64>)->Result<Response,ApiError>{
 let local=resource_boundary(&headers,state)?;
 let credential=headers.get("authorization").and_then(|v|v.to_str().ok()).and_then(|v|v.strip_prefix("Bearer ")).unwrap_or("").to_owned();
 let store=state.core.store.clone();let audience=resource(state);let earlier=earlier_audience(state,local);
 let authenticated=match tokio::task::spawn_blocking(move||match(store.authenticate_assistant(&credential,&audience),earlier){(Err(code),Some(earlier))if code=="ASSISTANT_UNAUTHORIZED"=>store.authenticate_assistant(&credential,&earlier),(result,_)=>result}).await{Ok(result)=>result,Err(_)=>Err("ASSISTANT_AUTH_WORKER_UNAVAILABLE".into())};
 if let Err(code)=&authenticated{state.assistant_discovery.authorization("MCP",Some(code));}
 let grant=match authenticated{
    Ok(g)=>g,Err(code) if !matches!(code.as_str(),"ASSISTANT_UNAUTHORIZED"|"ASSISTANT_GRANT_REVOKED_OR_EXPIRED"|"ASSISTANT_GRANT_UNAVAILABLE"|"ASSISTANT_BRIDGE_CHANGED_OR_REMOVED")=>return Ok(auth_unavailable()),Err(_)=>{let mut response=(StatusCode::UNAUTHORIZED,Json(serde_json::json!({"error":"invalid_token"}))).into_response();response.headers_mut().insert("www-authenticate",format!("Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource/mcp\", scope=\"{INSTANCE_SCOPE}\"",if local{local_origin(state)}else{state.config.allowed_origin.clone()}).parse().map_err(|_|bad())?);return Ok(response);}
 };
 state.assistant_discovery.authorized(trace);
 if let Some(v)=headers.get("mcp-protocol-version"){if !matches!(v.to_str().ok(),Some("2026-07-28"|"2025-11-25"|"2025-06-18"|"2025-03-26")){return Err(bad());}}
 let accept=headers.get("accept").and_then(|v|v.to_str().ok()).unwrap_or("");
 let mcp2=headers.get("mcp-protocol-version").and_then(|v|v.to_str().ok())==Some("2026-07-28")||input["method"]=="server/discover"||(input["method"]=="initialize"&&input.pointer("/params/protocolVersion").and_then(serde_json::Value::as_str)==Some("2026-07-28"));
 if !accept.contains("application/json")||(!mcp2&&!accept.contains("text/event-stream")){return Err(ApiError(StatusCode::NOT_ACCEPTABLE,"MCP requires JSON and event-stream Accept types".into()));}
 if input.get("id").is_none(){
    if input["jsonrpc"]=="2.0"&&matches!(input["method"].as_str(),Some("notifications/initialized"|"notifications/cancelled")){return Ok(StatusCode::ACCEPTED.into_response());}
    return Err(bad()); // Never execute tools disguised as a notification.
 }
 if input["method"].as_str().is_some_and(|m|m.starts_with("events/")){if !mcp2{return Err(ApiError(StatusCode::BAD_REQUEST,"MCP Events requires protocol2026-07-28".into()));}let result=crate::assistant_events::rpc(&state.core,&grant.id,input).await;state.assistant_discovery.rpc(trace,&result);let mut response=Json(result).into_response();response.headers_mut().insert("cache-control",HeaderValue::from_static("no-store"));return Ok(response);}
 crate::assistant_mcp::accept_loaded_tool_name(&mut input);
 let read_file=input["method"]=="tools/call"&&input.pointer("/params/name").and_then(serde_json::Value::as_str)==Some("starling_read_chat_file");
 let read_app=input["method"]=="tools/call"&&input.pointer("/params/name").and_then(serde_json::Value::as_str)==Some("starling_read_app");
 let tool_name=if input["method"]=="tools/call"{input.pointer("/params/name").and_then(serde_json::Value::as_str).map(str::to_owned)}else{None};
 let core=state.core.clone();let host=state.host.clone();let gid=grant.id;
 let mut result=run_core_blocking("Assistant MCP",move||Ok(crate::assistant_mcp::rpc_with_host(&core,Some(&host),&gid,input))).await?;
 if read_app&&result.pointer("/result/isError")==Some(&serde_json::Value::Bool(false)){
    if let Some(data)=result.pointer_mut("/result/structuredContent"){
        data["mcpDiscovery"]=state.assistant_discovery.snapshot();let text=data.to_string();
        if let Some(content)=result.pointer_mut("/result/content/0/text"){*content=serde_json::Value::String(text);}
    }
 }
 state.assistant_discovery.rpc(trace,&result);
 if let Some(name)=tool_name{state.assistant_discovery.tool_response(&name,&result);}
 if read_file{state.assistant_discovery.file_response(&result);}
 let mut response=Json(result).into_response();response.headers_mut().insert("cache-control",HeaderValue::from_static("no-store"));Ok(response)
}
pub(super) async fn grants(State(state):State<MobileHttpState>,headers:HeaderMap)->ApiResult<Vec<router_core::store::assistant::AssistantGrant>>{authenticated(&headers,&state,false).await?;state.core.store.assistant_grants().map(Json).map_err(core_error)}
pub(super) async fn revoke(Path(gid):Path<String>,State(state):State<MobileHttpState>,headers:HeaderMap)->ApiResult<serde_json::Value>{authenticated(&headers,&state,true).await?;state.core.store.revoke_assistant_grant(&gid).map_err(core_error)?;Ok(Json(serde_json::json!({"revoked":true})))}
pub(super) async fn renew(Path(gid):Path<String>,State(state):State<MobileHttpState>,headers:HeaderMap)->ApiResult<router_core::store::assistant::AssistantGrant>{authenticated(&headers,&state,true).await?;crate::renew_grant(&state.core,&gid).map(Json).map_err(core_error)}

#[cfg(test)]
#[path="assistant_http_tests.rs"]
mod tests;
