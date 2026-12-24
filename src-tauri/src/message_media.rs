#[path="local_file_reference.rs"]
mod reference_path;
use reference_path::local_reference;
use crate::host_application::RouterCore;
use base64ct::{Base64,Encoding};
use serde::{Deserialize,Serialize};
use std::path::Path;
#[derive(Clone,Deserialize)]#[serde(tag="kind",rename_all="SCREAMING_SNAKE_CASE",rename_all_fields="camelCase")]
pub(crate) enum MediaScope{Watch{thread_id:String,sequence:Option<i64>,turn_id:Option<String>,item_id:Option<String>},Role{workstream_id:String,role:String,observation_id:String}}
#[derive(Clone,Deserialize)]#[serde(rename_all="camelCase")]
pub(crate) struct MediaInput{pub scope:MediaScope,pub source:String,#[serde(default)]pub user_requested:bool,#[serde(default)]pub document_sources:Vec<String>}
#[derive(Serialize)]#[serde(rename_all="camelCase")]
pub(crate) struct MediaFile{pub filename:String,pub mime:String,pub data:String}
fn referenced(text:&str,source:&str)->bool{[format!("]({source})"),format!("](<{source}>)"),format!("`{source}`")].iter().any(|v|text.contains(v))||text.lines().any(|l|{let l=l.trim();l==source||["文件路径：","文件路径:","Path: "].iter().any(|p|l.strip_prefix(p).is_some_and(|v|v.trim()==source))})}
pub(crate) fn read(core:&RouterCore,input:MediaInput)->Result<MediaFile,String>{
 if let MediaScope::Watch{thread_id,turn_id,item_id,..}=&input.scope{if thread_id.starts_with("pi:"){if !input.document_sources.is_empty(){return Err("PI_MEDIA_REQUIRES_EXACT_NATIVE_IMAGE".into());}return crate::pi::media::read(core,thread_id,turn_id.as_deref(),item_id.as_deref(),&input.source);}}
 let (root,text)=source_context(core,&input)?;
 read_documents(root,text,&input.document_sources,&input.source,input.user_requested)
}
pub(crate) fn source_context(core:&RouterCore,input:&MediaInput)->Result<(String,String),String>{
 Ok(match input.scope.clone(){
  MediaScope::Watch{thread_id,sequence,turn_id,item_id}=>{
   let w=core.store.codex_watches()?.into_iter().find(|w|w.thread_id==thread_id).ok_or("MEDIA_SOURCE_MISMATCH")?;
   if let Some(sequence)=sequence{match core.store.codex_watch_event(sequence){Ok(e)=>{if e.thread_id!=thread_id{return Err("MEDIA_SOURCE_MISMATCH".into());}(e.cwd,e.snapshot.text)},Err(e) if e=="WATCH_EVENT_NOT_FOUND"=>public_original(core,&w,&turn_id,&item_id)?,Err(e)=>return Err(e)}}
   else if turn_id.is_some()||item_id.is_some(){let exact=|s:&router_core::store::codex_watch::WatchSnapshot|s.turn_id==turn_id&&s.item_id==item_id;if exact(&w.snapshot){(w.cwd,w.snapshot.text)}else{match core.store.codex_watch_feed(0)?.events.into_iter().find(|e|e.thread_id==thread_id&&exact(&e.snapshot)){Some(e)=>(e.cwd,e.snapshot.text),None=>public_original(core,&w,&turn_id,&item_id)?}}}
   else{(w.cwd,w.snapshot.text)}
  },
  MediaScope::Role{workstream_id,role,observation_id}=>{let state=crate::role_bridge::state(core,&workstream_id)?;let side=match role.as_str(){"DECISION"=>state.bindings.decision,"EXECUTION"=>state.bindings.execution,_=>None}.ok_or("MEDIA_SOURCE_MISMATCH")?;let reply=state.replies.iter().find(|r|r.id==observation_id&&r.endpoint_id==side.endpoint.id).ok_or("MEDIA_SOURCE_MISMATCH")?;(side.cwd.ok_or("MEDIA_ROOT_UNAVAILABLE")?,reply.text.clone())}
 })
}
fn read_documents(root:String,text:String,documents:&[String],source:&str,user_requested:bool)->Result<MediaFile,String>{
 let path=resolve_documents(root,text,documents,source,user_requested)?;read_bytes(&path)
}
fn resolve_documents(mut root:String,mut text:String,documents:&[String],source:&str,user_requested:bool)->Result<std::path::PathBuf,String>{
 if documents.len()>8{return Err("MEDIA_SOURCE_MISMATCH".into());}
 for document in documents{
 let file=read_file(&root,&text,document,true)?;
 if !file.filename.to_ascii_lowercase().ends_with(".md") {return Err("MEDIA_TYPE_UNAVAILABLE".into());}
 let bytes=Base64::decode_vec(&file.data).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?;
 let content=String::from_utf8(bytes).map_err(|_|"MEDIA_TYPE_UNAVAILABLE")?;
 let path=reference_path(document)?;let path=std::fs::canonicalize(if path.is_absolute(){path}else{Path::new(&root).join(path)}).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?;
 root=path.parent().ok_or("MEDIA_ROOT_UNAVAILABLE")?.to_string_lossy().into_owned();
 // canonicalize returns a verbatim drive path on Windows; retain local-drive semantics.
 if let Some(local)=root.strip_prefix(r"\\?\"){if !local.starts_with("UNC"){root=local.to_owned();}}
 text=content;
 }
 resolve_reference(&root,&text,source,user_requested)
}
fn public_original(core:&RouterCore,w:&router_core::store::codex_watch::CodexWatch,turn:&Option<String>,item:&Option<String>)->Result<(String,String),String>{
 let turn=turn.as_deref().ok_or("MEDIA_SOURCE_MISMATCH")?;let item=item.as_deref().ok_or("MEDIA_SOURCE_MISMATCH")?;
 if crate::antigravity::owns(&w.thread_id) {
  let mut before=None;
  for _ in 0..32 {let page=core.store.managed_public_history(&w.thread_id,before)?;
   if let Some(m)=page["messages"].as_array().and_then(|a|a.iter().find(|m|m["turnId"]==turn&&m["id"]==item)){return Ok((w.cwd.clone(),m["text"].as_str().ok_or("MEDIA_SOURCE_MISMATCH")?.to_owned()));}
   let next=page["nextCursor"].as_str().and_then(|s|s.strip_prefix("managed:")).and_then(|v|v.parse::<i64>().ok());if next.is_none()||next==before{break;}before=next;
  }return Err("MEDIA_SOURCE_EXPIRED".into());
 }

 if let Ok(sid)=router_core::store::claude_manual::native_id(&w.thread_id){
 let path=crate::claude_transcript::projects_root().and_then(|r|crate::claude_transcript::find(&r,sid)).ok_or("MEDIA_SOURCE_EXPIRED")?;
 return native_transcript(core,w,&path,turn,item);
 }
 let live=(||->Result<Option<String>,String>{
  let mut session=core.session.lock().map_err(|_|"Router session unavailable")?;let adapter=session.adapter.as_mut().filter(|a|!a.is_closed()).ok_or("MEDIA_SOURCE_EXPIRED")?;
  crate::watch_chat::metadata(adapter,w)?;adapter.read_public_chat_item(&w.thread_id,turn,item)
 })();
 if let Ok(Some(text))=live{return Ok((w.cwd.clone(),text));}
 // The connection may be busy or closed, and long turns exceed its page limit.
 // The conversation's own saved record holds the same message under the same ids.
 let home=std::env::var_os("USERPROFILE").or_else(||std::env::var_os("HOME")).ok_or("MEDIA_SOURCE_EXPIRED")?;
 let text=crate::harness_checks::session_file(Path::new(&home),"CODEX",&w.thread_id).and_then(|path|codex_record_item(&path,&w.thread_id,turn,item)).ok_or("MEDIA_SOURCE_EXPIRED")?;
 Ok((w.cwd.clone(),text))
}
/// Only a completed public assistant message with this exact thread, turn and item id.
fn codex_record_item(path:&Path,thread:&str,turn:&str,item:&str)->Option<String>{
 use std::io::BufRead;
 let mut reader=std::io::BufReader::with_capacity(1<<20,std::fs::File::open(path).ok()?);let mut line=Vec::new();
 loop{
  line.clear();if reader.read_until(b'\n',&mut line).ok()?==0{return None;}
  if line.len()>4_000_000||!line.windows(item.len()).any(|w|w==item.as_bytes()){continue;}
  let Ok(row)=serde_json::from_slice::<serde_json::Value>(&line) else{continue};let p=&row["payload"];let message=&p["item"];
  if row["type"]!="event_msg"||p["type"]!="item_completed"||p["thread_id"]!=thread||p["turn_id"]!=turn||message["id"]!=item||message["type"]!="AgentMessage"||!matches!(message["phase"].as_str(),None|Some("commentary"|"final_answer")){continue;}
  let text=message["content"].as_array()?.iter().filter(|c|c["type"]=="Text").filter_map(|c|c["text"].as_str()).collect::<Vec<_>>().join("\n");
  return Some(text).filter(|t|!t.trim().is_empty()&&t.len()<=1_000_000);
 }
}
#[cfg(test)]mod codex_record_tests{use super::*;
 #[test]fn saved_record_returns_only_the_exact_public_message(){
  let d=tempfile::tempdir().unwrap();let file=d.path().join("rollout.jsonl");
  let row=|thread:&str,turn:&str,id:&str,kind:&str,phase:&str,text:&str|serde_json::json!({"type":"event_msg","payload":{"type":"item_completed","thread_id":thread,"turn_id":turn,"item":{"type":kind,"id":id,"phase":phase,"content":[{"type":"Text","text":text}]}}}).to_string();
  std::fs::write(&file,["{\"torn msg-1".to_owned(),row("t","turn-1","msg-1","AgentMessage","final_answer","[报告](D:/资料/报告.md)"),row("t","turn-1","think-1","Reasoning","","private"),row("t","turn-1","msg-2","AgentMessage","analysis","hidden")].join("\n")).unwrap();
  assert_eq!(codex_record_item(&file,"t","turn-1","msg-1").as_deref(),Some("[报告](D:/资料/报告.md)"));
  for (thread,turn,item) in [("other","turn-1","msg-1"),("t","turn-2","msg-1"),("t","turn-1","msg"),("t","turn-1","think-1"),("t","turn-1","msg-2")]{assert_eq!(codex_record_item(&file,thread,turn,item),None);}
  assert_eq!(codex_record_item(&d.path().join("missing.jsonl"),"t","turn-1","msg-1"),None);
 }
}
fn native_transcript(core:&RouterCore,w:&router_core::store::codex_watch::CodexWatch,path:&Path,turn:&str,item:&str)->Result<(String,String),String>{
 let sid=router_core::store::claude_manual::native_id(&w.thread_id)?;
 // The registered adapter session/root is identity. A native shell cd or an
 // assistant's working directory is not a session rebinding.
 crate::claude_code::observed_session(core,sid,Some(&w.cwd)).map_err(|_|"MEDIA_SOURCE_MISMATCH")?;
 Ok((w.cwd.clone(),transcript_item(path,sid,turn,item)?))
}
fn transcript_item(path:&Path,sid:&str,turn:&str,item:&str)->Result<String,String>{
 let mut before=None;
 for _ in 0..32{
 let page=crate::claude_transcript::page(path,sid,before).map_err(|_|"MEDIA_SOURCE_EXPIRED")?;
 if let Some(message)=page.turns.iter().find(|t|t.id==turn).and_then(|t|t.messages.iter().find(|m|m.id==item)){return Ok(message.text.clone());}
 match page.next{Some(next) if Some(next)!=before=>before=Some(next),_=>break}
 }
 Err("MEDIA_SOURCE_EXPIRED".into())
}
fn decode_reference(source:&str)->String{
 fn hex(v:u8)->Option<u8>{match v{b'0'..=b'9'=>Some(v-b'0'),b'a'..=b'f'=>Some(v-b'a'+10),b'A'..=b'F'=>Some(v-b'A'+10),_=>None}}
 let mut out=Vec::new();let bytes=source.as_bytes();let mut i=0;while i<bytes.len(){if bytes[i]==b'%'&&i+2<bytes.len(){if let(Some(a),Some(b))=(hex(bytes[i+1]),hex(bytes[i+2])){out.push(a*16+b);i+=3;continue;}}out.push(bytes[i]);i+=1;}String::from_utf8(out).unwrap_or_else(|_|source.into())
}
fn reference_path(source:&str)->Result<std::path::PathBuf,String>{
 let source=source.split('#').next().unwrap_or(source);
 fn local_drive(s:&str)->&str{match s.strip_prefix(r"\\?\"){Some(rest) if rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)&&rest.as_bytes().get(1)==Some(&b':')&&rest.as_bytes().get(2).is_some_and(|b|matches!(*b,b'/'|b'\\'))=>rest,_=>s}}
 let path=if source.get(..5).is_some_and(|s|s.eq_ignore_ascii_case("file:")){
  // The URL parser normalizes file://localhost into an empty host. Preserve
  // the explicit no-authority rule before that normalization occurs.
  let remainder=&source[5..];
  if !remainder.starts_with("///")||remainder.starts_with("////"){return Err("MEDIA_NONLOCAL_REFERENCE".into());}
  let url=url::Url::parse(source).map_err(|_|"MEDIA_NONLOCAL_REFERENCE")?;
  if decode_reference(url.path()).starts_with("//"){return Err("MEDIA_NONLOCAL_REFERENCE".into());}
  // Preserve the existing local-only boundary; even file://localhost is not a
  // source-authorized filesystem alias. URL decoding occurs exactly once.
  if url.host_str().is_some()||url.query().is_some(){return Err("MEDIA_NONLOCAL_REFERENCE".into());}
  let path=url.to_file_path().map_err(|_|"MEDIA_NONLOCAL_REFERENCE")?;
  // The same line and column suffixes as in any other reference.
  std::path::PathBuf::from(local_reference(&path.to_string_lossy()))
 }else{std::path::PathBuf::from(local_drive(&decode_reference(local_reference(source))))};
 let text=path.to_string_lossy();
 if text.starts_with("\\\\")||text.starts_with("//")||text.contains('\0'){return Err("MEDIA_NONLOCAL_REFERENCE".into());}
 Ok(path)
}
#[cfg(test)]
mod file_url_tests {
 use super::*;
 #[test]
 fn localhost_rejection_uses_an_otherwise_valid_path_on_this_os(){
  let root=tempfile::tempdir().unwrap();let file=root.path().join("image.gif");
  let local=url::Url::from_file_path(&file).unwrap().to_string();assert_eq!(reference_path(&local).unwrap(),file);
  let invalid=local.replacen("file:///","file://localhost/",1);
  // Url normalizes localhost away. This control prevents a Windows-only
  // invalid POSIX path from making a missing authority guard look correct.
  assert_eq!(url::Url::parse(&invalid).unwrap().to_file_path().unwrap(),file);
  assert_eq!(reference_path(&invalid).unwrap_err(),"MEDIA_NONLOCAL_REFERENCE");
 }
 #[test]
 fn absolute_file_urls_keep_the_root_and_decode_filename_bytes_once(){
  let root=tempfile::tempdir().unwrap();
  let file=root.path().join("图 #100%20.gif");std::fs::write(&file,b"GIF89a exact bytes").unwrap();
  let source=url::Url::from_file_path(&file).unwrap().to_string();
  let media=read_file(root.path().to_str().unwrap(),&format!("![图](<{source}>)"),&source,false).unwrap();
  assert_eq!(media.filename,"图 #100%20.gif");
  assert_eq!(reference_path(&format!("{source}#L3")).unwrap(),file);
  assert!(read_file(root.path().to_str().unwrap(),"unrelated",&source,true).is_err());
 }
 #[test]
 fn file_url_authorities_and_encoded_network_paths_are_rejected(){
  for source in ["file://server.invalid/share/a.gif","file://localhost/tmp/a.gif","FILE://server.invalid/a.gif","file:////server.invalid/a.gif","file:///%2Fserver.invalid/a.gif","file:/tmp/a.gif","%2F%2Fserver.invalid/a.gif","file:///tmp/a.gif?token=secret"]{
   assert_eq!(reference_path(source).unwrap_err(),"MEDIA_NONLOCAL_REFERENCE", "{source}");
  }
 }
 #[test]
 fn nested_markdown_file_urls_keep_the_document_parent(){
  let root=tempfile::tempdir().unwrap();let docs=root.path().join("docs");std::fs::create_dir(&docs).unwrap();
  let file=docs.join("guide.md");std::fs::write(&file,"[data](data.csv)").unwrap();std::fs::write(docs.join("data.csv"),"a,b").unwrap();
  let source=url::Url::from_file_path(&file).unwrap().to_string();
  assert_eq!(read_documents(root.path().to_string_lossy().into_owned(),format!("[guide](<{source}>)"),&[source],"data.csv",true).unwrap().filename,"data.csv");
 }
}
fn read_file(root:&str,text:&str,source:&str,user_requested:bool)->Result<MediaFile,String>{
 read_bytes(&resolve_reference(root,text,source,user_requested)?)
}
fn resolve_relative_in_root(root:&Path,text:&str,raw:&Path)->Option<std::path::PathBuf>{
 if raw.is_absolute()||raw.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::Prefix(_)|std::path::Component::RootDir)){return None;}
 let mut parts=text.split('`');let _=parts.next();
 while let Some(seg)=parts.next(){
  let _=parts.next();
  let trimmed=seg.trim();
  if trimmed.is_empty()||trimmed.len()>512{continue;}
  let dir_raw=Path::new(trimmed);
  if dir_raw.components().any(|c|matches!(c,std::path::Component::ParentDir)){continue;}
  let candidate=if dir_raw.is_absolute(){dir_raw.join(raw)}else{root.join(dir_raw).join(raw)};
  if let Ok(canon)=std::fs::canonicalize(&candidate){if canon.is_file()&&canon.starts_with(root){return Some(canon);}}
 }
 const SKIP:&[&str]=&[".git","node_modules","target","library","temp","obj","bin","dist","build",".next",".turbo"];
 let mut queue=std::collections::VecDeque::from([(root.to_path_buf(),0usize)]);
 let mut visited=0usize;
 let mut matches=Vec::new();
 while let Some((dir,depth))=queue.pop_front(){
  if depth>5||visited>=2000{break;}
  let Ok(entries)=std::fs::read_dir(&dir)else{continue;};
  for entry in entries.flatten(){
   visited+=1;if visited>2000{break;}
   let Ok(ft)=entry.file_type()else{continue;};
   if ft.is_symlink(){continue;}
   let p=entry.path();
   if ft.is_dir(){
    let name=entry.file_name().to_string_lossy().to_ascii_lowercase();
    if depth<5&&!SKIP.contains(&name.as_str()){queue.push_back((p,depth+1));}
   }else if ft.is_file()&&p.ends_with(raw){
    if let Ok(canon)=std::fs::canonicalize(&p){if canon.is_file()&&canon.starts_with(root){matches.push(canon);}}
   }
  }
 }
 if matches.len()==1{return matches.pop();}
 if matches.len()>1{
  let norm_text=text.replace('\\',"/");
  let hinted:Vec<_>=matches.into_iter().filter(|p|p.parent().and_then(|d|d.strip_prefix(root).ok()).map(|rel|rel.to_string_lossy().replace('\\',"/")).is_some_and(|rel|!rel.is_empty()&&norm_text.contains(&rel))).collect();
  if hinted.len()==1{return hinted.into_iter().next();}
 }
 None
}
pub(crate) fn resolve_reference(root:&str,text:&str,source:&str,user_requested:bool)->Result<std::path::PathBuf,String>{
 let decoded=decode_reference(source);
 if source.len()>4096||(!referenced(text,source)&&!referenced(text,&decoded)){return Err("MEDIA_SOURCE_MISMATCH".into());}
 fn local_drive(s:&str)->&str{match s.strip_prefix(r"\\?\"){Some(rest) if rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)&&rest.as_bytes().get(1)==Some(&b':')&&rest.as_bytes().get(2).is_some_and(|b|matches!(*b,b'/'|b'\\'))=>rest,_=>s}}
 let raw=reference_path(source)?;
 let root=local_drive(root);
 if root.starts_with("\\\\")||root.starts_with("//"){return Err("MEDIA_NONLOCAL_REFERENCE".into());}
 let root=std::fs::canonicalize(root).map_err(|_|"MEDIA_ROOT_UNAVAILABLE")?;
 let path=std::fs::canonicalize(if raw.is_absolute(){raw.clone()}else{root.join(&raw)}).or_else(|_|resolve_relative_in_root(&root,text,&raw).ok_or(())).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?;
 let ext=path.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();
 // A source-declared raster is previewable even when its original cwd differs.
 if (!path.is_file()&&!(path.is_dir()&&user_requested))||(!path.starts_with(&root)&&!user_requested&&!matches!(ext.as_str(),"png"|"jpg"|"jpeg"|"gif"|"webp")){return Err("MEDIA_OUTSIDE_PROJECT".into());}
 Ok(path)
}
fn read_bytes(path:&Path)->Result<MediaFile,String>{
 let ext=path.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();
 let meta=std::fs::metadata(&path).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?;if meta.len()>8*1024*1024{return Err("MEDIA_TOO_LARGE".into());}
 let bytes=std::fs::read(&path).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?;if bytes.len()>8*1024*1024{return Err("MEDIA_TOO_LARGE".into());}
 let mime=match ext.as_str(){"png" if bytes.starts_with(b"\x89PNG\r\n\x1a\n")=>"image/png","jpg"|"jpeg" if bytes.starts_with(&[255,216,255])=>"image/jpeg","gif" if bytes.starts_with(b"GIF87a")||bytes.starts_with(b"GIF89a")=>"image/gif","webp" if bytes.starts_with(b"RIFF")&&bytes.get(8..12)==Some(b"WEBP")=>"image/webp","pdf"=>"application/pdf","md"|"txt"|"csv"|"json"|"rs"|"ts"|"tsx"|"js"|"jsx"|"py"|"cs"|"css"|"html"|"yaml"|"yml"|"toml"|"log"|"xml"|"sql"|"zip"|"docx"|"xlsx"|"svg"=>"application/octet-stream",_=>return Err("MEDIA_TYPE_UNAVAILABLE".into())};
 Ok(MediaFile{filename:path.file_name().unwrap().to_string_lossy().into(),mime:mime.into(),data:Base64::encode_string(&bytes)})
}

#[derive(Serialize)]#[serde(rename_all="camelCase")]
pub(crate) struct FileInfo{pub filename:String,pub mime:String,pub size:u64,pub kind:String}
pub(crate) fn resolve(core:&RouterCore,input:&MediaInput)->Result<std::path::PathBuf,String>{
 if matches!(&input.scope,MediaScope::Watch{thread_id,..} if thread_id.starts_with("pi:")){return Err("PI_MEDIA_REQUIRES_EXACT_NATIVE_IMAGE".into());}
 let(root,text)=source_context(core,input)?;resolve_documents(root,text,&input.document_sources,&input.source,input.user_requested)
}
pub(crate) fn info(path:&Path)->Result<FileInfo,String>{
 use std::io::Read;
 let meta=std::fs::metadata(path).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?;
 let filename=path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
 if meta.is_dir(){return Ok(FileInfo{filename,mime:String::new(),size:0,kind:"DIRECTORY".into()});}
 let mut head=[0;16];let n=std::fs::File::open(path).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?.read(&mut head).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?;let bytes=&head[..n];
 let ext=path.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();
 let mime=match ext.as_str(){"png" if bytes.starts_with(b"\x89PNG\r\n\x1a\n")=>"image/png","jpg"|"jpeg" if bytes.starts_with(&[255,216,255])=>"image/jpeg","gif" if bytes.starts_with(b"GIF87a")||bytes.starts_with(b"GIF89a")=>"image/gif","webp" if bytes.starts_with(b"RIFF")&&bytes.get(8..12)==Some(b"WEBP")=>"image/webp","mp4"|"m4v"=>"video/mp4","mov"=>"video/quicktime","webm"=>"video/webm","mp3"=>"audio/mpeg","wav"=>"audio/wav","m4a"=>"audio/mp4","ogg"=>"audio/ogg","pdf"=>"application/pdf","md"|"txt"|"csv"|"json"|"rs"|"ts"|"tsx"|"js"|"jsx"|"py"|"cs"|"css"|"html"|"yaml"|"yml"|"toml"|"log"|"xml"|"sql"|"zip"|"docx"|"xlsx"|"svg"=>"application/octet-stream",_=>return Err("MEDIA_TYPE_UNAVAILABLE".into())};
 Ok(FileInfo{filename,mime:mime.into(),size:meta.len(),kind:"FILE".into()})
}
pub(crate) fn inspect(core:&RouterCore,input:&MediaInput)->Result<FileInfo,String>{info(&resolve(core,input)?)}
/// Desktop-only URL admission. The native protocol starts with an empty scope;
/// allow exactly the file resolved from this owner-clicked original message.
pub(crate) fn inspect_desktop(core:&RouterCore,input:&MediaInput,allow:impl FnOnce(&Path)->Result<(),String>)->Result<serde_json::Value,String>{
 if !input.user_requested{return Err("MEDIA_OWNER_CLICK_REQUIRED".into());}
 let path=resolve(core,input)?;let info=info(&path)?;
 let mut result=serde_json::to_value(&info).map_err(|_|"MEDIA_ENCODING_FAILED")?;
 if info.kind=="FILE"{
  allow(&path)?;
  let raw=path.to_string_lossy();let local=raw.strip_prefix(r"\\?\").unwrap_or(&raw);
  result["localPath"]=serde_json::json!(local);
 }
 Ok(result)
}
pub(crate) fn open_directory(core:&RouterCore,input:&MediaInput,containing:bool)->Result<(),String>{
 if !input.user_requested{return Err("MEDIA_OWNER_CLICK_REQUIRED".into());}
 let path=resolve(core,input)?;
 if !path.is_dir()&&!(containing&&path.is_file()){return Err("MEDIA_NOT_DIRECTORY".into());}
 show_in_file_manager(&path)
}
/// Exact owner-clicked path only: no recursive search or containing-folder fallback.
fn explorer_path(root:&str,text:&str,source:&str)->Result<std::path::PathBuf,String>{
 if source.is_empty()||source.len()>4096||source.chars().any(char::is_control)||(!text.contains(source)&&!text.contains(&decode_reference(source))){return Err("MEDIA_SOURCE_MISMATCH".into());}
 let decoded=decode_reference(source.split('#').next().unwrap_or(source));
 let raw=local_reference(&decoded);
 // Reject network/device names before canonicalization can contact a server.
 if raw.starts_with("\\\\")||raw.starts_with("//")||root.starts_with("\\\\")||root.starts_with("//")||decoded.starts_with("file://")&&!decoded.starts_with("file:///"){return Err("MEDIA_NONLOCAL_REFERENCE".into());}
 if raw.contains(':')&&(!raw.as_bytes().get(1).is_some_and(|c|*c==b':')||raw.get(2..).is_some_and(|s|s.contains(':'))||!raw.as_bytes().get(2).is_some_and(|b|matches!(b,b'/'|b'\\'))){return Err("MEDIA_NONLOCAL_REFERENCE".into());}
 let path=Path::new(raw);let path=if path.is_absolute(){path.to_owned()}else{Path::new(root).join(path)};
 #[cfg(windows)]{use std::os::windows::fs::MetadataExt;
  for ancestor in path.ancestors().collect::<Vec<_>>().into_iter().rev(){if ancestor.as_os_str().is_empty(){continue}let meta=std::fs::symlink_metadata(ancestor).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?;if meta.file_attributes()&0x400!=0{return Err("MEDIA_REPARSE_REFERENCE_REQUIRES_LOCAL_PATH".into())}}
 }
 let resolved=std::fs::canonicalize(path).map_err(|_|"MEDIA_FILE_UNAVAILABLE")?;
 let local=resolved.to_string_lossy();
 if local.starts_with(r"\\?\UNC\")||local.starts_with(r"\\")&&!local.starts_with(r"\\?\"){return Err("MEDIA_NONLOCAL_REFERENCE".into());}
 Ok(resolved)
}
pub(crate) fn reveal_path(core:&RouterCore,input:&MediaInput)->Result<(),String>{
 if !input.user_requested||!input.document_sources.is_empty(){return Err("MEDIA_OWNER_CLICK_REQUIRED".into());}
 let(root,text)=source_context(core,input)?;let path=explorer_path(&root,&text,&input.source)?;
 show_in_file_manager(&path)
}
/// Opens a folder, or the folder that holds a file with that file selected.
fn show_in_file_manager(path:&Path)->Result<(),String>{
 if !path.is_file()&&!path.is_dir(){return Err("MEDIA_FILE_UNAVAILABLE".into());}
 #[cfg(windows)]{
  let local=path.to_string_lossy();let local=local.strip_prefix(r"\\?\").unwrap_or(&local);
  let mut command=std::process::Command::new("explorer.exe");
  if path.is_file(){command.arg("/select,");}
  command.arg(local).spawn().map_err(|_|"MEDIA_EXPLORER_UNAVAILABLE")?;Ok(())
 }
 #[cfg(target_os="macos")]{
  let mut command=std::process::Command::new("/usr/bin/open");
  if path.is_file(){command.arg("-R");}
  command.arg(path).spawn().map_err(|_|"MEDIA_EXPLORER_UNAVAILABLE")?;Ok(())
 }
 #[cfg(not(any(windows,target_os="macos")))]{Err("MEDIA_EXPLORER_UNAVAILABLE".into())}
}
#[cfg(test)]mod tests{use super::*;#[test]fn only_exact_referenced_project_media_is_returned(){let d=tempfile::tempdir().unwrap();let root=d.path().to_str().unwrap();std::fs::write(d.path().join("image.png"),b"\x89PNG\r\n\x1a\npublic fixture").unwrap();assert!(read_file(root,"![图](image.png)","image.png",false).is_ok());assert!(read_file(root,"![图](other.png)","image.png",false).is_err());let outside=tempfile::tempdir().unwrap();let path=outside.path().join("secret.png");std::fs::write(&path,b"\x89PNG\r\n\x1a\n").unwrap();let raw=path.to_string_lossy();assert!(read_file(root,&format!("![图]({raw})"),&raw,false).is_ok());assert!(read_file(root,&format!("![图]({raw})"),&raw,true).is_ok());assert!(read_file(root,"unrelated text",&raw,true).is_err());let doc=outside.path().join("report.txt");std::fs::write(&doc,b"public document").unwrap();let r=doc.to_string_lossy();assert!(read_file(root,&format!("[文件]({r})"),&r,false).is_err());assert!(read_file(root,&format!("[文件]({r})"),&r,true).is_ok());std::fs::write(d.path().join("bad.png"),b"not an image").unwrap();assert!(read_file(root,"![图](bad.png)","bad.png",false).is_err());}}

#[cfg(test)]mod reference_tests{use super::*;#[test]fn encoded_chinese_spaces_and_malformed_percent_are_lossless_and_non_panicking(){assert_eq!(decode_reference("%E5%9B%BE%20a.png"),"图 a.png");assert_eq!(decode_reference("100%图.png"),"100%图.png");let d=tempfile::tempdir().unwrap();std::fs::write(d.path().join("图 a.png"),b"\x89PNG\r\n\x1a\n").unwrap();assert!(read_file(d.path().to_str().unwrap(),"![图](<图 a.png>)","%E5%9B%BE%20a.png",false).is_ok());}}

#[cfg(test)]mod nonlocal_tests{use super::*;#[test]fn a_source_reference_cannot_trigger_network_share_authentication(){let root=tempfile::tempdir().unwrap();let source=r"\\remote.invalid\share\image.png";assert_eq!(read_file(root.path().to_str().unwrap(),&format!("![图]({source})"),source,false).err().as_deref(),Some("MEDIA_NONLOCAL_REFERENCE"));}}

#[cfg(test)]mod document_tests{
 use super::*;
 #[test]fn nested_markdown_is_read_only_exact_and_relative_to_its_document(){
 let d=tempfile::tempdir().unwrap();std::fs::create_dir(d.path().join("docs")).unwrap();std::fs::write(d.path().join("docs/guide.md"),"[next](next.md)\n[picture](pic.png)").unwrap();std::fs::write(d.path().join("docs/next.md"),"[data](data.csv)").unwrap();std::fs::write(d.path().join("docs/data.csv"),"name,value\na,1").unwrap();
 let root=d.path().to_string_lossy().into_owned();let original="[guide](docs/guide.md)".to_string();
 let docs=vec!["docs/guide.md".into(),"next.md".into()];
 assert_eq!(read_documents(root.clone(),original.clone(),&docs,"data.csv",true).unwrap().filename,"data.csv");
 assert!(read_documents(root.clone(),original.clone(),&docs,"secret.csv",true).is_err());
 assert!(read_documents(root,"unrelated".into(),&docs,"data.csv",true).is_err());
 }
 #[test]fn line_and_column_suffixes_do_not_change_source_authority(){let d=tempfile::tempdir().unwrap();std::fs::write(d.path().join("code.ts"),"const value = 1;").unwrap();let root=d.path().to_str().unwrap();assert!(read_file(root,"[code](code.ts:12:3)","code.ts:12:3",true).is_ok());assert_eq!(local_reference("C:/work/code.ts:12:3"),"C:/work/code.ts");assert!(read_file(root,"no link","code.ts:12:3",true).is_err());}
}

