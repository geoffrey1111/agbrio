//! Only never-admitted, owner-routed metadata is coalesced. Native UNKNOWNs
//! retain their original claim, payload and receipt. No business text is relayed.
use super::*;
use super::codex_notices::{Notice,Subscription,notice,subscription};
use std::collections::BTreeMap;
const WINDOW:i64=5*60_000;
/// Same rule as the reporting filter: a marker opening any paragraph counts, so
/// a progress line written first cannot delay a blocked line.
fn urgent(text:&str)->bool{management_reporting::paragraph_starts(text).any(|p|["【待审】","【卡住】","【找总管理】"].iter().any(|mark|p.starts_with(mark)))}
pub(super) fn record_final(c:&Connection,thread:&str,generation:i64,turn:&str,text:&str)->Result<(),String>{
 let urgent=urgent(text);
 c.execute("INSERT INTO management_notice_final_flags VALUES(?1,?2,?3,?4) ON CONFLICT(thread_id,generation,turn_id) DO UPDATE SET urgent=MAX(urgent,excluded.urgent)",params![thread,generation,turn,urgent]).map_err(db_error)?;Ok(())
}
fn ordinary(c:&Connection,s:&Subscription,n:&Notice)->Result<bool,String>{
 if s.management_zone_id.is_none()||n.kind!="TURN_RESULT"||!matches!(n.source_state.to_ascii_uppercase().as_str(),"COMPLETED"|"RESULT_READY"|"COMPLETE")||n.request_id.is_some(){return Ok(false)}
 let is_urgent=if let Some(id)=n.turn_id.strip_prefix("managed:acp-agent:"){
  let text:Option<String>=c.query_row("SELECT m.text FROM managed_public_messages m JOIN watch_replies r ON r.id=?2 AND r.thread_id=m.thread_id AND r.generation=?3 AND r.status='SENT' WHERE m.thread_id=?1 AND m.id='acp-agent:'||r.id AND m.role='assistant'",params![s.binding.thread_id,id,s.binding.generation],|r|r.get(0)).optional().map_err(db_error)?;
  text.is_none_or(|text|urgent(&text))
 }else{c.query_row("SELECT urgent FROM management_notice_final_flags WHERE thread_id=?1 AND generation=?2 AND turn_id=?3",params![s.binding.thread_id,s.binding.generation,n.turn_id],|r|r.get::<_,bool>(0)).optional().map_err(db_error)?.unwrap_or(true)};
 Ok(!is_urgent)
}
fn receiver(c:&Connection,s:&Subscription)->Option<management_zones::Conversation>{
 let id=if s.receiver_provider=="CLAUDE_CODE"{format!("claude_code:{}",s.binding.receiver_sid)}else{s.binding.receiver_sid.clone()};management_zones::conversation(c,&id).ok()
}
fn busy(state:&str)->bool{matches!(state,"RUNNING"|"STARTING"|"SESSION_START"|"IN_PROGRESS"|"inProgress")}
/// A failed turn has ended. On Codex/AGY the three-failure breaker decides when
/// failures stop notices; one failed turn must not hold them indefinitely.
fn idle(r:&management_zones::Conversation)->bool{matches!(r.state.as_str(),"COMPLETE"|"COMPLETED"|"IDLE"|"EMPTY"|"RESULT_READY"|"completed")||r.provider!="CLAUDE_CODE"&&r.state=="FAILED"}
/// Merging keeps only the newest notice per line, so name every open question.
fn questions(ns:&[&Notice])->String{let ids=ns.iter().filter(|n|n.kind=="QUESTION").filter_map(|n|n.request_id.as_deref()).collect::<Vec<_>>();if ids.is_empty(){String::new()}else{format!(" · open question requestIds: {}",ids.join(", "))}}
pub(super) fn track(c:&Connection,s:&Subscription,n:&Notice)->Result<(),String>{
 if s.management_zone_id.is_none()||management_reminders::validate_native_kind(&n.kind).is_err(){return Ok(())}
 if matches!(n.status.as_str(),"READY"|"BACKLOG")&&n.claimed_at.is_none()&&n.native_message_id.is_none(){
  let suffix=super::member_auto_continue::notice_suffix(c,&s.binding.thread_id,s.binding.generation,&n.turn_id)?;
  if !suffix.is_empty(){c.execute("UPDATE claude_codex_notices SET text=text||char(10)||?2 WHERE id=?1 AND instr(text,?2)=0 AND claimed_at IS NULL AND native_message_id IS NULL AND NOT EXISTS(SELECT 1 FROM management_codex_attempts WHERE notice_id=?1) AND NOT EXISTS(SELECT 1 FROM claude_codex_notice_claims WHERE notice_id=?1) AND NOT EXISTS(SELECT 1 FROM management_notice_batches WHERE root_id=?1)",params![n.id,suffix]).map_err(db_error)?;}
  let running=receiver(c,s).is_some_and(|r|busy(&r.state));
  let waited_busy:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM management_notice_pending WHERE notice_id=?1 AND saw_busy=1)",[&n.id],|r|r.get(0)).map_err(db_error)?;
  if running||waited_busy||ordinary(c,s,n)?{c.execute("INSERT INTO management_notice_pending VALUES(?1,?2) ON CONFLICT(notice_id) DO UPDATE SET saw_busy=MAX(saw_busy,excluded.saw_busy)",params![n.id,running]).map_err(db_error)?;}
  else{c.execute("DELETE FROM management_notice_pending WHERE notice_id=?1",[&n.id]).map_err(db_error)?;}
 }Ok(())
}

