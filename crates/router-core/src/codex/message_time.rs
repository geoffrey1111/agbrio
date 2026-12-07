//! Bounded metadata projection of the last visible native message. No body escapes.
use serde_json::Value;
use std::{fs::File,io::{BufRead,BufReader,Read,Seek,SeekFrom},path::Path};
pub(super) fn read(path:&Path,thread:&str,cwd:&str)->Option<String>{
 // Only the exact native thread/read metadata supplies this path. Histories
 // can legitimately live outside the current default CODEX_HOME after moves.
 if !path.is_absolute()||path.extension().is_none_or(|e|e!="jsonl"){return None;}
 let path=path.canonicalize().ok()?;
 type Cache=std::collections::HashMap<(std::path::PathBuf,String,String),((u64,std::time::SystemTime),Option<String>)>;
 static CACHE:std::sync::OnceLock<std::sync::Mutex<Cache>>=std::sync::OnceLock::new();
 let meta=std::fs::metadata(&path).ok()?;let stamp=(meta.len(),meta.modified().ok()?);let key=(path.clone(),thread.to_owned(),cwd.to_owned());
 if let Ok(c)=CACHE.get_or_init(Default::default).lock(){if let Some((old,result))=c.get(&key){if *old==stamp{return result.clone();}}}
 let mut file=File::open(&path).ok()?;let mut first=String::new();BufReader::new((&mut file).take(2*1024*1024)).read_line(&mut first).ok()?;
 let header:Value=serde_json::from_str(&first).ok()?;
 if header["type"]!="session_meta"||header["payload"]["id"].as_str()!=Some(thread)||!Path::new(header["payload"]["cwd"].as_str()?).canonicalize().ok()?.eq(&Path::new(cwd).canonicalize().ok()?){return None;}
 let result=recent_time(&mut file,stamp.0);
 if let Ok(mut c)=CACHE.get_or_init(Default::default).lock(){if c.len()>=64&&!c.contains_key(&key){if let Some(evict)=c.keys().next().cloned(){c.remove(&evict);}}c.insert(key,(stamp,result.clone()));}result
}
#[cfg(test)]thread_local!{static TAIL_BYTES:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
// The newest public timestamp is normally in the final few records. Grow only
// when necessary; preserve the original 16 MiB ceiling and complete-line rule.
fn recent_time(file:&mut File,len:u64)->Option<String>{
 let mut window=64*1024u64;
 loop{
  let start=len.saturating_sub(window);let aligned=if start>0{file.seek(SeekFrom::Start(start-1)).ok()?;let mut byte=[0];file.read_exact(&mut byte).ok()?;byte[0]==b'\n'}else{file.seek(SeekFrom::Start(0)).ok()?;true};
  let mut bytes=Vec::new();(&mut *file).take(window).read_to_end(&mut bytes).ok()?;
  #[cfg(test)]TAIL_BYTES.with(|v|v.set(v.get()+bytes.len()));
  let skip=if !aligned{bytes.iter().position(|b|*b==b'\n').map(|i|i+1).unwrap_or(bytes.len())}else{0};
  let value=project(&bytes[skip..]);if value.is_some()||start==0||window==16*1024*1024{return value}
  window=(window*4).min(16*1024*1024);
 }
}
fn project(bytes:&[u8])->Option<String>{
 // Skip a partial appended row. Native order owns "last", not clock maximum.
 for line in bytes.split_inclusive(|b|*b==b'\n').rev(){
  if !line.ends_with(b"\n")||line.len()>2*1024*1024{continue;}
  let Ok(v)=serde_json::from_slice::<Value>(line)else{continue};let p=&v["payload"];
  if v["type"]!="response_item"{continue;}
  // The native asynchronous question is rendered as a public decision card.
  let question=p["type"]=="function_call"&&p["name"]=="request_user_input_async"&&p["arguments"].as_str().filter(|s|s.len()<=131072).and_then(|s|serde_json::from_str::<Value>(s).ok()).is_some_and(|a|a["questions"].as_array().is_some_and(|q|!q.is_empty()&&q.len()<=12&&q.iter().any(|q|q["title"].as_str().is_some_and(|s|!s.trim().is_empty()))));
  if question {if let Some(at)=v["timestamp"].as_str().filter(|s|s.len()<=40){return Some(at.into());}continue;}
  if p["type"]!="message"{continue;}
  let public=match p["role"].as_str(){Some("user")=>true,Some("assistant")=>matches!(p["phase"].as_str(),None|Some("commentary"|"final_answer"))&&!matches!(p["channel"].as_str(),Some("analysis")),_=>false};
  if !public||!p["content"].as_array().is_some_and(|rows|rows.iter().any(|r|matches!(r["type"].as_str(),Some("input_text"|"output_text"|"input_image")))){continue;}
  return v["timestamp"].as_str().filter(|s|s.len()<=40).map(str::to_owned);
 }None
}
#[cfg(test)]mod tests{
 use super::*;use serde_json::json;
 #[test]#[ignore="Explicit metadata-only audit of owner-selected native paths; no provider calls or writes"]
 fn owner_selected_native_message_times(){
  let path=std::env::var_os("AGBRIO_MESSAGE_TIME_AUDIT").expect("explicit local source audit");
  let rows:Vec<Value>=serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();assert!(!rows.is_empty());
  for row in &rows{assert!(read(Path::new(row["path"].as_str().unwrap()),row["thread"].as_str().unwrap(),row["cwd"].as_str().unwrap()).is_some(),"exact native source has no readable public message time");}
  println!("NATIVE_MESSAGE_TIME_READ_ONLY_PASS sources={}",rows.len());
 }
 #[test]fn only_native_public_messages_move_time(){
  let row=|role:&str,phase:&str,at:&str|json!({"type":"response_item","timestamp":at,"payload":{"type":"message","role":role,"phase":phase,"content":[{"type":"output_text","text":"fixture"}]}}).to_string()+"\n";
  let input=row("user","","2026-10-23T00:01:00Z")+&row("assistant","commentary","2026-10-23T00:02:00Z")+&row("assistant","analysis","2026-10-23T00:09:00Z")+"{\"type\":\"event_msg\",\"timestamp\":\"2026-10-23T00:10:00Z\"}\n";
  assert_eq!(project(input.as_bytes()).as_deref(),Some("2026-10-23T00:02:00Z"));assert_eq!(project((input+&row("assistant","final_answer","2026-10-23T00:03:00Z")).as_bytes()).as_deref(),Some("2026-10-23T00:03:00Z"));
 }
 #[test]fn a_visible_async_question_counts_but_an_ordinary_tool_does_not(){
  let row=|name|json!({"type":"response_item","timestamp":"2026-10-23T00:05:00Z","payload":{"type":"function_call","name":name,"arguments":"{\"questions\":[{\"title\":\"Choose a direction\"}]}"}}).to_string()+"\n";
  assert!(project(row("exec_command").as_bytes()).is_none());assert_eq!(project(row("request_user_input_async").as_bytes()).as_deref(),Some("2026-10-23T00:05:00Z"));
 }
 #[test]fn native_metadata_path_identity_project_and_file_change_are_checked(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("session.jsonl");let header=json!({"type":"session_meta","payload":{"id":"exact","cwd":d.path()}}).to_string()+"\n";std::fs::write(&p,&header).unwrap();assert_eq!(read(&p,"wrong",d.path().to_str().unwrap()),None);
  let row=json!({"type":"response_item","timestamp":"2026-10-23T00:03:00Z","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"fixture"}]}}).to_string()+"\n";std::fs::write(&p,header+&row).unwrap();assert_eq!(read(&p,"exact",d.path().to_str().unwrap()).as_deref(),Some("2026-10-23T00:03:00Z"));assert!(read(&p,"exact",d.path().join("missing").to_str().unwrap()).is_none());
 }
 #[test]fn rc223_recent_time_reads_a_small_tail_and_expands_for_large_public_records(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("time.jsonl");
  let row=|role:&str,phase:&str,at:&str,text:&str|json!({"type":"response_item","timestamp":at,"payload":{"type":"message","role":role,"phase":phase,"content":[{"type":"output_text","text":text}]}}).to_string()+"\n";
  let visible=row("assistant","commentary","2026-12-07T00:01:00Z","visible");
  std::fs::write(&p,format!("{}\n{visible}","x".repeat(8*1024*1024))).unwrap();
  let mut f=File::open(&p).unwrap();let before=TAIL_BYTES.with(|n|n.get());assert_eq!({let len=f.metadata().unwrap().len();recent_time(&mut f,len)}.as_deref(),Some("2026-12-07T00:01:00Z"));assert!(TAIL_BYTES.with(|n|n.get())-before<=64*1024);
  let bytes=row("user","","2026-12-07T00:00:00Z","old")+&row("assistant","commentary","2026-12-07T00:02:00Z",&"v".repeat(160*1024))+&row("assistant","analysis","2026-12-07T00:09:00Z",&"hidden".repeat(12000));
  std::fs::write(&p,&bytes).unwrap();let mut f=File::open(&p).unwrap();let len=f.metadata().unwrap().len();assert_eq!(recent_time(&mut f,len),project(bytes.as_bytes()));
  let partial=row("user","","2026-12-07T00:10:00Z","partial");let appended=bytes+partial.trim_end();std::fs::write(&p,&appended).unwrap();let mut f=File::open(&p).unwrap();let len=f.metadata().unwrap().len();assert_eq!(recent_time(&mut f,len).as_deref(),Some("2026-12-07T00:02:00Z"));
 }

 #[test]fn rc223_timestamp_at_exact_tail_ceiling_boundary_is_not_skipped(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("boundary.jsonl");let row=json!({"type":"response_item","timestamp":"2026-12-07T00:02:00Z","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"at boundary"}]}}).to_string()+"\n";
  let tail=row.clone()+&"x".repeat(16*1024*1024-row.len()-1)+"\n";std::fs::write(&p,format!("prefix\n{tail}")).unwrap();let mut f=File::open(&p).unwrap();let len=f.metadata().unwrap().len();assert_eq!(recent_time(&mut f,len),project(tail.as_bytes()));assert_eq!(recent_time(&mut f,len).as_deref(),Some("2026-12-07T00:02:00Z"));
 }

}