#[cfg(test)]mod transcript_tests{
 use super::*;use serde_json::json;
 #[test]fn older_native_claude_item_requires_exact_session_turn_item_and_root(){
 let d=tempfile::tempdir().unwrap();let path=d.path().join("transcript.jsonl");let sid="10000000-0000-4000-8000-000000000001";
 let mut rows=vec![];for n in 0..8{rows.push(json!({"type":"user","sessionId":sid,"promptId":format!("p{n}"),"uuid":format!("u{n}"),"cwd":d.path().to_str().unwrap(),"message":{"role":"user","content":"question"}}).to_string());rows.push(json!({"type":"assistant","sessionId":sid,"cwd":d.path().to_str().unwrap(),"message":{"id":format!("m{n}"),"content":[{"type":"text","text":format!("[document](report{n}.md)")}]}}).to_string());}
 std::fs::write(&path,rows.join("\n")+"\n").unwrap();
 assert_eq!(transcript_item(&path,sid,"claude_turn:p0","claude_msg:m0").unwrap(),"[document](report0.md)");
 assert!(transcript_item(&path,"foreign","claude_turn:p0","claude_msg:m0").is_err());assert!(transcript_item(&path,sid,"claude_turn:p1","claude_msg:m0").is_err());
 }
}

#[cfg(test)]
mod gif_tests {
    use super::*;
    #[test]
    fn presented_gif_bytes_are_preserved_for_animation() {
        let root = tempfile::tempdir().unwrap();
        let bytes = b"GIF89a exact animated bytes";
        std::fs::write(root.path().join("animation.gif"), bytes).unwrap();
        let media = read_file(root.path().to_str().unwrap(), "![animation](<animation.gif>)", "animation.gif", false).unwrap();
        assert_eq!(media.mime, "image/gif");
        assert_eq!(Base64::decode_vec(&media.data).unwrap(), bytes);
        assert!(read_file(root.path().to_str().unwrap(), "other message", "animation.gif", false).is_err());
    }
}