fn members(c:&Connection,root:&str)->Result<Vec<(Notice,Subscription)>,String>{
 let mut q=c.prepare("SELECT n.* FROM management_notice_batches b JOIN claude_codex_notices n ON n.id=b.notice_id WHERE b.root_id=?1 ORDER BY n.created_at,n.id").map_err(db_error)?;
 let rows=q.query_map([root],notice).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
 rows.into_iter().map(|n|{let s=c.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],subscription).map_err(db_error)?;Ok((n,s))}).collect()
}
/// Recheck every source and current receiver seat, not only the representative.
pub(super) fn validate(c:&Connection,root:&str)->Result<(),String>{
 let rows=members(c,root)?;let mut route=None;
 if rows.is_empty(){
  let n=c.query_row("SELECT * FROM claude_codex_notices WHERE id=?1",[root],notice).optional().map_err(db_error)?;
  if let Some(n)=n{let s=c.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],subscription).map_err(db_error)?;
   if s.management_zone_id.is_some(){management_zones::validate_subscription(c,&s)?;management_reminders::validate_native_kind(&n.kind)?;
    if !management_reporting::member_allowed(c,&s,&n.turn_id,&n.kind,&n.source_state)?{return Err("MANAGEMENT_ROUTE_CHANGED_REFRESH".into())}
   }
  }return Ok(());
 }
 let mut latest=BTreeMap::new();for(n,s)in &rows{latest.insert(s.binding.thread_id.as_str(),(n,s));}
 if !rows.is_empty(){
  let body:String=c.query_row("SELECT text FROM claude_codex_notices WHERE id=?1",[root],|r|r.get(0)).map_err(db_error)?;
  for(thread,(n,s))in latest{
   if super::member_auto_continue::notice_query_pending(c,thread,s.binding.generation,&n.turn_id)?{return Err("AUTO_CONTINUE_CLAIMABLE_QUERY_PENDING".into())}
   let suffix=super::member_auto_continue::notice_suffix(c,thread,s.binding.generation,&n.turn_id)?;if !suffix.is_empty()&&!body.contains(suffix){return Err("AUTO_CONTINUE_NOTICE_SUFFIX_CHANGED".into())}
   if (ordinary(c,s,n)?&&stale(c,n,s)?)!=body.contains(&format!("threadId: {thread} · superseded noticeIds:")){return Err("MANAGEMENT_SOURCE_ADVANCED_BATCH_HELD".into())}}
 }
 for(n,s)in rows{
  management_reminders::validate_native_kind(&n.kind)?;
  management_zones::validate_subscription(c,&s)?;
  if !management_reporting::member_allowed(c,&s,&n.turn_id,&n.kind,&n.source_state)?{return Err("MANAGEMENT_ROUTE_CHANGED_REFRESH".into())}
  let key=(s.receiver_provider,s.binding.receiver_sid,s.binding.receiver_cwd);
  if route.as_ref().is_some_and(|old|old!=&key){return Err("MANAGEMENT_ROUTE_CHANGED_REFRESH".into())}route=Some(key);
 }Ok(())
}
pub(super) fn require_idle(c:&Connection,root:&str)->Result<(),String>{
 let rows=members(c,root)?;
 let s=if let Some((_,s))=rows.first(){Some(s.clone())}else{c.query_row("SELECT s.* FROM claude_codex_subscriptions s JOIN claude_codex_notices n ON n.subscription_id=s.id WHERE n.id=?1 AND s.management_zone_id IS NOT NULL",[root],subscription).optional().map_err(db_error)?};
 if let Some(s)=s{let r=receiver(c,&s).ok_or("MANAGEMENT_RECEIVER_NOT_IDLE")?;if !r.available||now()-r.checked_at>30_000||!idle(&r){return Err("MANAGEMENT_RECEIVER_NOT_IDLE".into())}}Ok(())
}
/// Aggregate envelopes keep every original member's admission check. The root
/// has no independent source event and must not be reclassified as one.
pub(super) fn permitted(c:&Connection,s:&Subscription,n:&Notice)->Result<bool,String>{
 let aggregate:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM management_notice_batches WHERE root_id=?1)",[&n.id],|r|r.get(0)).map_err(db_error)?;
 if super::member_auto_continue::notice_query_pending(c,&s.binding.thread_id,s.binding.generation,&n.turn_id)?{return Ok(false)}
 if aggregate{Ok(validate(c,&n.id).is_ok())}else{management_reporting::member_allowed(c,s,&n.turn_id,&n.kind,&n.source_state)}
}

