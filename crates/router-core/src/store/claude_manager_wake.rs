//! Owner-only Desktop activation. Never mutates a notice or delivery receipt.
use super::*;
use serde_json::json;
pub(super) fn migrate(c:&Connection)->Result<(),String>{c.execute_batch("CREATE TABLE IF NOT EXISTS claude_manager_wake_settings(singleton INTEGER PRIMARY KEY CHECK(singleton=1),enabled INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS claude_manager_wake_attempts(receiver TEXT NOT NULL,checked_at INTEGER NOT NULL,notice_id TEXT NOT NULL,at INTEGER NOT NULL,status TEXT NOT NULL,PRIMARY KEY(receiver,checked_at));").map_err(db_error)}
fn enabled(c:&Connection)->Result<bool,String>{Ok(c.query_row("SELECT enabled FROM claude_manager_wake_settings WHERE singleton=1",[],|r|r.get(0)).optional().map_err(db_error)?.unwrap_or(false))}
fn candidates(c:&Connection,at:i64)->Result<Vec<Value>,String>{
 let mut q=c.prepare("SELECT DISTINCT z.id,z.manager_id,cs.cwd,cs.checked_at,n.id FROM management_zones z JOIN claude_sessions cs ON z.manager_id='claude_code:'||cs.session_id JOIN claude_connections a ON a.id=cs.connection_id JOIN claude_codex_subscriptions s ON s.receiver_sid=cs.session_id AND s.receiver_provider='CLAUDE_CODE' AND s.status='ACTIVE' AND s.expires_at>?1 JOIN claude_codex_notices n ON n.subscription_id=s.id WHERE (s.management_zone_id=z.id OR EXISTS(SELECT 1 FROM management_report_routes r WHERE r.subscription_id=s.id AND r.target_zone_id=z.id)) AND a.revoked_at IS NULL AND a.expires_at>?1 AND cs.lease_until<=?1 AND cs.state IN ('SESSION_END','COMPLETE') AND n.status IN ('READY','BACKLOG') AND NOT EXISTS(SELECT 1 FROM claude_codex_notices u JOIN claude_codex_subscriptions us ON us.id=u.subscription_id WHERE us.receiver_sid=cs.session_id AND us.status='ACTIVE' AND u.status='UNKNOWN') ORDER BY n.created_at LIMIT 64").map_err(db_error)?;
 let rows=q.query_map([at],|r|Ok(json!({"zoneId":r.get::<_,String>(0)?,"receiverId":r.get::<_,String>(1)?,"cwd":r.get::<_,String>(2)?,"checkedAt":r.get::<_,i64>(3)?,"noticeId":r.get::<_,String>(4)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)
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
  run(&store,"UPDATE claude_manager_wake_attempts SET status='OPEN_REQUESTED';UPDATE claude_sessions SET checked_at=190000,lease_until=235000,state='SESSION_START'");store.reconcile_claude_manager_wakes(190000).unwrap();assert_eq!(store.claude_manager_wake_settings().unwrap()["attempts"][0]["status"],"LEASE_RESTORED");
 }
 #[test]fn cooldown_spaces_new_offline_epochs_without_an_hourly_delivery_cutoff(){
  let (_dir,store)=fixture();store.set_claude_manager_wake(true).unwrap();let first=store.claude_manager_wake_candidates(110000).unwrap().remove(0);assert!(store.claim_claude_manager_wake(&first,110000).unwrap());
  run(&store,"UPDATE claude_sessions SET checked_at=120000,lease_until=120000");let second=store.claude_manager_wake_candidates(130000).unwrap().remove(0);assert!(!store.claim_claude_manager_wake(&second,130000).unwrap());assert!(store.claim_claude_manager_wake(&second,420000).unwrap());
  run(&store,"UPDATE claude_sessions SET checked_at=430000,lease_until=430000");let third=store.claude_manager_wake_candidates(740000).unwrap().remove(0);assert!(store.claim_claude_manager_wake(&third,740000).unwrap());
 }
}
impl RouterStore {
 pub fn reconcile_claude_manager_wakes(&self,at:i64)->Result<(),String>{self.with_connection(|c|{c.execute("UPDATE claude_manager_wake_attempts SET status='LEASE_RESTORED' WHERE status IN ('OPEN_REQUESTED','ACTIVATION_UNKNOWN','NO_HEARTBEAT') AND EXISTS(SELECT 1 FROM claude_sessions cs WHERE 'claude_code:'||cs.session_id=receiver AND cs.checked_at>claude_manager_wake_attempts.checked_at AND cs.lease_until>?1)",[at]).map_err(db_error)?;c.execute("UPDATE claude_manager_wake_attempts SET status='NO_HEARTBEAT' WHERE status='OPEN_REQUESTED' AND at<?1",[at-60_000]).map_err(db_error)?;Ok(())})}

 pub fn claude_manager_wake_settings(&self)->Result<Value,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT receiver,checked_at,notice_id,at,status FROM claude_manager_wake_attempts ORDER BY at DESC LIMIT 20").map_err(db_error)?;let attempts=q.query_map([],|r|Ok(json!({"receiverId":r.get::<_,String>(0)?,"checkedAt":r.get::<_,i64>(1)?,"noticeId":r.get::<_,String>(2)?,"at":r.get::<_,i64>(3)?,"status":r.get::<_,String>(4)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(json!({"enabled":enabled(c)?,"mayFocusDesktop":true,"attempts":attempts}))})}
 pub fn set_claude_manager_wake(&self,value:bool)->Result<Value,String>{self.with_connection(|c|{c.execute("INSERT INTO claude_manager_wake_settings VALUES(1,?1) ON CONFLICT(singleton) DO UPDATE SET enabled=excluded.enabled",[value]).map_err(db_error)?;Ok(())})?;self.claude_manager_wake_settings()}
 pub fn claude_manager_wake_candidates(&self,at:i64)->Result<Vec<Value>,String>{self.with_connection(|c|if enabled(c)?{candidates(c,at)}else{Ok(vec![])})}
 /// Recheck owner opt-in, current seat, original pending notice and offline epoch atomically.
 pub fn claim_claude_manager_wake(&self,row:&Value,at:i64)->Result<bool,String>{self.with_connection(|c|{let tx=c.transaction().map_err(db_error)?;if !enabled(&tx)?||!candidates(&tx,at)?.contains(row){return Ok(false)}
 let receiver=row["receiverId"].as_str().ok_or("CLAUDE_WAKE_IDENTITY_INVALID")?;
 let limited:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM claude_manager_wake_attempts WHERE at>?1) OR EXISTS(SELECT 1 FROM claude_manager_wake_attempts WHERE receiver=?2 AND at>?3)",params![at-5_000,receiver,at-60_000],|r|r.get(0)).map_err(db_error)?;if limited{return Ok(false)}
 let changed=tx.execute("INSERT OR IGNORE INTO claude_manager_wake_attempts VALUES(?1,?2,?3,?4,'ACTIVATION_UNKNOWN')",params![receiver,row["checkedAt"].as_i64(),row["noticeId"].as_str(),at]).map_err(db_error)?;tx.commit().map_err(db_error)?;Ok(changed==1)})}
 pub fn finish_claude_manager_wake(&self,row:&Value,status:&str)->Result<(),String>{if !matches!(status,"OPEN_REQUESTED"|"LAUNCH_FAILED"){return Err("CLAUDE_WAKE_STATUS_INVALID".into())}self.with_connection(|c|{c.execute("UPDATE claude_manager_wake_attempts SET status=?3 WHERE receiver=?1 AND checked_at=?2 AND status='ACTIVATION_UNKNOWN'",params![row["receiverId"].as_str(),row["checkedAt"].as_i64(),status]).map_err(db_error)?;Ok(())})}
}
