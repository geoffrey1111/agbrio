//! Explicit owner release of one never-attempted FIFO head after interruption.
use super::*;
impl RouterStore{
 pub fn resume_interrupted_queue(&self,thread:&str,generation:i64,turn:&str,head:&str)->Result<(),String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  let current:Option<(String,i64)>=tx.query_row("SELECT thread_id,generation FROM watch_replies WHERE id=?1 AND status='QUEUED' AND mode='QUEUE'",[head],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
  if current!=Some((thread.into(),generation)){return Err("QUEUE_RESUME_HEAD_CHANGED".into())}
  let earlier:i64=tx.query_row("SELECT COUNT(*) FROM watch_replies WHERE thread_id=?1 AND (status IN ('SENDING','UNKNOWN') OR (status='QUEUED' AND rowid<(SELECT rowid FROM watch_replies WHERE id=?2)))",params![thread,head],|r|r.get(0)).map_err(db_error)?;
  if earlier!=0{return Err("QUEUE_RESUME_PREDECESSOR_PENDING".into())}
  tx.execute("INSERT OR IGNORE INTO watch_queue_resumptions(thread_id,generation,turn_id,head_reply_id,created_at) VALUES(?1,?2,?3,?4,?5)",params![thread,generation,turn,head,now()]).map_err(db_error)?;
  let original:String=tx.query_row("SELECT head_reply_id FROM watch_queue_resumptions WHERE thread_id=?1 AND generation=?2 AND turn_id=?3",params![thread,generation,turn],|r|r.get(0)).map_err(db_error)?;
  if original!=head{return Err("QUEUE_RESUME_ALREADY_USED_FOR_TURN".into())}
  tx.commit().map_err(db_error)
 })}
 pub fn interrupted_queue_released(&self,head:&str,turn:&str)->Result<bool,String>{self.with_connection(|c|{
  let n:i64=c.query_row("SELECT COUNT(*) FROM watch_queue_resumptions p JOIN watch_replies r ON r.id=p.head_reply_id AND r.thread_id=p.thread_id AND r.generation=p.generation WHERE p.head_reply_id=?1 AND p.turn_id=?2 AND r.status='QUEUED' AND r.mode='QUEUE'",params![head,turn],|r|r.get(0)).map_err(db_error)?;Ok(n==1)
 })}
}

#[cfg(test)]mod tests{
 use super::*;use super::super::watch_reply::WatchReply;
 #[test]fn release_is_original_fifo_only_persistent_and_never_bypasses_unknown(){
  let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("router.db")).unwrap();
  let thread=Uuid::new_v4().to_string();let cwd=d.path().to_string_lossy().to_string();s.enable_codex_watch(&thread,"fixture",&cwd,&super::super::codex_watch::WatchSnapshot{state:"INTERRUPTED".into(),turn_id:Some("old".into()),item_id:None,text:String::new()}).unwrap();
  let input=WatchReply{id:Uuid::new_v4().to_string(),thread_id:thread.clone(),cwd,generation:1,source_sequence:None,expected_turn_id:Some("old".into()),mode:"QUEUE".into(),text:"original accepted bytes".into(),options:serde_json::json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
  let first=s.prepare_watch_reply(&input).unwrap();let mut second=input.clone();second.id=Uuid::new_v4().to_string();s.prepare_watch_reply(&second).unwrap();
  assert_eq!(s.resume_interrupted_queue(&thread,1,"old",&second.id).unwrap_err(),"QUEUE_RESUME_PREDECESSOR_PENDING");
  assert!(!s.interrupted_queue_released(&first.id,"old").unwrap());s.resume_interrupted_queue(&thread,1,"old",&first.id).unwrap();s.resume_interrupted_queue(&thread,1,"old",&first.id).unwrap();
  assert!(s.interrupted_queue_released(&first.id,"old").unwrap());assert!(!s.interrupted_queue_released(&first.id,"other").unwrap());assert_eq!(serde_json::to_value(s.watch_reply(&first.id).unwrap().unwrap()).unwrap(),serde_json::to_value(&first).unwrap());
  drop(s);let s=RouterStore::open_at(d.path().join("router.db")).unwrap();assert!(s.interrupted_queue_released(&first.id,"old").unwrap());s.claim_watch_reply(&first.id).unwrap();s.finish_watch_reply(&first.id,"UNKNOWN",None,Some("ack lost")).unwrap();
  assert!(!s.interrupted_queue_released(&first.id,"old").unwrap());assert!(s.queued_watch_replies().unwrap().is_empty());assert_eq!(s.resume_interrupted_queue(&thread,1,"old",&second.id).unwrap_err(),"QUEUE_RESUME_PREDECESSOR_PENDING");
 }
}