pub(super) fn settle(c:&Connection,root:&str)->Result<(),String>{
 c.execute("UPDATE claude_codex_notices SET status=(SELECT status FROM claude_codex_notices WHERE id=?1),native_message_id=(SELECT native_message_id FROM claude_codex_notices WHERE id=?1),confirmed_at=(SELECT confirmed_at FROM claude_codex_notices WHERE id=?1),delivered_via=(SELECT delivered_via FROM claude_codex_notices WHERE id=?1) WHERE status='BATCHED' AND id IN(SELECT notice_id FROM management_notice_batches WHERE root_id=?1) AND EXISTS(SELECT 1 FROM claude_codex_notices WHERE id=?1 AND status IN('DELIVERED','OBSOLETE','FAILED'))",[root]).map_err(db_error)?;Ok(())
}
fn stale(c:&Connection,n:&Notice,s:&Subscription)->Result<bool,String>{
 let turn:Option<String>=c.query_row("SELECT json_extract(snapshot_json,'$.turnId') FROM codex_watches WHERE thread_id=?1 AND generation=?2 AND checked_at>=?3",params![s.binding.thread_id,s.binding.generation,n.created_at],|r|r.get(0)).optional().map_err(db_error)?.flatten();
 Ok(turn.is_some_and(|turn|!turn.is_empty()&&turn!=n.turn_id))
}