#[cfg(test)]
mod owner_presentation_acceptance {
    use super::*;
    #[test]
    #[ignore = "read-only exact owner transcript/file acceptance; explicit environment required"]
    fn exact_native_file_card_resolves_existing_rasters() {
        let path = std::path::PathBuf::from(std::env::var_os("AGBRIO_MEDIA_TRANSCRIPT").expect("exact transcript"));
        let session = std::env::var("AGBRIO_MEDIA_SESSION").unwrap();
        let item = std::env::var("AGBRIO_MEDIA_ITEM").unwrap();
        let mut before = None;
        for _ in 0..32 {
            let page = crate::claude_transcript::page(&path, &session, before).unwrap();
            if let Some((turn, message)) = page.turns.iter().find_map(|turn| turn.messages.iter().find(|m| m.id == item).map(|m| (turn, m))) {
                let root = page.cwd.as_ref().unwrap();
                let exact = transcript_item(&path, &session, &turn.id, &message.id).unwrap();
                let sources: Vec<_> = exact.split("](<").skip(1).filter_map(|v| v.split_once(">)").map(|(source,_)| source)).collect();
                assert!(!sources.is_empty(), "native file card absent");
                for source in sources {
                    let media = read_file(root, &exact, source, false).unwrap();
                    assert!(media.mime.starts_with("image/"));
                    let bytes = Base64::decode_vec(&media.data).unwrap();
                    assert!(!bytes.is_empty());
                    eprintln!("native presentation accepted: {} bytes, {}", bytes.len(), media.mime);
                }
                return;
            }
            match page.next { Some(next) if Some(next) != before => before = Some(next), _ => break }
        }
        panic!("exact native item not found");
    }
}

