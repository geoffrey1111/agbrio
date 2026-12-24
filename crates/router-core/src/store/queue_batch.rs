//! Durable Codex-only queue bundles. Original logical intents and hashes never change.
use super::*;
use super::watch_reply::WatchReply;
use serde_json::json;

use super::watch_reply::{COLS,row};
const WIRE_LIMIT:usize=128*1024;
#[derive(Clone,Debug)]
pub struct QueueBatch {pub id:String,pub members:Vec<WatchReply>,pub wire:WatchReply,pub wire_hash:String}
fn selection(o:&Value)->Value{json!({"model":o.get("model").and_then(Value::as_str),"effort":o.get("effort").and_then(Value::as_str),"mode":o.get("mode").and_then(Value::as_str)})}
fn clean(s:&str)->String{s.chars().map(|c|if c.is_control()||c=='|'{ ' ' }else{c}).take(120).collect()}
fn sender(c:&Connection,r:&WatchReply)->Result<String,String>{
 let grant:Option<(String,String)>=c.query_row("SELECT g.label,g.id FROM assistant_actions a JOIN assistant_grants g ON g.id=a.grant_id WHERE a.id=?1",[&r.id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
 if let Some((label,id))=grant{return Ok(format!("助手连接 {} ({id})",clean(&label)))}
 let kind:Option<String>=c.query_row("SELECT COALESCE(json_extract(json,'$.kind'),'PRODUCTION_MONITOR') FROM production_monitor_events WHERE id=?1",[&r.id],|r|r.get(0)).optional().map_err(db_error)?.flatten();
 Ok(kind.map(|k|format!("Starling 系统提醒 {}",clean(&k))).unwrap_or_else(||"本机所有者".into()))
}
fn idle_metadata(c:&Connection,r:&WatchReply)->Result<bool,String>{c.query_row("SELECT EXISTS(SELECT 1 FROM production_monitor_events WHERE id=?1 AND json_extract(json,'$.kind')='CHAIN_FOCUS_PATROL' AND json_extract(json,'$.target')=?2 AND json_extract(json,'$.text')=?3)",params![r.id,r.thread_id,r.text],|r|r.get(0)).map_err(db_error)}

impl RouterStore {
 pub fn plan_codex_queue_batch(&self,head:&str)->Result<Option<QueueBatch>,String>{self.with_connection(|c|{
  let first=c.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[head],row).map_err(db_error)?;
  if Uuid::parse_str(&first.thread_id).is_err()||first.mode!="QUEUE"||first.status!="QUEUED"{return Ok(None)}
  if first.error_code.as_deref()==Some("REPLY_TURN_CHANGED_REFRESH_NOT_SENT")&&now()-first.updated_at<60_000{return Err("REPLY_BATCH_TURN_CHANGED_COOLDOWN".into())}
  let cooldown:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM codex_queue_batches WHERE head_reply_id=?1 AND status='REJECTED_NOT_SENT' AND attempts>=2 AND updated_at>?2)",params![head,now()-60_000],|r|r.get(0)).map_err(db_error)?;
  if cooldown{return Err("REPLY_BATCH_TURN_CHANGED_COOLDOWN".into())}
  let mut q=c.prepare(&format!("SELECT {COLS} FROM watch_replies WHERE thread_id=?1 AND status='QUEUED' ORDER BY rowid LIMIT 32")).map_err(db_error)?;
  let rows=q.query_map([&first.thread_id],row).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  if rows.first().map(|r|r.id.as_str())!=Some(head){return Err("REPLY_BATCH_HEAD_CHANGED".into())}
  let mut members=Vec::new();let mut text=String::new();let mut attachments=Vec::new();let chosen=selection(&first.options);
  for r in rows {
   if r.mode!="QUEUE"||r.generation!=first.generation||r.cwd!=first.cwd||selection(&r.options)!=chosen||member_auto_continue::known(c,&r.id)?||idle_metadata(c,&r)?||r.text.trim_start().starts_with("<send_user_message_question_reply>"){break}
   let ids:Vec<Value>=r.options.get("attachments").and_then(Value::as_array).cloned().unwrap_or_default();let mut next=attachments.clone();for id in ids{if !next.contains(&id){next.push(id)}}
   if next.len()>4{break}
   let at=chrono::DateTime::<chrono::Utc>::from_timestamp_millis(r.created_at).ok_or("REPLY_BATCH_TIME_INVALID")?.to_rfc3339_opts(chrono::SecondsFormat::Millis,true);
   let part=format!("[已排队消息 {} | 发送方：{} | UTC {} | replyId: {} | attachments: {}]\n{}\n\n",members.len()+1,sender(c,&r)?,at,r.id,r.options.get("attachments").cloned().unwrap_or(json!([])).to_string(),r.text);
   if text.len()+part.len()>WIRE_LIMIT{break}
   text.push_str(&part);attachments=next;members.push(r);
  }
  if members.is_empty(){return Ok(None)}
  let mut wire=first;if members.len()>1{wire.text=text;}let mut options=wire.options.as_object().cloned().ok_or("REPLY_BATCH_OPTIONS_INVALID")?;options.insert("attachments".into(),json!(attachments));wire.options=json!(options);
  let wire_hash=length_prefixed_hash(&[wire.text.as_bytes(),serde_json::to_string(&wire.options).map_err(|_|"REPLY_BATCH_OPTIONS_INVALID")?.as_bytes()]);
  Ok(Some(QueueBatch{id:Uuid::new_v4().to_string(),members,wire,wire_hash}))
 })}
 pub fn claim_codex_queue_batch(&self,b:&QueueBatch,mode:&str,expected:Option<&str>)->Result<(),String>{self.with_connection(|c|{
  if !matches!(mode,"QUEUE"|"STEER")||b.members.is_empty()||b.members.len()>32||b.wire.id!=b.members[0].id||b.wire.text.len()>WIRE_LIMIT{return Err("REPLY_BATCH_INVALID".into())}
  let computed=length_prefixed_hash(&[b.wire.text.as_bytes(),serde_json::to_string(&b.wire.options).map_err(|_|"REPLY_BATCH_OPTIONS_INVALID")?.as_bytes()]);
  if computed!=b.wire_hash{return Err("REPLY_BATCH_CHANGED_REFRESH".into())}
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  super::goal_control::require_no_goal_writer(&tx,&b.wire.thread_id)?;
  let current=codex_watch::chat_context(&tx,&b.wire.thread_id)?;if !current.enabled||current.generation!=b.wire.generation||current.cwd!=b.wire.cwd{return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
  let pending:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM watch_replies WHERE thread_id=?1 AND (status IN ('SENDING','UNKNOWN') OR status='QUEUED' AND rowid<(SELECT rowid FROM watch_replies WHERE id=?2)))",params![b.wire.thread_id,b.wire.id],|r|r.get(0)).map_err(db_error)?;
  if pending{return Err("REPLY_PREVIOUS_PENDING_CHECK_FIRST".into())}
  let writer:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM provider_runs r JOIN endpoints e ON e.id=r.endpoint_id WHERE e.provider='CODEX' AND e.external_id=?1 AND r.status IN ('STARTING','RUNNING','UNKNOWN') AND NOT COALESCE(?2 AND r.status='RUNNING' AND r.external_run_id=?3,0)) OR EXISTS(SELECT 1 FROM handoffs h JOIN endpoints e ON e.id=h.destination_endpoint_id WHERE e.provider='CODEX' AND e.external_id=?1 AND h.status='SENDING')",params![b.wire.thread_id,mode=="STEER",expected],|r|r.get(0)).map_err(db_error)?;
  if writer{return Err("REPLY_OTHER_WRITER_PENDING".into())}
  for m in &b.members {
   let live=tx.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[&m.id],row).map_err(db_error)?;
   if live.status!="QUEUED"||live.mode!="QUEUE"||live.payload_hash!=m.payload_hash||live.thread_id!=b.wire.thread_id||live.generation!=b.wire.generation||live.cwd!=b.wire.cwd||live.text!=m.text||live.options!=m.options{return Err("REPLY_BATCH_CHANGED_REFRESH".into())}
   super::member_auto_continue::validate(&tx,&m.id)?;super::management_zones::validate_reply_route(&tx,&m.id)?;
   let action:Option<(String,String)>=tx.query_row("SELECT grant_id,status FROM assistant_actions WHERE id=?1",[&m.id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
   if let Some((gid,status))=action{let g=assistant::active(&tx,&gid)?;if g.scope!="INSTANCE"||!matches!(status.as_str(),"EXECUTING"|"APPLIED"){return Err("ASSISTANT_ACTION_NOT_AUTHORIZED_FOR_SEND".into())}}
  }
  let prior:Option<(String,String,i64)>=tx.query_row("SELECT status,wire_hash,attempts FROM codex_queue_batches WHERE id=?1",[&b.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(db_error)?;
  if let Some((status,hash,attempts))=prior{if status!="REJECTED_NOT_SENT"||hash!=b.wire_hash||attempts>=2{return Err("REPLY_BATCH_ALREADY_ATTEMPTED".into())}
   tx.execute("UPDATE codex_queue_batches SET status='SENDING',attempts=attempts+1,mode=?2,expected_turn_id=?3,wire_text=?4,updated_at=?5,error_code=NULL WHERE id=?1",params![b.id,mode,expected,b.wire.text,now()]).map_err(db_error)?;
  }else{
   tx.execute("INSERT INTO codex_queue_batches(id,head_reply_id,thread_id,generation,cwd,wire_text,wire_hash,options_json,mode,expected_turn_id,status,attempts,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,'SENDING',1,?11,?11)",params![b.id,b.wire.id,b.wire.thread_id,b.wire.generation,b.wire.cwd,b.wire.text,b.wire_hash,serde_json::to_string(&b.wire.options).map_err(|_|"REPLY_BATCH_OPTIONS_INVALID")?,mode,expected,now()]).map_err(db_error)?;
   for (i,m) in b.members.iter().enumerate(){tx.execute("INSERT INTO codex_queue_batch_items VALUES(?1,?2,?3,?4)",params![b.id,m.id,i as i64,m.payload_hash]).map_err(db_error)?;}
  }
  for m in &b.members{if tx.execute("UPDATE watch_replies SET status='SENDING',updated_at=?2,batch_id=?3,batch_head=(id=?4) WHERE id=?1 AND status='QUEUED'",params![m.id,now(),b.id,b.wire.id]).map_err(db_error)?!=1{return Err("REPLY_BATCH_CHANGED_REFRESH".into())}}
  tx.commit().map_err(db_error)
 })}
 pub fn finish_codex_queue_batch(&self,id:&str,status:&str,turn:Option<&str>,error:Option<&str>)->Result<(),String>{self.with_connection(|c|{
  if !matches!(status,"SENT"|"UNKNOWN"){return Err("REPLY_BATCH_STATUS_INVALID".into())}
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  if tx.execute("UPDATE codex_queue_batches SET status=?2,native_turn_id=?3,error_code=?4,wire_text='',updated_at=?5 WHERE id=?1 AND status='SENDING'",params![id,status,turn,error,now()]).map_err(db_error)?!=1{return Err("REPLY_BATCH_ALREADY_ATTEMPTED".into())}
  tx.execute("UPDATE watch_replies SET status=CASE WHEN removed_at IS NOT NULL AND ?2='UNKNOWN' THEN 'ACKNOWLEDGED' ELSE ?2 END,turn_id=?3,error_code=CASE WHEN removed_at IS NOT NULL AND ?2='UNKNOWN' THEN 'OWNER_DISCARDED_UNCONFIRMED_REPLY' ELSE ?4 END,text=CASE WHEN removed_at IS NULL THEN text ELSE '' END,options_json=CASE WHEN removed_at IS NULL THEN options_json ELSE '{}' END,updated_at=?5 WHERE id IN(SELECT reply_id FROM codex_queue_batch_items WHERE batch_id=?1) AND status='SENDING'",params![id,status,turn,error,now()]).map_err(db_error)?;
  tx.commit().map_err(db_error)
 })}
 /// Only the local adapter's exact structured no-write turn mismatch may release a claim.
 pub fn reject_codex_queue_batch_turn_changed(&self,id:&str)->Result<(),String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  if tx.execute("UPDATE codex_queue_batches SET status='REJECTED_NOT_SENT',wire_text='',error_code='REPLY_TURN_CHANGED_REFRESH_NOT_SENT',updated_at=?2 WHERE id=?1 AND status='SENDING'",params![id,now()]).map_err(db_error)?!=1{return Err("REPLY_BATCH_ALREADY_ATTEMPTED".into())}
  tx.execute("UPDATE watch_replies SET status='QUEUED',batch_id=NULL,batch_head=0,error_code='REPLY_TURN_CHANGED_REFRESH_NOT_SENT',updated_at=?2 WHERE id IN(SELECT reply_id FROM codex_queue_batch_items WHERE batch_id=?1) AND status='SENDING' AND removed_at IS NULL",params![id,now()]).map_err(db_error)?;
  tx.execute("UPDATE watch_replies SET status='CANCELLED',batch_id=NULL,batch_head=0,text='',options_json='{}',updated_at=?2 WHERE id IN(SELECT reply_id FROM codex_queue_batch_items WHERE batch_id=?1) AND status='SENDING' AND removed_at IS NOT NULL",params![id,now()]).map_err(db_error)?;
  tx.commit().map_err(db_error)
 })}
 pub fn defer_codex_queue_head(&self,id:&str,code:&str)->Result<(),String>{self.with_connection(|c|{let code:String=code.chars().take(256).collect();c.execute("UPDATE watch_replies SET error_code=?2,updated_at=?3 WHERE id=?1 AND status='QUEUED' AND error_code IS NOT ?2",params![id,code,now()]).map_err(db_error)?;Ok(())})}
 pub fn codex_queue_batch_for_reply(&self,id:&str)->Result<Option<Value>,String>{self.with_connection(|c|c.query_row("SELECT b.id,b.status,b.mode,b.native_turn_id,(SELECT count(*) FROM codex_queue_batch_items WHERE batch_id=b.id) FROM codex_queue_batches b JOIN codex_queue_batch_items i ON i.batch_id=b.id WHERE i.reply_id=?1 AND b.status IN('SENDING','UNKNOWN','SENT') ORDER BY b.created_at DESC LIMIT 1",[id],|r|Ok(json!({"batchId":r.get::<_,String>(0)?,"status":r.get::<_,String>(1)?,"mode":r.get::<_,String>(2)?,"turnId":r.get::<_,Option<String>>(3)?,"count":r.get::<_,i64>(4)?}))).optional().map_err(db_error))}
}

