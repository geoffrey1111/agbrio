//! On-demand exact turn outcomes for the updater's in-memory active set only.
use std::{path::{Path,PathBuf},io::{BufRead,BufReader,Read,Seek,SeekFrom}};
pub fn current(thread:&str,cwd:&str,turn:&str)->Result<Option<&'static str>,String>{
 let home=std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(||std::env::var_os("USERPROFILE").map(|v|PathBuf::from(v).join(".codex"))).ok_or("CODEX_SOURCE_INDEX_UNAVAILABLE")?;
 read_at(&home,thread,cwd,turn)
}
#[cfg(feature="test-support")]
pub fn fixture_at(home:&Path,thread:&str,cwd:&str,turn:&str)->Result<Option<&'static str>,String>{read_at(home,thread,cwd,turn)}
fn read_at(home:&Path,thread:&str,cwd:&str,turn:&str)->Result<Option<&'static str>,String>{
 use rusqlite::OptionalExtension;
 let fail=||"CODEX_TURN_OUTCOME_UNCONFIRMED".to_owned();
 if uuid::Uuid::parse_str(thread).is_err()||uuid::Uuid::parse_str(turn).is_err(){return Err(fail())}
 let c=rusqlite::Connection::open_with_flags(home.join("state_5.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY|rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(|_|fail())?;
 c.busy_timeout(std::time::Duration::from_millis(50)).map_err(|_|fail())?;
 let row:Option<(String,String)>=c.query_row("SELECT cwd,rollout_path FROM threads WHERE id=?1",[thread],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|_|fail())?;
 let Some((actual,path))=row else{return Ok(None)};
 if !crate::claude_code::same_root(&actual,cwd){return Err(fail())}
 let root=home.canonicalize().map_err(|_|fail())?;let path=Path::new(&path).canonicalize().map_err(|_|fail())?;
 if ![root.join("sessions"),root.join("archived_sessions")].iter().any(|p|path.starts_with(p))||path.extension().is_none_or(|s|s!="jsonl"){return Err(fail())}
 let mut file=std::fs::File::open(path).map_err(|_|fail())?;
 let mut first=String::new();BufReader::new((&mut file).take(65536)).read_line(&mut first).map_err(|_|fail())?;
 let meta:serde_json::Value=serde_json::from_str(&first).map_err(|_|fail())?;
 if meta["type"]!="session_meta"||meta["payload"]["id"]!=thread||!meta["payload"]["cwd"].as_str().is_some_and(|v|crate::claude_code::same_root(v,cwd)){return Err(fail())}
 let length=file.metadata().map_err(|_|fail())?.len();let start=length.saturating_sub(1024*1024);file.seek(SeekFrom::Start(start)).map_err(|_|fail())?;
 let mut bytes=Vec::new();file.take(1024*1024).read_to_end(&mut bytes).map_err(|_|fail())?;
 Ok(parse_tail(&bytes,start>0,turn))
}
fn parse_tail(bytes:&[u8],partial_start:bool,wanted:&str)->Option<&'static str>{
 let mut context=None::<String>;let mut outcome=None;
 for (index,line) in bytes.split_inclusive(|b|*b==b'\n').enumerate(){
  if (index==0&&partial_start)||!line.ends_with(b"\n")||line.len()>256*1024{continue}
  let Ok(v)=serde_json::from_slice::<serde_json::Value>(line)else{continue};
  if v["type"]=="turn_context"{context=v["payload"]["turn_id"].as_str().map(str::to_owned);continue}
  if v["type"]!="event_msg"{continue}let p=&v["payload"];
  if p["turn_id"].as_str().or(context.as_deref())!=Some(wanted){continue}
  outcome=match p["type"].as_str(){Some("turn_aborted")=>Some("INTERRUPTED"),Some("task_complete"|"turn_completed")=>Some("COMPLETED"),Some("task_failed"|"turn_failed")if p["will_retry"]!=true=>Some("FAILED"),Some("task_started"|"turn_started")=>Some("RUNNING"),_=>outcome};
 }outcome
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn old_interrupted_turn_is_not_hidden_by_a_new_turn_or_retry(){let raw=b"{\"type\":\"event_msg\",\"payload\":{\"type\":\"turn_aborted\",\"turn_id\":\"old\"}}\n{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_started\",\"turn_id\":\"new\"}}\n";assert_eq!(parse_tail(raw,false,"old"),Some("INTERRUPTED"));assert_eq!(parse_tail(raw,false,"new"),Some("RUNNING"));assert_eq!(parse_tail(b"{\"type\":\"event_msg\",\"payload\":{\"type\":\"error\",\"turn_id\":\"old\",\"will_retry\":true}}\n",false,"old"),None);}
 #[test]fn unknown_context_and_incomplete_lines_do_not_invent_a_terminal(){assert_eq!(parse_tail(b"{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_complete\"}}\n",false,"old"),None);assert_eq!(parse_tail(b"{\"type\":\"event_msg\",\"payload\":{\"type\":\"turn_aborted\",\"turn_id\":\"old\"}}",false,"old"),None);}
 #[test]fn registered_source_requires_exact_identity_and_reports_old_turn() {
  let d=tempfile::tempdir().unwrap();let sessions=d.path().join("sessions");std::fs::create_dir(&sessions).unwrap();
  let thread=uuid::Uuid::new_v4().to_string();let turn=uuid::Uuid::new_v4().to_string();let path=sessions.join("fixture.jsonl");let cwd=d.path().to_string_lossy();
  let meta=serde_json::json!({"type":"session_meta","payload":{"id":thread,"cwd":cwd}});
  let terminal=serde_json::json!({"type":"event_msg","payload":{"type":"turn_aborted","turn_id":turn}});
  std::fs::write(&path,format!("{meta}\n{terminal}\n")).unwrap();
  let c=rusqlite::Connection::open(d.path().join("state_5.sqlite")).unwrap();c.execute_batch("CREATE TABLE threads(id TEXT,cwd TEXT,rollout_path TEXT)").unwrap();
  c.execute("INSERT INTO threads VALUES(?1,?2,?3)",rusqlite::params![thread,cwd,path.to_string_lossy()]).unwrap();
  assert_eq!(read_at(d.path(),&thread,&cwd,&turn).unwrap(),Some("INTERRUPTED"));
  assert!(read_at(d.path(),&thread,"wrong-root",&turn).is_err());
  let wrong=serde_json::json!({"type":"session_meta","payload":{"id":"other","cwd":cwd}});
  std::fs::write(&path,format!("{wrong}\n{terminal}\n")).unwrap();
  assert!(read_at(d.path(),&thread,&cwd,&turn).is_err());
 }

}