#[cfg(test)]
mod native_root_tests {
 use super::*;
 use std::sync::{Arc,Mutex};
 #[test]
 fn shell_directory_changes_do_not_rebind_native_media_identity(){
  let d=tempfile::tempdir().unwrap();let root=d.path().to_string_lossy().into_owned();let sid="10000000-0000-4000-8000-000000000001";
  let store=Arc::new(crate::RouterStore::open_at(d.path().join("router.db")).unwrap());
  let core=RouterCore{session:Arc::new(Mutex::new(crate::host_application::Session::default())),store:store.clone()};
  let pair=store.create_claude_connection().unwrap();
  let event=router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.into(),instance_id:"20000000-0000-4000-8000-000000000001".into(),sequence:1,cwd:root.clone(),version:"2.1.309".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None};
  store.ingest_claude_event(&pair.token,&event).unwrap();
  let thread=format!("claude_code:{sid}");store.enable_codex_watch(&thread,"fixture",&root,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
  let w=store.codex_watches().unwrap().into_iter().find(|w|w.thread_id==thread).unwrap();
  let path=d.path().join("transcript.jsonl");let prompt=serde_json::json!({"type":"user","sessionId":sid,"promptId":"p","uuid":"u","cwd":"X:/different-shell-directory","message":{"content":"question"}});let reply=serde_json::json!({"type":"assistant","sessionId":sid,"message":{"id":"m","content":[{"type":"tool_use","name":"SendUserFile","input":{"files":["animation.gif"]}}]}});
  std::fs::write(&path,format!("{prompt}\n{reply}\n")).unwrap();std::fs::write(d.path().join("animation.gif"),b"GIF89a original animation").unwrap();
  let (actual_root,text)=native_transcript(&core,&w,&path,"claude_turn:p","claude_msg:m").unwrap();
  assert_eq!(read_file(&actual_root,&text,"animation.gif",false).unwrap().mime,"image/gif");
  let mut wrong=w.clone();wrong.cwd="X:/foreign".into();assert_eq!(native_transcript(&core,&wrong,&path,"claude_turn:p","claude_msg:m").unwrap_err(),"MEDIA_SOURCE_MISMATCH");
  assert!(native_transcript(&core,&w,&path,"claude_turn:other","claude_msg:m").is_err());
 }
}

