//! Owner-selected manager-to-manager metadata reporting. No business relay.
use super::*;
use codex_notices::Subscription;
use std::collections::HashSet;
use serde_json::json;
fn source_supported(row:&management_zones::Conversation)->bool{matches!(row.provider.as_str(),"CODEX"|"ANTIGRAVITY")&&row.watch_enabled}
pub(super) fn view(c:&Connection,zone:&str)->Result<Value,String>{
 let config=c.query_row("SELECT target_zone_id,mode FROM management_reporting WHERE zone_id=?1",[zone],|r|Ok((r.get::<_,Option<String>>(0)?,r.get::<_,String>(1)?))).optional().map_err(db_error)?;
 let (target,mode)=config.unwrap_or((None,"OFF".into()));
 let source:Option<String>=c.query_row("SELECT manager_id FROM management_zones WHERE id=?1",[zone],|r|r.get(0)).map_err(db_error)?;
 let receiver=target.as_deref().and_then(|id|c.query_row("SELECT manager_id FROM management_zones WHERE id=?1",[id],|r|r.get::<_,Option<String>>(0)).optional().ok().flatten().flatten());
 let valid=source.as_deref().and_then(|id|management_zones::conversation(c,id).ok()).is_some_and(|r|source_supported(&r))&&receiver.as_deref().and_then(|id|management_zones::conversation(c,id).ok()).is_some();
 Ok(json!({"mode":mode,"targetZoneId":target,"sourceId":source,"receiverId":receiver,"state":if mode=="OFF"{"OFF"}else if valid{"ON"}else{"PAUSED"}}))
}
pub(super) fn configure(c:&Connection,zone:&str,target:Option<&str>,mode:Option<&str>)->Result<(),String>{
 let mode=mode.filter(|m|matches!(*m,"OFF"|"IMPORTANT"|"ALL")).ok_or("MANAGEMENT_REPORT_INVALID")?;
 if mode!="OFF" {
  let target=target.filter(|t|*t!=zone).ok_or("MANAGEMENT_REPORT_INVALID")?;
  if !c.query_row("SELECT EXISTS(SELECT 1 FROM management_zones WHERE id=?1)",[target],|r|r.get::<_,bool>(0)).map_err(db_error)?{return Err("MANAGEMENT_REPORT_INVALID".into())}
  // Resolve registered native sources; a provider-looking prefix is not authority.
  let source:Option<String>=c.query_row("SELECT manager_id FROM management_zones WHERE id=?1",[zone],|r|r.get(0)).map_err(db_error)?;
  if !source.and_then(|s|management_zones::conversation(c,&s).ok()).is_some_and(|r|matches!(r.provider.as_str(),"CODEX"|"ANTIGRAVITY")){return Err("MANAGEMENT_REPORT_SOURCE_UNSUPPORTED".into())}
  let cycle:bool=c.query_row("WITH RECURSIVE path(id) AS (SELECT ?1 UNION SELECT r.target_zone_id FROM management_reporting r JOIN path p ON r.zone_id=p.id WHERE r.mode!='OFF') SELECT EXISTS(SELECT 1 FROM path WHERE id=?2)",params![target,zone],|r|r.get(0)).map_err(db_error)?;
  if cycle{return Err("MANAGEMENT_REPORT_CYCLE".into())}
 }
 c.execute("INSERT INTO management_reporting VALUES(?1,?2,?3) ON CONFLICT(zone_id) DO UPDATE SET target_zone_id=excluded.target_zone_id,mode=excluded.mode",params![zone,if mode=="OFF"{None}else{target},mode]).map_err(db_error)?;
 Ok(())
}
pub(super) fn validate(c:&Connection,s:&Subscription)->Result<Option<()>,String>{
 let route=c.query_row("SELECT source_zone_id,target_zone_id FROM management_report_routes WHERE subscription_id=?1",[&s.id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional().map_err(db_error)?;
 let Some((source,target))=route else{return Ok(None)};
 let current=route_shape(c,&source,&target)?;
 if s.status!="ACTIVE"||current.as_ref().is_none_or(|(id,_,_)|id!=&s.id){return Err("MANAGEMENT_ROUTE_CHANGED_REFRESH".into())}
 Ok(Some(()))
}
fn route_shape(c:&Connection,source:&str,target:&str)->Result<Option<(String,management_zones::Conversation,management_zones::Conversation)>,String>{
 let seat=c.query_row("SELECT a.manager_id,a.manager_epoch,b.manager_id,b.manager_epoch FROM management_reporting r JOIN management_zones a ON a.id=r.zone_id JOIN management_zones b ON b.id=r.target_zone_id WHERE r.zone_id=?1 AND r.target_zone_id=?2 AND r.mode!='OFF'",params![source,target],|r|Ok((r.get::<_,Option<String>>(0)?,r.get::<_,i64>(1)?,r.get::<_,Option<String>>(2)?,r.get::<_,i64>(3)?))).optional().map_err(db_error)?;
 let Some((Some(src),se,Some(dst),de))=seat else{return Ok(None)};
 let (Ok(a),Ok(b))=(management_zones::conversation(c,&src),management_zones::conversation(c,&dst))else{return Ok(None)};
 if !source_supported(&a){return Ok(None)}
 let mode:String=c.query_row("SELECT mode FROM management_reporting WHERE zone_id=?1",[source],|r|r.get(0)).map_err(db_error)?;
 let id=length_prefixed_hash(&[b"manager-report-v1",mode.as_bytes(),source.as_bytes(),target.as_bytes(),&se.to_be_bytes(),&de.to_be_bytes(),a.thread_id.as_bytes(),b.thread_id.as_bytes(),&a.generation.to_be_bytes(),a.cwd.as_bytes(),b.cwd.as_bytes()]);
 Ok(Some((id,a,b)))
}
pub(super) fn sync(c:&Connection)->Result<(),String>{
 let mut q=c.prepare("SELECT zone_id,target_zone_id FROM management_reporting WHERE mode!='OFF' AND target_zone_id IS NOT NULL").map_err(db_error)?;
 let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
 let mut active=HashSet::new();
 for(source,target)in rows {
  let Some((id,a,b))=route_shape(c,&source,&target)? else{continue};active.insert(id.clone());
  let sid=b.thread_id.strip_prefix("claude_code:").unwrap_or(&b.thread_id);
  c.execute("INSERT INTO claude_codex_subscriptions(id,receiver_sid,receiver_cwd,thread_id,generation,source_cwd,anchor_turn,mode,expires_at,created_at,management_zone_id,management_revision,receiver_provider) VALUES(?1,?2,?3,?4,?5,?6,'await-first-turn','TASK',253402300799000,?7,?8,0,?9) ON CONFLICT(id) DO UPDATE SET status='ACTIVE'",params![id,sid,b.cwd,a.thread_id,a.generation,a.cwd,now(),source,b.provider]).map_err(db_error)?;
  c.execute("INSERT OR IGNORE INTO management_report_routes VALUES(?1,?2,?3)",params![id,source,target]).map_err(db_error)?;
  let sub=c.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&id],codex_notices::subscription).map_err(db_error)?;
  let mut q=c.prepare("SELECT n.* FROM claude_codex_notices n JOIN management_report_routes r ON r.subscription_id=n.subscription_id JOIN claude_codex_subscriptions s ON s.id=r.subscription_id WHERE r.source_zone_id=?1 AND n.subscription_id!=?2 AND s.thread_id=?3 AND s.generation=?4 AND n.status='READY'").map_err(db_error)?;
  let waiting=q.query_map(params![source,id,a.thread_id,a.generation],codex_notices::notice).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  for n in waiting{c.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE id=?1 AND status='READY'",[&n.id]).map_err(db_error)?;codex_notices::enqueue(c,&sub,&n.turn_id,&n.kind,&n.source_state,n.request_id.as_deref(),n.created_at)?;}
  // Owner's explicit seat route replaces only an equivalent legacy receiver.
  c.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE status='READY' AND subscription_id IN(SELECT id FROM claude_codex_subscriptions WHERE management_zone_id IS NULL AND thread_id=?1 AND receiver_sid=?2 AND receiver_provider=?3)",params![a.thread_id,sid,b.provider]).map_err(db_error)?;
  c.execute("UPDATE claude_codex_subscriptions SET status='CANCELLED' WHERE management_zone_id IS NULL AND thread_id=?1 AND receiver_sid=?2 AND receiver_provider=?3 AND status='ACTIVE'",params![a.thread_id,sid,b.provider]).map_err(db_error)?;
 }
 let mut q=c.prepare("SELECT subscription_id FROM management_report_routes").map_err(db_error)?;
 let old=q.query_map([],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
 for id in old.into_iter().filter(|id|!active.contains(id)) {
  c.execute("UPDATE claude_codex_subscriptions SET status='CANCELLED' WHERE id=?1",[&id]).map_err(db_error)?;
  c.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE subscription_id=?1 AND status='READY'",[id]).map_err(db_error)?;
 }
 Ok(())
}
pub(super) fn member_final_important(text:&str)->bool {
 let first=text.lines().find(|v|!v.trim().is_empty()).unwrap_or("").trim();
 ["【交付】","【待审】","【卡住】","【阻塞】","【找总管理】","【停"].iter().any(|mark|first.starts_with(mark))
}
pub(super) fn member_allowed(c:&Connection,s:&Subscription,turn:&str,kind:&str,state:&str)->Result<bool,String>{
 if s.management_revision==Some(0){return Ok(true)}
 let mode:Option<String>=c.query_row("SELECT notification_mode FROM management_members WHERE thread_id=?1 AND zone_id=?2 AND generation=?3",params![s.binding.thread_id,s.management_zone_id,s.binding.generation],|r|r.get(0)).optional().map_err(db_error)?;
 if mode.as_deref()==Some("OFF"){return Ok(false)}
 if mode.as_deref()!=Some("IMPORTANT"){return Ok(true)}
 if kind!="TURN_RESULT"||matches!(state,"failed"|"interrupted"|"FAILED"|"INTERRUPTED"|"UNKNOWN"|"INCOMPLETE"|"ACTION_REQUIRED"){return Ok(true)}
 if let Some(id)=turn.strip_prefix("managed:acp-agent:"){
  let text:Option<String>=c.query_row("SELECT m.text FROM managed_public_messages m JOIN watch_replies r ON r.id=?2 AND r.thread_id=m.thread_id AND r.generation=?3 AND r.status='SENT' WHERE m.thread_id=?1 AND m.id='acp-agent:'||r.id AND m.role='assistant'",params![s.binding.thread_id,id,s.binding.generation],|r|r.get(0)).optional().map_err(db_error)?;
  return Ok(text.is_some_and(|v|member_final_important(&v)))
 }
 c.query_row("SELECT member_important FROM management_report_marks WHERE thread_id=?1 AND generation=?2 AND turn_id=?3",params![s.binding.thread_id,s.binding.generation,turn],|r|r.get(0)).optional().map_err(db_error).map(|v|v.unwrap_or(false))
}
pub(super) fn allowed(c:&Connection,s:&Subscription,turn:&str,kind:&str,state:&str,request:Option<&str>)->Result<bool,String>{
 if !member_allowed(c,s,turn,kind,state)?{return Ok(false)}
 let mode=c.query_row("SELECT p.mode FROM management_reporting p JOIN management_report_routes r ON r.source_zone_id=p.zone_id WHERE r.subscription_id=?1",[&s.id],|r|r.get::<_,String>(0)).optional().map_err(db_error)?;
 if mode.is_some() {
  let attempted:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_notices n JOIN claude_codex_subscriptions old ON old.id=n.subscription_id JOIN management_report_routes r ON r.subscription_id=old.id WHERE old.thread_id=?1 AND old.generation=?2 AND n.turn_id=?3 AND n.kind=?4 AND n.request_id IS ?5 AND n.status IN ('READY','UNKNOWN','DELIVERED','BACKLOG'))",params![s.binding.thread_id,s.binding.generation,turn,kind,request],|r|r.get(0)).map_err(db_error)?;
  if attempted{return Ok(false)}
 }
 if mode.as_deref()!=Some("IMPORTANT"){return Ok(mode.as_deref()!=Some("OFF"))}
 if kind!="TURN_RESULT"||matches!(state,"failed"|"interrupted"|"FAILED"|"INTERRUPTED"|"UNKNOWN"|"INCOMPLETE"){return Ok(true)}
 if s.binding.thread_id.starts_with("antigravity:"){
  // Read only this exact ACP prompt's public assistant result, never a snapshot
  // preview, thoughts, user instruction, or another turn's marked answer.
  let Some(id)=turn.strip_prefix("managed:acp-agent:")else{return Ok(false)};
  let text:Option<String>=c.query_row("SELECT m.text FROM managed_public_messages m JOIN watch_replies r ON r.thread_id=m.thread_id AND r.id=?2 AND r.generation=?3 AND r.status='SENT' WHERE m.thread_id=?1 AND m.id='acp-agent:'||r.id AND m.role='assistant'",params![s.binding.thread_id,id,s.binding.generation],|r|r.get(0)).optional().map_err(db_error)?;
  return Ok(text.is_some_and(|v|v.lines().next().unwrap_or("").trim().starts_with("【找总管理】")))
 }
 c.query_row("SELECT important FROM management_report_marks WHERE thread_id=?1 AND generation=?2 AND turn_id=?3",params![s.binding.thread_id,s.binding.generation,turn],|r|r.get(0)).optional().map_err(db_error).map(|v|v.unwrap_or(false))
}
impl RouterStore {
 pub fn report_needs_final_marker(&self,thread:&str,generation:i64,turn:&str)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT (EXISTS(SELECT 1 FROM management_report_routes r JOIN claude_codex_subscriptions s ON s.id=r.subscription_id JOIN management_reporting p ON p.zone_id=r.source_zone_id WHERE s.status='ACTIVE' AND s.thread_id=?1 AND s.generation=?2 AND p.mode='IMPORTANT') OR EXISTS(SELECT 1 FROM management_members m WHERE m.thread_id=?1 AND m.generation=?2 AND m.notification_mode='IMPORTANT')) AND NOT EXISTS(SELECT 1 FROM management_report_marks WHERE thread_id=?1 AND generation=?2 AND turn_id=?3)",params![thread,generation,turn],|r|r.get(0)).map_err(db_error))}
 pub fn record_report_final(&self,thread:&str,generation:i64,turn:&str,text:&str)->Result<(),String>{self.with_connection(|c|{
  let w=codex_watch::chat_context(c,thread)?;if !w.enabled||w.generation!=generation{return Err("MANAGEMENT_SOURCE_CHANGED_REFRESH".into())}
  let important=text.lines().next().unwrap_or("").trim().starts_with("【找总管理】");
  c.execute("INSERT OR IGNORE INTO management_report_marks(thread_id,generation,turn_id,important,member_important) VALUES(?1,?2,?3,?4,?5)",params![thread,generation,turn,important,member_final_important(text)]).map_err(db_error)?;Ok(())
 })}
}
