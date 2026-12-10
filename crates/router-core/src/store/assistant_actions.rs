//! Durable instance-operation intent. Same-ID retries never repeat a mutation.
use super::*;
use super::assistant::{active,bounded};
use serde::Deserialize;
use serde_json::json;
pub(super) fn migrate(c:&mut Connection)->Result<(),String>{
 let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
 let done:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM router_feature_migrations WHERE key='assistant-action-failed-v1')",[],|r|r.get(0)).map_err(db_error)?;
 if !done {
  tx.execute_batch(include_str!("../../migrations/normal/025_assistant_action_failed.sql")).map_err(db_error)?;
  tx.execute("INSERT INTO router_feature_migrations(key,applied_at) VALUES('assistant-action-failed-v1',?1)",[now()]).map_err(db_error)?;
 }
 tx.commit().map_err(db_error)
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ActionInput{pub request_id:String,pub operation:String,pub input:Value}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ActionApproval{pub action_id:String,pub expected_hash:String,pub rule_id:Option<String>,pub use_owner_answer:bool,pub assessment:String}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct AssistantAction{
 pub id:String,pub grant_id:String,pub payload_hash:String,pub operation:String,pub input:Value,pub status:String,
 pub question:Option<String>,pub answer:Option<String>,pub answer_reference:Option<String>,pub basis:Option<String>,pub assessment:Option<String>,pub result:Option<Value>,pub error_code:Option<String>
}
fn action(c:&Connection,gid:&str,aid:&str,hash:Option<&str>)->Result<AssistantAction,String>{
 let g=active(c,gid)?;if g.scope!="INSTANCE"{return Err("ASSISTANT_INSTANCE_AUTHORITY_REQUIRED".into());}
 let a=c.query_row("SELECT id,grant_id,payload_hash,operation,input_json,status,question,answer,answer_reference,basis,assessment,result_json,error_code FROM assistant_actions WHERE id=?1 AND grant_id=?2",params![aid,gid],|r|{
  let input:String=r.get(4)?;let result:Option<String>=r.get(11)?;
  Ok(AssistantAction{id:r.get(0)?,grant_id:r.get(1)?,payload_hash:r.get(2)?,operation:r.get(3)?,input:serde_json::from_str(&input).map_err(|e|rusqlite::Error::FromSqlConversionFailure(4,rusqlite::types::Type::Text,Box::new(e)))?,status:r.get(5)?,question:r.get(6)?,answer:r.get(7)?,answer_reference:r.get(8)?,basis:r.get(9)?,assessment:r.get(10)?,result:result.map(|s|serde_json::from_str(&s)).transpose().map_err(|e|rusqlite::Error::FromSqlConversionFailure(11,rusqlite::types::Type::Text,Box::new(e)))?,error_code:r.get(12)?})
 }).map_err(|_|"ASSISTANT_ACTION_UNAVAILABLE".to_string())?;
 if hash.is_some_and(|h|h!=a.payload_hash){return Err("ASSISTANT_ACTION_CHANGED".into());}Ok(a)
}
impl RouterStore{
 /// Withdraw only an accepted, never-claimed QUEUE created by this grant.
 /// The same IMMEDIATE transaction serializes cancellation with native claims.
 pub fn withdraw_assistant_queued_chat(&self,gid:&str,aid:&str,hash:&str)->Result<Value,String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  let original=action(&tx,gid,aid,Some(hash))?;
  if original.operation!="SEND_CHAT"||original.status!="APPLIED"{return Err("REPLY_WITHDRAW_ACCEPTED_SEND_REQUIRED".into());}
  let (thread,mode,status,turn,code):(String,String,String,Option<String>,Option<String>)=tx.query_row("SELECT thread_id,mode,status,turn_id,error_code FROM watch_replies WHERE id=?1",[aid],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(db_error)?.ok_or("REPLY_WITHDRAW_QUEUE_UNAVAILABLE")?;
  if mode!="QUEUE"||original.input["threadId"].as_str()!=Some(thread.as_str()){return Err("REPLY_WITHDRAW_QUEUE_REQUIRED".into());}
  let already=status=="CANCELLED"&&code.as_deref()==Some("SENDER_WITHDREW_NOT_SENT");
  let withdrawn=if status=="QUEUED"{
   let changed=tx.execute("UPDATE watch_replies SET status='CANCELLED',error_code='SENDER_WITHDREW_NOT_SENT',updated_at=?2 WHERE id=?1 AND mode='QUEUE' AND status='QUEUED' AND turn_id IS NULL",params![aid,now()]).map_err(db_error)?==1;
   if changed{tx.execute("INSERT OR IGNORE INTO watch_reply_cancellations(id,thread_id,created_at) VALUES(?1,?2,?3)",params![aid,thread,now()]).map_err(db_error)?;}changed
  }else{already};
  let result=json!({"actionId":aid,"replyId":aid,"threadId":thread,"withdrawn":withdrawn,"status":if withdrawn{"CANCELLED"}else{status.as_str()},"delivery":if withdrawn||status=="CANCELLED"{"NOT_SENT"}else{status.as_str()},"reason":if withdrawn{"SENDER_WITHDREW_NOT_SENT"}else if status=="SENT"{"ALREADY_SENT"}else{"NOT_WITHDRAWN_RETAIN_ORIGINAL_RECEIPT"},"turnId":turn,"ownership":"ORIGINAL_ACTION_GRANT","nativeCallerAttested":false,"automaticReplay":false});
  tx.commit().map_err(db_error)?;Ok(result)
 })}
 pub fn assistant_action_has_owner_answer(&self,aid:&str)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT EXISTS(SELECT 1 FROM assistant_actions WHERE id=?1 AND status='EXECUTING' AND basis='ASSISTANT_ATTESTED_OWNER_ANSWER' AND question IS NOT NULL AND answer IS NOT NULL AND answer_reference IS NOT NULL)",[aid],|r|r.get(0)).map_err(db_error))}
 pub fn prepare_assistant_action(&self,gid:&str,input:ActionInput)->Result<AssistantAction,String>{
  bounded(&input.request_id,100)?;bounded(&input.operation,80)?;if !input.input.is_object(){return Err("ASSISTANT_ARGUMENTS_INVALID".into());}
  let raw=serde_json::to_string(&input.input).map_err(|_|"ASSISTANT_ARGUMENTS_INVALID")?;if raw.len()>150000{return Err("ASSISTANT_ACTION_TOO_LARGE".into());}
  let hash=length_prefixed_hash(&[input.operation.as_bytes(),raw.as_bytes()]);
  self.with_connection(|c|{
   let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
   let g=active(&tx,gid)?;if g.scope!="INSTANCE"{return Err("ASSISTANT_INSTANCE_AUTHORITY_REQUIRED".into());}
   let previous:Option<String>=tx.query_row("SELECT id FROM assistant_actions WHERE grant_id=?1 AND request_id=?2",params![gid,input.request_id],|r|r.get(0)).optional().map_err(db_error)?;
   if let Some(aid)=previous{return action(&tx,gid,&aid,Some(&hash));}
   let aid=id();tx.execute("INSERT INTO assistant_actions(id,grant_id,request_id,payload_hash,operation,input_json,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,'READY',?7,?7)",params![aid,gid,input.request_id,hash,input.operation,raw,now()]).map_err(db_error)?;
   let a=action(&tx,gid,&aid,None)?;tx.commit().map_err(db_error)?;Ok(a)
  })
 }
 pub fn assistant_action(&self,gid:&str,aid:&str,hash:Option<&str>)->Result<AssistantAction,String>{self.with_connection(|c|action(c,gid,aid,hash))}
 pub fn assistant_actions(&self,gid:&str)->Result<Vec<AssistantAction>,String>{self.with_connection(|c|{
  let g=active(c,gid)?;if g.scope!="INSTANCE"{return Err("ASSISTANT_INSTANCE_AUTHORITY_REQUIRED".into());}
  let ids=c.prepare("SELECT id FROM assistant_actions WHERE grant_id=?1 ORDER BY created_at DESC,rowid DESC LIMIT 50").map_err(db_error)?.query_map([gid],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
  ids.iter().map(|id|action(c,gid,id,None)).collect()
 })}
 pub fn ask_assistant_action(&self,gid:&str,aid:&str,hash:&str,question:&str)->Result<AssistantAction,String>{bounded(question,8000)?;self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let a=action(&tx,gid,aid,Some(hash))?;
  if a.status!="READY"||a.answer.is_some(){return Err("ASSISTANT_ACTION_ALREADY_ATTEMPTED_OR_ANSWERED".into());}
  if a.question.as_deref().is_some_and(|q|q!=question){return Err("ASSISTANT_ACTION_QUESTION_CHANGED".into());}
  tx.execute("UPDATE assistant_actions SET question=?2,updated_at=?3 WHERE id=?1",params![aid,question,now()]).map_err(db_error)?;let a=action(&tx,gid,aid,Some(hash))?;tx.commit().map_err(db_error)?;Ok(a)
 })}
 pub fn answer_assistant_action(&self,gid:&str,aid:&str,hash:&str,answer:&str,reference:&str)->Result<AssistantAction,String>{bounded(answer,16000)?;bounded(reference,1024)?;self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let a=action(&tx,gid,aid,Some(hash))?;
  if a.status!="READY"||a.question.is_none()||a.answer.is_some(){return Err("ASSISTANT_ACTION_NOT_WAITING_FOR_ANSWER".into());}
  tx.execute("UPDATE assistant_actions SET answer=?2,answer_reference=?3,updated_at=?4 WHERE id=?1",params![aid,answer,reference,now()]).map_err(db_error)?;let a=action(&tx,gid,aid,Some(hash))?;tx.commit().map_err(db_error)?;Ok(a)
 })}
 pub fn claim_assistant_action(&self,gid:&str,input:ActionApproval)->Result<AssistantAction,String>{bounded(&input.assessment,8000)?;self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let a=action(&tx,gid,&input.action_id,Some(&input.expected_hash))?;let g=active(&tx,gid)?;
  if a.status!="READY"{return Err("ASSISTANT_ACTION_ALREADY_ATTEMPTED".into());}
  if a.operation=="ACKNOWLEDGE_UNKNOWN_CHAT"&&(a.question.is_none()||a.answer.is_none()||!input.use_owner_answer||input.rule_id.is_some()){return Err("ASSISTANT_OWNER_ANSWER_REQUIRED".into());}
  let basis=if a.question.is_some(){if a.answer.is_none()||!input.use_owner_answer||input.rule_id.is_some(){return Err("ASSISTANT_OWNER_ANSWER_REQUIRED".into());}"ASSISTANT_ATTESTED_OWNER_ANSWER".to_string()}
   else if a.operation=="RECOVER_UNKNOWN_CHAT"&&!input.use_owner_answer&&input.rule_id.is_none(){"INSTANCE_RECOVERY_POLICY".to_string()}
   else if !input.use_owner_answer&&input.rule_id.as_ref().is_some_and(|id|g.rules.iter().any(|r|&r.id==id)){format!("BRIEF_RULE:{}",input.rule_id.unwrap())}
   else if !input.use_owner_answer&&input.rule_id.is_none()&&g.approval_mode=="CONVERSATION_REVIEW"{"ASSISTANT_REVIEW".to_string()}
   else{return Err("ASSISTANT_APPROVAL_BASIS_REQUIRED".into());};
  tx.execute("UPDATE assistant_actions SET status='EXECUTING',basis=?2,assessment=?3,updated_at=?4 WHERE id=?1 AND status='READY'",params![a.id,basis,input.assessment,now()]).map_err(db_error)?;
  let out=action(&tx,gid,&a.id,None)?;tx.commit().map_err(db_error)?;Ok(out)
 })}
 pub fn checkpoint_assistant_created_chat(&self,aid:&str,result:&Value)->Result<(),String>{self.with_connection(|c|{
  if c.execute("UPDATE assistant_actions SET result_json=?2,updated_at=?3 WHERE id=?1 AND status='EXECUTING' AND operation='CREATE_CHAT' AND result_json IS NULL",params![aid,result.to_string(),now()]).map_err(db_error)?!=1{return Err("ASSISTANT_CREATE_RECEIPT_UNAVAILABLE".into());}Ok(())
 })}
 pub fn finish_assistant_action(&self,aid:&str,result:Result<Value,String>)->Result<(),String>{self.with_connection(|c|{
  // Direct sends must persist a reply before claiming any native writer. Its
  // absence (or a proven pre-write failure) is NOT an ambiguous delivery.
  let operation:String=c.query_row("SELECT operation FROM assistant_actions WHERE id=?1",[aid],|r|r.get(0)).map_err(db_error)?;
  let reply:Option<String>=c.query_row("SELECT status FROM watch_replies WHERE id=?1",[aid],|r|r.get(0)).optional().map_err(db_error)?;
  let pi_target:bool=c.query_row("SELECT COALESCE(json_extract(input_json,'$.threadId') LIKE 'pi:%',0) FROM assistant_actions WHERE id=?1",[aid],|r|r.get(0)).map_err(db_error)?;
  let pi_reply:Option<String>=if pi_target{c.query_row("SELECT p.status FROM pi_commands p JOIN pi_tasks t ON t.id=p.task_id WHERE p.request_id=?1 AND t.native_session_id=substr((SELECT json_extract(input_json,'$.threadId') FROM assistant_actions WHERE id=?1),4)",[aid],|r|r.get(0)).optional().map_err(db_error)?}else{None};
  let pi_not_created:bool=c.query_row("SELECT operation='CREATE_CHAT' AND json_extract(input_json,'$.provider')='PI' AND result_json IS NULL AND NOT EXISTS(SELECT 1 FROM pi_tasks WHERE create_action_id=?1) FROM assistant_actions WHERE id=?1",[aid],|r|r.get::<_,Option<bool>>(0)).map_err(db_error)?.unwrap_or(false);
  let local_dismiss:bool=c.query_row("SELECT COALESCE(json_extract(input_json,'$.input.closeOptional')=1,0) FROM assistant_actions WHERE id=?1",[aid],|r|r.get(0)).map_err(db_error)?;
  let known_not_sent=operation=="DISMISS_CHAT_QUESTION"||(operation=="RESPOND_CHAT"&&local_dismiss)||matches!(operation.as_str(),"SEND_CHAT"|"RECOVER_UNKNOWN_CHAT") && if pi_target{pi_reply.as_deref().is_none_or(|s|matches!(s,"NOT_SENT"|"CANCELLED"))}else{reply.as_deref().is_none_or(|s|matches!(s,"FAILED"|"CANCELLED"))};
  let(status,value,error)=match result{Ok(v) if (operation=="RECOVER_UNKNOWN_CHAT"&&v["delivery"]=="UNCONFIRMED")||pi_reply.as_deref().is_some_and(|s|matches!(s,"SENDING"|"UNKNOWN"))=>("UNKNOWN",Some(v.to_string()),Some(if operation=="RECOVER_UNKNOWN_CHAT"{"REPLY_RECOVERY_ACK_UNOBSERVED".to_string()}else{"PI_OPERATION_RECEIPT_UNCONFIRMED".to_string()})),Ok(v)=>("APPLIED",Some(v.to_string()),None),Err(e) if operation=="ENABLE_WATCH"&&pi_target&&e=="PI_ADMIN_BACKEND_PREPARE_ON_DESKTOP"=>("FAILED",Some(json!({"restored":false,"nativeProcessStarted":false,"firstMessageSent":false,"delivery":"NOT_SENT","automaticRetry":false,"recovery":"PREPARE_ADMIN_BACKEND_THEN_NEW_REVIEWED_ACTION"}).to_string()),Some(e)),Err(e) if operation=="ENABLE_WATCH"&&e=="MANAGEMENT_SAME_GRANT_CREATION_REQUIRED"=>("FAILED",Some(json!({"membership":"NOT_CHANGED","automaticRetry":false}).to_string()),Some(e)),Err(e) if pi_not_created=>("FAILED",Some(json!({"creation":"NOT_CREATED","firstMessageSent":false,"automaticRetry":false}).to_string()),Some(e)),Err(e) if known_not_sent||(operation=="RESPOND_CHAT"&&(e.starts_with("REPLY_ASYNC_IDLE_USE_SEND_CHAT_NOT_SENT:")||e.starts_with("REPLY_ASYNC_TURN_CHANGED_NOT_SENT:")))=>("FAILED",Some(json!({"delivery":"NOT_SENT","automaticRetry":false}).to_string()),Some(e)),Err(e)=>("UNKNOWN",None,Some(e))};
  if c.execute("UPDATE assistant_actions SET status=?2,result_json=COALESCE(?3,result_json),error_code=?4,updated_at=?5 WHERE id=?1 AND status='EXECUTING'",params![aid,status,value,error,now()]).map_err(db_error)?!=1{return Err("ASSISTANT_ACTION_ALREADY_ATTEMPTED".into());}Ok(())
 })}
}
