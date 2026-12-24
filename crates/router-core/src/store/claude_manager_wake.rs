//! Owner-only Desktop activation. Never mutates a notice or delivery receipt.
use super::*;
use serde_json::json;
pub(super) fn migrate(c:&Connection)->Result<(),String>{c.execute_batch("CREATE TABLE IF NOT EXISTS claude_manager_wake_retries(receiver TEXT NOT NULL,checked_at INTEGER NOT NULL,count INTEGER NOT NULL,PRIMARY KEY(receiver,checked_at)); CREATE TABLE IF NOT EXISTS claude_publisher_heartbeats(session_id TEXT PRIMARY KEY,instance_id TEXT NOT NULL,at INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS claude_manager_wake_settings(singleton INTEGER PRIMARY KEY CHECK(singleton=1),enabled INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS claude_manager_wake_attempts(receiver TEXT NOT NULL,checked_at INTEGER NOT NULL,notice_id TEXT NOT NULL,at INTEGER NOT NULL,status TEXT NOT NULL,PRIMARY KEY(receiver,checked_at));").map_err(db_error)}
fn enabled(c:&Connection)->Result<bool,String>{Ok(c.query_row("SELECT enabled FROM claude_manager_wake_settings WHERE singleton=1",[],|r|r.get(0)).optional().map_err(db_error)?.unwrap_or(false))}
fn candidates(c:&Connection,at:i64)->Result<Vec<Value>,String>{
 let mut q=c.prepare("SELECT DISTINCT z.id,z.manager_id,cs.cwd,cs.checked_at,n.id FROM management_zones z JOIN claude_sessions cs ON z.manager_id='claude_code:'||cs.session_id JOIN claude_connections a ON a.id=cs.connection_id JOIN claude_codex_subscriptions s ON s.receiver_sid=cs.session_id AND s.receiver_provider='CLAUDE_CODE' AND s.status='ACTIVE' AND s.expires_at>?1 JOIN claude_codex_notices n ON n.subscription_id=s.id WHERE (s.management_zone_id=z.id OR EXISTS(SELECT 1 FROM management_report_routes r WHERE r.subscription_id=s.id AND r.target_zone_id=z.id)) AND a.revoked_at IS NULL AND a.expires_at>?1 AND cs.lease_until<=?1 AND cs.state IN ('SESSION_END','COMPLETE','RUNNING') AND n.status IN ('READY','BACKLOG') AND NOT EXISTS(SELECT 1 FROM claude_codex_notices u JOIN claude_codex_subscriptions us ON us.id=u.subscription_id WHERE us.receiver_sid=cs.session_id AND us.status='ACTIVE' AND u.status='UNKNOWN') ORDER BY n.created_at LIMIT 64").map_err(db_error)?;
 let rows=q.query_map([at],|r|Ok(json!({"zoneId":r.get::<_,String>(0)?,"receiverId":r.get::<_,String>(1)?,"cwd":r.get::<_,String>(2)?,"checkedAt":r.get::<_,i64>(3)?,"noticeId":r.get::<_,String>(4)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
 let mut rows=rows;
 let mut monitor=c.prepare("SELECT z.id,z.manager_id,cs.cwd,cs.checked_at,(SELECT key FROM json_each(json_extract(p.json,'$.items')) i WHERE json_extract(i.value,'$.at') BETWEEN ?1-120000 AND ?1 ORDER BY key LIMIT 1) FROM management_zones z JOIN claude_sessions cs ON z.manager_id='claude_code:'||cs.session_id JOIN claude_connections a ON a.id=cs.connection_id JOIN production_monitor_events p ON p.id='claude-monitor-pending:'||z.manager_id WHERE a.revoked_at IS NULL AND a.expires_at>?1 AND cs.lease_until<=?1 AND cs.state IN ('SESSION_END','COMPLETE','RUNNING') AND EXISTS(SELECT 1 FROM json_each(json_extract(p.json,'$.items')) i WHERE json_extract(i.value,'$.at') BETWEEN ?1-120000 AND ?1) AND NOT EXISTS(SELECT 1 FROM watch_replies r WHERE r.thread_id=z.manager_id AND r.status IN ('UNKNOWN','SENDING')) AND NOT EXISTS(SELECT 1 FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.receiver_sid=cs.session_id AND s.status='ACTIVE' AND n.status='UNKNOWN') LIMIT 64").map_err(db_error)?;
 for row in monitor.query_map([at],|r|{let receiver:String=r.get(1)?;Ok(json!({"zoneId":r.get::<_,String>(0)?,"receiverId":receiver,"cwd":r.get::<_,String>(2)?,"checkedAt":r.get::<_,i64>(3)?,"noticeId":format!("monitor:{}",r.get::<_,String>(4)?)}))}).map_err(db_error)?{let row=row.map_err(db_error)?;if !rows.iter().any(|v|v["receiverId"]==row["receiverId"]){rows.push(row);}}
 Ok(rows)
}

#[cfg(test)]
mod tests {
 use super::*;
 fn fixture()->(tempfile::TempDir,RouterStore){
  let dir=tempfile::tempdir().unwrap();let store=RouterStore::open_at(dir.path().join("router.db")).unwrap();
  store.with_connection(|c|{c.execute_batch("INSERT INTO claude_connections VALUES('conn','hash',9999999999,NULL);
   INSERT INTO claude_sessions(session_id,connection_id,instance_id,sequence,cwd,version,state,checked_at,lease_until) VALUES('native','conn','instance',1,'D:/project','version','SESSION_END',100000,100000);
   INSERT INTO management_zones(id,name,manager_id,created_at,updated_at) VALUES('zone','Zone','claude_code:native',1,1);
   INSERT INTO claude_codex_subscriptions(id,receiver_sid,receiver_cwd,thread_id,generation,source_cwd,anchor_turn,mode,expires_at,created_at,management_zone_id,management_revision) VALUES('sub','native','D:/project','executor',1,'D:/project','turn','TASK',9999999999,1,'zone',1);
   INSERT INTO claude_codex_notices(id,subscription_id,turn_id,kind,source_state,text,created_at) VALUES('original','sub','turn','TURN_RESULT','completed','Original notice',1);").map_err(db_error)}) .unwrap();(dir,store)
 }
 fn run(store:&RouterStore,sql:&str){store.with_connection(|c|c.execute_batch(sql).map_err(db_error)).unwrap();}
 #[test]fn expired_running_publisher_with_original_pending_notice_is_inspected_for_native_recovery(){
  let (_dir,store)=fixture();store.set_claude_manager_wake(true).unwrap();
  run(&store,"UPDATE claude_sessions SET state='RUNNING'");
  assert_eq!(store.claude_manager_wake_candidates(110000).unwrap().len(),1,"publisher death can leave RUNNING stale; the native adapter must prove the automatic shutdown");
  for state in ["WAITING_DECISION","INTERRUPTED","FAILED","LIMITED"]{
   run(&store,&format!("UPDATE claude_sessions SET state='{state}'"));
   assert!(store.claude_manager_wake_candidates(110000).unwrap().is_empty(),"{state} must not be resumed by a notice");
  }
 }
 #[test]fn disabled_by_default_and_claim_is_durable_without_mutating_notice(){
  let (dir,store)=fixture();assert!(store.claude_manager_wake_candidates(110000).unwrap().is_empty());store.set_claude_manager_wake(true).unwrap();let row=store.claude_manager_wake_candidates(110000).unwrap().remove(0);
  assert!(store.claim_claude_manager_wake(&row,110000).unwrap());store.finish_claude_manager_wake(&row,"OPEN_REQUESTED").unwrap();
  drop(store);let store=RouterStore::open_at(dir.path().join("router.db")).unwrap();assert!(!store.claim_claude_manager_wake(&row,500000).unwrap());
  store.with_connection(|c|{let original:(String,String,Option<String>)=c.query_row("SELECT status,text,native_message_id FROM claude_codex_notices WHERE id='original'",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(db_error)?;assert_eq!(original,("READY".into(),"Original notice".into(),None));Ok(())}).unwrap();
 }
 #[test]fn recheck_blocks_owner_off_reassignment_online_revocation_and_unknown(){
  for mutation in ["UPDATE claude_manager_wake_settings SET enabled=0","UPDATE management_zones SET manager_id='claude_code:other'","UPDATE claude_sessions SET lease_until=9999999999","UPDATE claude_connections SET revoked_at=1","UPDATE claude_codex_notices SET status='UNKNOWN'","UPDATE claude_codex_subscriptions SET status='CANCELLED'","UPDATE claude_codex_notices SET status='DELIVERED'"]{
   let (_dir,store)=fixture();store.set_claude_manager_wake(true).unwrap();let row=store.claude_manager_wake_candidates(110000).unwrap().remove(0);run(&store,mutation);assert!(!store.claim_claude_manager_wake(&row,110000).unwrap(),"{mutation}");
  }
 }
 #[test]fn heartbeat_recovery_is_distinct_from_notice_delivery_and_timeout(){
  let (_dir,store)=fixture();store.set_claude_manager_wake(true).unwrap();let row=store.claude_manager_wake_candidates(110000).unwrap().remove(0);assert!(store.claim_claude_manager_wake(&row,110000).unwrap());store.finish_claude_manager_wake(&row,"OPEN_REQUESTED").unwrap();
  store.reconcile_claude_manager_wakes(180001).unwrap();assert_eq!(store.claude_manager_wake_settings().unwrap()["attempts"][0]["status"],"NO_HEARTBEAT");
  run(&store,"UPDATE claude_manager_wake_attempts SET status='OPEN_REQUESTED';UPDATE claude_sessions SET checked_at=190000,lease_until=235000,state='SESSION_START'");store.reconcile_claude_manager_wakes(190000).unwrap();assert_eq!(store.claude_manager_wake_settings().unwrap()["attempts"][0]["status"],"NO_HEARTBEAT");
 }
 #[test]fn resume_1222_fresh_lease_without_post_activation_heartbeat_is_not_wake_success(){
  let(_dir,store)=fixture();store.set_claude_manager_wake(true).unwrap();let row=store.claude_manager_wake_candidates(110000).unwrap().remove(0);assert!(store.claim_claude_manager_wake(&row,110000).unwrap());store.finish_claude_manager_wake(&row,"OPEN_REQUESTED").unwrap();
  run(&store,"UPDATE claude_sessions SET checked_at=190000,lease_until=235000,state='SESSION_START'");store.reconcile_claude_manager_wakes(190000).unwrap();assert_eq!(store.claude_manager_wake_settings().unwrap()["attempts"][0]["status"],"NO_HEARTBEAT");
  run(&store,"INSERT INTO claude_publisher_heartbeats VALUES('native','instance',190001)");store.reconcile_claude_manager_wakes(190002).unwrap();assert_eq!(store.claude_manager_wake_settings().unwrap()["attempts"][0]["status"],"HEARTBEAT_RESTORED_NOTICE_PENDING");
  run(&store,"UPDATE claude_codex_notices SET status='DELIVERED',native_message_id='confirmed-native'");store.reconcile_claude_manager_wakes(190003).unwrap();assert_eq!(store.claude_manager_wake_settings().unwrap()["attempts"][0]["status"],"WAKE_CONFIRMED");
 }
 #[test]fn resume_1222_app_restart_without_session_reload_retries_three_times_then_reports_offline(){
  let(_dir,store)=fixture();store.set_claude_manager_wake(true).unwrap();let row=store.claude_manager_wake_candidates(110000).unwrap().remove(0);
  for at in [110000,180001,250002]{assert!(store.claim_claude_manager_wake(&row,at).unwrap());store.finish_claude_manager_wake(&row,"OPEN_REQUESTED").unwrap();store.reconcile_claude_manager_wakes(at+60001).unwrap();}
  assert_eq!(store.claude_manager_wake_settings().unwrap()["attempts"][0]["status"],"WAKE_FAILED_NOT_ONLINE");assert!(!store.claim_claude_manager_wake(&row,400000).unwrap());
 }
 #[test]fn resume_1222_offline_manager_with_only_stall_digest_has_an_exact_reopen_candidate(){
  let(_dir,store)=fixture();store.set_claude_manager_wake(true).unwrap();run(&store,"DELETE FROM claude_codex_notices;DELETE FROM claude_codex_subscriptions");
  store.production_monitor_record("claude-monitor-pending:claude_code:native",&json!({"target":"claude_code:native","items":{"original":{"at":110000,"text":"fixed abnormal metadata"}}})).unwrap();
  let row=store.claude_manager_wake_candidates(110000).unwrap().remove(0);assert_eq!(row["receiverId"],"claude_code:native");assert_eq!(row["noticeId"],"monitor:original");assert!(store.claim_claude_manager_wake(&row,110000).unwrap());
 }
 #[test]fn cooldown_spaces_new_offline_epochs_without_an_hourly_delivery_cutoff(){
  let (_dir,store)=fixture();store.set_claude_manager_wake(true).unwrap();let first=store.claude_manager_wake_candidates(110000).unwrap().remove(0);assert!(store.claim_claude_manager_wake(&first,110000).unwrap());
  run(&store,"UPDATE claude_sessions SET checked_at=120000,lease_until=120000");let second=store.claude_manager_wake_candidates(130000).unwrap().remove(0);assert!(!store.claim_claude_manager_wake(&second,130000).unwrap());assert!(store.claim_claude_manager_wake(&second,420000).unwrap());
  run(&store,"UPDATE claude_sessions SET checked_at=430000,lease_until=430000");let third=store.claude_manager_wake_candidates(740000).unwrap().remove(0);assert!(store.claim_claude_manager_wake(&third,740000).unwrap());
 }
}
impl RouterStore {
 /// Managers whose exact session the plugin has reported. Appointment needs no
 /// separate watch, so their turn state has to be observed by seat.
 pub fn claude_manager_sessions(&self)->Result<Vec<String>,String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT DISTINCT cs.session_id FROM management_zones z JOIN claude_sessions cs ON z.manager_id='claude_code:'||cs.session_id").map_err(db_error)?;
  let rows=q.query_map([],|r|r.get(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)
 })}
 pub fn reconcile_claude_manager_wakes(&self,at:i64)->Result<(),String>{self.with_connection(|c|{c.execute("UPDATE claude_manager_wake_attempts SET status='NO_HEARTBEAT' WHERE status='LEASE_RESTORED'",[]).map_err(db_error)?;c.execute("UPDATE claude_manager_wake_attempts SET status=CASE WHEN EXISTS(SELECT 1 FROM claude_codex_notices n WHERE n.id=notice_id AND n.status='DELIVERED' AND n.native_message_id IS NOT NULL) OR (notice_id LIKE 'monitor:%' AND EXISTS(SELECT 1 FROM production_monitor_events original JOIN watch_replies r ON r.id=json_extract(original.json,'$.batchId') JOIN production_monitor_events p ON p.id=r.id WHERE original.id=substr(notice_id,9) AND json_extract(p.json,'$.kind')='CLAUDE_STALL_DIGEST' AND r.thread_id=receiver AND r.status='SENT' AND r.turn_id IS NOT NULL AND r.updated_at>claude_manager_wake_attempts.at)) THEN 'WAKE_CONFIRMED' ELSE 'HEARTBEAT_RESTORED_NOTICE_PENDING' END WHERE status IN ('OPEN_REQUESTED','ACTIVATION_UNKNOWN','NO_HEARTBEAT','LEASE_RESTORED','HEARTBEAT_RESTORED_NOTICE_PENDING') AND EXISTS(SELECT 1 FROM claude_sessions cs JOIN claude_publisher_heartbeats h ON h.session_id=cs.session_id AND h.instance_id=cs.instance_id WHERE 'claude_code:'||cs.session_id=receiver AND h.at>claude_manager_wake_attempts.at AND cs.lease_until>?1)",[at]).map_err(db_error)?;c.execute("UPDATE claude_manager_wake_attempts SET status='NO_HEARTBEAT' WHERE status='OPEN_REQUESTED' AND at<?1",[at-60_000]).map_err(db_error)?;c.execute("UPDATE claude_manager_wake_attempts SET status='WAKE_FAILED_NOT_ONLINE' WHERE status IN ('NO_HEARTBEAT','LAUNCH_FAILED') AND EXISTS(SELECT 1 FROM claude_manager_wake_retries r WHERE r.receiver=claude_manager_wake_attempts.receiver AND r.checked_at=claude_manager_wake_attempts.checked_at AND r.count>=3)",[]).map_err(db_error)?;Ok(())})}

 pub fn claude_manager_wake_settings(&self)->Result<Value,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT receiver,checked_at,notice_id,at,status FROM claude_manager_wake_attempts ORDER BY at DESC LIMIT 20").map_err(db_error)?;let attempts=q.query_map([],|r|Ok(json!({"receiverId":r.get::<_,String>(0)?,"checkedAt":r.get::<_,i64>(1)?,"noticeId":r.get::<_,String>(2)?,"at":r.get::<_,i64>(3)?,"status":r.get::<_,String>(4)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(json!({"enabled":enabled(c)?,"mayFocusDesktop":true,"attempts":attempts}))})}
 pub fn set_claude_manager_wake(&self,value:bool)->Result<Value,String>{self.with_connection(|c|{c.execute("INSERT INTO claude_manager_wake_settings VALUES(1,?1) ON CONFLICT(singleton) DO UPDATE SET enabled=excluded.enabled",[value]).map_err(db_error)?;Ok(())})?;self.claude_manager_wake_settings()}
 pub fn claude_manager_wake_candidates(&self,at:i64)->Result<Vec<Value>,String>{self.with_connection(|c|if enabled(c)?{candidates(c,at)}else{Ok(vec![])})}
 /// Recheck owner opt-in, current seat, original pending notice and offline epoch atomically.
 pub fn claim_claude_manager_wake(&self,row:&Value,at:i64)->Result<bool,String>{self.with_connection(|c|{let tx=c.transaction().map_err(db_error)?;if !enabled(&tx)?||!candidates(&tx,at)?.contains(row){return Ok(false)}
 let receiver=row["receiverId"].as_str().ok_or("CLAUDE_WAKE_IDENTITY_INVALID")?;
 let limited:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM claude_manager_wake_attempts WHERE at>?1) OR EXISTS(SELECT 1 FROM claude_manager_wake_attempts WHERE receiver=?2 AND at>?3)",params![at-5_000,receiver,at-60_000],|r|r.get(0)).map_err(db_error)?;if limited{return Ok(false)}
 let changed=tx.execute("INSERT INTO claude_manager_wake_attempts VALUES(?1,?2,?3,?4,'ACTIVATION_UNKNOWN') ON CONFLICT(receiver,checked_at) DO UPDATE SET at=excluded.at,status=excluded.status WHERE claude_manager_wake_attempts.status IN ('NO_HEARTBEAT','LAUNCH_FAILED') AND claude_manager_wake_attempts.notice_id=excluded.notice_id AND COALESCE((SELECT count FROM claude_manager_wake_retries r WHERE r.receiver=excluded.receiver AND r.checked_at=excluded.checked_at),1)<3",params![receiver,row["checkedAt"].as_i64(),row["noticeId"].as_str(),at]).map_err(db_error)?;
 if changed==1{tx.execute("INSERT INTO claude_manager_wake_retries VALUES(?1,?2,1) ON CONFLICT(receiver,checked_at) DO UPDATE SET count=count+1",params![receiver,row["checkedAt"].as_i64()]).map_err(db_error)?;}
 tx.commit().map_err(db_error)?;Ok(changed==1)})}
 pub fn finish_claude_manager_wake(&self,row:&Value,status:&str)->Result<(),String>{if !matches!(status,"OPEN_REQUESTED"|"LAUNCH_FAILED"){return Err("CLAUDE_WAKE_STATUS_INVALID".into())}self.with_connection(|c|{c.execute("UPDATE claude_manager_wake_attempts SET status=?3 WHERE receiver=?1 AND checked_at=?2 AND status='ACTIVATION_UNKNOWN'",params![row["receiverId"].as_str(),row["checkedAt"].as_i64(),status]).map_err(db_error)?;Ok(())})}
}
