//! Host-local monitor persistence; no provider calls or background worker.
use super::*;
use serde_json::json;
fn audit(c:&Connection,id:&str,v:&Value)->Result<(),String>{
 use std::io::Write;
 let Some(path)=c.path().filter(|s|!s.is_empty())else{return Ok(())};
 let path=Path::new(path).parent().ok_or("PRODUCTION_MONITOR_LOG_PATH")?.join("production-monitor.jsonl");
 let mut file=std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|_|"PRODUCTION_MONITOR_LOG_UNAVAILABLE")?;
 writeln!(file,"{}",json!({"eventId":id,"at":now(),"event":v})).map_err(|_|"PRODUCTION_MONITOR_LOG_UNAVAILABLE".into())
}
impl RouterStore {
 /// Re-admit only the known pre-dispatch breaker refusal, never a native attempt.
 /// The atomic transition fences two workers and a crash before a queue receipt.
 pub fn rearm_breaker_blocked_node(&self,id:&str,target:&str,at:i64)->Result<Option<Value>,String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  let raw:Option<String>=tx.query_row("SELECT json FROM production_monitor_events WHERE id=?1",[id],|r|r.get(0)).optional().map_err(db_error)?;
  let Some(raw)=raw else{return Ok(None)};let mut event:Value=serde_json::from_str(&raw).map_err(|_|"PRODUCTION_MONITOR_EVENT_INVALID")?;
  if event["id"]!=id||event["kind"]!="NODE_REMINDER"||event["target"]!=target||event["state"]!="UNDELIVERED"||event["errorCode"]!="TARGET_FAILURE_BREAKER_TRIPPED"||event["text"].as_str().is_none(){return Ok(None)}
  if event["lastPreflightCheckAt"].as_i64().is_some_and(|last|at.saturating_sub(last)<60_000){return Ok(None)}
  let attempted:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM watch_replies WHERE id=?1)",[id],|r|r.get(0)).map_err(db_error)?;
  if attempted{return Ok(None)}
  event["state"]=json!("CLAIMED_NO_REPLAY");event["lastPreflightCheckAt"]=json!(at);event["preflightRecovery"]=json!("BREAKER_REFUSAL_BEFORE_FIRST_ADMISSION");
  tx.execute("UPDATE production_monitor_events SET at=?2,json=?3 WHERE id=?1",params![id,at,event.to_string()]).map_err(db_error)?;
  tx.commit().map_err(db_error)?;Ok(Some(event))
 })}
 pub fn production_monitor_read(&self)->Result<(i64,Value),String>{self.with_connection(|c|{
  let row:Option<(i64,String)>=c.query_row("SELECT revision,json FROM production_monitor_state WHERE singleton=1",[],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
  row.map(|(rev,s)|serde_json::from_str(&s).map(|v|(rev,v)).map_err(|_|"PRODUCTION_MONITOR_INVALID".into())).unwrap_or(Ok((0,Value::Null)))
 })}
 pub fn production_monitor_configure(&self,revision:i64,value:&Value)->Result<i64,String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  let actual=tx.query_row("SELECT revision FROM production_monitor_state WHERE singleton=1",[],|r|r.get::<_,i64>(0)).optional().map_err(db_error)?.unwrap_or(0);
  if actual!=revision{return Err("PRODUCTION_MONITOR_CHANGED_REFRESH".into())}
  tx.execute("INSERT INTO production_monitor_state VALUES(1,?1,?2) ON CONFLICT(singleton) DO UPDATE SET revision=excluded.revision,json=excluded.json",params![actual+1,value.to_string()]).map_err(db_error)?;tx.commit().map_err(db_error)?;Ok(actual+1)
 })}
 pub fn production_monitor_event(&self,id:&str)->Result<Option<Value>,String>{self.with_connection(|c|{
  let s:Option<String>=c.query_row("SELECT json FROM production_monitor_events WHERE id=?1",[id],|r|r.get(0)).optional().map_err(db_error)?;
  s.map(|s|serde_json::from_str(&s).map_err(|_|"PRODUCTION_MONITOR_EVENT_INVALID".into())).transpose()
 })}
 pub fn production_monitor_claim(&self,id:&str,v:&Value)->Result<bool,String>{self.with_connection(|c|{let claimed=c.execute("INSERT OR IGNORE INTO production_monitor_events VALUES(?1,?2,?3)",params![id,now(),v.to_string()]).map_err(db_error)?==1;if claimed{audit(c,id,v)?;}Ok(claimed)})}
 pub fn production_monitor_record(&self,id:&str,v:&Value)->Result<(),String>{self.with_connection(|c|{c.execute("INSERT INTO production_monitor_events VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET at=excluded.at,json=excluded.json",params![id,now(),v.to_string()]).map_err(db_error)?;audit(c,id,v)?;Ok(())})}
 pub fn production_monitor_history(&self)->Result<Vec<Value>,String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT json FROM production_monitor_events ORDER BY at DESC LIMIT 64").map_err(db_error)?;
  let rows=q.query_map([],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
  rows.into_iter().map(|s|serde_json::from_str(&s).map_err(|_|"PRODUCTION_MONITOR_EVENT_INVALID".into())).collect()
 })}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn blocked_node_rearm_is_atomic_exact_and_never_crosses_any_message_receipt(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("rearm.db");let s=RouterStore::open_at(&path).unwrap();let target=Uuid::new_v4().to_string();
  s.enable_codex_watch(&target,"fixture",d.path().to_str().unwrap(),&crate::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
  let event=|id:&str|json!({"id":id,"kind":"NODE_REMINDER","target":target,"text":"original metadata","state":"UNDELIVERED","errorCode":"TARGET_FAILURE_BREAKER_TRIPPED"});
  // Put UNKNOWN last: normal admission correctly fences later independent
  // messages to that target, which is separate from this exact-ID rearm check.
  for status in ["QUEUED","FAILED","CANCELLED","SENT","UNKNOWN"]{
   let id=Uuid::new_v4().to_string();s.production_monitor_claim(&id,&event(&id)).unwrap();
   s.prepare_watch_reply(&crate::store::watch_reply::WatchReply{id:id.clone(),thread_id:target.clone(),cwd:d.path().to_string_lossy().into(),generation:1,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),text:"original metadata".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,created_at:0,updated_at:0,error_code:None}).unwrap();
   if status!="QUEUED"{s.with_connection(|c|{c.execute("UPDATE watch_replies SET status=?2 WHERE id=?1",params![id,status]).map_err(db_error)?;Ok(())}).unwrap();}
   assert!(s.rearm_breaker_blocked_node(&id,&target,1000).unwrap().is_none(),"{status} must never re-admit");
  }
  let id=Uuid::new_v4().to_string();s.production_monitor_claim(&id,&event(&id)).unwrap();
  assert!(s.rearm_breaker_blocked_node(&id,"changed-manager",1000).unwrap().is_none());
  let recovered=s.rearm_breaker_blocked_node(&id,&target,1000).unwrap().unwrap();assert_eq!(recovered["text"],"original metadata");assert_eq!(recovered["id"],id);
  assert!(s.rearm_breaker_blocked_node(&id,&target,1001).unwrap().is_none());drop(s);
  let s=RouterStore::open_at(path).unwrap();assert!(s.rearm_breaker_blocked_node(&id,&target,62000).unwrap().is_none(),"crash after claim stays fenced");
 }
 #[test]fn cas_and_durable_notice_claim_survive_restart(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");let s=RouterStore::open_at(&path).unwrap();
  assert_eq!(s.production_monitor_read().unwrap(),(0,Value::Null));
  assert_eq!(s.production_monitor_configure(0,&json!({"enabled":false})).unwrap(),1);
  assert!(s.production_monitor_configure(0,&json!({"enabled":true})).is_err());
  assert!(s.production_monitor_claim("original",&json!({"state":"QUEUED"})).unwrap());
  assert!(!s.production_monitor_claim("original",&json!({"state":"SENT"})).unwrap());drop(s);
  let reopened=RouterStore::open_at(&path).unwrap();assert!(!reopened.production_monitor_claim("original",&json!({})).unwrap());
  assert_eq!(reopened.production_monitor_event("original").unwrap().unwrap()["state"],"QUEUED");
  assert_eq!(reopened.production_monitor_read().unwrap().0,1);
 }
}
