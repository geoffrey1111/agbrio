//! Exact per-offer proof for pre-admission rejections. UNKNOWN native calls are
//! never retried. Health and retention contain no business text.
use super::*;
use serde::Deserialize;
use serde_json::json;
#[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct CompactAck{pub request_id:String,pub text_sha256:String}
#[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Health{pub session_id:String,pub instance_id:String,pub cwd:String,pub manual_error:Option<String>,pub writer_busy:bool,#[serde(default)]pub compacted:Vec<CompactAck>}
pub(super) fn stamp(c:&Connection,request:&str)->Result<(String,Option<String>),String>{
 let old=c.query_row("SELECT offer_id,attempt,disposition FROM claude_manual_offer_heads WHERE request_id=?1",[request],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?))).optional().map_err(db_error)?;
 if old.as_ref().is_some_and(|r|r.2!="NOT_SENT"){return Err("CLAUDE_OFFER_ALREADY_ADMITTED".into())}
 let previous=old.as_ref().map(|r|r.0.clone());let attempt=old.map(|r|r.1+1).unwrap_or(1);let id=Uuid::new_v4().to_string();
 c.execute("INSERT INTO claude_manual_offer_heads(request_id,offer_id,previous_not_sent,attempt,disposition) VALUES(?1,?2,?3,?4,'OFFERED') ON CONFLICT(request_id) DO UPDATE SET offer_id=excluded.offer_id,previous_not_sent=excluded.previous_not_sent,attempt=excluded.attempt,disposition='OFFERED',retry_at=0",params![request,id,previous,attempt]).map_err(db_error)?;Ok((id,previous))
}
pub(super) fn pre_reason(reason:&str)->bool{matches!(reason,"AGBRIO_COMMAND_WRITER_BUSY"|"AGBRIO_COMMAND_NATIVE_DECISION_PENDING"|"AGBRIO_COMMAND_TARGET_INVALID"|"AGBRIO_COMMAND_STORAGE_WRITE_FAILED")}
pub(super) fn pre_rejection(c:&Connection,input:&claude_manual::ManualReceipt)->Result<bool,String>{
 if input.status!="NOT_SENT"||input.native_attempted!=Some(false){return Ok(false)}
 let reason=input.reason.as_deref().filter(|r|pre_reason(r)).ok_or("CLAUDE_RECEIPT_INVALID")?;let offer=input.offer_id.as_deref().ok_or("CLAUDE_RECEIPT_INVALID")?;
 let previous=c.query_row("SELECT request_id,reason FROM claude_manual_pre_rejections WHERE offer_id=?1",[offer],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional().map_err(db_error)?;
 if let Some((id,old))=previous{return if id==input.request_id&&old==reason{Ok(true)}else{Err("CLAUDE_RECEIPT_CONFLICT".into())}}
 let (current,attempt):(String,i64)=c.query_row("SELECT offer_id,attempt FROM claude_manual_offer_heads WHERE request_id=?1",[&input.request_id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?;
 if current!=offer||input.message_id.is_some(){return Err("CLAUDE_RECEIPT_TARGET_MISMATCH".into())}
 let status:String=c.query_row("SELECT status FROM watch_replies WHERE id=?1",[&input.request_id],|r|r.get(0)).map_err(db_error)?;
 if !matches!(status.as_str(),"SENDING"|"UNKNOWN"){return Err("CLAUDE_RECEIPT_CONFLICT".into())}
 c.execute("INSERT INTO claude_manual_pre_rejections VALUES(?1,?2,?3,?4)",params![offer,input.request_id,reason,now()]).map_err(db_error)?;
 c.execute("UPDATE claude_manual_offer_heads SET disposition='NOT_SENT',retry_at=?2 WHERE request_id=?1",params![input.request_id,now()+if attempt==1{5000}else{15000}]).map_err(db_error)?;
 c.execute("UPDATE watch_replies SET status=?2,error_code=?3,updated_at=?4 WHERE id=?1 AND status IN('SENDING','UNKNOWN')",params![input.request_id,if attempt<3{"QUEUED"}else{"FAILED"},reason,now()]).map_err(db_error)?;
 if attempt<3{c.execute("UPDATE claude_manual_commands SET offered_at=NULL WHERE request_id=?1",[&input.request_id]).map_err(db_error)?;}Ok(true)
}
pub(super) fn receipt_offer(c:&Connection,input:&claude_manual::ManualReceipt)->Result<(),String>{
 let row=c.query_row("SELECT offer_id,attempt FROM claude_manual_offer_heads WHERE request_id=?1",[&input.request_id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?))).optional().map_err(db_error)?;
 if let Some((id,attempt))=row{if input.offer_id.as_deref().is_some_and(|v|v!=id)||input.offer_id.is_none()&&attempt>1{return Err("CLAUDE_RECEIPT_TARGET_MISMATCH".into())}}Ok(())
}
impl RouterStore{
 pub fn claude_manager_queue_retained(&self,key:&str)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT EXISTS(SELECT 1 FROM management_zones WHERE manager_id=?1) OR EXISTS(SELECT 1 FROM claude_manager_queue_intents keep JOIN watch_replies r ON r.id=keep.request_id WHERE r.thread_id=?1 AND r.status='QUEUED')",[key],|r|r.get(0)).map_err(db_error))}
 pub fn accept_claude_manual_health(&self,token:&str,p:&Health)->Result<(),String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;claude_manual::verify_publisher(&tx,token,&p.session_id,&p.instance_id,&p.cwd)?;
  if p.manual_error.as_ref().is_some_and(|s|s.len()>96||!s.starts_with("AGBRIO_")||!s.bytes().all(|b|b.is_ascii_uppercase()||b.is_ascii_digit()||b==b'_'))||p.compacted.len()>16{return Err("CLAUDE_MANUAL_STATUS_INVALID".into())}
  tx.execute("INSERT INTO claude_manual_health VALUES(?1,?2,?3,?4,?5) ON CONFLICT(session_id) DO UPDATE SET instance_id=excluded.instance_id,error_code=excluded.error_code,writer_busy=excluded.writer_busy,checked_at=excluded.checked_at",params![p.session_id,p.instance_id,p.manual_error,p.writer_busy,now()]).map_err(db_error)?;
  for ack in &p.compacted{
   let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM claude_manual_commands m JOIN watch_replies r ON r.id=m.request_id JOIN claude_sessions original ON original.session_id=m.session_id JOIN claude_sessions current ON current.session_id=?2 AND current.connection_id=original.connection_id WHERE m.request_id=?1 AND r.status='SENT' AND m.message_id IS NOT NULL AND r.updated_at<?3)",params![ack.request_id,p.session_id,now()-7*86400000],|r|r.get(0)).map_err(db_error)?;
   let text:Option<String>=tx.query_row("SELECT text FROM watch_replies WHERE id=?1",[&ack.request_id],|r|r.get(0)).optional().map_err(db_error)?;
   if !valid||!text.is_some_and(|text|format!("{:x}",Sha256::digest(text.as_bytes()))==ack.text_sha256){return Err("CLAUDE_MANUAL_RETENTION_INVALID".into())}
   tx.execute("INSERT OR IGNORE INTO claude_manual_compacted VALUES(?1,?2)",params![ack.request_id,now()]).map_err(db_error)?;
  }tx.commit().map_err(db_error)
 })}
 pub fn claude_manual_health_view(&self,sid:Option<&str>)->Result<Value,String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT h.session_id,h.instance_id,h.error_code,h.writer_busy,h.checked_at FROM claude_manual_health h JOIN claude_sessions s ON s.session_id=h.session_id AND s.instance_id=h.instance_id WHERE (?1 IS NULL OR h.session_id=?1) ORDER BY h.checked_at DESC LIMIT 64").map_err(db_error)?;
  let rows=q.query_map([sid],|r|Ok(json!({"sessionId":r.get::<_,String>(0)?,"instanceId":r.get::<_,String>(1)?,"manualError":r.get::<_,Option<String>>(2)?,"writerBusy":r.get::<_,bool>(3)?,"checkedAt":r.get::<_,i64>(4)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(json!(rows))
 })}
 pub fn claude_manual_retention(&self,token:&str,event:&crate::claude_code::Event)->Result<Value,String>{self.with_connection(|c|{
  claude_manual::verify_publisher(c,token,&event.session_id,&event.instance_id,&event.cwd)?;
  let mut q=c.prepare("SELECT r.id,r.text,m.message_id,r.updated_at,m.session_id,m.cwd FROM claude_manual_commands m JOIN watch_replies r ON r.id=m.request_id JOIN claude_sessions original ON original.session_id=m.session_id JOIN claude_sessions current ON current.session_id=?1 AND current.connection_id=original.connection_id WHERE r.status='SENT' AND m.message_id IS NOT NULL AND r.updated_at<?2 AND NOT EXISTS(SELECT 1 FROM claude_manual_compacted done WHERE done.request_id=r.id) ORDER BY r.updated_at,r.id LIMIT 16").map_err(db_error)?;
  let rows=q.query_map(params![event.session_id,now()-7*86400000],|r|{let text:String=r.get(1)?;Ok(json!({"requestId":r.get::<_,String>(0)?,"textSha256":format!("{:x}",Sha256::digest(text.as_bytes())),"messageId":r.get::<_,String>(2)?,"confirmedAt":r.get::<_,i64>(3)?,"sessionId":r.get::<_,String>(4)?,"cwd":r.get::<_,String>(5)?}))}).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(json!(rows))
 })}
}