#[cfg(test)]
mod native_media_http_tests {
 use super::*;use std::sync::{Arc,Mutex};use serde_json::{json,Value};
 #[test]
 #[ignore="isolated authenticated native HISTORY -> media HTTP; run alone, no provider"]
 fn changed_shell_directory_survives_authenticated_native_history_to_media(){
  let d=tempfile::tempdir().unwrap();let root=d.path().to_string_lossy().into_owned();let sid="10000000-0000-4000-8000-000000000001";
  let store=Arc::new(crate::RouterStore::open_at(d.path().join("router.db")).unwrap());let core=RouterCore{session:Arc::new(Mutex::new(crate::host_application::Session::default())),store:store.clone()};
  let pair=store.create_claude_connection().unwrap();let e=router_core::claude_code::Event{event_id:uuid::Uuid::new_v4().to_string(),session_id:sid.into(),instance_id:"20000000-0000-4000-8000-000000000001".into(),sequence:1,cwd:root.clone(),version:"2.1.309".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None};store.ingest_claude_event(&pair.token,&e).unwrap();
  let thread=format!("claude_code:{sid}");store.enable_codex_watch(&thread,"fixture",&root,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
  let projects=d.path().join("projects");let project=projects.join("registered-project");std::fs::create_dir_all(&project).unwrap();let file=d.path().join("图 #1.gif");let bytes=b"GIF89a original animation";std::fs::write(&file,bytes).unwrap();
  let prompt=json!({"type":"user","sessionId":sid,"promptId":"p","uuid":"u","cwd":"X:/different-shell-directory","message":{"content":"question"}});let reply=json!({"type":"assistant","sessionId":sid,"message":{"id":"m","content":[{"type":"tool_use","name":"SendUserFile","input":{"files":[file.to_string_lossy()]}}]}});std::fs::write(project.join(format!("{sid}.jsonl")),format!("{prompt}\n{reply}\n")).unwrap();
  struct Reset;impl Drop for Reset{fn drop(&mut self){*crate::claude_transcript::TEST_PROJECTS.lock().unwrap()=None;}}
  *crate::claude_transcript::TEST_PROJECTS.lock().unwrap()=Some(projects);let _reset=Reset;
  let host=crate::HostRuntime::default();let auth=Arc::new(crate::web_auth::WebAuth::open(None).unwrap());let code=auth.issue().unwrap();let token=auth.exchange(&code.code,"fixture phone",false).unwrap();*host.test_web_auth.lock().unwrap()=Some(auth);
  host.ensure_mobile(core.clone(),crate::mobile_http::MobileHttpConfig{port:0,allowed_host:"media.fixture.invalid".into(),allowed_origin:"https://media.fixture.invalid".into(),access_issuer:String::new(),access_audience:String::new(),access_jwks_url:String::new(),static_dir:d.path().into()});let base=format!("http://{}/v1/mobile",host.mobile_address().unwrap());
  let client=reqwest::blocking::Client::new();let post=|path:&str,body:Value|client.post(format!("{base}{path}")).header("host","media.fixture.invalid").header("origin","https://media.fixture.invalid").header("cookie",format!("{}={token}",crate::web_auth::COOKIE)).json(&body).send().unwrap();
  let response=post("/claude-code/chat",json!({"action":"HISTORY","threadId":thread}));assert!(response.status().is_success());let history:Value=response.json().unwrap();let message=history["messages"].as_array().unwrap().iter().find(|m|m["id"]=="claude_msg:m").unwrap();let text=message["text"].as_str().unwrap();let source=text.split("](<").nth(1).unwrap().split(">)").next().unwrap();let mut body=json!({"scope":{"kind":"WATCH","threadId":thread,"turnId":message["turnId"],"itemId":message["id"]},"source":source,"userRequested":false});
  assert_eq!(client.post(format!("{base}/media")).header("host","media.fixture.invalid").header("origin","https://media.fixture.invalid").json(&body).send().unwrap().status(),reqwest::StatusCode::UNAUTHORIZED);
  let response=post("/media",body.clone());assert!(response.status().is_success(),"{}",response.text().unwrap());let media:Value=response.json().unwrap();assert_eq!(media["mime"],"image/gif");assert_eq!(Base64::decode_vec(media["data"].as_str().unwrap()).unwrap(),bytes);
  body["scope"]["itemId"]=json!("claude_msg:foreign");assert!(!post("/media",body.clone()).status().is_success());body["scope"]["itemId"]=message["id"].clone();body["source"]=json!("unreferenced.gif");assert!(!post("/media",body).status().is_success());assert!(core.session.lock().unwrap().adapter.is_none());host.shutdown(&core);
 }
}

#[cfg(test)]mod fragment_tests{use super::*;#[test]fn encoded_filename_hash_and_literal_line_anchor_remain_distinct(){
 let d=tempfile::tempdir().unwrap();std::fs::write(d.path().join("图 #1.gif"),b"GIF89a exact bytes").unwrap();let source="%E5%9B%BE%20%231.gif";
 assert_eq!(read_file(d.path().to_str().unwrap(),&format!("![图](<{source}>)"),source,false).unwrap().filename,"图 #1.gif");
 std::fs::write(d.path().join("code.ts"),"const value=1;").unwrap();assert!(read_file(d.path().to_str().unwrap(),"[code](code.ts#L12)","code.ts#L12",true).is_ok());
}}

