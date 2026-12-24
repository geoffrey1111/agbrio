//! Paired-owner file delivery: exact message reference -> short-lived, device-bound handle.
//! Bytes stream in bounded chunks; paths and credentials never enter the URL.
use super::*;
use axum::{body::{Body,Bytes},response::Response};
use sha2::{Digest,Sha256};
use std::{collections::HashMap,time::{Instant,SystemTime}};
use tokio::io::{AsyncReadExt,AsyncSeekExt};

#[derive(Clone)]
struct Ticket{owner:String,path:PathBuf,size:u64,modified:Option<SystemTime>,mime:String,name:String,until:Instant}
#[derive(Default)]
pub(super) struct Tickets(HashMap<String,Ticket>);
fn owner(headers:&HeaderMap)->String{
 let token=crate::web_auth::cookie_token(headers).unwrap_or_else(||headers.get(ACCESS_JWT_HEADER).and_then(|v|v.to_str().ok()).unwrap_or_default().to_owned());
 format!("{:x}",Sha256::digest(token.as_bytes()))
}
pub(super) async fn prepare(State(state):State<MobileHttpState>,headers:HeaderMap,Json(input):Json<crate::message_media::MediaInput>)->ApiResult<serde_json::Value>{
 authenticated(&headers,&state,true).await?;
 let core=state.core.clone();
 let(path,info,modified)=run_core_blocking("File reference",move||{
  if !input.user_requested{return Err("MEDIA_OWNER_CLICK_REQUIRED".into());}
  let path=crate::message_media::resolve(&core,&input)?;let info=crate::message_media::info(&path)?;
  let modified=std::fs::metadata(&path).ok().and_then(|m|m.modified().ok());Ok((path,info,modified))
 }).await?;
 let mut result=serde_json::to_value(&info).map_err(|_|ApiError(StatusCode::INTERNAL_SERVER_ERROR,"MEDIA_ENCODING_FAILED".into()))?;
 if info.kind=="FILE"{
  let now=Instant::now();let mut tickets=state.media_files.lock().map_err(|_|ApiError(StatusCode::SERVICE_UNAVAILABLE,"MEDIA_BUSY".into()))?;
  tickets.0.retain(|_,v|v.until>now);if tickets.0.len()>=128{return Err(ApiError(StatusCode::SERVICE_UNAVAILABLE,"MEDIA_BUSY".into()));}
  let id=uuid::Uuid::new_v4().to_string();
  tickets.0.insert(id.clone(),Ticket{owner:owner(&headers),path,size:info.size,modified,mime:info.mime,name:info.filename,until:now+Duration::from_secs(45*60)});
  result["url"]=serde_json::json!(format!("/v1/mobile/media/files/{id}"));
 }
 Ok(Json(result))
}
fn range(value:Option<&str>,size:u64)->Result<(u64,u64,bool),()>{
 let Some(value)=value else{return Ok((0,size,false))};
 if size==0{return Err(());}
 let(a,b)=value.strip_prefix("bytes=").and_then(|v|v.split_once('-')).ok_or(())?;
 if a.is_empty(){let n=b.parse::<u64>().map_err(|_|())?;if n==0{return Err(());}let start=size.saturating_sub(n);return Ok((start,size-start,true));}
 let start=a.parse::<u64>().map_err(|_|())?;
 let end=if b.is_empty(){size-1}else{b.parse::<u64>().map_err(|_|())?.min(size-1)};
 if start>end||start>=size{return Err(());}Ok((start,end-start+1,true))
}
fn disposition(name:&str,download:bool,mime:&str)->String{
 let encoded=name.bytes().map(|b|if b.is_ascii_alphanumeric()||b"-._".contains(&b){(b as char).to_string()}else{format!("%{b:02X}")}).collect::<String>();
 let inline=!download&&(mime.starts_with("image/")||mime.starts_with("video/")||mime.starts_with("audio/")||mime=="application/pdf");
 format!("{}; filename=\"download\"; filename*=UTF-8''{encoded}",if inline{"inline"}else{"attachment"})
}
#[derive(Deserialize)]pub(super) struct Options{#[serde(default)]download:u8}
pub(super) async fn file(Path(id):Path<String>,State(state):State<MobileHttpState>,headers:HeaderMap,Query(options):Query<Options>)->Result<Response,ApiError>{
 authenticated(&headers,&state,false).await?;
 let ticket=state.media_files.lock().map_err(|_|ApiError(StatusCode::SERVICE_UNAVAILABLE,"MEDIA_BUSY".into()))?.0.get(&id).filter(|v|v.until>Instant::now()&&v.owner==owner(&headers)).cloned().ok_or(ApiError(StatusCode::NOT_FOUND,"MEDIA_LINK_EXPIRED_REFRESH".into()))?;
 let mut file=tokio::fs::File::open(&ticket.path).await.map_err(|_|ApiError(StatusCode::NOT_FOUND,"MEDIA_FILE_UNAVAILABLE".into()))?;
 let meta=file.metadata().await.map_err(|_|ApiError(StatusCode::NOT_FOUND,"MEDIA_FILE_UNAVAILABLE".into()))?;
 if !meta.is_file()||meta.len()!=ticket.size||meta.modified().ok()!=ticket.modified{return Err(ApiError(StatusCode::CONFLICT,"MEDIA_FILE_CHANGED_REFRESH".into()));}
 let(start,len,partial)=match range(headers.get("range").and_then(|v|v.to_str().ok()),ticket.size){Ok(v)=>v,Err(_)=>return Ok(Response::builder().status(StatusCode::RANGE_NOT_SATISFIABLE).header("content-range",format!("bytes */{}",ticket.size)).header("cache-control","private, no-store").body(Body::empty()).unwrap())};
 file.seek(std::io::SeekFrom::Start(start)).await.map_err(|_|ApiError(StatusCode::INTERNAL_SERVER_ERROR,"MEDIA_READ_FAILED".into()))?;
 let stream=futures_util::stream::try_unfold((file,len),|(mut file,left)|async move{
  if left==0{return Ok::<_,std::io::Error>(None);}
  let mut bytes=vec![0;(left.min(64*1024)) as usize];let n=file.read(&mut bytes).await?;
  if n==0{return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof,"File changed while reading"));}
  bytes.truncate(n);Ok(Some((Bytes::from(bytes),(file,left-n as u64))))
 });
 let mut response=Response::builder().status(if partial{StatusCode::PARTIAL_CONTENT}else{StatusCode::OK})
  .header("content-type",&ticket.mime).header("content-length",len.to_string()).header("accept-ranges","bytes")
  .header("content-disposition",disposition(&ticket.name,options.download!=0,&ticket.mime))
  .header("cache-control","private, no-store").header("x-content-type-options","nosniff")
  .header("content-security-policy","default-src 'none'; sandbox");
 if partial{response=response.header("content-range",format!("bytes {start}-{}/{}",start+len-1,ticket.size));}
 response.body(Body::from_stream(stream)).map_err(|_|ApiError(StatusCode::INTERNAL_SERVER_ERROR,"MEDIA_ENCODING_FAILED".into()))
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn byte_ranges_cover_video_seek_suffix_empty_and_invalid_requests(){assert_eq!(range(None,0),Ok((0,0,false)));assert_eq!(range(Some("bytes=100-199"),1000),Ok((100,100,true)));assert_eq!(range(Some("bytes=990-"),1000),Ok((990,10,true)));assert_eq!(range(Some("bytes=-20"),1000),Ok((980,20,true)));for v in ["bytes=1000-","bytes=2-1","bytes=0-1,3-4","bytes=-0","bad"]{assert!(range(Some(v),1000).is_err());}assert!(range(Some("bytes=0-"),0).is_err());}
 #[test]fn filenames_cannot_inject_headers_and_active_documents_download(){let v=disposition("中文\r\nX: test.html",false,"application/octet-stream");assert!(v.starts_with("attachment;"));assert!(!v.contains('\r')&&!v.contains('\n'));assert!(disposition("clip.mp4",false,"video/mp4").starts_with("inline;"));}
}

