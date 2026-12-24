//! Retire only unowned, quiet listeners. Keep all history and native receipts.
use super::*;
pub(super) fn observe(c:&Connection,thread:&str,at:i64,missing:bool,active:bool,healthy:bool)->Result<(),String>{
 c.execute("INSERT OR IGNORE INTO watch_retirement_clock(thread_id,last_activity) VALUES(?1,COALESCE((SELECT m.message_at FROM conversation_message_times m JOIN codex_watches w ON w.thread_id=m.thread_id AND w.cwd=m.cwd WHERE m.thread_id=?1),?2))",params![thread,at]).map_err(db_error)?;
 c.execute("UPDATE watch_retirement_clock SET missing_since=CASE WHEN ?3 THEN COALESCE(missing_since,?2) WHEN ?5 THEN NULL ELSE missing_since END,last_activity=CASE WHEN ?4 THEN ?2 ELSE last_activity END WHERE thread_id=?1",params![thread,at,missing,active,healthy]).map_err(db_error)?;Ok(())
}
pub(super) fn reclaim(c:&Connection,at:i64)->Result<usize,String>{
 c.execute("INSERT OR IGNORE INTO watch_retirement_clock(thread_id,last_activity) SELECT w.thread_id,COALESCE(m.message_at,?1) FROM codex_watches w LEFT JOIN conversation_message_times m ON m.thread_id=w.thread_id AND m.cwd=w.cwd",[at]).map_err(db_error)?;
 // A cached native message time outranks snapshot polling and our first observation.
 c.execute("UPDATE watch_retirement_clock SET last_activity=MAX(last_activity,COALESCE((SELECT m.message_at FROM conversation_message_times m JOIN codex_watches w ON w.thread_id=m.thread_id AND w.cwd=m.cwd WHERE m.thread_id=watch_retirement_clock.thread_id),last_activity))",[]).map_err(db_error)?;
 let mut q=c.prepare("SELECT w.thread_id,CASE WHEN t.missing_since<=?1-86400000 THEN 'SOURCE_MISSING_24H' ELSE 'NO_ACTIVITY_7D' END FROM codex_watches w JOIN watch_retirement_clock t ON t.thread_id=w.thread_id WHERE w.enabled=1 AND (t.missing_since<=?1-86400000 OR (t.last_activity<=?1-604800000 AND w.checked_at>=?1-30000 AND COALESCE(json_extract(w.snapshot_json,'$.state'),'UNKNOWN')!='UNKNOWN')) AND COALESCE(json_extract(w.snapshot_json,'$.state'),'UNKNOWN') IN ('IDLE','RESULT_READY','COMPLETE','COMPLETED','EMPTY','UNKNOWN','FAILED') AND COALESCE(json_extract(w.snapshot_json,'$._lastConfirmedState'),'') NOT IN ('RUNNING','STARTING','ACTION_REQUIRED') AND NOT EXISTS(SELECT 1 FROM management_members WHERE thread_id=w.thread_id) AND NOT EXISTS(SELECT 1 FROM management_zones WHERE manager_id=w.thread_id) AND NOT EXISTS(SELECT 1 FROM watch_replies WHERE thread_id=w.thread_id AND status IN ('QUEUED','SENDING','UNKNOWN')) ORDER BY t.last_activity,w.thread_id LIMIT 256").map_err(db_error)?;
 let rows=q.query_map([at],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
 for(thread,reason)in &rows{c.execute("UPDATE codex_watches SET enabled=0,generation=generation+1 WHERE thread_id=?1 AND enabled=1",[thread]).map_err(db_error)?;c.execute("UPDATE watch_retirement_clock SET paused_at=?2,reason=?3 WHERE thread_id=?1",params![thread,at,reason]).map_err(db_error)?;}
 Ok(rows.len())
}
impl RouterStore{
 pub fn reclaim_inactive_watches(&self,at:i64)->Result<usize,String>{self.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let n=reclaim(&tx,at)?;tx.commit().map_err(db_error)?;Ok(n)})}
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn full_capacity_reclaims_expired_but_not_running_unknown_or_managed(){
  let(d,s,_,manager,source)=management_zones::tests::fixture();let zone=management_zones::tests::create(&s,"protected",&manager);management_zones::tests::add(&s,&zone,&source,1).unwrap();let root=d.path().to_str().unwrap();let snap=codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
  for i in 0..126{s.enable_codex_watch(&format!("old-{i}"),"old",root,&snap).unwrap();}
  s.with_connection(|c|{reclaim(c,now())?;c.execute("UPDATE watch_retirement_clock SET last_activity=?1",[now()-604800001]).map_err(db_error)?;c.execute("UPDATE codex_watches SET snapshot_json=json_set(snapshot_json,'$.state','RUNNING') WHERE thread_id='old-0'",[]).map_err(db_error)?;c.execute("INSERT INTO watch_replies(id,thread_id,cwd,generation,mode,text,options_json,payload_hash,status,created_at,updated_at) VALUES('unknown','old-1',?1,1,'SEND','metadata','{}','hash','UNKNOWN',1,1)",[root]).map_err(db_error)?;Ok(())}).unwrap();
  let request=Uuid::new_v4().to_string();let(_,slot,claimed)=s.claim_owner_conversation_with_watch_slot(&request,&serde_json::json!({"provider":"CODEX","directory":root})).unwrap();assert!(claimed&&slot.is_some());assert!(s.registered_codex_watch(&manager).unwrap().enabled);assert!(s.registered_codex_watch(&source).unwrap().enabled);assert!(s.registered_codex_watch("old-0").unwrap().enabled);assert!(s.registered_codex_watch("old-1").unwrap().enabled);assert!(!s.registered_codex_watch("old-2").unwrap().enabled);
 }

 #[test]fn owner_restore_resets_retirement_and_stale_generation_cannot_restart_missing_clock(){
  let(d,s,_,_,_)=management_zones::tests::fixture();let cwd=d.path().to_str().unwrap();let snap=codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};s.enable_codex_watch("restored","restored",cwd,&snap).unwrap();s.with_connection(|c|{observe(c,"restored",now()-86400001,true,false,false)?;Ok(())}).unwrap();s.pause_codex_watch("restored").unwrap();s.enable_codex_watch("restored","restored",cwd,&snap).unwrap();
  let generation=s.registered_codex_watch("restored").unwrap().generation;s.codex_watch_unavailable_reason("restored",generation-1,"WATCH_SOURCE_FILE_MISSING").unwrap();s.with_connection(|c|{let missing:Option<i64>=c.query_row("SELECT missing_since FROM watch_retirement_clock WHERE thread_id='restored'",[],|r|r.get(0)).map_err(db_error)?;assert_eq!(missing,None);Ok(())}).unwrap();
  s.codex_watch_unavailable_reason("restored",generation,"WATCH_SOURCE_FILE_MISSING").unwrap();s.codex_watch_unavailable_reason("restored",generation,"WATCH_READ_UNAVAILABLE").unwrap();s.with_connection(|c|{let missing:Option<i64>=c.query_row("SELECT missing_since FROM watch_retirement_clock WHERE thread_id='restored'",[],|r|r.get(0)).map_err(db_error)?;assert_eq!(missing,None);assert_eq!(reclaim(c,now())?,0);Ok(())}).unwrap();assert!(s.registered_codex_watch("restored").unwrap().enabled);
 }
 #[test]fn missing_clock_requires_continuous_24h_and_healthy_observation_resets_it(){
  let(d,s,_,_,_)=management_zones::tests::fixture();let root=d.path().to_str().unwrap();let snap=codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};s.enable_codex_watch("missing","missing",root,&snap).unwrap();
  s.with_connection(|c|{observe(c,"missing",now()-86400001,true,false,false)?;observe(c,"missing",now(),false,false,true)?;assert_eq!(reclaim(c,now())?,0);observe(c,"missing",now()-86400001,true,false,false)?;assert_eq!(reclaim(c,now())?,1);Ok(())}).unwrap();assert!(!s.registered_codex_watch("missing").unwrap().enabled);
 }
}