#[cfg(test)] mod tests {
 use super::*;
 fn setup()->(tempfile::TempDir,RouterStore,WatchReply){
  let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("router.db")).unwrap();let thread=Uuid::new_v4().to_string();let cwd=d.path().to_string_lossy().into_owned();
  s.enable_codex_watch(&thread,"fixture",&cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:Some("old".into()),item_id:None,text:String::new()}).unwrap();
  let r=WatchReply{id:Uuid::new_v4().to_string(),thread_id:thread,cwd,generation:1,source_sequence:None,expected_turn_id:Some("old".into()),mode:"QUEUE".into(),text:"first original".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};(d,s,r)
 }
 #[test] fn claims_all_and_settles_individual_receipts_without_changing_original_bytes(){
  let(_d,s,r)=setup();let a=s.prepare_watch_reply(&r).unwrap();let mut r2=r.clone();r2.id=Uuid::new_v4().to_string();r2.text="second original".into();let b=s.prepare_watch_reply(&r2).unwrap();
  let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();assert_eq!(batch.members.len(),2);assert!(batch.wire.text.find(&a.text)<batch.wire.text.find(&b.text));assert!(batch.wire.text.contains("UTC"));assert!(batch.wire.text.contains("本机所有者"));
  s.claim_codex_queue_batch(&batch,"QUEUE",None).unwrap();s.finish_codex_queue_batch(&batch.id,"SENT",Some("new"),None).unwrap();
  for old in [&a,&b]{let current=s.watch_reply(&old.id).unwrap().unwrap();assert_eq!(current.status,"SENT");assert_eq!(current.turn_id.as_deref(),Some("new"));assert_eq!(current.text,old.text);assert_eq!(current.payload_hash,old.payload_hash);}
  assert!(s.queued_watch_replies().unwrap().is_empty());assert!(s.claim_codex_queue_batch(&batch,"QUEUE",None).is_err());
 }
 #[test] fn a_restart_after_claim_makes_every_member_unknown_and_never_replays(){
  let(d,s,r)=setup();let a=s.prepare_watch_reply(&r).unwrap();let mut second=r.clone();second.id=Uuid::new_v4().to_string();s.prepare_watch_reply(&second).unwrap();let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();s.claim_codex_queue_batch(&batch,"STEER",Some("active")).unwrap();drop(s);
  let s=RouterStore::open_at(d.path().join("router.db")).unwrap();s.recover_watch_replies().unwrap();for m in batch.members{assert_eq!(s.watch_reply(&m.id).unwrap().unwrap().status,"UNKNOWN");assert!(s.codex_queue_batch_for_reply(&m.id).unwrap().is_some());}assert!(s.queued_watch_replies().unwrap().is_empty());
 }
 #[test] fn options_and_attachment_limits_preserve_contiguous_fifo_and_cancellation_is_atomic(){
  let(_d,s,r)=setup();let a=s.prepare_watch_reply(&r).unwrap();let mut second=r.clone();second.id=Uuid::new_v4().to_string();second.options=json!({"model":"explicit"});let b=s.prepare_watch_reply(&second).unwrap();let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();assert_eq!(batch.members.len(),1);
  s.cancel_watch_reply(&r.thread_id,&a.id).unwrap();assert!(s.claim_codex_queue_batch(&batch,"QUEUE",None).is_err());assert_eq!(s.watch_reply(&b.id).unwrap().unwrap().status,"QUEUED");
 }
 #[test] fn uncertain_goal_mutation_blocks_both_batch_and_legacy_claims(){
  let(_d,s,r)=setup();let gid=Uuid::new_v4().to_string();s.prepare_goal_control(&r.thread_id,&gid,&"a".repeat(64)).unwrap();s.claim_goal_control(&r.thread_id,&gid).unwrap();s.finish_goal_control(&r.thread_id,&gid,"UNKNOWN",None,None).unwrap();let a=s.prepare_watch_reply(&r).unwrap();let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();
  assert_eq!(s.claim_codex_queue_batch(&batch,"QUEUE",None).unwrap_err(),"GOAL_CONTROL_PENDING_OR_UNCERTAIN");assert_eq!(s.claim_watch_reply(&a.id).unwrap_err(),"GOAL_CONTROL_PENDING_OR_UNCERTAIN");assert_eq!(s.watch_reply(&a.id).unwrap().unwrap().status,"QUEUED");
 }
 #[test]fn patrol_metadata_is_never_batched_or_auto_steered(){
  let(_d,s,mut r)=setup();let a=s.prepare_watch_reply(&r).unwrap();r.id=Uuid::new_v4().to_string();s.production_monitor_record(&r.id,&json!({"kind":"CHAIN_FOCUS_PATROL","target":r.thread_id,"text":r.text})).unwrap();let p=s.prepare_watch_reply(&r).unwrap();let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();assert_eq!(batch.members.len(),1);s.claim_codex_queue_batch(&batch,"QUEUE",None).unwrap();s.finish_codex_queue_batch(&batch.id,"SENT",Some("new"),None).unwrap();assert!(s.plan_codex_queue_batch(&p.id).unwrap().is_none());
 }
 #[test] fn legacy_system_events_are_not_labelled_as_a_human_sender(){
  let(_d,s,mut r)=setup();s.production_monitor_record(&r.id,&json!({"target":r.thread_id,"text":r.text,"state":"CLAIMED_NO_REPLAY"})).unwrap();let a=s.prepare_watch_reply(&r).unwrap();r.id=Uuid::new_v4().to_string();s.prepare_watch_reply(&r).unwrap();let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();assert!(batch.wire.text.contains("Starling 系统提醒 PRODUCTION_MONITOR"));
 }
 #[test] fn typed_no_write_rejection_allows_one_same_identity_retry_only(){
  let(_d,s,r)=setup();let a=s.prepare_watch_reply(&r).unwrap();let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();
  s.claim_codex_queue_batch(&batch,"STEER",Some("a")).unwrap();s.reject_codex_queue_batch_turn_changed(&batch.id).unwrap();
  assert_eq!(s.watch_reply(&a.id).unwrap().unwrap().status,"QUEUED");s.claim_codex_queue_batch(&batch,"STEER",Some("b")).unwrap();s.reject_codex_queue_batch_turn_changed(&batch.id).unwrap();
  assert!(s.claim_codex_queue_batch(&batch,"STEER",Some("c")).is_err());assert!(s.plan_codex_queue_batch(&a.id).unwrap_err().contains("COOLDOWN"));
  let old=s.watch_reply(&a.id).unwrap().unwrap();assert_eq!(old.payload_hash,a.payload_hash);assert_eq!(old.text,a.text);
 }
 #[test] fn acknowledging_unknown_head_does_not_release_unknown_followers_or_another_writer(){
  let(_d,s,r)=setup();let a=s.prepare_watch_reply(&r).unwrap();let mut next=r.clone();next.id=Uuid::new_v4().to_string();let b=s.prepare_watch_reply(&next).unwrap();let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();
  s.claim_codex_queue_batch(&batch,"QUEUE",None).unwrap();s.finish_codex_queue_batch(&batch.id,"UNKNOWN",None,Some("ambiguous")).unwrap();
  s.acknowledge_watch_reply_unknown(&r.thread_id,&a.id,true).unwrap();assert_eq!(s.watch_reply(&b.id).unwrap().unwrap().status,"UNKNOWN");
  next.id=Uuid::new_v4().to_string();assert!(s.prepare_watch_reply(&next).is_err());
  // Insert a fixture queued successor to exercise the legacy claim and database fence.
  s.with_connection(|db|{db.execute("INSERT INTO watch_replies(id,thread_id,cwd,generation,mode,text,options_json,payload_hash,status,created_at,updated_at) VALUES(?1,?2,?3,1,'QUEUE','next','{}','hash','QUEUED',1,1)",params![next.id,next.thread_id,next.cwd]).map_err(db_error)?;Ok(())}).unwrap();let c=s.watch_reply(&next.id).unwrap().unwrap();assert!(s.claim_watch_reply(&c.id).is_err());assert!(s.queued_watch_replies().unwrap().is_empty());
  // Enforce the same physical writer rule even against a legacy direct SQL claim.
  assert!(s.with_connection(|db|db.execute("UPDATE watch_replies SET status='SENDING' WHERE id=?1",[&c.id]).map_err(db_error)).is_err());
 }
 #[test] fn attachment_cap_stops_at_the_first_incompatible_member(){
  let(_d,s,mut r)=setup();r.options=json!({"attachments":["a","b","c"]});let a=s.prepare_watch_reply(&r).unwrap();r.id=Uuid::new_v4().to_string();r.options=json!({"attachments":["c","d"]});s.prepare_watch_reply(&r).unwrap();r.id=Uuid::new_v4().to_string();r.options=json!({"attachments":["e"]});let third=s.prepare_watch_reply(&r).unwrap();
  let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();assert_eq!(batch.members.len(),2);assert_eq!(batch.wire.options["attachments"],json!(["a","b","c","d"]));s.claim_codex_queue_batch(&batch,"QUEUE",None).unwrap();s.finish_codex_queue_batch(&batch.id,"SENT",Some("new"),None).unwrap();assert_eq!(s.watch_reply(&third.id).unwrap().unwrap().status,"QUEUED");
 }
 #[test] fn revoked_second_member_blocks_the_entire_batch_before_claim(){
  let(_d,s,mut r)=setup();let a=s.prepare_watch_reply(&r).unwrap();r.id=Uuid::new_v4().to_string();let b=s.prepare_watch_reply(&r).unwrap();
  s.with_connection(|c|{c.execute("INSERT INTO assistant_grants(id,source_role,binding_revision,label,brief_json,created_at,expires_at,revoked_at,scope) VALUES('fixture','BOTH',0,'fixture','[]',1,9999999999999,2,'INSTANCE')",[]).map_err(db_error)?;c.execute("INSERT INTO assistant_actions(id,grant_id,request_id,payload_hash,operation,input_json,status,created_at,updated_at) VALUES(?1,'fixture','request','hash','SEND_CHAT','{}','APPLIED',1,1)",[&b.id]).map_err(db_error)?;Ok(())}).unwrap();
  let batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();assert!(s.claim_codex_queue_batch(&batch,"QUEUE",None).is_err());for id in [&a.id,&b.id]{assert_eq!(s.watch_reply(id).unwrap().unwrap().status,"QUEUED");}
 }
 #[test] fn changing_planned_wire_is_rejected_and_a_single_message_preserves_original_body(){
  let(_d,s,r)=setup();let a=s.prepare_watch_reply(&r).unwrap();let mut batch=s.plan_codex_queue_batch(&a.id).unwrap().unwrap();assert_eq!(batch.wire.text,a.text);batch.wire.text.push_str("tampered");assert!(s.claim_codex_queue_batch(&batch,"QUEUE",None).is_err());assert_eq!(s.watch_reply(&a.id).unwrap().unwrap().status,"QUEUED");
 }
 fn reminder(s:&RouterStore,r:&WatchReply,source:&str,kind:&str){
  s.production_monitor_record(&r.id,&json!({"id":r.id,"kind":kind,"target":r.thread_id,"text":r.text,"key":format!("chain-idle-claimable:{}:{source}:1:turn:item",Uuid::new_v4())})).unwrap();
 }
 #[test] fn only_trusted_same_source_unattempted_idle_reminders_are_coalesced(){
  let(_d,s,mut r)=setup();let source=Uuid::new_v4().to_string();reminder(&s,&r,&source,"CHAIN_IDLE_CLAIMABLE");let old=s.prepare_watch_reply(&r).unwrap();
  r.id=Uuid::new_v4().to_string();r.text="business with identical wording".into();let business=s.prepare_watch_reply(&r).unwrap();
  r.id=Uuid::new_v4().to_string();reminder(&s,&r,&Uuid::new_v4().to_string(),"CHAIN_IDLE_CLAIMABLE");let other=s.prepare_watch_reply(&r).unwrap();
  r.id=Uuid::new_v4().to_string();reminder(&s,&r,&source,"NODE_DUE");let node=s.prepare_watch_reply(&r).unwrap();
  r.id=Uuid::new_v4().to_string();r.text="newest idle metadata".into();reminder(&s,&r,&source,"CHAIN_IDLE_CLAIMABLE");let latest=s.prepare_watch_reply(&r).unwrap();
  assert_eq!(s.watch_reply(&old.id).unwrap().unwrap().error_code.as_deref(),Some("METADATA_SUPERSEDED_UNSENT"));for x in [&business,&other,&node,&latest]{assert_eq!(s.watch_reply(&x.id).unwrap().unwrap().status,"QUEUED");}
  // An attempted notice is never superseded by a new reminder.
  s.cancel_watch_reply(&r.thread_id,&business.id).unwrap();s.cancel_watch_reply(&r.thread_id,&other.id).unwrap();s.cancel_watch_reply(&r.thread_id,&node.id).unwrap();s.claim_watch_reply(&latest.id).unwrap();s.finish_watch_reply(&latest.id,"UNKNOWN",None,None).unwrap();
  r.id=Uuid::new_v4().to_string();reminder(&s,&r,&source,"CHAIN_IDLE_CLAIMABLE");assert!(s.prepare_watch_reply(&r).is_err());assert_eq!(s.watch_reply(&latest.id).unwrap().unwrap().status,"UNKNOWN");assert!(s.queued_watch_replies().unwrap().is_empty());
 }

}