#[cfg(test)]mod authenticated_tests{
 use super::*;
 #[test]fn paired_download_streams_large_files_and_ranges_without_exposing_paths(){
  let scratch=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("runtime/media-delivery-tests");std::fs::create_dir_all(&scratch).unwrap();let d=tempfile::tempdir_in(scratch).unwrap();
  let path=d.path().join("clip.mp4");let bytes=vec![42u8;9*1024*1024+17];std::fs::write(&path,&bytes).unwrap();
  let core=RouterCore{store:Arc::new(crate::RouterStore::open_at(d.path().join("router.db")).unwrap()),session:Arc::default()};
  core.store.enable_codex_watch("exact","fixture",&d.path().to_string_lossy(),&router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("turn".into()),item_id:Some("item".into()),text:"[video](clip.mp4)".into()}).unwrap();
  let auth=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());let token=auth.exchange(&auth.issue().unwrap().code,"media fixture",false).unwrap();let cookie=format!("{}={token}",crate::web_auth::COOKIE);
  let second=auth.exchange(&auth.issue().unwrap().code,"other fixture",false).unwrap();let other=format!("{}={second}",crate::web_auth::COOKIE);
  let rt=tokio::runtime::Runtime::new().unwrap();let handle=rt.block_on(start_with_web_auth(core,MobileHttpConfig{port:0,allowed_host:"media.fixture.invalid".into(),allowed_origin:"https://media.fixture.invalid".into(),access_issuer:"https://unused.invalid".into(),access_audience:"unused".into(),access_jwks_url:"https://unused.invalid/keys".into(),static_dir:d.path().into()},crate::HostRuntime::default(),auth)).unwrap();
  let client=reqwest::blocking::Client::builder().timeout(Duration::from_secs(15)).build().unwrap();let base=format!("http://{}",handle.address);
  let post=|cookie:&str,source:&str|client.post(format!("{base}/v1/mobile/media/prepare")).header("host","media.fixture.invalid").header("origin","https://media.fixture.invalid").header("cookie",cookie).json(&serde_json::json!({"scope":{"kind":"WATCH","threadId":"exact","turnId":"turn","itemId":"item"},"source":source,"userRequested":true})).send().unwrap();
  assert_eq!(post("","clip.mp4").status(),StatusCode::UNAUTHORIZED);
  assert!(!post(&cookie,"router.db").status().is_success());
  let prepared=post(&cookie,"clip.mp4");assert!(prepared.status().is_success());let value:serde_json::Value=prepared.json().unwrap();assert_eq!(value["size"],bytes.len());let url=value["url"].as_str().unwrap();assert!(!url.contains("clip.mp4")&&!value.to_string().contains(&d.path().to_string_lossy().to_string()));
  let get=|cookie:&str|client.get(format!("{base}{url}")).header("host","media.fixture.invalid").header("cookie",cookie);
  assert_eq!(get("").send().unwrap().status(),StatusCode::UNAUTHORIZED);assert_eq!(get(&other).send().unwrap().status(),StatusCode::NOT_FOUND);
  let partial=get(&cookie).header("range","bytes=8388600-8388639").send().unwrap();assert_eq!(partial.status(),StatusCode::PARTIAL_CONTENT);assert_eq!(partial.headers()["content-range"],format!("bytes 8388600-8388639/{}",bytes.len()));assert_eq!(partial.bytes().unwrap().as_ref(),&bytes[8388600..8388640]);
  assert_eq!(get(&cookie).send().unwrap().bytes().unwrap().as_ref(),bytes);
  assert_eq!(get(&cookie).header("range","bytes=99999999-").send().unwrap().status(),StatusCode::RANGE_NOT_SATISFIABLE);
  std::fs::write(&path,b"changed").unwrap();assert_eq!(get(&cookie).send().unwrap().status(),StatusCode::CONFLICT);
  rt.block_on(handle.shutdown());
 }
}
