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