#[cfg(test)]mod file_delivery_tests{
 use super::*;
 #[test]fn declared_directories_require_owner_click_and_do_not_read_contents(){let d=tempfile::tempdir().unwrap();std::fs::create_dir(d.path().join("docs")).unwrap();let root=d.path().to_str().unwrap();assert!(resolve_reference(root,"[docs](docs)","docs",false).is_err());let path=resolve_reference(root,"[docs](docs)","docs",true).unwrap();assert_eq!(info(&path).unwrap().kind,"DIRECTORY");assert!(resolve_reference(root,"no link","docs",true).is_err());}
 #[test]fn older_agy_public_files_resolve_by_exact_native_item_without_codex_adapter(){
  let d=tempfile::tempdir().unwrap();let store=std::sync::Arc::new(router_core::store::RouterStore::open_at(d.path().join("router.db")).unwrap());let core=RouterCore{store:store.clone(),session:std::sync::Arc::default()};let key="antigravity:fixture";let root=d.path().to_string_lossy().into_owned();std::fs::write(d.path().join("report.txt"),"public report").unwrap();
  store.enable_codex_watch(key,"fixture",&root,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();store.register_managed_conversation(&router_core::store::managed_conversations::ManagedConversation{thread_id:key.into(),native_id:"fixture".into(),provider:"ANTIGRAVITY".into(),cwd:root,epoch:"fixture".into(),configuration:serde_json::json!({})}).unwrap();store.managed_append_text(key,"fixture","old-public","assistant","[report](report.txt)").unwrap();let page=store.managed_public_history(key,None).unwrap();let m=&page["messages"][0];let w=store.codex_chat_context(key).unwrap();let(turn,item)=(Some(m["turnId"].as_str().unwrap().to_owned()),Some(m["id"].as_str().unwrap().to_owned()));assert_eq!(public_original(&core,&w,&turn,&item).unwrap().1,"[report](report.txt)");assert!(public_original(&core,&w,&Some("wrong".into()),&item).is_err());
 }
}