/// Recover only never-admitted envelopes, including a route retired before
/// the next provider poll. A native UNKNOWN is never dissolved or rehomed.
pub(super) fn recover(c:&Connection)->Result<(),String>{
 let mut q=c.prepare("SELECT DISTINCT n.id,n.status FROM claude_codex_notices n JOIN management_notice_batches b ON b.root_id=n.id JOIN claude_codex_notices member ON member.id=b.notice_id WHERE member.status='BATCHED' AND n.status IN('READY','BACKLOG','OBSOLETE','DELIVERED','FAILED') ORDER BY n.created_at LIMIT 128").map_err(db_error)?;
 let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
 for(root,status)in rows{
  let released:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_notice_claims WHERE notice_id=?1 AND released_at IS NOT NULL)",[&root],|r|r.get(0)).map_err(db_error)?;
  let retired_without_attempt:bool=c.query_row("SELECT NOT EXISTS(SELECT 1 FROM management_codex_attempts WHERE notice_id=?1) AND NOT EXISTS(SELECT 1 FROM claude_codex_notice_claims WHERE notice_id=?1)",[&root],|r|r.get(0)).map_err(db_error)?;
  if matches!(status.as_str(),"READY"|"BACKLOG"|"OBSOLETE")&&(validate(c,&root).is_err()||released||status=="OBSOLETE"&&retired_without_attempt){
   let safe:bool=c.query_row("SELECT (claimed_at IS NULL OR ?2) AND native_message_id IS NULL AND NOT EXISTS(SELECT 1 FROM management_codex_attempts a JOIN watch_replies w ON w.id=a.reply_id WHERE a.notice_id=?1 AND w.status NOT IN('FAILED','CANCELLED')) AND NOT EXISTS(SELECT 1 FROM claude_codex_notice_claims WHERE notice_id=?1 AND released_at IS NULL) FROM claude_codex_notices WHERE id=?1",params![root,released],|r|r.get(0)).map_err(db_error)?;
   if safe{c.execute("UPDATE claude_codex_notices SET status='READY' WHERE status='BATCHED' AND id IN(SELECT notice_id FROM management_notice_batches WHERE root_id=?1)",[&root]).map_err(db_error)?;c.execute("DELETE FROM management_notice_batches WHERE root_id=?1",[&root]).map_err(db_error)?;c.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE id=?1",[&root]).map_err(db_error)?;continue;}
  }
  settle(c,&root)?;
 }Ok(())
}
/// Caller holds an IMMEDIATE transaction; sealing, hiding originals and frozen
/// digest text commit together. This journal survives Host restart.
pub(super) fn prepare(c:&Connection,provider:&str,sid:&str,cwd:&str,at:i64)->Result<(),String>{
 c.execute("DELETE FROM management_notice_pending WHERE notice_id IN(SELECT id FROM claude_codex_notices WHERE status NOT IN('READY','BACKLOG'))",[]).map_err(db_error)?;
 recover(c)?;
 let mut q=c.prepare("SELECT n.* FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.receiver_provider=?1 AND s.receiver_sid=?2 AND s.receiver_cwd=?3 AND s.status='ACTIVE' AND s.management_zone_id IS NOT NULL AND n.status IN('READY','BACKLOG') AND n.claimed_at IS NULL AND n.native_message_id IS NULL AND NOT EXISTS(SELECT 1 FROM management_notice_batches WHERE root_id=n.id) AND NOT EXISTS(SELECT 1 FROM management_codex_attempts WHERE notice_id=n.id) AND NOT EXISTS(SELECT 1 FROM claude_codex_notice_claims WHERE notice_id=n.id) ORDER BY n.created_at,n.id LIMIT 1024").map_err(db_error)?;
 let rows=q.query_map(params![provider,sid,cwd],notice).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
 let mut pending=Vec::new();
 for n in rows{let s=c.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],subscription).map_err(db_error)?;
  if super::member_auto_continue::notice_query_pending(c,&s.binding.thread_id,s.binding.generation,&n.turn_id)?{continue}
  track(c,&s,&n)?;let held:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM management_notice_pending WHERE notice_id=?1)",[&n.id],|r|r.get(0)).map_err(db_error)?;if held&&management_zones::validate_subscription(c,&s).is_ok()&&management_reporting::member_allowed(c,&s,&n.turn_id,&n.kind,&n.source_state)?{pending.push((n,s));}
 }
 let Some((_,s))=pending.first()else{return Ok(())};let Some(r)=receiver(c,s)else{return Ok(())};
 if busy(&r.state){c.execute("UPDATE management_notice_pending SET saw_busy=1 WHERE notice_id IN(SELECT n.id FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.receiver_provider=?1 AND s.receiver_sid=?2 AND s.receiver_cwd=?3)",params![provider,sid,cwd]).map_err(db_error)?;return Ok(())}
 if !r.available||at-r.checked_at>30_000||!idle(&r){return Ok(())}
 let saw_busy:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM management_notice_pending p JOIN claude_codex_notices n ON n.id=p.notice_id JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.receiver_provider=?1 AND s.receiver_sid=?2 AND s.receiver_cwd=?3 AND n.status IN('READY','BACKLOG') AND p.saw_busy=1)",params![provider,sid,cwd],|r|r.get(0)).map_err(db_error)?;
 if !saw_busy&&at-pending[0].0.created_at<WINDOW{return Ok(())}
 let mut groups:BTreeMap<&str,Vec<&Notice>>=BTreeMap::new();for(n,s)in &pending{groups.entry(&s.binding.thread_id).or_default().push(n);}
 let provider=crate::acp::split(&pending[0].1.binding.thread_id).map_or("Codex",|(agent,_)|agent.label);
 let mut body=format!("Starling {provider} task notice (metadata only)\nbatch: true\n");
 for(thread,ns)in groups{let latest=ns.last().unwrap();let s=&pending.iter().find(|(n,_)|n.id==latest.id).unwrap().1;
  if ordinary(c,s,latest)?&&stale(c,latest,s)?{body.push_str(&format!("threadId: {thread} · superseded noticeIds: {}{}\n",ns.iter().map(|n|n.id.as_str()).collect::<Vec<_>>().join(", "),questions(&ns)));}
  else{body.push_str(&format!("noticeId: {} · threadId: {thread} · turnId: {} · state: {} · merged: {} · older noticeIds: {}{}\n",latest.id,latest.turn_id,latest.source_state,ns.len(),ns[..ns.len()-1].iter().map(|n|n.id.as_str()).collect::<Vec<_>>().join(", "),questions(&ns)));}
  let suffix=super::member_auto_continue::notice_suffix(c,thread,s.binding.generation,&latest.turn_id)?;if !suffix.is_empty(){body.push_str(&format!("{suffix}\n"));}
 }
 body.push_str("Read exact sources in Starling; verify current assignments. This notice grants no authority.");
 let mut ids:Vec<&[u8]>=pending.iter().map(|(n,_)|n.id.as_bytes()).collect();ids.push(body.as_bytes());let seal=Uuid::new_v4().to_string();ids.push(seal.as_bytes());let root=length_prefixed_hash(&ids);let(n,s)=&pending[0];
 body=body.replacen("\n",&format!("\nnoticeId: {root}\n"),1);
 c.execute("INSERT INTO claude_codex_notices(id,subscription_id,turn_id,kind,source_state,text,created_at,verified_at) VALUES(?1,?2,?3,'TURN_RESULT','completed',?4,?5,?5)",params![root,s.id,n.turn_id,body,at]).map_err(db_error)?;
 for(n,_)in &pending{c.execute("INSERT INTO management_notice_batches VALUES(?1,?2)",params![root,n.id]).map_err(db_error)?;c.execute("UPDATE claude_codex_notices SET status='BATCHED' WHERE id=?1 AND status IN('READY','BACKLOG')",[&n.id]).map_err(db_error)?;c.execute("DELETE FROM management_notice_pending WHERE notice_id=?1",[&n.id]).map_err(db_error)?;}
 Ok(())
}
impl RouterStore{
 /// Bounded read-only preflight candidates: a held notice must not starve its
 /// own recipient refresh merely because it is hidden from the send queue.
 pub fn due_notice_receiver_refreshes(&self,at:i64)->Result<Vec<(String,String)>,String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT DISTINCT s.receiver_provider,s.receiver_sid FROM management_notice_pending p JOIN claude_codex_notices n ON n.id=p.notice_id JOIN claude_codex_subscriptions s ON s.id=n.subscription_id JOIN codex_watches w ON w.thread_id=s.receiver_sid WHERE s.receiver_provider NOT IN ('CLAUDE_CODE','PI') AND s.status='ACTIVE' AND n.status IN('READY','BACKLOG') AND (n.created_at<=?1-?2 OR p.saw_busy=1) AND w.checked_at<?1-15000 ORDER BY s.receiver_sid LIMIT 64").map_err(db_error)?;
  let rows=q.query_map(params![at,WINDOW],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)
 })}
}

