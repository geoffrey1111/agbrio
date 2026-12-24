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
  let mut q=c.prepare("SELECT n.* FROM claude_codex_notices n JOIN management_report_routes r ON r.subscription_id=n.subscription_id JOIN claude_codex_subscriptions s ON s.id=r.subscription_id WHERE r.source_zone_id=?1 AND n.subscription_id!=?2 AND s.thread_id=?3 AND s.generation=?4 AND n.status='READY' AND NOT EXISTS(SELECT 1 FROM management_notice_batches b WHERE b.root_id=n.id)").map_err(db_error)?;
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
pub(crate) fn paragraph_starts(text:&str)->impl Iterator<Item=&str> {
 let mut in_paragraph=false;
 text.lines().filter_map(move |line|{
  let trimmed=line.trim();
  if trimmed.is_empty(){
   in_paragraph=false;
   None
  } else if !in_paragraph {
   in_paragraph=true;
   Some(trimmed)
  } else {
   None
  }
 })
}
pub fn escalation_final_important(text:&str)->bool {
 paragraph_starts(text).any(|p|p.starts_with("【找总管理】"))
}
pub fn member_final_important(text:&str)->bool {
 paragraph_starts(text).any(|p|["【交付】","【待审】","【卡住】","【阻塞】","【找总管理】","【停"].iter().any(|mark|p.starts_with(mark)))
}
pub(crate) fn stalled_trigger_final(text:&str)->bool {
 paragraph_starts(text).any(|p|p.starts_with("【交付】")||p.starts_with("【卡住】"))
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
  return Ok(text.is_some_and(|v|escalation_final_important(&v)))
 }
 c.query_row("SELECT important FROM management_report_marks WHERE thread_id=?1 AND generation=?2 AND turn_id=?3",params![s.binding.thread_id,s.binding.generation,turn],|r|r.get(0)).optional().map_err(db_error).map(|v|v.unwrap_or(false))
}
impl RouterStore {
 pub fn report_needs_final_marker(&self,thread:&str,generation:i64,turn:&str)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT (EXISTS(SELECT 1 FROM management_report_routes r JOIN claude_codex_subscriptions s ON s.id=r.subscription_id JOIN management_reporting p ON p.zone_id=r.source_zone_id WHERE s.status='ACTIVE' AND s.thread_id=?1 AND s.generation=?2 AND p.mode!='OFF') OR EXISTS(SELECT 1 FROM management_members m WHERE m.thread_id=?1 AND m.generation=?2 AND m.notification_mode!='OFF')) AND NOT EXISTS(SELECT 1 FROM management_notice_final_flags WHERE thread_id=?1 AND generation=?2 AND turn_id=?3)",params![thread,generation,turn],|r|r.get(0)).map_err(db_error))}
 pub fn record_report_final(&self,thread:&str,generation:i64,turn:&str,text:&str)->Result<(),String>{self.with_connection(|c|{
  let w=codex_watch::chat_context(c,thread)?;if !w.enabled||w.generation!=generation{return Err("MANAGEMENT_SOURCE_CHANGED_REFRESH".into())}
  super::notice_batches::record_final(c,thread,generation,turn,text)?;
  let important=escalation_final_important(text);
  c.execute("INSERT OR IGNORE INTO management_report_marks(thread_id,generation,turn_id,important,member_important) VALUES(?1,?2,?3,?4,?5)",params![thread,generation,turn,important,member_final_important(text)]).map_err(db_error)?;Ok(())
 })}
}