/// Coalescing uses only a trusted fixed-format production event, never a guessed text prefix.
pub(super) fn prepare_metadata(c:&Connection,input:&WatchReply)->Result<Option<(String,String)>,String>{
 if input.mode!="QUEUE"||Uuid::parse_str(&input.thread_id).is_err(){return Ok(None)}
 fn key(c:&Connection,id:&str,thread:&str,text:&str)->Result<Option<(String,String)>,String>{
  let raw:Option<String>=c.query_row("SELECT json FROM production_monitor_events WHERE id=?1",[id],|r|r.get(0)).optional().map_err(db_error)?;
  let Some(raw)=raw else{return Ok(None)};let v:Value=serde_json::from_str(&raw).map_err(|_|"QUEUE_METADATA_INVALID")?;
  if v["kind"]!="CHAIN_IDLE_CLAIMABLE"||v["target"]!=thread||v["text"]!=text{return Ok(None)}
  let parts:Vec<_>=v["key"].as_str().unwrap_or("").split(':').collect();
  if parts.len()<6||parts[0]!="chain-idle-claimable"||Uuid::parse_str(parts[1]).is_err(){return Ok(None)}
  let source=if parts[2]=="antigravity"{parts.get(3).copied().unwrap_or("")}else{parts[2]};if Uuid::parse_str(source).is_err(){return Ok(None)}
  Ok(Some(("CHAIN_IDLE_CLAIMABLE".into(),format!("{}{}",if parts[2]=="antigravity"{"antigravity:"}else{""},source))))
 }
 let Some(newkey)=key(c,&input.id,&input.thread_id,&input.text)?else{return Ok(None)};
 let mut q=c.prepare("SELECT id,text FROM watch_replies WHERE thread_id=?1 AND generation=?2 AND mode='QUEUE' AND status='QUEUED' ORDER BY rowid LIMIT 32").map_err(db_error)?;
 let old=q.query_map(params![input.thread_id,input.generation],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
 for(id,text)in old{if key(c,&id,&input.thread_id,&text)?.as_ref()==Some(&newkey){c.execute("UPDATE watch_replies SET status='CANCELLED',error_code='METADATA_SUPERSEDED_UNSENT',updated_at=?2 WHERE id=?1 AND status='QUEUED'",params![id,now()]).map_err(db_error)?;}}
 Ok(Some(newkey))
}
