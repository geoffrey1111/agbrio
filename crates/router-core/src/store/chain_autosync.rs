//! Durable native-transition outbox; never writes the production-chain files.
use super::*;
use serde_json::json;
pub(super) fn observe(tx:&rusqlite::Transaction<'_>,old:&codex_watch::CodexWatch,snapshot:&codex_watch::WatchSnapshot)->Result<(),String>{
 let raw_id=old.thread_id.strip_prefix("antigravity:").or_else(||old.thread_id.strip_prefix("codex:")).unwrap_or(&old.thread_id);
 if uuid::Uuid::parse_str(raw_id).is_err() || (old.snapshot.turn_id==snapshot.turn_id && old.snapshot.state==snapshot.state) || !matches!(snapshot.state.as_str(),"RUNNING"|"RESULT_READY"|"INTERRUPTED"|"FAILED"){return Ok(())}
 let Some(turn)=snapshot.turn_id.as_deref()else{return Ok(())};
 let phase=if snapshot.state=="RUNNING"{"START"}else{"END"};
 let event=json!({"threadId":old.thread_id,"generation":old.generation,"label":old.label,"turnId":turn,"state":snapshot.state,"text":snapshot.text,"observedAt":now()});
 tx.execute("INSERT OR IGNORE INTO chain_autosync_events(thread_id,generation,turn_id,phase,json) VALUES(?1,?2,?3,?4,?5)",params![old.thread_id,old.generation,turn,phase,event.to_string()]).map_err(db_error)?;Ok(())
}
impl RouterStore{
 /// A late START observation is conservative: missing or later evidence cannot prove self-recording.
 pub fn chain_autosync_started_at(&self,thread:&str,generation:i64,turn:&str)->Result<Option<i64>,String>{self.with_connection(|c|c.query_row("SELECT json_extract(json,'$.observedAt') FROM chain_autosync_events WHERE thread_id=?1 AND generation=?2 AND turn_id=?3 AND phase='START'",params![thread,generation,turn],|r|r.get(0)).optional().map_err(db_error))}
 pub fn chain_autosync_config(&self)->Result<(i64,Value),String>{self.with_connection(|c|{let r:Option<(i64,String)>=c.query_row("SELECT revision,json FROM chain_autosync_config WHERE singleton=1",[],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;r.map(|(rev,s)|serde_json::from_str(&s).map(|v|(rev,v)).map_err(|_|"CHAIN_CONFIG_INVALID".into())).unwrap_or(Ok((0,Value::Null)))})}
 pub fn chain_autosync_configure(&self,expected:i64,v:&Value)->Result<(),String>{self.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let rev:i64=tx.query_row("SELECT revision FROM chain_autosync_config WHERE singleton=1",[],|r|r.get(0)).optional().map_err(db_error)?.unwrap_or(0);if rev!=expected{return Err("CHAIN_CONFIG_CHANGED_REFRESH".into())}tx.execute("INSERT INTO chain_autosync_config VALUES(1,?1,?2) ON CONFLICT(singleton) DO UPDATE SET revision=excluded.revision,json=excluded.json",params![rev+1,v.to_string()]).map_err(db_error)?;tx.commit().map_err(db_error)})}
 pub fn chain_autosync_pending(&self)->Result<Vec<(i64,Value)>,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT sequence,json FROM chain_autosync_events WHERE status='PENDING' ORDER BY sequence LIMIT 8").map_err(db_error)?;let rows=q.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;rows.into_iter().map(|(id,s)|serde_json::from_str(&s).map(|v|(id,v)).map_err(|_|"CHAIN_EVENT_INVALID".into())).collect()})}
 pub fn chain_autosync_claim(&self,sequence:i64)->Result<bool,String>{self.with_connection(|c|Ok(c.execute("UPDATE chain_autosync_events SET status='ATTEMPTED_NO_REPLAY' WHERE sequence=?1 AND status='PENDING'",[sequence]).map_err(db_error)?==1))}
 pub fn chain_autosync_unconfirmed(&self)->Result<Vec<(i64,Value)>,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT sequence,json FROM chain_autosync_events WHERE status='ATTEMPTED_NO_REPLAY' AND result IS NULL ORDER BY sequence LIMIT 8").map_err(db_error)?;let rows=q.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;rows.into_iter().map(|(id,s)|serde_json::from_str(&s).map(|v|(id,v)).map_err(|_|"CHAIN_EVENT_INVALID".into())).collect()})}
 pub fn chain_autosync_finish(&self,sequence:i64,result:&Value)->Result<(),String>{self.with_connection(|c|{
  use std::io::Write;
  c.execute("UPDATE chain_autosync_events SET result=?2 WHERE sequence=?1 AND status='ATTEMPTED_NO_REPLAY'",params![sequence,result.to_string()]).map_err(db_error)?;
  let event:String=c.query_row("SELECT json FROM chain_autosync_events WHERE sequence=?1",[sequence],|r|r.get(0)).map_err(db_error)?;
  let mut event:Value=serde_json::from_str(&event).map_err(|_|"CHAIN_EVENT_INVALID")?;
  // Full public text is needed only while resolving item IDs. Do not retain
  // another permanent transcript in the outbox or append log after settlement.
  event["text"]=json!(event["text"].as_str().unwrap_or_default().lines().next().unwrap_or_default().chars().take(4096).collect::<String>());
  c.execute("UPDATE chain_autosync_events SET json=?2 WHERE sequence=?1",params![sequence,event.to_string()]).map_err(db_error)?;
  if let Some(path)=c.path().filter(|s|!s.is_empty()).and_then(|s|Path::new(s).parent()){
   let mut file=std::fs::OpenOptions::new().create(true).append(true).open(path.join("chain-autosync.jsonl")).map_err(|_|"CHAIN_AUDIT_UNAVAILABLE")?;
   writeln!(file,"{}",json!({"sequence":sequence,"event":event,"result":result,"at":now()})).map_err(|_|"CHAIN_AUDIT_UNAVAILABLE")?;
  }Ok(())
 })}
 pub fn chain_autosync_history(&self)->Result<Vec<Value>,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT sequence,json,status,result FROM chain_autosync_events ORDER BY sequence DESC LIMIT 64").map_err(db_error)?;let rows=q.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;rows.into_iter().map(|(id,s,status,result)|Ok(json!({"sequence":id,"event":serde_json::from_str::<Value>(&s).map_err(|_|"CHAIN_EVENT_INVALID")?,"status":status,"result":result.and_then(|s|serde_json::from_str::<Value>(&s).ok())}))).collect()})}
}
#[cfg(test)]mod tests{
 use super::*;use codex_watch::WatchSnapshot;
 #[test]fn transitions_are_durable_once_and_do_not_replay_uncertain_writes(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");let s=RouterStore::open_at(&path).unwrap();let thread=uuid::Uuid::new_v4().to_string();
  let snap=|state:&str,turn:&str,text:&str|WatchSnapshot{state:state.into(),turn_id:Some(turn.into()),item_id:None,text:text.into()};
  s.enable_codex_watch(&thread,"isolated",d.path().to_str().unwrap(),&snap("IDLE","old","")).unwrap();assert!(s.chain_autosync_pending().unwrap().is_empty());
  s.record_codex_watch(&thread,1,&snap("RUNNING","one","progress")).unwrap();s.record_codex_watch(&thread,1,&snap("RUNNING","one","more progress")).unwrap();assert_eq!(s.chain_autosync_pending().unwrap().len(),1);
  s.record_codex_watch(&thread,1,&snap("ACTION_REQUIRED","one","question")).unwrap();s.record_codex_watch(&thread,1,&snap("RUNNING","one","resumed")).unwrap();assert_eq!(s.chain_autosync_pending().unwrap().len(),1);
  s.record_codex_watch(&thread,1,&snap("RESULT_PENDING","one","")).unwrap();s.record_codex_watch(&thread,1,&snap("RESULT_READY","one","【交付】 isolated")).unwrap();s.record_codex_watch(&thread,1,&snap("RESULT_READY","one","【交付】 more")).unwrap();assert_eq!(s.chain_autosync_pending().unwrap().len(),2);
  let start=s.chain_autosync_started_at(&thread,1,"one").unwrap().unwrap();assert!(start>0);
  assert_eq!(s.chain_autosync_started_at(&thread,2,"one").unwrap(),None);assert_eq!(s.chain_autosync_started_at(&thread,1,"absent").unwrap(),None);
  let id=s.chain_autosync_pending().unwrap()[0].0;assert!(s.chain_autosync_claim(id).unwrap());drop(s);
  let s=RouterStore::open_at(&path).unwrap();assert!(!s.chain_autosync_claim(id).unwrap());assert_eq!(s.chain_autosync_pending().unwrap().len(),1);let v=json!({"outcome":"PM_REQUIRED","reason":"UNKNOWN_NO_REPLAY"});s.chain_autosync_finish(id,&v).unwrap();assert!(d.path().join("chain-autosync.jsonl").exists());
  assert!(s.chain_autosync_configure(0,&json!({"enabled":false})).is_ok());assert!(s.chain_autosync_configure(0,&json!({"enabled":true})).is_err());
  s.record_codex_watch(&thread,1,&snap("RUNNING","two","")).unwrap();s.record_codex_watch(&thread,1,&snap("INTERRUPTED","two","")).unwrap();assert_eq!(s.chain_autosync_pending().unwrap().len(),3);
  let last=s.chain_autosync_pending().unwrap().pop().unwrap().1;assert_eq!(last["state"],"INTERRUPTED");
 }
 #[test]fn antigravity_transitions_enqueue_for_running_result_ready_and_failed(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");let s=RouterStore::open_at(&path).unwrap();
  let agy=format!("antigravity:{}",uuid::Uuid::new_v4());
  let snap=|state:&str,turn:&str,text:&str|WatchSnapshot{state:state.into(),turn_id:Some(turn.into()),item_id:None,text:text.into()};
  s.enable_codex_watch(&agy,"AGY 工程",d.path().to_str().unwrap(),&snap("IDLE","old","")).unwrap();
  s.record_codex_watch(&agy,1,&snap("RUNNING","managed:acp-agent:1","")).unwrap();
  s.record_codex_watch(&agy,1,&snap("RESULT_READY","managed:acp-agent:1","【交付】 agy-item")).unwrap();
  s.record_codex_watch(&agy,1,&snap("RUNNING","managed:acp-agent:2","")).unwrap();
  s.record_codex_watch(&agy,1,&snap("FAILED","managed:acp-agent:2","quota")).unwrap();
  let pending=s.chain_autosync_pending().unwrap();
  assert_eq!(pending.len(),4);
  assert_eq!(pending[0].1["threadId"],agy);assert_eq!(pending[0].1["state"],"RUNNING");
  assert_eq!(pending[1].1["state"],"RESULT_READY");assert_eq!(pending[1].1["text"],"【交付】 agy-item");
  assert_eq!(pending[3].1["state"],"FAILED");
 }
}