#[cfg(test)]mod desktop_stream_tests{
 use super::*;use std::sync::{Arc,Mutex};
 #[test]fn desktop_stream_admits_only_the_owner_clicked_exact_message_file(){
 let d=tempfile::tempdir().unwrap();let root=d.path().to_string_lossy().to_string();let path=d.path().join("large clip.mp4");let file=std::fs::File::create(&path).unwrap();file.set_len(32*1024*1024).unwrap();
 let core=RouterCore{store:Arc::new(crate::RouterStore::open_at(d.path().join("router.db")).unwrap()),session:Arc::new(Mutex::new(Default::default()))};
 let id=uuid::Uuid::new_v4().to_string();core.store.enable_codex_watch(&id,"fixture",&root,&router_core::store::codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:None,item_id:None,text:"[clip](<large clip.mp4>)".into()}).unwrap();
 let mut input=MediaInput{scope:MediaScope::Watch{thread_id:id,sequence:None,turn_id:None,item_id:None},source:"large%20clip.mp4".into(),user_requested:true,document_sources:vec![]};
 let result=inspect_desktop(&core,&input,|allowed|{assert_eq!(allowed,std::fs::canonicalize(&path).unwrap());Ok(())}).unwrap();assert_eq!(result["mime"],"video/mp4");assert_eq!(result["size"],32*1024*1024);assert!(result["localPath"].as_str().unwrap().ends_with("large clip.mp4"));
 input.source="unreferenced.mp4".into();assert!(inspect_desktop(&core,&input,|_|panic!("unreferenced file must not be admitted")).is_err());
 input.source="large%20clip.mp4".into();input.user_requested=false;assert!(inspect_desktop(&core,&input,|_|panic!("owner click required")).is_err());
 }
}