/// A terminal belongs to its original native turn, regardless of the current snapshot.
#[derive(Debug)]
pub struct CodexReportEvent {pub turn_id:String,pub state:String}
impl RouterStore {
 pub fn record_codex_report_terminal(&self,thread:&str,turn:&str,state:&str)->Result<(),String>{
  if uuid::Uuid::parse_str(thread).is_err()||turn.is_empty()||turn.len()>256||!matches!(state,"completed"|"failed"|"interrupted"){return Err("REPORT_EVENT_INVALID".into())}
  self.with_connection(|c|{
   let w=match codex_watch::chat_context(c,thread){Ok(w)=>w,Err(code) if code=="WATCH_NOT_FOUND"=>return Ok(()),Err(code)=>return Err(code)};if !w.enabled{return Ok(())}
   let active:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_subscriptions WHERE thread_id=?1 AND generation=?2 AND source_cwd=?3 AND management_zone_id IS NOT NULL AND status='ACTIVE' AND expires_at>?4)",params![thread,w.generation,w.cwd,now()],|r|r.get(0)).map_err(db_error)?;
   if active{c.execute("INSERT OR IGNORE INTO codex_report_events(thread_id,generation,turn_id,cwd,state,observed_at) VALUES(?1,?2,?3,?4,?5,?6)",params![thread,w.generation,turn,w.cwd,state,now()]).map_err(db_error)?;}Ok(())
  })
 }
 /// The compatibility snapshot path must not bypass a journalled turn's retry budget.
 pub fn codex_report_event_recorded(&self,thread:&str,generation:i64,turn:&str)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT EXISTS(SELECT 1 FROM codex_report_events WHERE thread_id=?1 AND generation=?2 AND turn_id=?3)",params![thread,generation,turn],|r|r.get(0)).map_err(db_error))}
 pub fn pending_codex_report_events(&self,thread:&str,generation:i64)->Result<Vec<CodexReportEvent>,String>{self.with_connection(|c|{
  c.execute("UPDATE codex_report_events SET status='OBSOLETE',error_code='REPORT_SOURCE_CHANGED' WHERE thread_id=?1 AND generation!=?2 AND status='PENDING'",params![thread,generation]).map_err(db_error)?;
  let mut q=c.prepare("SELECT turn_id,state FROM codex_report_events WHERE thread_id=?1 AND generation=?2 AND status='PENDING' AND retry_at<=?3 ORDER BY observed_at,turn_id LIMIT 4").map_err(db_error)?;
  let rows=q.query_map(params![thread,generation,now()],|r|Ok(CodexReportEvent{turn_id:r.get(0)?,state:r.get(1)?})).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)
 })}
 /// Settle classification, metadata notice and consumption atomically; never offer/retry a send here.
 pub fn settle_codex_report_event(&self,thread:&str,generation:i64,turn:&str,final_text:Option<&str>)->Result<(),String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  let event:Option<(String,String,i64)>=tx.query_row("SELECT cwd,state,observed_at FROM codex_report_events WHERE thread_id=?1 AND generation=?2 AND turn_id=?3 AND status='PENDING'",params![thread,generation,turn],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(db_error)?;
  let Some((cwd,state,at))=event else{return Ok(())};let w=codex_watch::chat_context(&tx,thread)?;
  if !w.enabled||w.generation!=generation||w.cwd!=cwd{
   tx.execute("UPDATE codex_report_events SET status='OBSOLETE',error_code='REPORT_SOURCE_CHANGED' WHERE thread_id=?1 AND generation=?2 AND turn_id=?3",params![thread,generation,turn]).map_err(db_error)?;return tx.commit().map_err(db_error)
  }
  if state=="completed"{
   let text=final_text.ok_or("REPORT_FINAL_UNOBSERVED")?;
   super::notice_batches::record_final(&tx,thread,generation,turn,text)?;
   let important=escalation_final_important(text);
   tx.execute("INSERT OR IGNORE INTO management_report_marks(thread_id,generation,turn_id,important,member_important) VALUES(?1,?2,?3,?4,?5)",params![thread,generation,turn,important,member_final_important(text)]).map_err(db_error)?;
  }
  let mut q=tx.prepare("SELECT * FROM claude_codex_subscriptions WHERE thread_id=?1 AND generation=?2 AND source_cwd=?3 AND management_zone_id IS NOT NULL AND status='ACTIVE' AND created_at<=?4 AND expires_at>?5").map_err(db_error)?;
  let rows=q.query_map(params![thread,generation,cwd,at,now()],codex_notices::subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  for sub in rows{if sub.binding.mode=="TASK"||sub.binding.mode=="TURN"&&sub.binding.anchor_turn==turn{
   codex_notices::enqueue(&tx,&sub,turn,"TURN_RESULT",&state,None,at)?;
  }}
  tx.execute("UPDATE codex_report_events SET status='CONSUMED',error_code=NULL WHERE thread_id=?1 AND generation=?2 AND turn_id=?3",params![thread,generation,turn]).map_err(db_error)?;
  tx.commit().map_err(db_error)
 })}
 pub fn fail_codex_report_event(&self,thread:&str,generation:i64,turn:&str,code:&str)->Result<(),String>{self.with_connection(|c|{
  // Read failures retry three times on the existing observer, then remain visible. No send retry.
  let code=if code=="REPORT_FINAL_UNOBSERVED"{code}else{"REPORT_EVENT_READ_FAILED"};
  c.execute("UPDATE codex_report_events SET attempts=attempts+1,status=CASE WHEN attempts>=2 THEN 'FAILED' ELSE 'PENDING' END,retry_at=?4+5000,error_code=?5 WHERE thread_id=?1 AND generation=?2 AND turn_id=?3 AND status='PENDING'",params![thread,generation,turn,now(),code]).map_err(db_error)?;Ok(())
 })}
 pub fn codex_report_event_diagnostics(&self)->Result<Value,String>{self.with_connection(|c|{
  let pending:i64=c.query_row("SELECT count(*) FROM codex_report_events WHERE status='PENDING'",[],|r|r.get(0)).map_err(db_error)?;
  let failed:i64=c.query_row("SELECT count(*) FROM codex_report_events WHERE status='FAILED'",[],|r|r.get(0)).map_err(db_error)?;
  Ok(json!({"pending":pending,"failed":failed,"automaticHistoricalReplay":false}))
 })}
 /// Exact identities are reserved for the current-user local CLI, not shared diagnostics.
 pub fn codex_report_event_failures(&self)->Result<Vec<Value>,String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT thread_id,generation,turn_id,state,attempts,error_code FROM codex_report_events WHERE status='FAILED' ORDER BY observed_at DESC LIMIT 16").map_err(db_error)?;
  let errors=q.query_map([],|r|Ok(json!({"threadId":r.get::<_,String>(0)?,"generation":r.get::<_,i64>(1)?,"turnId":r.get::<_,String>(2)?,"state":r.get::<_,String>(3)?,"attempts":r.get::<_,i64>(4)?,"errorCode":r.get::<_,String>(5)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
  Ok(errors)
 })}
}

