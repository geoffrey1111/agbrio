//! Owner opt-in provenance around the incumbent native action/receipt journals.
use super::*;
use serde_json::json;

pub const REVIEW_INSTRUCTION:&str="继续：增量已交 Root 异步核，按已批阶段往下做";
pub fn instruction(text:&str,review:bool)->Option<&'static str>{
 let line=text.lines().map(str::trim).find(|s|!s.is_empty())?;
 if delivered(text){Some(INSTRUCTION)}else if review&&line.starts_with("【待审】")&&!["【交付】","【卡住】","【阻塞】","【找总管理】","【停"].iter().any(|m|line.contains(m)){Some(REVIEW_INSTRUCTION)}else{None}
}
pub const INSTRUCTION:&str="继续：跑 chain.mjs next 领下一件（自动续，PM 稍后审）";
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Member {
 pub thread_id:String,pub zone_id:String,pub generation:i64,pub cwd:String,
 pub review:bool,pub instruction:String,pub provider:String,pub manager_epoch:i64,pub policy_epoch:i64,pub state:String,pub current_turn:Option<String>,pub probe:bool,
}
pub fn delivered(text:&str)->bool{text.lines().map(str::trim).find(|s|!s.is_empty()).is_some_and(|s|s.starts_with("【交付】")&&!["【待审】","【卡住】","【阻塞】","【找总管理】","【停"].iter().any(|m|s.contains(m)))}
fn identity(thread:&str,generation:i64,turn:&str)->String{
 let hash=Sha256::digest(format!("member-auto-continue-v1:{thread}:{generation}:{turn}"));
 let mut bytes=[0;16];bytes.copy_from_slice(&hash[..16]);bytes[6]=(bytes[6]&15)|64;bytes[8]=(bytes[8]&63)|128;Uuid::from_bytes(bytes).to_string()
}
fn native_admitted(c:&Connection,id:&str)->Result<bool,String>{
 c.query_row("SELECT EXISTS(SELECT 1 FROM watch_replies WHERE id=?1 AND status IN('SENDING','UNKNOWN','SENT','ACKNOWLEDGED')) OR EXISTS(SELECT 1 FROM pi_commands WHERE request_id=?1 AND status IN('SENDING','ACCEPTED','UNKNOWN','ACKNOWLEDGED'))",[id],|r|r.get(0)).map_err(db_error)
}
pub(super) fn known(c:&Connection,id:&str)->Result<bool,String>{c.query_row("SELECT EXISTS(SELECT 1 FROM management_auto_actions WHERE id=?1)",[id],|r|r.get(0)).map_err(db_error)}
pub(super) fn cancel_one(c:&Connection,id:&str,reason:&str)->Result<(),String>{
 if native_admitted(c,id)?{return Ok(())}
 c.execute("UPDATE management_auto_actions SET cancel_reason=COALESCE(cancel_reason,?2),sealed_at=?3 WHERE id=?1",params![id,reason,now()]).map_err(db_error)?;
 c.execute("UPDATE watch_replies SET status='CANCELLED',error_code=?2,updated_at=?3 WHERE id=?1 AND status='QUEUED' AND turn_id IS NULL",params![id,reason,now()]).map_err(db_error)?;
 c.execute("UPDATE pi_commands SET status='CANCELLED',error_code=?2,updated_at=?3 WHERE request_id=?1 AND status='READY'",params![id,reason,now()]).map_err(db_error)?;Ok(())
}
fn turn_key(c:&Connection,thread:&str,fallback:Option<&str>)->Option<String>{
 if let Some(sid)=thread.strip_prefix("pi:"){
  return c.query_row("SELECT json_extract(result_json,'$.nativeTerminalReceiptId') FROM pi_tasks WHERE native_session_id=?1",[sid],|r|r.get::<_,Option<String>>(0)).optional().ok().flatten().flatten().map(|item|item)
 }
 fallback.map(str::to_owned).or_else(||codex_watch::chat_context(c,thread).ok()?.snapshot.turn_id)
}
/// Any explicit incoming instruction wins; never infer sender identity from text.
pub(super) fn override_pending(c:&Connection,thread:&str,turn:Option<&str>,reason:&str)->Result<(),String>{
 let member:Option<(String,i64,i64,i64)>=c.query_row("SELECT m.zone_id,m.generation,m.auto_continue_epoch,z.manager_epoch,m.auto_continue_review FROM management_members m JOIN management_zones z ON z.id=m.zone_id WHERE m.thread_id=?1 AND m.auto_continue=1",[thread],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(db_error)?;
 let Some((zone,generation,epoch,manager_epoch))=member else{return Ok(())};
 let mut q=c.prepare("SELECT id FROM management_auto_actions WHERE thread_id=?1 AND sealed_at IS NULL").map_err(db_error)?;
 let ids=q.query_map([thread],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
 for id in ids{cancel_one(c,&id,reason)?;}
 // Remember the current round even if the observer has not staged its intent.
 if let Some(turn)=turn_key(c,thread,turn){
  let id=identity(thread,generation,&turn);
  c.execute("INSERT OR IGNORE INTO management_auto_actions(id,zone_id,thread_id,generation,cwd,turn_key,snapshot_turn,manager_epoch,policy_epoch,payload_hash,created_at,cancel_reason,sealed_at) VALUES(?1,?2,?3,?4,'',?5,?5,?6,?7,?8,?9,?10,?9)",params![id,zone,thread,generation,turn,manager_epoch,epoch,length_prefixed_hash(&[id.as_bytes(),INSTRUCTION.as_bytes()]),now(),reason]).map_err(db_error)?;
 }
 c.execute("UPDATE management_members SET auto_continue_epoch=auto_continue_epoch+1 WHERE thread_id=?1",[thread]).map_err(db_error)?;Ok(())
}
pub(super) fn before_reply(c:&Connection,input:&watch_reply::WatchReply)->Result<(),String>{
 if known(c,&input.id)?{
  validate(c,&input.id)?;
  let text:String=c.query_row("SELECT COALESCE(instruction,?2) FROM management_auto_actions WHERE id=?1",params![input.id,INSTRUCTION],|r|r.get(0)).map_err(db_error)?;
  if input.mode!="SEND"||input.text!=text||input.source_sequence.is_some(){return Err("AUTO_CONTINUE_INTENT_CHANGED".into())}
  if input.options.get("model").is_some_and(|v|!v.is_null())||input.options.get("effort").is_some_and(|v|!v.is_null())||input.options.get("attachments").and_then(Value::as_array).is_some_and(|v|!v.is_empty()){return Err("AUTO_CONTINUE_INTENT_CHANGED".into())}
 }else{
  let metadata=c.query_row("SELECT EXISTS(SELECT 1 FROM management_codex_attempts WHERE reply_id=?1)",[&input.id],|r|r.get::<_,bool>(0)).map_err(db_error)?;
  if !metadata{override_pending(c,&input.thread_id,input.expected_turn_id.as_deref(),"AUTO_CONTINUE_SUPERSEDED_BY_INPUT")?;}
 }Ok(())
}
pub(super) fn seal(c:&Connection,id:&str)->Result<(),String>{c.execute("UPDATE management_auto_actions SET sealed_at=COALESCE(sealed_at,?2) WHERE id=?1",params![id,now()]).map_err(db_error)?;Ok(())}
pub(super) fn validate(c:&Connection,id:&str)->Result<(),String>{
 let row:Option<(String,i64,String,String,String,i64,i64,Option<String>,Option<i64>)>=c.query_row("SELECT thread_id,generation,zone_id,cwd,turn_key,manager_epoch,policy_epoch,cancel_reason,attempted_at FROM management_auto_actions WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?,r.get(8)?))).optional().map_err(db_error)?;
 let Some((thread,generation,zone,cwd,turn,manager_epoch,epoch,cancel,attempt))=row else{return Ok(())};
 let valid:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM management_members m JOIN management_zones z ON z.id=m.zone_id WHERE m.thread_id=?1 AND m.generation=?2 AND m.zone_id=?3 AND m.auto_continue=1 AND m.auto_continue_epoch=?4 AND z.manager_epoch=?5 AND z.manager_id IS NOT NULL)",params![thread,generation,zone,epoch,manager_epoch],|r|r.get(0)).map_err(db_error)?;
 if cancel.is_some()||attempt.is_none()||!valid{return Err("AUTO_CONTINUE_CANCELLED_NOT_SENT".into())}
 let target=management_zones::conversation(c,&thread)?;
 if !target.watch_enabled||target.generation!=generation||target.cwd!=cwd{return Err("AUTO_CONTINUE_SOURCE_CHANGED".into())}
 if target.provider=="CLAUDE_CODE"&&target.state!="COMPLETE"{return Err("AUTO_CONTINUE_NATIVE_STATE_CHANGED".into())}
 if thread.starts_with("pi:")&&turn_key(c,&thread,None).as_deref()!=Some(turn.as_str()){return Err("AUTO_CONTINUE_SOURCE_CHANGED".into())}Ok(())
}
fn receipt(c:&Connection,id:&str,hash:Option<&str>)->Result<Option<Value>,String>{
 let row:Option<(String,String,String,String,i64,Option<i64>,Option<String>,Option<String>)>=c.query_row("SELECT payload_hash,thread_id,zone_id,turn_key,created_at,attempted_at,cancel_reason,call_error FROM management_auto_actions WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?))).optional().map_err(db_error)?;
 let Some((payload_hash,thread,zone,turn,created,attempt,cancel,error))=row else{return Ok(None)};
 if hash.is_some_and(|h|h!=payload_hash){return Err("ASSISTANT_ACTION_CHANGED".into())}
 let native:Option<(String,Option<String>,Option<String>)>=c.query_row("SELECT status,turn_id,error_code FROM watch_replies WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(db_error)?;
 let pi:Option<(String,Option<String>)>=if thread.starts_with("pi:"){c.query_row("SELECT status,error_code FROM pi_commands WHERE request_id=?1 ORDER BY created_at DESC LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?}else{None};
 let status=native.as_ref().map(|n|n.0.as_str()).or_else(||pi.as_ref().map(|p|match p.0.as_str(){"ACCEPTED"=>"SENT","READY"=>"QUEUED",s=>s})).unwrap_or(if cancel.is_some(){"CANCELLED"}else if error.is_some(){"FAILED"}else if attempt.is_some(){"UNKNOWN"}else{"READY"});
 let native_message:Option<String>=if thread.starts_with("claude_code:"){c.query_row("SELECT message_id FROM claude_manual_commands WHERE request_id=?1",[id],|r|r.get(0)).optional().map_err(db_error)?.flatten()}else{None};
 Ok(Some(json!({"id":id,"actionId":id,"payloadHash":payload_hash,"operation":"AUTO_CONTINUE","origin":"OWNER_MEMBER_POLICY","threadId":thread,"zoneId":zone,"sourceTurnId":turn,"createdAt":created,"status":status,"delivery":{"status":status,"turnId":native.as_ref().and_then(|n|n.1.as_ref()),"errorCode":native.as_ref().and_then(|n|n.2.as_ref()).or(cancel.as_ref()).or(error.as_ref())},"nativeMessageId":native_message,"automaticRetry":false})))
}
pub(super) fn notice_suffix(c:&Connection,thread:&str,generation:i64,turn:&str)->Result<&'static str,String>{
 let reason:Option<String>=c.query_row("SELECT COALESCE(cancel_reason,call_error) FROM management_auto_actions WHERE thread_id=?1 AND generation=?2 AND snapshot_turn=?3 AND instruction=?4 ORDER BY created_at DESC LIMIT 1",params![thread,generation,turn,INSTRUCTION],|r|r.get(0)).optional().map_err(db_error)?.flatten();
 Ok(match reason.as_deref(){Some("AUTO_CONTINUE_NO_CLAIMABLE")=>"本线没有可领的件，请审完派下一件",Some("AUTO_CONTINUE_CLAIMABLE_UNKNOWN")=>"本线可领件查询未确认，未自动续做，请经理核对清单",_=>""})
}
pub(super) fn notice_query_pending(c:&Connection,thread:&str,generation:i64,turn:&str)->Result<bool,String>{
 c.query_row("SELECT EXISTS(SELECT 1 FROM management_auto_actions WHERE thread_id=?1 AND generation=?2 AND snapshot_turn=?3 AND instruction=?4 AND call_error='AUTO_CONTINUE_CLAIMABLE_UNKNOWN' AND cancel_reason IS NULL AND attempted_at IS NULL AND created_at>?5)",params![thread,generation,turn,INSTRUCTION,now()-60_000],|r|r.get(0)).map_err(db_error)
}
impl RouterStore{
 pub fn auto_continue_members(&self)->Result<Vec<Member>,String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT m.thread_id,m.zone_id,m.generation,m.auto_continue_epoch,z.manager_epoch,m.auto_continue_review FROM management_members m JOIN management_zones z ON z.id=m.zone_id WHERE m.auto_continue=1 AND z.manager_id IS NOT NULL ORDER BY m.thread_id LIMIT 128").map_err(db_error)?;
  let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,i64>(3)?,r.get::<_,i64>(4)?,r.get::<_,bool>(5)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
  Ok(rows.into_iter().filter_map(|(thread_id,zone_id,generation,policy_epoch,manager_epoch,review)|{
   let target=management_zones::conversation(c,&thread_id).ok()?;if !target.watch_enabled||target.generation!=generation{return None}
   let cached=codex_watch::chat_context(c,&thread_id).ok()?;let mut current_turn=turn_key(c,&thread_id,cached.snapshot.turn_id.as_deref());let mut text=cached.snapshot.text;
   if let Some(sid)=thread_id.strip_prefix("claude_code:"){
    if let Ok((turn,reply))=c.query_row("SELECT turn_id,latest_reply FROM claude_sessions WHERE session_id=?1",[sid],|r|Ok((r.get::<_,Option<String>>(0)?,r.get::<_,Option<String>>(1)?))){current_turn=turn;let value=reply.and_then(|raw|serde_json::from_str::<Value>(&raw).ok());text=value.filter(|v|v["turnId"].as_str()==current_turn.as_deref()).and_then(|v|v["text"].as_str().map(str::to_owned)).unwrap_or_default();}
   }
   let sealed=current_turn.as_deref().is_some_and(|turn|c.query_row("SELECT EXISTS(SELECT 1 FROM management_auto_actions WHERE id=?1 AND sealed_at IS NOT NULL)",[identity(&thread_id,generation,turn)],|r|r.get::<_,bool>(0)).unwrap_or(true));
   let terminal=!crate::acp::is_provider(&target.provider)||current_turn.as_deref().is_some_and(|turn|c.query_row("SELECT normal FROM management_auto_terminals WHERE thread_id=?1 AND generation=?2 AND turn_key=?3",params![thread_id,generation,turn],|r|r.get::<_,bool>(0)).optional().ok().flatten().unwrap_or(false));
   let probe=matches!(target.state.as_str(),"RESULT_READY"|"COMPLETE")&&instruction(&text,review).is_some()&&!sealed&&terminal;
   Some(Member{review,instruction:instruction(&text,review).unwrap_or(INSTRUCTION).into(),thread_id,zone_id,generation,cwd:target.cwd,provider:target.provider,policy_epoch,manager_epoch,state:target.state,current_turn,probe})
  }).collect())
 })}
 pub fn is_member_auto_continue(&self,id:&str)->Result<bool,String>{self.with_connection(|c|known(c,id))}
 pub fn override_member_auto_continue(&self,thread:&str,turn:Option<&str>)->Result<(),String>{self.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;override_pending(&tx,thread,turn,"AUTO_CONTINUE_MANAGER_OVERRIDE")?;tx.commit().map_err(db_error)})}
 pub fn stage_member_auto_continue(&self,m:&Member,turn:&str,snapshot_turn:&str)->Result<String,String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM management_members m JOIN management_zones z ON z.id=m.zone_id WHERE m.thread_id=?1 AND m.generation=?2 AND m.zone_id=?3 AND m.auto_continue=1 AND m.auto_continue_epoch=?4 AND z.manager_epoch=?5)",params![m.thread_id,m.generation,m.zone_id,m.policy_epoch,m.manager_epoch],|r|r.get(0)).map_err(db_error)?;
  if !valid{return Err("AUTO_CONTINUE_POLICY_CHANGED".into())}
  if m.instruction==INSTRUCTION&&m.provider!="PI"&&!crate::acp::is_provider(&m.provider){tx.execute("INSERT INTO management_report_marks(thread_id,generation,turn_id,important,member_important) VALUES(?1,?2,?3,0,1) ON CONFLICT(thread_id,generation,turn_id) DO UPDATE SET member_important=1",params![m.thread_id,m.generation,snapshot_turn]).map_err(db_error)?;}
  let id=identity(&m.thread_id,m.generation,turn);let hash=length_prefixed_hash(&[id.as_bytes(),m.cwd.as_bytes(),snapshot_turn.as_bytes(),m.instruction.as_bytes()]);
  tx.execute("INSERT OR IGNORE INTO management_auto_actions(id,zone_id,thread_id,generation,cwd,turn_key,snapshot_turn,manager_epoch,policy_epoch,payload_hash,created_at,instruction) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",params![id,m.zone_id,m.thread_id,m.generation,m.cwd,turn,snapshot_turn,m.manager_epoch,m.policy_epoch,hash,now(),m.instruction]).map_err(db_error)?;tx.commit().map_err(db_error)?;Ok(id)
 })}
 /// Claim the read once before spawning. A crash/timeout stays sealed UNKNOWN;
 /// only a positive, completed query may reopen this exact never-attempted intent.
 pub fn begin_member_claimable_query(&self,id:&str)->Result<bool,String>{self.with_connection(|c|{
  c.execute("UPDATE management_auto_actions SET call_error='AUTO_CONTINUE_CLAIMABLE_UNKNOWN',sealed_at=?2 WHERE id=?1 AND attempted_at IS NULL AND cancel_reason IS NULL AND call_error IS NULL AND sealed_at IS NULL",params![id,now()]).map_err(db_error).map(|n|n==1)
 })}
 pub fn member_claimable_ready(&self,id:&str)->Result<bool,String>{self.with_connection(|c|{
  c.execute("UPDATE management_auto_actions SET call_error='AUTO_CONTINUE_CLAIMABLE_UNKNOWN',cancel_reason='AUTO_CONTINUE_CLAIMABLE_UNKNOWN',sealed_at=?2 WHERE id=?1 AND call_error='AUTO_CONTINUE_CLAIMABLE_READY' AND attempted_at IS NULL AND cancel_reason IS NULL AND created_at<=?2-60000",params![id,now()]).map_err(db_error)?;
  c.query_row("SELECT call_error='AUTO_CONTINUE_CLAIMABLE_READY' AND sealed_at IS NULL FROM management_auto_actions WHERE id=?1",[id],|r|r.get(0)).map_err(db_error)})}
 pub fn finish_member_claimable_query(&self,id:&str,result:Option<bool>)->Result<(),String>{self.with_connection(|c|{
  let reason=match result{Some(true)=>"AUTO_CONTINUE_CLAIMABLE_READY",Some(false)=>"AUTO_CONTINUE_NO_CLAIMABLE",None=>"AUTO_CONTINUE_CLAIMABLE_UNKNOWN"};
  c.execute("UPDATE management_auto_actions SET call_error=?2,cancel_reason=CASE WHEN ?2='AUTO_CONTINUE_CLAIMABLE_READY' THEN NULL ELSE ?2 END,sealed_at=CASE WHEN ?2='AUTO_CONTINUE_CLAIMABLE_READY' THEN NULL ELSE sealed_at END WHERE id=?1 AND attempted_at IS NULL AND cancel_reason IS NULL AND call_error='AUTO_CONTINUE_CLAIMABLE_UNKNOWN'",params![id,reason]).map_err(db_error)?;Ok(())
 })}
 pub fn claim_member_auto_continue(&self,id:&str)->Result<bool,String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  let changed=tx.execute("UPDATE management_auto_actions SET attempted_at=?2 WHERE id=?1 AND attempted_at IS NULL AND cancel_reason IS NULL",params![id,now()]).map_err(db_error)?;
  if changed==0{return Ok(false)}validate(&tx,id)?;
  let thread:String=tx.query_row("SELECT thread_id FROM management_auto_actions WHERE id=?1",[id],|r|r.get(0)).map_err(db_error)?;
  let pending:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM watch_replies WHERE thread_id=?1 AND status IN('QUEUED','SENDING','UNKNOWN')) OR EXISTS(SELECT 1 FROM pi_commands p JOIN pi_tasks t ON t.id=p.task_id WHERE 'pi:'||t.native_session_id=?1 AND (p.status IN('READY','SENDING','UNKNOWN') OR (p.status='ACCEPTED' AND json_extract(p.result_json,'$.terminalReceiptId') IS NULL)))",[thread],|r|r.get(0)).map_err(db_error)?;
  if pending{return Ok(false)}tx.commit().map_err(db_error)?;Ok(true)
 })}
 pub fn finish_member_auto_continue_call(&self,id:&str,error:Option<&str>)->Result<(),String>{self.with_connection(|c|{c.execute("UPDATE management_auto_actions SET call_error=?2,sealed_at=CASE WHEN ?2 IS NOT NULL THEN COALESCE(sealed_at,?3) ELSE sealed_at END WHERE id=?1",params![id,error,now()]).map_err(db_error)?;Ok(())})}
 pub fn member_auto_continue_receipt(&self,id:&str,hash:Option<&str>)->Result<Option<Value>,String>{self.with_connection(|c|receipt(c,id,hash))}
 pub fn member_auto_continue_history(&self,zone:&str)->Result<Vec<Value>,String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT id FROM management_auto_actions WHERE zone_id=?1 ORDER BY created_at DESC LIMIT 20").map_err(db_error)?;let ids=q.query_map([zone],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;ids.iter().map(|id|receipt(c,id,None).map(|v|v.unwrap_or(Value::Null))).collect()
 })}
 pub fn cancel_stale_member_auto_actions(&self,thread:&str,current:&str)->Result<(),String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT id FROM management_auto_actions WHERE thread_id=?1 AND turn_key!=?2 AND sealed_at IS NULL").map_err(db_error)?;
  let ids=q.query_map(params![thread,current],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  if ids.is_empty(){return Ok(())}
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  for id in ids{cancel_one(&tx,&id,"AUTO_CONTINUE_TURN_CHANGED")?;}tx.commit().map_err(db_error)
 })}
 pub fn cancel_member_auto_pending(&self,thread:&str,reason:&str)->Result<(),String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT id FROM management_auto_actions WHERE thread_id=?1 AND sealed_at IS NULL").map_err(db_error)?;
  let ids=q.query_map([thread],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  if ids.is_empty(){return Ok(())}
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  for id in ids{cancel_one(&tx,&id,reason)?;}tx.commit().map_err(db_error)
 })}
 pub fn cleanup_member_auto_actions(&self)->Result<(),String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT a.id FROM management_auto_actions a WHERE a.sealed_at IS NULL AND NOT EXISTS(SELECT 1 FROM management_members m JOIN management_zones z ON z.id=m.zone_id WHERE m.thread_id=a.thread_id AND m.generation=a.generation AND m.zone_id=a.zone_id AND m.auto_continue=1 AND m.auto_continue_epoch=a.policy_epoch AND z.manager_epoch=a.manager_epoch AND z.manager_id IS NOT NULL AND EXISTS(SELECT 1 FROM codex_watches w WHERE w.thread_id=a.thread_id AND w.generation=a.generation AND w.cwd=a.cwd AND w.enabled=1)) LIMIT 64").map_err(db_error)?;
  let ids=q.query_map([],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  if ids.is_empty(){return Ok(())}
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  for id in ids{cancel_one(&tx,&id,"AUTO_CONTINUE_POLICY_CHANGED")?;}tx.commit().map_err(db_error)
 })}
 pub fn record_member_auto_terminal(&self,thread:&str,generation:i64,turn:&str,normal:bool)->Result<(),String>{self.with_connection(|c|{c.execute("INSERT OR IGNORE INTO management_auto_terminals SELECT ?1,?2,?3,?4 WHERE EXISTS(SELECT 1 FROM management_members WHERE thread_id=?1 AND generation=?2 AND auto_continue=1)",params![thread,generation,turn,normal]).map_err(db_error)?;Ok(())})}
 pub fn member_auto_terminal_normal(&self,thread:&str,generation:i64,turn:&str)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT normal FROM management_auto_terminals WHERE thread_id=?1 AND generation=?2 AND turn_key=?3",params![thread,generation,turn],|r|r.get(0)).optional().map_err(db_error).map(|v|v.unwrap_or(false)))}
}
pub(super) fn history_at(c:&Connection,zone:&str)->Result<Vec<Value>,String>{
 let mut q=c.prepare("SELECT id FROM management_auto_actions WHERE zone_id=?1 ORDER BY created_at DESC LIMIT 20").map_err(db_error)?;
 let ids=q.query_map([zone],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
 ids.iter().map(|id|receipt(c,id,None).map(|v|v.unwrap_or(Value::Null))).collect()
}

#[cfg(test)]
#[path="member_auto_continue_tests.rs"]
mod tests;