#[cfg(all(test,feature="native-board-acceptance"))]
#[path="message_media_native_acceptance.rs"]mod native_acceptance;

#[cfg(all(test,windows))]
mod extended_drive_tests {
 use super::*;
 #[test] fn explicitly_referenced_verbatim_drive_is_local_but_unc_and_devices_stay_closed(){
  let d=tempfile::tempdir().unwrap();let file=d.path().join("attachment.csv");std::fs::write(&file,"a,b\n1,2").unwrap();
  let file=file.canonicalize().unwrap();let source=file.to_string_lossy();let root=d.path().canonicalize().unwrap();
  assert!(resolve_reference(root.to_str().unwrap(),&format!("文件路径：{source}"),&source,true).is_ok());
  for source in [r"\\?\UNC\remote.invalid\share\x.csv",r"\\.\PhysicalDrive0",r"\\?\GLOBALROOT\Device\HarddiskVolumeShadowCopy1\x"] {
   assert_eq!(resolve_reference(d.path().to_str().unwrap(),&format!("`{source}`"),source,true).unwrap_err(),"MEDIA_NONLOCAL_REFERENCE");
  }
 }
 #[test] fn bare_filename_resolves_within_project_subdir_using_message_hint_or_unique_match(){
  let d=tempfile::tempdir().unwrap();let sub=d.path().join("a-pawn5009-wolfkin").join("第1轮");std::fs::create_dir_all(&sub).unwrap();
  let file=sub.join("wolfkin_r1_01.jpg");std::fs::write(&file,&[255u8,216,255,224,0,16]).unwrap();
  let root=d.path().to_str().unwrap();
  let msg="第 1 张完整原图（`wolfkin_r1_01.jpg`, 1752×2336）已存至 `a-pawn5009-wolfkin/第1轮/`";
  assert_eq!(resolve_reference(root,msg,"wolfkin_r1_01.jpg",true).unwrap(),std::fs::canonicalize(&file).unwrap());
  assert_eq!(resolve_reference(root,"查看 `wolfkin_r1_01.jpg`","wolfkin_r1_01.jpg",true).unwrap(),std::fs::canonicalize(&file).unwrap());
  let sub2=d.path().join("other");std::fs::create_dir_all(&sub2).unwrap();
  std::fs::write(sub2.join("wolfkin_r1_01.jpg"),&[255u8,216,255,224,0,16]).unwrap();
  assert_eq!(resolve_reference(root,"查看 `wolfkin_r1_01.jpg`","wolfkin_r1_01.jpg",true).unwrap_err(),"MEDIA_FILE_UNAVAILABLE");
  assert_eq!(resolve_reference(root,msg,"wolfkin_r1_01.jpg",true).unwrap(),std::fs::canonicalize(&file).unwrap());
 }
}

#[cfg(test)]mod explorer_tests{
 use super::*;
 #[test]fn exact_chinese_space_lines_relative_missing_and_unc(){
  let d=tempfile::tempdir().unwrap();let root=d.path().to_str().unwrap();let file=d.path().join("中文 空格.txt");std::fs::write(&file,"fixture").unwrap();let source=format!("{}:12:3",file.to_string_lossy());assert_eq!(explorer_path(root,&source,&source).unwrap(),std::fs::canonicalize(&file).unwrap());
  assert_eq!(explorer_path(root,"`中文 空格.txt:4`","中文 空格.txt:4").unwrap(),std::fs::canonicalize(&file).unwrap());assert!(explorer_path(root,"missing.txt","missing.txt").is_err());assert_eq!(explorer_path(root,r"\\server\share\file",r"\\server\share\file").unwrap_err(),"MEDIA_NONLOCAL_REFERENCE");assert!(explorer_path(root,"other","中文 空格.txt").is_err());
 }
}

#[cfg(all(test,windows,feature="native-board-acceptance"))]
#[path="path_menu_native_acceptance.rs"]mod path_menu_acceptance;