#[cfg(test)] mod event_tests {
 use super::*;
 fn fixture()->(tempfile::TempDir,RouterStore,String){
  let d=tempfile::tempdir().unwrap();let store=RouterStore::open_at(d.path().join("router.db")).unwrap();
  let source=uuid::Uuid::new_v4().to_string();let manager=uuid::Uuid::new_v4().to_string();let cwd=d.path().to_string_lossy();
  for id in [&source,&manager]{store.enable_codex_watch(id,"fixture",&cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();}
  let change=|v|store.change_management_zone(&serde_json::from_value(v).unwrap()).unwrap();
  let parent=change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Parent","managerId":manager}))["zoneId"].as_str().unwrap().to_owned();
  let child=change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Child","managerId":source}))["zoneId"].as_str().unwrap().to_owned();
  change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":parent}));
  (d,store,source)
 }
 #[test] fn completed_round_survives_next_running_round_restart_and_duplicate_event(){
  let(d,store,thread)=fixture();
  store.record_codex_report_terminal(&thread,"old","completed").unwrap();
  // Already observing the next round must not replace the old event.
  store.observe_codex_notices(&thread,1,&d.path().to_string_lossy(),"new","inProgress",None,None,&[]).unwrap();
  store.record_codex_report_terminal(&thread,"old","completed").unwrap();drop(store);
  let store=RouterStore::open_at(d.path().join("router.db")).unwrap();
  let events=store.pending_codex_report_events(&thread,1).unwrap();assert_eq!(events.len(),1);assert_eq!(events[0].turn_id,"old");
  store.settle_codex_report_event(&thread,1,"old",Some("【找总管理】 PRIVATE_BODY")).unwrap();
  store.settle_codex_report_event(&thread,1,"old",Some("【找总管理】 PRIVATE_BODY")).unwrap();
  let notices=store.management_codex_deliveries().unwrap();assert_eq!(notices.len(),1);assert_eq!(notices[0].0.turn_id,"old");assert!(!notices[0].0.text.contains("PRIVATE_BODY"));
  assert!(store.pending_codex_report_events(&thread,1).unwrap().is_empty());
 }
 #[test] fn event_final_read_failure_is_visible_bounded_and_duplicate_does_not_reset_it(){
  let(_d,store,thread)=fixture();store.record_codex_report_terminal(&thread,"failed-read","completed").unwrap();
  for _ in 0..3{store.fail_codex_report_event(&thread,1,"failed-read","REPORT_FINAL_UNOBSERVED").unwrap();}
  store.record_codex_report_terminal(&thread,"failed-read","completed").unwrap();
  assert!(store.pending_codex_report_events(&thread,1).unwrap().is_empty());
  assert!(store.codex_report_event_recorded(&thread,1,"failed-read").unwrap());
  let diagnostics=store.codex_report_event_diagnostics().unwrap();assert_eq!(diagnostics["failed"],1);
  assert!(!diagnostics.to_string().contains(&thread));assert!(!diagnostics.to_string().contains("failed-read"));
  assert_eq!(store.codex_report_event_failures().unwrap()[0]["turnId"],"failed-read");
  assert!(store.management_codex_deliveries().unwrap().is_empty());
 }
 #[test] fn revoked_source_never_emits_old_event_and_failure_needs_no_final(){
  let(_d,store,thread)=fixture();store.record_codex_report_terminal(&thread,"native-failure","failed").unwrap();
  store.settle_codex_report_event(&thread,1,"native-failure",None).unwrap();assert_eq!(store.management_codex_deliveries().unwrap().len(),1);
  store.record_codex_report_terminal(&thread,"before-pause","completed").unwrap();store.pause_codex_watch(&thread).unwrap();
  store.settle_codex_report_event(&thread,1,"before-pause",Some("【找总管理】 private")).unwrap();
  assert!(store.pending_codex_report_events(&thread,1).unwrap().is_empty());
  assert!(store.settle_codex_report_event(&thread,1,"unrecorded-history",Some("【找总管理】 private")).is_ok());
  store.with_connection(|c|{assert_eq!(c.query_row("SELECT count(*) FROM management_report_marks WHERE turn_id IN ('before-pause','unrecorded-history')",[],|r|r.get::<_,i64>(0)).unwrap(),0);Ok(())}).unwrap();
 }
 #[test] fn unmarked_final_stays_quiet_and_unknown_delivery_is_never_rearmed(){
  let(_d,store,thread)=fixture();store.record_codex_report_terminal(&thread,"routine","completed").unwrap();
  store.settle_codex_report_event(&thread,1,"routine",Some("ordinary final")).unwrap();assert!(store.management_codex_deliveries().unwrap().is_empty());
  store.record_codex_report_terminal(&thread,"marked","completed").unwrap();store.settle_codex_report_event(&thread,1,"marked",Some("【找总管理】 PRIVATE_BODY")).unwrap();
  store.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE turn_id='marked'",[]).map_err(db_error)?;Ok(())}).unwrap();
  store.record_codex_report_terminal(&thread,"marked","completed").unwrap();store.settle_codex_report_event(&thread,1,"marked",Some("【找总管理】 PRIVATE_BODY")).unwrap();
  store.with_connection(|c|{assert_eq!(c.query_row("SELECT count(*) FROM claude_codex_notices WHERE turn_id='marked' AND status='UNKNOWN'",[],|r|r.get::<_,i64>(0)).unwrap(),1);Ok(())}).unwrap();
 }
 #[test] fn paragraph_markers_match_later_paragraph_start_and_ignore_mid_paragraph_quotes(){
  let third_para_escalation="已鲜核资源，正在构建，等待完成通知。\n\n已完成构建，完成后会以 `【找总管理】` 顶格回报。\n\n【找总管理】[t-item] 出包完成。";
  assert!(escalation_final_important(third_para_escalation));
  assert!(member_final_important(third_para_escalation));

  for mark in ["【交付】","【待审】","【卡住】","【阻塞】","【停：等用户】"]{
   let msg=format!("已读规范。\n\n正在执行中。\n\n{mark} 本轮处理结果。");
   assert!(member_final_important(&msg),"paragraph start {mark} should notify");
   assert!(!escalation_final_important(&msg),"{mark} must not trigger upward escalation");
  }

  // Mid-paragraph quotes or non-first line inside the same paragraph must NOT trigger.
  let mid_quotes="已读规范。\n\n收到，已记牢规则（交件写【交付】/【待审】置顶，遇阻写【卡住】置顶，急事写【找总管理】），继续待命。";
  assert!(!member_final_important(mid_quotes));
  assert!(!escalation_final_important(mid_quotes));

  let same_paragraph_second_line="正在推进中\n【找总管理】同一段第二行没有空行分隔不应触发";
  assert!(!member_final_important(same_paragraph_second_line));
  assert!(!escalation_final_important(same_paragraph_second_line));

  // CRLF blank lines also split paragraphs cleanly.
  let crlf="进度1\r\n\r\n【交付】已完成";
  assert!(member_final_important(crlf));
  assert!(!escalation_final_important(crlf));
 }
 #[test] fn agy_third_paragraph_escalation_and_member_notice_trigger_once_and_mid_quote_stays_quiet(){
  let d=tempfile::tempdir().unwrap();let store=RouterStore::open_at(d.path().join("router.db")).unwrap();
  let cwd=d.path().to_string_lossy().to_string();
  let root_mgr=uuid::Uuid::new_v4().to_string();
  let zone_mgr_raw=uuid::Uuid::new_v4().to_string();
  let zone_mgr=format!("antigravity:{zone_mgr_raw}");
  let exec_raw=uuid::Uuid::new_v4().to_string();
  let exec=format!("antigravity:{exec_raw}");
  let snap=codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
  for id in [&root_mgr,&zone_mgr,&exec]{store.enable_codex_watch(id,"fixture",&cwd,&snap).unwrap();}
  for (key,native) in [(&zone_mgr,&zone_mgr_raw),(&exec,&exec_raw)]{
   store.register_managed_conversation(&managed_conversations::ManagedConversation{thread_id:key.clone(),provider:"ANTIGRAVITY".into(),native_id:native.clone(),cwd:cwd.clone(),epoch:"ep1".into(),configuration:json!({})}).unwrap();
  }
  let change=|v|store.change_management_zone(&serde_json::from_value(v).unwrap()).unwrap();
  let root_zone=change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"Root","managerId":root_mgr}))["zoneId"].as_str().unwrap().to_owned();
  let sub_zone=change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"CREATE","name":"AGY Zone","managerId":zone_mgr}))["zoneId"].as_str().unwrap().to_owned();
  change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"ADD","zoneId":sub_zone,"revision":1,"threadId":exec,"generation":1}));
  change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":sub_zone,"revision":2,"threadId":exec,"generation":1,"reportMode":"IMPORTANT"}));
  change(json!({"requestId":uuid::Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":sub_zone,"revision":3,"reportMode":"IMPORTANT","reportTargetZoneId":root_zone}));

  let append_and_publish=|thread:&str,text:&str|->String{
   let rid=uuid::Uuid::new_v4().to_string();
   let r=watch_reply::WatchReply{id:rid.clone(),thread_id:thread.into(),cwd:cwd.clone(),generation:1,source_sequence:None,expected_turn_id:None,mode:"SEND".into(),text:"go".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
   store.prepare_watch_reply(&r).unwrap();store.claim_watch_reply(&rid).unwrap();store.finish_watch_reply(&rid,"SENT",Some(&rid),None).unwrap();
   store.managed_append_text(thread,"ep1",&format!("acp-agent:{rid}"),"assistant",text).unwrap();
   let turn=format!("managed:acp-agent:{rid}");
   store.notify_antigravity_event(thread,1,&turn,"TURN_RESULT","RESULT_READY",None,now()).unwrap();
   // Duplicate publish for the same round must notify at most once.
   store.notify_antigravity_event(thread,1,&turn,"TURN_RESULT","RESULT_READY",None,now()).unwrap();
   turn
  };

  // 1) Mid-paragraph quote on both executor and manager stays quiet.
  append_and_publish(&exec,"已读规范。\n\n收到，记住【交付】【待审】【卡住】【找总管理】规则，继续待命。");
  append_and_publish(&zone_mgr,"正在巡检。\n\n说明一下：正常情况不要写【找总管理】在正文中间。");
  assert!(store.management_codex_deliveries().unwrap().is_empty());

  // 2) Executor: progress line first, 【卡住】 in 3rd paragraph -> notifies zone manager once.
  let t_exec_stuck=append_and_publish(&exec,"正在冷装构建。\n\n构建遇到磁盘不足，正在还原。\n\n【卡住】D盘不足。");
  // 3) Executor: progress line first, 【交付】 in 2nd + 【找总管理】 in 3rd -> still only ONE notice for that turn.
  let t_exec_multi=append_and_publish(&exec,"正在收尾。\n\n【交付】源码完成。\n\n【找总管理】请确认。");
  // 4) Zone manager: progress lines first, 【找总管理】 in 3rd paragraph -> upward report notifies root once.
  let t_mgr_esc=append_and_publish(&zone_mgr,"正在核对全区。\n\n中间状态正常，稍后写 `【找总管理】` 汇报。\n\n【找总管理】主攻阻塞需裁定。");
  // 5) Zone manager: 【交付】 in 3rd paragraph (not 【找总管理】) -> upward report stays quiet.
  append_and_publish(&zone_mgr,"正在整理。\n\n进度更新。\n\n【交付】本区自闭环完成。");

  let notices=store.management_codex_deliveries().unwrap();
  assert_eq!(notices.len(),3);
  let turns:std::collections::HashSet<&str>=notices.iter().map(|(n,_,_,_)|n.turn_id.as_str()).collect();
  assert!(turns.contains(t_exec_stuck.as_str()));
  assert!(turns.contains(t_exec_multi.as_str()));
  assert!(turns.contains(t_mgr_esc.as_str()));
 }
 #[test] fn codex_multi_paragraph_escalation_triggers_once_and_mid_quote_stays_quiet(){
  let(_d,store,thread)=fixture();
  store.record_codex_report_terminal(&thread,"mid-quote","completed").unwrap();
  store.settle_codex_report_event(&thread,1,"mid-quote",Some("第一段。\n\n第二段里引用了【找总管理】但不算段首。")).unwrap();
  assert!(store.management_codex_deliveries().unwrap().is_empty());

  store.record_codex_report_terminal(&thread,"para3-esc","completed").unwrap();
  store.settle_codex_report_event(&thread,1,"para3-esc",Some("正在执行。\n\n已完成自查。\n\n【找总管理】需要总管理裁定。")).unwrap();
  let notices=store.management_codex_deliveries().unwrap();
  assert_eq!(notices.len(),1);
  assert_eq!(notices[0].0.turn_id,"para3-esc");
 }
}