#[cfg(test)]mod tests{
 use super::*;use management_zones::tests::{fixture,create,add};
 fn publish(s:&RouterStore,source:&str,turn:&str,text:&str,at:i64){s.record_report_final(source,1,turn,text).unwrap();s.publish_management_event(source,1,turn,"TURN_RESULT","completed",None,at).unwrap();}
 fn prep(s:&RouterStore,manager:&str){s.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let cwd:String=tx.query_row("SELECT cwd FROM codex_watches WHERE thread_id=?1",[manager],|r|r.get(0)).map_err(db_error)?;prepare(&tx,"CODEX",manager,&cwd,now())?;tx.commit().map_err(db_error)}).unwrap();}
 fn roots(s:&RouterStore)->Vec<(String,String)>{s.with_connection(|c|{let mut q=c.prepare("SELECT id,text FROM claude_codex_notices WHERE id IN(SELECT root_id FROM management_notice_batches) ORDER BY created_at").map_err(db_error)?;let rows=q.query_map([],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)}).unwrap()}


 #[test]fn unclaimed_batch_rehomes_all_sources_but_unknown_batch_fences_every_source(){
  for unknown in [false,true]{let(d,s,claude,manager,source)=fixture();let zone=create(&s,"handover",&manager);add(&s,&zone,&source,1).unwrap();let second=Uuid::new_v4().to_string();let cwd=d.path().to_str().unwrap();s.enable_codex_watch(&second,"second",cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();add(&s,&zone,&second,2).unwrap();publish(&s,&source,"one","【交付】one",now()-WINDOW-1);publish(&s,&second,"two","【交付】two",now()-WINDOW);prep(&s,&manager);let root=roots(&s)[0].0.clone();
   if unknown{s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE id=?1",[&root]).map_err(db_error)?;Ok(())}).unwrap();}
   let change=serde_json::from_value(serde_json::json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":zone,"revision":3,"managerId":claude})).unwrap();s.change_management_zone(&change).unwrap();s.sync_management_routes().unwrap();
   if unknown{publish(&s,&source,"one","【交付】one",now());publish(&s,&second,"two","【交付】two",now());}
   s.with_connection(|c|{let count:i64=c.query_row("SELECT count(*) FROM claude_codex_notices n JOIN claude_codex_subscriptions sub ON sub.id=n.subscription_id WHERE sub.status='ACTIVE' AND n.status='READY'",[],|r|r.get(0)).map_err(db_error)?;assert_eq!(count,if unknown{0}else{2});let status:String=c.query_row("SELECT status FROM claude_codex_notices WHERE id=?1",[&root],|r|r.get(0)).map_err(db_error)?;assert_eq!(status,if unknown{"UNKNOWN"}else{"OBSOLETE"});Ok(())}).unwrap();
  }
 }
 #[test]fn codex_and_antigravity_lines_share_one_claude_claim_and_receipt(){
  let(d,s,_,_,source)=fixture();let cwd=d.path().to_str().unwrap();let pair=s.create_claude_connection().unwrap();let sid=Uuid::new_v4().to_string();let instance=Uuid::new_v4().to_string();
  s.ingest_claude_event(&pair.token,&crate::claude_code::Event{event_id:Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:cwd.into(),version:"2.1.354".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();
  let zone=create(&s,"Claude batch",&format!("claude_code:{sid}"));add(&s,&zone,&source,1).unwrap();
  let native=Uuid::new_v4().to_string();let agy=format!("antigravity:{native}");s.enable_codex_watch(&agy,"AGY",cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
  s.register_managed_conversation(&managed_conversations::ManagedConversation{thread_id:agy.clone(),provider:"ANTIGRAVITY".into(),native_id:native,cwd:cwd.into(),epoch:"fixture".into(),configuration:serde_json::json!({})}).unwrap();add(&s,&zone,&agy,2).unwrap();
  let request=Uuid::new_v4().to_string();let turn=format!("managed:acp-agent:{request}");s.with_connection(|c|{c.execute("UPDATE claude_sessions SET state='COMPLETE',checked_at=?1",[now()]).map_err(db_error)?;c.execute("INSERT INTO watch_replies(id,thread_id,cwd,generation,mode,text,options_json,payload_hash,status,created_at,updated_at) VALUES(?1,?2,?3,1,'SEND','fixture','{}','fixture','SENT',?4,?4)",params![request,agy,cwd,now()]).map_err(db_error)?;c.execute("INSERT INTO managed_public_messages(thread_id,id,role,text,at) VALUES(?1,?2,'assistant','【交付】fixture result body not forwarded',?3)",params![agy,format!("acp-agent:{request}"),now()]).map_err(db_error)?;Ok(())}).unwrap();
  publish(&s,&source,"codex-turn","【交付】private body",now()-WINDOW-1);s.publish_management_event(&agy,1,&turn,"TURN_RESULT","completed",None,now()-WINDOW).unwrap();
  let mut p:codex_notices::Command=serde_json::from_value(serde_json::json!({"sessionId":sid,"instanceId":instance,"cwd":cwd,"action":"OFFER"})).unwrap();let offered=s.codex_notice_sync(&pair.token,&p).unwrap()["notice"].clone();let text=offered["text"].as_str().unwrap();assert!(text.contains(&source)&&text.contains(&agy)&&text.contains("codex-turn")&&text.contains(&turn));assert!(!text.contains("private body")&&!text.contains("result body"));
  p.notice_id=offered["id"].as_str().map(str::to_owned);p.claim_id=Some(Uuid::new_v4().to_string());p.action="CLAIM".into();s.with_connection(|c|{c.execute("UPDATE claude_sessions SET state='RUNNING'",[]).map_err(db_error)?;Ok(())}).unwrap();assert!(s.codex_notice_sync(&pair.token,&p).is_err());
  s.with_connection(|c|{c.execute("UPDATE claude_sessions SET state='COMPLETE'",[]).map_err(db_error)?;Ok(())}).unwrap();assert_eq!(s.codex_notice_sync(&pair.token,&p).unwrap()["accepted"],true);p.action="ACK".into();p.message_id=Some(Uuid::new_v4().to_string());s.codex_notice_sync(&pair.token,&p).unwrap();
  s.with_connection(|c|{let count:i64=c.query_row("SELECT count(*) FROM claude_codex_notices WHERE status='DELIVERED'",[],|r|r.get(0)).map_err(db_error)?;assert_eq!(count,3);Ok(())}).unwrap();p.action="OFFER".into();assert!(s.codex_notice_sync(&pair.token,&p).unwrap()["notice"].is_null());
 }
 #[test]fn idle_deadline_latest_per_line_and_cross_line_restart_receipt(){
  let(d,s,_,manager,source)=fixture();let zone=create(&s,"batch",&manager);add(&s,&zone,&source,1).unwrap();
  publish(&s,&source,"turn-1","【交付】one",now());prep(&s,&manager);assert!(roots(&s).is_empty());
  publish(&s,&source,"turn-2","【交付】two",now()+1);prep(&s,&manager);assert!(roots(&s).is_empty());
  s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET created_at=created_at-900001",[]).map_err(db_error)?;Ok(())}).unwrap();prep(&s,&manager);
  let batch=roots(&s);assert_eq!(batch.len(),1);assert!(batch[0].1.contains("turnId: turn-2"));assert!(!batch[0].1.contains("turnId: turn-1"));assert!(batch[0].1.contains("merged: 2"));
  s.with_connection(|c|{let count:i64=c.query_row("SELECT count(*) FROM claude_codex_notices WHERE status='BATCHED'",[],|r|r.get(0)).map_err(db_error)?;assert_eq!(count,2);c.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE id=?1",[&batch[0].0]).map_err(db_error)?;Ok(())}).unwrap();drop(s);
  let s=RouterStore::open_at(d.path().join("zones.db")).unwrap();prep(&s,&manager);assert_eq!(roots(&s).len(),1);
  s.reconcile_codex_notice(&batch[0].0,"native-confirmed").unwrap();s.with_connection(|c|{let count:i64=c.query_row("SELECT count(*) FROM claude_codex_notices WHERE status='DELIVERED' AND native_message_id='native-confirmed'",[],|r|r.get(0)).map_err(db_error)?;assert_eq!(count,3);Ok(())}).unwrap();prep(&s,&manager);assert_eq!(roots(&s).len(),1);
 }
 #[test]fn busy_waits_past_deadline_then_flushes_once_at_turn_end(){
  let(_d,s,_,manager,source)=fixture();let zone=create(&s,"busy",&manager);add(&s,&zone,&source,1).unwrap();s.with_connection(|c|{c.execute("UPDATE codex_watches SET snapshot_json=json_set(snapshot_json,'$.state','RUNNING') WHERE thread_id=?1",[&manager]).map_err(db_error)?;Ok(())}).unwrap();
  publish(&s,&source,"turn","【交付】done",now()-2*WINDOW);prep(&s,&manager);assert!(roots(&s).is_empty());
  s.with_connection(|c|{c.execute("UPDATE codex_watches SET snapshot_json=json_set(snapshot_json,'$.state','IDLE') WHERE thread_id=?1",[&manager]).map_err(db_error)?;Ok(())}).unwrap();prep(&s,&manager);assert_eq!(roots(&s).len(),1);prep(&s,&manager);assert_eq!(roots(&s).len(),1);
 }
 #[test]fn merged_digest_still_names_a_question_hidden_behind_a_newer_result(){
  let(_d,s,_,manager,source)=fixture();let zone=create(&s,"hidden question",&manager);add(&s,&zone,&source,1).unwrap();
  let state=|v:&str|s.with_connection(|c|{c.execute("UPDATE codex_watches SET snapshot_json=json_set(snapshot_json,'$.state',?2) WHERE thread_id=?1",params![manager,v]).map_err(db_error)?;Ok(())}).unwrap();
  state("RUNNING");s.publish_management_event(&source,1,"asked","QUESTION","ACTION_REQUIRED",Some("still-open"),now()-2).unwrap();publish(&s,&source,"later","【交付】later",now()-1);prep(&s,&manager);assert!(roots(&s).is_empty());
  state("IDLE");prep(&s,&manager);let batch=roots(&s);assert_eq!(batch.len(),1);assert!(batch[0].1.contains("turnId: later"));assert!(batch[0].1.contains("open question requestIds: still-open"));
 }
 #[test]fn one_failed_manager_turn_does_not_hold_notices_but_interruption_does(){
  for (state,sent) in [("FAILED",1),("INTERRUPTED",0),("ACTION_REQUIRED",0)]{
   let(_d,s,_,manager,source)=fixture();let zone=create(&s,"failed turn",&manager);add(&s,&zone,&source,1).unwrap();publish(&s,&source,"turn","【交付】done",now()-WINDOW-1);
   s.with_connection(|c|{c.execute("UPDATE codex_watches SET snapshot_json=json_set(snapshot_json,'$.state',?2) WHERE thread_id=?1",params![manager,state]).map_err(db_error)?;Ok(())}).unwrap();prep(&s,&manager);assert_eq!(roots(&s).len(),sent,"{state}");
  }
 }
 #[test]fn urgent_prefix_question_failure_permissions_never_held(){
  let(_d,s,_,manager,source)=fixture();let zone=create(&s,"urgent",&manager);add(&s,&zone,&source,1).unwrap();
  for(turn,text)in [("blocked","\n【卡住】reason"),("manager","【找总管理】reason")]{publish(&s,&source,turn,text,now());}
  s.publish_management_event(&source,1,"q","QUESTION","ACTION_REQUIRED",Some("permission-request"),now()).unwrap();s.publish_management_event(&source,1,"f","TURN_RESULT","failed",None,now()).unwrap();
  assert_eq!(s.management_codex_deliveries().unwrap().len(),4);assert!(roots(&s).is_empty());
 }
 #[test]fn superseded_only_is_announced_once_after_the_wait_and_changed_source_route_fences_digest(){
  let(_d,s,_,manager,source)=fixture();let zone=create(&s,"stale",&manager);add(&s,&zone,&source,1).unwrap();publish(&s,&source,"old","【交付】old",now());prep(&s,&manager);assert!(roots(&s).is_empty());
  s.with_connection(|c|{c.execute("UPDATE codex_watches SET snapshot_json=json_set(snapshot_json,'$.turnId','newer'),checked_at=?2 WHERE thread_id=?1",params![source,now()]).map_err(db_error)?;c.execute("UPDATE claude_codex_notices SET created_at=created_at-?1",[WINDOW+1]).map_err(db_error)?;Ok(())}).unwrap();prep(&s,&manager);
  let first=roots(&s);assert_eq!(first.len(),1);assert!(first[0].1.contains("superseded noticeIds:"));assert!(!first[0].1.contains("turnId: old"));prep(&s,&manager);assert_eq!(roots(&s).len(),1);
  publish(&s,&source,"newer","【交付】new",now()-WINDOW-1);prep(&s,&manager);let batch:Vec<_>=roots(&s).into_iter().filter(|(_,text)|text.contains("turnId: newer")).collect();assert_eq!(batch.len(),1);
  s.with_connection(|c|{c.execute("UPDATE codex_watches SET generation=2 WHERE thread_id=?1",[&source]).map_err(db_error)?;assert!(validate(c,&batch[0].0).is_err());Ok(())}).unwrap();
 }
}
