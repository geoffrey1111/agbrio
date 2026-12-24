//! Durable, bounded, metadata-only native notifications. No provider write here.
const AGY_NOTICE_BACKFILL_SQL: &str = "SELECT w.thread_id,w.generation,w.snapshot_json,r.id,r.updated_at FROM codex_watches w JOIN managed_conversations m ON m.thread_id=w.thread_id AND m.cwd=w.cwd JOIN watch_replies r ON r.rowid=(SELECT x.rowid FROM watch_replies x WHERE x.thread_id=w.thread_id AND x.generation=w.generation ORDER BY x.updated_at DESC,x.rowid DESC LIMIT 1) AND r.status='SENT' WHERE w.enabled=1 AND EXISTS(SELECT 1 FROM claude_codex_subscriptions s WHERE s.thread_id=w.thread_id AND s.generation=w.generation AND s.status='ACTIVE' AND s.expires_at>?1 AND s.created_at<=r.updated_at) LIMIT 128";
const CLAUDE_NOTICE_BACKLOG_SQL:&str="SELECT n.* FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.receiver_sid=?1 AND s.receiver_cwd=?2 AND s.status='ACTIVE' AND s.management_zone_id IS NOT NULL AND n.kind='TURN_RESULT' AND n.status='BACKLOG' AND n.claimed_at IS NULL AND n.native_message_id IS NULL AND NOT EXISTS(SELECT 1 FROM claude_codex_notice_claims cl WHERE cl.notice_id=n.id) ORDER BY n.created_at,n.id LIMIT 64";
use super::*;
use serde::Deserialize;
use serde_json::json;
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Binding{pub receiver_sid:String,pub receiver_cwd:String,pub thread_id:String,pub generation:i64,pub source_cwd:String,pub anchor_turn:String,pub mode:String,pub goal_key:Option<String>,pub expires_at:i64}
#[derive(Clone,Serialize)]#[serde(rename_all="camelCase")]
pub struct Subscription{pub id:String,#[serde(flatten)]pub binding:Binding,pub status:String,pub management_zone_id:Option<String>,pub management_revision:Option<i64>,pub receiver_provider:String}
#[derive(Clone,Serialize)]#[serde(rename_all="camelCase")]
pub struct Notice{pub id:String,pub subscription_id:String,pub turn_id:String,pub kind:String,pub source_state:String,pub request_id:Option<String>,pub text:String,pub status:String,pub created_at:i64,pub native_message_id:Option<String>,pub offered_at:Option<i64>,pub claimed_at:Option<i64>,pub confirmed_at:Option<i64>,pub verified_at:Option<i64>,pub delivered_via:Option<String>}
#[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct LegacyWait{pub thread_id:String,pub generation:i64,pub turn_id:String,pub source_state:String}
#[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Command{pub session_id:String,pub instance_id:String,pub cwd:String,pub action:String,pub thread_id:Option<String>,pub generation:Option<i64>,pub turn_id:Option<String>,pub follow_goal:Option<bool>,pub follow_task:Option<bool>,pub ttl_seconds:Option<i64>,pub notice_id:Option<String>,pub message_id:Option<String>,pub subscription_id:Option<String>,pub legacy_waits:Option<Vec<LegacyWait>>,pub claim_id:Option<String>,pub delivery_channel:Option<String>,pub proof_nonce:Option<String>,pub exclude_notice_ids:Option<Vec<String>>}
#[derive(Clone,Serialize,Deserialize)]#[serde(rename_all="camelCase")]
pub struct Question{pub request_id:String,pub turn_id:String,pub kind:String}
#[derive(Clone,Serialize)]#[serde(rename_all="camelCase")]
pub struct ClaimEvidence{pub delivery_channel:String,pub proof_nonce:Option<String>,pub released_at:Option<i64>}
// Age bounds unverified intents. Managed never-attempted backlog needs fresh source/route proof before offer.
pub(super) const NOTICE_MAX_AGE_MS:i64=10*60*1000;
const REPORT_OFFER_LIMIT:i64=3;

/// The seat's own publisher is authoritative. Another valid connection cannot
/// make an expired session online, even while its old heartbeat is still fresh.
pub(super) fn receiver_health(c:&Connection,sid:&str,at:i64)->Result<(Option<&'static str>,Option<i64>),String>{
    let row=c.query_row("SELECT a.revoked_at IS NOT NULL,a.expires_at,cs.lease_until,
        EXISTS(SELECT 1 FROM claude_connections WHERE revoked_at IS NULL AND expires_at>?2)
        FROM claude_sessions cs JOIN claude_connections a ON a.id=cs.connection_id
        WHERE cs.session_id=?1",params![sid,at],|r|Ok((r.get::<_,bool>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,bool>(3)?)))
        .optional().map_err(db_error)?;
    let Some((revoked,expires,lease,has_valid))=row else{return Ok((Some("CLAUDE_SESSION_UNAVAILABLE"),None))};
    let manual:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM claude_manual_health h JOIN claude_sessions s ON s.session_id=h.session_id AND s.instance_id=h.instance_id WHERE h.session_id=?1 AND h.error_code IS NOT NULL)",[sid],|r|r.get(0)).map_err(db_error)?;
    let reason=if revoked {Some("CLAUDE_CONNECTION_REVOKED")}
        else if expires<=at && has_valid {Some("CLAUDE_PUBLISHER_RELOAD_REQUIRED")}
        else if expires<=at {Some("CLAUDE_CONNECTION_EXPIRED")}
        else if lease<=at {Some("CLAUDE_SESSION_LEASE_EXPIRED")}
        else if manual {Some("CLAUDE_MANUAL_PLUGIN_ERROR")}else {None};
    Ok((reason,Some(expires)))
}

impl RouterStore {
    pub fn claude_receiver_blocker(&self,sid:&str)->Result<Option<&'static str>,String>{
        self.with_connection(|c|Ok(receiver_health(c,sid,now())?.0))
    }
}

pub(super) fn receiver_delivery(c:&Connection,zone:&str,sid:&str,checked:i64)->Result<Value,String>{
    let at=now();
    let (blocker,expires)=receiver_health(c,sid,at)?;
    let scope="FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id
        LEFT JOIN management_report_routes r ON r.subscription_id=s.id
        WHERE (s.management_zone_id=?1 OR r.target_zone_id=?1) AND s.receiver_provider='CLAUDE_CODE'
        AND s.receiver_sid=?2 AND s.status='ACTIVE' AND s.expires_at>?3 AND n.status IN ('READY','BACKLOG','UNKNOWN')";
    let (pending,unknown,exhausted)=c.query_row(&format!("SELECT count(*) FILTER(WHERE n.status!='UNKNOWN'),
        count(*) FILTER(WHERE n.status='UNKNOWN'),count(*) FILTER(WHERE n.status!='UNKNOWN' AND n.offer_count>=?4) {scope}"),
        params![zone,sid,at,REPORT_OFFER_LIMIT],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?))).map_err(db_error)?;
    let oldest=c.query_row(&format!("SELECT n.id,s.thread_id,n.turn_id,n.created_at,n.offer_count,n.last_offer_at,n.status
        {scope} AND n.status!='UNKNOWN' ORDER BY n.created_at,n.id LIMIT 1"),params![zone,sid,at],|r|Ok(json!({
            "noticeId":r.get::<_,String>(0)?,"threadId":r.get::<_,String>(1)?,"turnId":r.get::<_,String>(2)?,
            "createdAt":r.get::<_,i64>(3)?,"offerCount":r.get::<_,i64>(4)?,"lastOfferAt":r.get::<_,Option<i64>>(5)?,
            "status":r.get::<_,String>(6)?
        }))).optional().map_err(db_error)?.unwrap_or(Value::Null);
    Ok(json!({"receiverOnline":blocker.is_none(),"checkedAt":checked,"blocker":blocker,"expiresAt":expires,
        "pending":pending,"unconfirmed":unknown,"exhausted":exhausted,"oldestPendingAt":oldest["createdAt"],"oldestPending":oldest}))
}
fn is_stale_notice(n:&Notice,at:i64)->bool{n.verified_at.unwrap_or(n.created_at)<=at-NOTICE_MAX_AGE_MS}
fn annotate_late_notice(text:&str,created_at:i64,at:i64)->Option<String>{
 if at-created_at<NOTICE_MAX_AGE_MS || text.contains("【迟到通知】") { return None; }
 let delay_minutes=((at-created_at)/60_000).max(1);
 let created_label=chrono::DateTime::from_timestamp_millis(created_at)
  .map(|t|t.to_rfc3339_opts(chrono::SecondsFormat::Secs,true))
  .unwrap_or_else(||created_at.to_string());
 Some(format!("{text}\n【迟到通知】原事件产生于 {created_label}，本次补送已延迟约 {delay_minutes} 分钟，内容可能已过时；请先核对原对话当前最新状态再决定是否处理。"))
}
pub(super) fn subscription(r:&rusqlite::Row<'_>)->rusqlite::Result<Subscription>{Ok(Subscription{id:r.get(0)?,binding:Binding{receiver_sid:r.get(1)?,receiver_cwd:r.get(2)?,thread_id:r.get(3)?,generation:r.get(4)?,source_cwd:r.get(5)?,anchor_turn:r.get(6)?,mode:r.get(7)?,goal_key:r.get(8)?,expires_at:r.get(9)?},status:r.get(10)?,management_zone_id:r.get("management_zone_id")?,management_revision:r.get("management_revision")?,receiver_provider:r.get("receiver_provider")?})}
pub(super) fn notice(r:&rusqlite::Row<'_>)->rusqlite::Result<Notice>{Ok(Notice{id:r.get(0)?,subscription_id:r.get(1)?,turn_id:r.get(2)?,kind:r.get(3)?,source_state:r.get(4)?,request_id:r.get(5)?,text:r.get(6)?,status:r.get(7)?,created_at:r.get(8)?,native_message_id:r.get(9)?,offered_at:r.get("offered_at")?,claimed_at:r.get("claimed_at")?,confirmed_at:r.get("confirmed_at")?,verified_at:r.get("verified_at")?,delivered_via:r.get("delivered_via")?})}
fn identifier(parts:&[&str])->String{let bytes:Vec<_>=parts.iter().map(|s|s.as_bytes()).collect();length_prefixed_hash(&bytes)}
fn require_binding(c:&Connection,b:&Binding)->Result<(),String>{
 if !crate::claude_code::native_id(&b.receiver_sid)||b.thread_id.len()>256||b.anchor_turn.is_empty()||b.anchor_turn.len()>256||!matches!(b.mode.as_str(),"GOAL"|"TURN"|"TASK"|"PI")||b.expires_at<=now()||(!matches!(b.mode.as_str(),"TASK"|"PI")&&b.expires_at>now()+86_401_000)||b.mode=="GOAL"&&!b.goal_key.as_ref().is_some_and(|s|s.len()==64&&s.bytes().all(|c|c.is_ascii_hexdigit())){return Err("CLAUDE_NOTICE_BINDING_INVALID".into());}
 if let Some(owner)=super::management_zones::assigned_manager(c,&b.thread_id)?{if owner!=format!("claude_code:{}",b.receiver_sid){return Err("CLAUDE_NOTICE_MANAGED_BY_OTHER_SESSION".into());}}
 let root:String=c.query_row("SELECT cwd FROM claude_sessions WHERE session_id=?1",[&b.receiver_sid],|r|r.get(0)).map_err(db_error)?;
 if !crate::claude_code::same_root(&root,&b.receiver_cwd){return Err("CLAUDE_ROOT_CHANGED".into());}
 if let Some(native)=b.thread_id.strip_prefix("pi:"){
 let row:Option<(i64,String,String,String,String)>=c.query_row("SELECT t.generation,t.directory,t.parent_provider,t.parent_external_id,t.parent_cwd FROM pi_tasks t JOIN pi_directory_scopes d ON d.id=t.scope_id AND d.enabled=1 AND d.generation=t.scope_generation WHERE t.native_session_id=?1 AND t.file_verified=1",[native],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(db_error)?;
 let Some((generation,cwd,provider,parent,root))=row else{return Err("CLAUDE_NOTICE_SOURCE_CHANGED".into())};
 if b.mode!="PI"||generation!=b.generation||cwd!=b.source_cwd||provider!="CLAUDE_CODE"||parent!=b.receiver_sid||!crate::claude_code::same_root(&root,&b.receiver_cwd){return Err("CLAUDE_NOTICE_SOURCE_CHANGED".into());}return Ok(());
 }
 let w=super::codex_watch::chat_context(c,&b.thread_id)?;if !w.enabled||w.generation!=b.generation||w.cwd!=b.source_cwd||b.thread_id.starts_with("claude_code:"){return Err("CLAUDE_NOTICE_SOURCE_CHANGED".into());}Ok(())
}
fn notice_binding(c:&Connection,s:&Subscription,n:&Notice)->Result<(),String>{
 super::notice_batches::validate(c,&n.id)?;
 if s.receiver_provider!="CLAUDE_CODE"{return Err("CLAUDE_NOTICE_RECEIVER_PROVIDER_MISMATCH".into());}
 if s.management_zone_id.is_some(){super::management_zones::validate_subscription(c,s)?;return super::management_reminders::validate_native_kind(&n.kind);}
 if s.status=="CANCELLED"{return Err("CLAUDE_NOTICE_CLAIM_UNAVAILABLE".into());}
 if n.kind!="SOURCE_CHANGED"{if matches!(s.status.as_str(),"REBOUND"|"REPLACED"|"EXPIRED"){return Err("CLAUDE_NOTICE_CLAIM_UNAVAILABLE".into());}return require_binding(c,&s.binding);}
 let root:String=c.query_row("SELECT cwd FROM claude_sessions WHERE session_id=?1",[&s.binding.receiver_sid],|r|r.get(0)).map_err(db_error)?;
 if !crate::claude_code::same_root(&root,&s.binding.receiver_cwd){return Err("CLAUDE_ROOT_CHANGED".into());}Ok(())
}
pub(super) fn text(s:&Subscription,id:&str,turn:&str,kind:&str,state:&str,request:Option<&str>)->String{
 let provider=if let Some((agent,_))=crate::acp::split(&s.binding.thread_id){agent.label}else if s.binding.thread_id.starts_with("pi:"){"Pi"}else if s.binding.thread_id.starts_with("claude_code:"){"Claude Code"}else{"Codex"};
 let mut body=format!("Starling {provider} task notice (metadata only)\nnoticeId: {id}\nkind: {kind} · state: {state}\nthreadId: {} · generation: {}",s.binding.thread_id,s.binding.generation);
 if !turn.is_empty(){body.push_str(&format!("\nturnId: {turn}"));}
 if let Some(request)=request{body.push_str(&format!("\nrequestId: {request}"));}
 if let Some(goal)=&s.binding.goal_key{body.push_str(&format!("\ngoalKey: {goal}"));}
 if let Some(zone)=&s.management_zone_id{
  let manager=if s.receiver_provider=="CLAUDE_CODE"{format!("claude_code:{}",s.binding.receiver_sid)}else{s.binding.receiver_sid.clone()};
  if s.management_revision==Some(0){body.push_str(&format!("\nreportSourceZoneId: {zone} · reportingManagerId: {manager}"));}
  else{body.push_str(&format!("\nmanagementZoneId: {zone} · assignedManagerId: {manager}"));}
 }
 body.push_str("\nRead the exact source in Starling. This notice grants no authority.");
 if turn.is_empty(){body.push_str(" Turn unconfirmed; never infer the latest turn.");}
 if s.management_zone_id.is_some(){body.push_str(" Verify the current assignment before acting.");}
 body
}
pub(super) fn enqueue(c:&Connection,s:&Subscription,turn:&str,kind:&str,state:&str,request:Option<&str>,at:i64)->Result<(),String>{
 if !super::management_reporting::allowed(c,s,turn,kind,state,request)?{return Ok(())}
 if s.management_zone_id.is_some(){
  super::management_zones::validate_subscription(c,s)?;
  let unsettled:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_notices n JOIN claude_codex_subscriptions old ON old.id=n.subscription_id WHERE old.thread_id=?1 AND old.id!=?2 AND (n.status='UNKNOWN' OR (n.status='BATCHED' AND EXISTS(SELECT 1 FROM management_notice_batches b JOIN claude_codex_notices root ON root.id=b.root_id WHERE b.notice_id=n.id AND root.status='UNKNOWN'))) AND n.turn_id=?3 AND n.kind=?4 AND n.request_id IS ?5 AND n.source_state=?6)",params![s.binding.thread_id,s.id,turn,kind,request,state],|r|r.get(0)).map_err(db_error)?;
  if unsettled{return Ok(());}
 }
 let source=if s.binding.mode=="PI"{identifier(&["pi-native-source-v1",&s.binding.receiver_sid,&s.binding.receiver_cwd,&s.binding.thread_id])}else{s.id.clone()};let id=identifier(&["codex-notice-v1",&source,turn,kind,state,request.unwrap_or("")]);let mut body=text(s,&id,turn,kind,state,request);
 if s.management_zone_id.is_some(){let suffix=super::member_auto_continue::notice_suffix(c,&s.binding.thread_id,s.binding.generation,turn)?;if !suffix.is_empty(){body.push_str(&format!("\n{suffix}"));}}
 // A question's stable request identity survives recovery of a missing turn.
 // Never change text or repeat a native UNKNOWN/DELIVERED attempt.
 if kind=="QUESTION"&&request.is_some(){let exists:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_notices WHERE subscription_id=?1 AND kind='QUESTION' AND request_id=?2)",params![s.id,request],|r|r.get(0)).map_err(db_error)?;if exists{return Ok(())}}
 c.execute("INSERT OR IGNORE INTO claude_codex_notices(id,subscription_id,turn_id,kind,source_state,request_id,text,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![id,s.id,turn,kind,state,request,body,at]).map_err(db_error)?;
 let n=c.query_row("SELECT * FROM claude_codex_notices WHERE id=?1",[&id],notice).map_err(db_error)?;super::notice_batches::track(c,s,&n)?;Ok(())
}
pub(super) fn backlog_for_receiver(c:&Connection,sid:&str,cwd:&str)->Result<(Vec<Value>,i64),String>{
 let from="FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.receiver_provider='CLAUDE_CODE' AND s.receiver_sid=?1 AND s.receiver_cwd=?2 AND n.status='BACKLOG' AND (n.kind!='AWAITING_MANAGER' OR (s.status='ACTIVE' AND n.id IN(SELECT notice_id FROM management_reminder_evidence WHERE verified_at>=?3)))";
 let cutoff=now()-super::management_reminders::PROOF_LIFETIME;
 let total=c.query_row(&format!("SELECT count(*) {from}"),params![sid,cwd,cutoff],|r|r.get(0)).map_err(db_error)?;
 let mut q=c.prepare(&format!("SELECT n.id,s.thread_id,s.generation,n.turn_id,n.kind,n.source_state,n.request_id,n.created_at {from} ORDER BY n.created_at DESC,n.id DESC LIMIT 64")).map_err(db_error)?;
 let mut rows=q.query_map(params![sid,cwd,cutoff],backlog_item).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
 super::management_reminders::decorate_backlog(c,&mut rows)?;
 Ok((rows,total))
}
pub(super) fn backlog_for_zone(c:&Connection,zone:&str)->Result<Value,String>{
 let scope="FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.status='ACTIVE' AND s.receiver_provider='CLAUDE_CODE' AND (s.management_zone_id=?1 OR EXISTS(SELECT 1 FROM management_report_routes r WHERE r.subscription_id=s.id AND r.target_zone_id=?1)) AND (n.status='BACKLOG' OR (n.status='READY' AND COALESCE(n.verified_at,n.created_at)<=?2)) AND (n.kind!='AWAITING_MANAGER' OR n.id IN (SELECT notice_id FROM management_reminder_evidence WHERE verified_at>=?3))";
 let total:i64=c.query_row(&format!("SELECT count(*) {scope}"),params![zone,now()-NOTICE_MAX_AGE_MS,now()-super::management_reminders::PROOF_LIFETIME],|r|r.get(0)).map_err(db_error)?;
 let mut q=c.prepare(&format!("SELECT n.id,s.thread_id,s.generation,n.turn_id,n.kind,n.source_state,n.request_id,n.created_at {scope} ORDER BY CASE n.kind WHEN 'QUESTION' THEN 0 ELSE 1 END,n.created_at LIMIT 64")).map_err(db_error)?;
 let mut items=q.query_map(params![zone,now()-NOTICE_MAX_AGE_MS,now()-super::management_reminders::PROOF_LIFETIME],backlog_item).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
 super::management_reminders::decorate_backlog(c,&mut items)?;
 Ok(serde_json::json!({"total":total,"truncated":total>items.len() as i64,"items":items}))
}
pub(super) fn backlog_item(r:&rusqlite::Row<'_>)->rusqlite::Result<Value>{Ok(serde_json::json!({
 "status":"BACKLOG","noticeId":r.get::<_,String>(0)?,"threadId":r.get::<_,String>(1)?,"generation":r.get::<_,i64>(2)?,"turnId":r.get::<_,String>(3)?,
 "kind":r.get::<_,String>(4)?,"sourceState":r.get::<_,String>(5)?,"requestId":r.get::<_,Option<String>>(6)?,"createdAt":r.get::<_,i64>(7)?
}))}
impl RouterStore{
 pub fn register_codex_notice(&self,b:&Binding)->Result<Subscription,String>{self.with_connection(|c|{let mut normalized=b.clone();normalized.receiver_cwd=c.query_row("SELECT cwd FROM claude_sessions WHERE session_id=?1",[&b.receiver_sid],|r|r.get(0)).map_err(db_error)?;if !crate::claude_code::same_root(&normalized.receiver_cwd,&b.receiver_cwd){return Err("CLAUDE_ROOT_CHANGED".into());}let b=&normalized;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;require_binding(&tx,b)?;
  let report=tx.query_row("SELECT s.* FROM claude_codex_subscriptions s JOIN management_report_routes r ON r.subscription_id=s.id WHERE s.thread_id=?1 AND s.receiver_sid=?2 AND s.receiver_provider='CLAUDE_CODE' AND s.status='ACTIVE' ORDER BY s.created_at LIMIT 1",params![b.thread_id,b.receiver_sid],subscription).optional().map_err(db_error)?;
  if let Some(report)=report{super::management_zones::validate_subscription(&tx,&report)?;tx.commit().map_err(db_error)?;return Ok(report)}
  // Owner-managed membership already provides the notification route. Registering
  // the same manager must not create a second, unmanaged route beside it.
  if super::management_zones::assigned_manager(&tx,&b.thread_id)?.is_some(){
   let current=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE thread_id=?1 AND management_zone_id IS NOT NULL AND receiver_provider='CLAUDE_CODE' AND receiver_sid=?2 AND status='ACTIVE'",params![b.thread_id,b.receiver_sid],subscription).map_err(|_|"MANAGEMENT_ROUTE_CHANGED_REFRESH")?;
   super::management_zones::validate_subscription(&tx,&current)?;tx.commit().map_err(db_error)?;return Ok(current);
  }
  let id=identifier(&["codex-subscription-v1",&b.receiver_sid,&b.receiver_cwd,&b.thread_id,&b.generation.to_string(),&b.source_cwd,if matches!(b.mode.as_str(),"GOAL"|"TASK"|"PI"){""}else{&b.anchor_turn},&b.mode,b.goal_key.as_deref().unwrap_or("")]);
  if let Some(old)=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&id],subscription).optional().map_err(db_error)?{if matches!(old.status.as_str(),"ACTIVE")&&b.expires_at>old.binding.expires_at{tx.execute("UPDATE claude_codex_subscriptions SET expires_at=?2 WHERE id=?1",params![id,b.expires_at]).map_err(db_error)?;let mut renewed=old;renewed.binding.expires_at=b.expires_at;tx.commit().map_err(db_error)?;return Ok(renewed);}return Ok(old);}
  if b.mode=="TASK"{
   tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE status='READY' AND subscription_id IN(SELECT id FROM claude_codex_subscriptions WHERE receiver_sid=?1 AND receiver_cwd=?2 AND thread_id=?3 AND generation=?4 AND mode='GOAL' AND status='ACTIVE')",params![b.receiver_sid,b.receiver_cwd,b.thread_id,b.generation]).map_err(db_error)?;
   tx.execute("UPDATE claude_codex_subscriptions SET status='CANCELLED' WHERE receiver_sid=?1 AND receiver_cwd=?2 AND thread_id=?3 AND generation=?4 AND mode='GOAL' AND status='ACTIVE'",params![b.receiver_sid,b.receiver_cwd,b.thread_id,b.generation]).map_err(db_error)?;
  }
  let count:i64=tx.query_row("SELECT count(*) FROM claude_codex_subscriptions WHERE receiver_sid=?1 AND mode!='PI' AND status='ACTIVE' AND expires_at>?2",params![b.receiver_sid,now()],|r|r.get(0)).map_err(db_error)?;if b.mode!="PI"&&count>=128{return Err("CLAUDE_NOTICE_ACTIVE_LIMIT".into());}
  tx.execute("INSERT INTO claude_codex_subscriptions(id,receiver_sid,receiver_cwd,thread_id,generation,source_cwd,anchor_turn,mode,goal_key,expires_at,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",params![id,b.receiver_sid,b.receiver_cwd,b.thread_id,b.generation,b.source_cwd,b.anchor_turn,b.mode,b.goal_key,b.expires_at,now()]).map_err(db_error)?;let result=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&id],subscription).map_err(db_error)?;tx.commit().map_err(db_error)?;Ok(result)
 })}
 pub fn owner_delivery_notice(&self,source:&str,generation:i64,turn:&str,manager:&str,request:&str,blocked:bool)->Result<Value,String>{self.with_connection(|c|{
  let receiver=manager.strip_prefix("claude_code:").filter(|id|crate::claude_code::native_id(id)).ok_or("CLAUDE_NOTICE_TARGET_INVALID")?;
  let mut q=c.prepare("SELECT * FROM claude_codex_subscriptions WHERE thread_id=?1 AND generation=?2 AND receiver_sid=?3 AND receiver_provider='CLAUDE_CODE' AND mode='TASK' AND status='ACTIVE' AND expires_at>?4 LIMIT 1").map_err(db_error)?;
  let sub=q.query_row(params![source,generation,receiver,now()],subscription).optional().map_err(db_error)?.ok_or("CLAUDE_NOTICE_BINDING_REQUIRED")?;drop(q);
  if turn.is_empty()||turn.len()>256||uuid::Uuid::parse_str(request).is_err(){return Err("CLAUDE_NOTICE_TARGET_INVALID".into())}require_binding(c,&sub.binding)?;
  if sub.management_zone_id.is_some(){super::management_zones::validate_subscription(c,&sub)?;}
  let id=identifier(&["owner-delivery-notice-v1",&sub.id,request]);let state=if blocked{"BLOCKED_OWNER_REVIEW"}else{"DELIVERY_READY"};
  let mut body=text(&sub,&id,turn,"OWNER_DELIVERY",state,None);
  body.push_str(&format!("\nRemote MCP unavailable: use current-user local CLI: pwsh -NoProfile -File \"D:/apps/AI Work Router/app-control/control.ps1\" -Command ReadConversation -Compact -SessionId \"{source}\". This notice is not an instruction to install or resume."));
  let old:Option<(String,String)>=c.query_row("SELECT text,status FROM claude_codex_notices WHERE id=?1",[&id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
  if let Some((prior,_))=old{if prior!=body{return Err("CLAUDE_NOTICE_REPLAY_CONFLICT".into())}}
  else{let pending:i64=c.query_row("SELECT count(*) FROM claude_codex_notices WHERE subscription_id=?1 AND kind='OWNER_DELIVERY' AND status IN ('READY','UNKNOWN','OFFERED')",[&sub.id],|r|r.get(0)).map_err(db_error)?;if pending>=32{return Err("CLAUDE_NOTICE_PENDING_LIMIT".into())}
   c.execute("INSERT INTO claude_codex_notices(id,subscription_id,turn_id,kind,source_state,text,created_at) VALUES(?1,?2,?3,'OWNER_DELIVERY',?4,?5,?6)",params![id,sub.id,turn,state,body,now()]).map_err(db_error)?;}
  let status:String=c.query_row("SELECT status FROM claude_codex_notices WHERE id=?1",[&id],|r|r.get(0)).map_err(db_error)?;
  Ok(json!({"noticeId":id,"status":status,"receiverId":manager,"transport":"EXISTING_LOCAL_TASK_NOTICE","nativeDeliveryConfirmed":status=="DELIVERED","remoteMcpRequired":false}))
 })}
 pub fn owner_delivery_notice_receipt(&self,id:&str)->Result<Value,String>{self.with_connection(|c|{c.query_row("SELECT status,native_message_id FROM claude_codex_notices WHERE id=?1 AND kind='OWNER_DELIVERY'",[id],|r|{let status:String=r.get(0)?;Ok(json!({"noticeId":id,"status":status,"nativeMessageId":r.get::<_,Option<String>>(1)?,"nativeDeliveryConfirmed":status=="DELIVERED"}))}).map_err(db_error)})}
 pub fn codex_notice_sources(&self,thread:Option<&str>)->Result<Vec<Subscription>,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT * FROM claude_codex_subscriptions WHERE status='ACTIVE' AND mode!='PI' AND expires_at>?1 AND (?2 IS NULL OR thread_id=?2) ORDER BY created_at LIMIT 512").map_err(db_error)?;let rows=q.query_map(params![now(),thread],subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)})}
 /// Native ACP result only; preserves all exact subscription and source guards.
 pub fn notify_antigravity_event(&self,thread:&str,generation:i64,turn:&str,kind:&str,state:&str,request:Option<&str>,at:i64)->Result<(),String>{self.with_connection(|c|{
  let w=codex_watch::chat_context(c,thread)?;
  let valid:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM managed_conversations WHERE thread_id=?1 AND cwd=?2)",params![thread,w.cwd],|r|r.get(0)).map_err(db_error)?;
  if !valid||!w.enabled||w.generation!=generation{return Err("CLAUDE_NOTICE_SOURCE_CHANGED".into());}
  let mut q=c.prepare("SELECT * FROM claude_codex_subscriptions WHERE thread_id=?1 AND generation=?2 AND status='ACTIVE' AND expires_at>?3 AND created_at<=?4").map_err(db_error)?;
  let rows=q.query_map(params![thread,generation,now(),at],subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  for sub in rows{if sub.binding.source_cwd!=w.cwd{continue;}
   if sub.management_zone_id.is_some(){super::management_zones::validate_subscription(c,&sub)?;}else{require_binding(c,&sub.binding)?;}
   if sub.binding.mode!="TASK"&&sub.binding.anchor_turn!=turn{continue;}
   enqueue(c,&sub,turn,kind,state,request,at)?;
   if state=="WORKER_EXITED"{
    if let Some(zone_id)=sub.management_zone_id.as_deref(){
     let mut visited=std::collections::HashSet::new();
     let mut current_zone=zone_id.to_owned();
     let escalated_turn=format!("worker-exited:{thread}:{turn}");
     while visited.insert(current_zone.clone()){
      let manager:Option<String>=c.query_row("SELECT manager_id FROM management_zones WHERE id=?1",[&current_zone],|r|r.get(0)).optional().map_err(db_error)?.flatten();
      let Some(manager_id)=manager else{break;};
      let manager_down:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM watch_replies WHERE thread_id=?1 AND status='UNKNOWN' AND error_code='ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED') OR EXISTS(SELECT 1 FROM codex_watches WHERE thread_id=?1 AND error_code='ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED')",[&manager_id],|r|r.get(0)).map_err(db_error)?;
      if !manager_down{break;}
      let mut pq=c.prepare("SELECT s.*,r.target_zone_id FROM claude_codex_subscriptions s JOIN management_report_routes r ON r.subscription_id=s.id WHERE r.source_zone_id=?1 AND s.status='ACTIVE' AND s.expires_at>?2").map_err(db_error)?;
      let parents=pq.query_map(params![&current_zone,now()],|r|Ok((subscription(r)?,r.get::<_,String>("target_zone_id")?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(pq);
      let mut next_zone=None;
      for(parent_sub,target_zone)in parents{
       if super::management_zones::validate_subscription(c,&parent_sub).is_ok(){
        let _=enqueue(c,&parent_sub,&escalated_turn,"TURN_FAILURE","WORKER_EXITED",None,at);
        if next_zone.is_none(){next_zone=Some(target_zone);}
       }
      }
      if let Some(nz)=next_zone{current_zone=nz;}else{break;}
     }
    }
   }
   if kind=="TURN_RESULT" && sub.binding.mode=="TURN" {c.execute("UPDATE claude_codex_subscriptions SET status='DONE' WHERE id=?1",[&sub.id]).map_err(db_error)?;}
  }Ok(())
 })}
 /// Recover only a proven original ACP terminal receipt. UNKNOWN is never completion.
 pub fn observe_antigravity_notices(&self)->Result<(),String>{
  let rows=self.with_connection(|c|{
   let mut q=c.prepare(AGY_NOTICE_BACKFILL_SQL).map_err(db_error)?;
   let rows=q.query_map([now()],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,i64>(4)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)
  })?;
  for(thread,generation,snapshot,id,at)in rows{let v:Value=serde_json::from_str(&snapshot).map_err(|_|"CLAUDE_NOTICE_SOURCE_CHANGED")?;let state=v["state"].as_str().unwrap_or("");if matches!(state,"RESULT_READY"|"INTERRUPTED"){self.notify_antigravity_event(&thread,generation,&format!("managed:acp-agent:{id}"),"TURN_RESULT",state,None,at)?;}}
  Ok(())
 }
 pub fn observe_codex_notices(&self,thread:&str,generation:i64,cwd:&str,turn:&str,turn_state:&str,goal_key:Option<&str>,goal_state:Option<&str>,questions:&[Question])->Result<(),String>{self.with_connection(|c|{
  let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let w=super::codex_watch::chat_context(&tx,thread)?;if !w.enabled||w.generation!=generation||w.cwd!=cwd{return Err("CLAUDE_NOTICE_SOURCE_CHANGED".into());}
  let mut q=tx.prepare("SELECT * FROM claude_codex_subscriptions WHERE thread_id=?1 AND status='ACTIVE' AND expires_at>?2").map_err(db_error)?;let sources=q.query_map(params![thread,now()],subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  for s in sources{let b=&s.binding;if b.generation!=generation||b.source_cwd!=cwd{enqueue(&tx,&s,&b.anchor_turn,"SOURCE_CHANGED","SOURCE_REBOUND",None,now())?;tx.execute("UPDATE claude_codex_subscriptions SET status='REBOUND' WHERE id=?1",[&s.id]).map_err(db_error)?;continue;}
   if turn_state=="unknown"&&tx.query_row("SELECT EXISTS(SELECT 1 FROM management_report_routes WHERE subscription_id=?1)",[&s.id],|r|r.get::<_,bool>(0)).map_err(db_error)?{enqueue(&tx,&s,turn,"TURN_RESULT","UNKNOWN",None,now())?;}
   if b.mode=="GOAL"&&b.goal_key.as_deref()!=goal_key{if goal_key.is_some()||goal_state==Some("missing"){enqueue(&tx,&s,&b.anchor_turn,"SOURCE_CHANGED",if goal_key.is_some(){"GOAL_CHANGED"}else{"GOAL_REMOVED"},None,now())?;tx.execute("UPDATE claude_codex_subscriptions SET status='REPLACED' WHERE id=?1",[&s.id]).map_err(db_error)?;}continue;}
   for question in questions.iter().filter(|q|b.mode=="TASK"||b.mode=="GOAL"&&!q.turn_id.is_empty()||q.turn_id==b.anchor_turn){enqueue(&tx,&s,&question.turn_id,"QUESTION","ACTION_REQUIRED",Some(&question.request_id),now())?;}
   if b.mode=="GOAL"{tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE subscription_id=?1 AND kind='GOAL_STATUS' AND status='READY' AND source_state IN ('blocked','paused','usageLimited') AND source_state!=?2",params![s.id,goal_state]).map_err(db_error)?;}
   for question in questions {
    tx.execute("UPDATE claude_codex_notices SET verified_at=?3,status=CASE WHEN status='BACKLOG' AND claimed_at IS NULL AND native_message_id IS NULL AND NOT EXISTS(SELECT 1 FROM claude_codex_notice_claims claim WHERE claim.notice_id=claude_codex_notices.id) THEN 'READY' ELSE status END WHERE subscription_id=?1 AND kind='QUESTION' AND request_id=?2",params![s.id,question.request_id,now()]).map_err(db_error)?;
   }
   let pending:Vec<String>=questions.iter().map(|q|q.request_id.clone()).collect();let mut old=tx.prepare("SELECT id,request_id FROM claude_codex_notices WHERE subscription_id=?1 AND kind='QUESTION' AND status='READY'").map_err(db_error)?;let rows=old.query_map([&s.id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(old);for(id,request)in rows{if !pending.contains(&request){tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE id=?1",[id]).map_err(db_error)?;}}
   if b.mode=="GOAL"&&matches!(turn_state,"failed"|"interrupted"){enqueue(&tx,&s,turn,"TURN_FAILURE",turn_state,None,now())?;}
   if b.mode=="GOAL"&&questions.is_empty(){if let Some(state @ ("blocked"|"paused"|"usageLimited"|"complete"|"completed"))=goal_state{enqueue(&tx,&s,turn,"GOAL_STATUS",state,None,now())?;if matches!(state,"complete"|"completed"){tx.execute("UPDATE claude_codex_subscriptions SET status='DONE' WHERE id=?1",[&s.id]).map_err(db_error)?;}}}
   else if (b.mode=="TASK"||turn==b.anchor_turn)&&matches!(turn_state,"completed"|"failed"|"interrupted"){enqueue(&tx,&s,turn,"TURN_RESULT",turn_state,None,now())?;if b.mode!="TASK"{tx.execute("UPDATE claude_codex_subscriptions SET status='DONE' WHERE id=?1",[&s.id]).map_err(db_error)?;}}
  }tx.commit().map_err(db_error)
 })}
 /// Explicitly delegated Pi tasks use their reviewed native parent, never titles.
 /// Publish a verified native round even when a newer input already owns the task snapshot.
 pub fn notify_pi_terminal(&self,key:&str,receipt:&str,state:&str,completed_at:Option<i64>)->Result<(),String>{
  let t=self.pi_task(key)?;if !t.file_verified{return Ok(());}let Some(native)=t.native_session_id.as_ref()else{return Ok(())};
  let managed=format!("pi:{native}");if self.management_has_source(&managed)?{return self.publish_management_event(&managed,t.generation,receipt,"PI_RESULT",state,None,completed_at.unwrap_or(t.updated_at));}
  if t.parent.provider!="CLAUDE_CODE"{return Ok(());}
  if !matches!(state,"RESULT_READY"|"FAILED"|"PARTIAL"|"CANCELLED")||receipt.is_empty()||receipt.len()>128||!receipt.bytes().all(|b|b.is_ascii_alphanumeric()||b"_-".contains(&b)){return Err("PI_NOTICE_RESULT_INVALID".into());}
  let at=completed_at.unwrap_or(t.updated_at);let activation=self.with_connection(|c|c.query_row("SELECT applied_at FROM router_feature_migrations WHERE key='claude-notice-claims-v2'",[],|r|r.get::<_,i64>(0)).map_err(db_error))?;if at<activation{return Ok(());}
  let b=Binding{receiver_sid:t.parent.external_id,receiver_cwd:t.parent.cwd,thread_id:format!("pi:{native}"),generation:t.generation,source_cwd:t.directory,anchor_turn:"pi-delegation".into(),mode:"PI".into(),goal_key:None,expires_at:253402300799000};let source=self.register_codex_notice(&b)?;if source.status!="ACTIVE"{return Ok(());}
  self.with_connection(|c|{require_binding(c,&source.binding)?;enqueue(c,&source,receipt,"PI_RESULT",state,None,at)})
 }
 pub fn observe_pi_manager_notices(&self)->Result<(),String>{self.observe_pi_notices(None,false)}
 pub fn observe_pi_current_task(&self,key:&str)->Result<(),String>{let task=self.pi_task(key)?;let Some(native)=task.native_session_id else{return Ok(())};self.observe_pi_notices(Some(&format!("pi:{native}")),false)}
 pub fn observe_pi_manager_notice_target(&self,target:Option<&str>)->Result<(),String>{self.observe_pi_notices(target,true)}
 fn observe_pi_notices(&self,target:Option<&str>,historical:bool)->Result<(),String>{
  let activation=self.with_connection(|c|c.query_row("SELECT applied_at FROM router_feature_migrations WHERE key='claude-notice-claims-v2'",[],|r|r.get::<_,i64>(0)).map_err(db_error))?;
  let tasks=if let Some(target)=target{vec![self.pi_task(target)?]}else{self.pi_notice_tasks()?};
  for t in tasks{if t.native_session_id.as_deref().is_some_and(|id|self.management_has_source(&format!("pi:{id}")).unwrap_or(true)){continue;}if t.parent.provider!="CLAUDE_CODE"||!t.file_verified{continue;}let Some(native)=t.native_session_id.as_ref()else{continue};if target.is_some_and(|id|id!=format!("pi:{native}")){continue;}
   let b=Binding{receiver_sid:t.parent.external_id.clone(),receiver_cwd:t.parent.cwd.clone(),thread_id:format!("pi:{native}"),generation:t.generation,source_cwd:t.directory.clone(),anchor_turn:"pi-delegation".into(),mode:"PI".into(),goal_key:None,expires_at:253402300799000};
   let Ok(sub)=self.register_codex_notice(&b)else{continue};if sub.status!="ACTIVE"{continue;}
   for q in self.pi_owner_questions(&t.id)?{if !historical&&q["observedAt"].as_i64().unwrap_or(0)<activation{continue;}if let Some(request)=q["requestId"].as_str(){let epoch=t.runtime_epoch.as_deref().unwrap_or("none");self.with_connection(|c|enqueue(c,&sub,epoch,"PI_QUESTION","NATIVE_UI_UNAVAILABLE",Some(request),q["observedAt"].as_i64().unwrap_or(t.updated_at)))?;}}
   let native_time=t.result.as_ref().and_then(|r|r["completedAt"].as_i64()).or_else(||t.result.as_ref().and_then(|r|r["lastAssistant"]["timestamp"].as_str()).and_then(|stamp|self.with_connection(|c|c.query_row("SELECT CAST((julianday(?1)-2440587.5)*86400000 AS INTEGER)",[stamp],|r|r.get::<_,Option<i64>>(0)).map_err(db_error)).ok().flatten())).unwrap_or(t.updated_at);
   if !historical&&native_time<activation{continue;}
   let result=t.result.as_ref();let receipt=result.and_then(|v|v["nativeTerminalReceiptId"].as_str());
   if !matches!(t.state.as_str(),"RESULT_READY"|"WAITING_DECISION"|"FAILED"|"CANCELLED"|"PARTIAL"){continue;}
   let anchor=receipt.map(str::to_owned).unwrap_or_else(||format!("{}:{}",t.runtime_epoch.as_deref().unwrap_or("none"),&identifier(&[t.error_code.as_deref().unwrap_or(&t.state)])));
   self.with_connection(|c|{require_binding(c,&b)?;enqueue(c,&sub,&anchor,if t.state=="WAITING_DECISION"{"QUESTION"}else{"PI_RESULT"},&t.state,None,t.updated_at)})?;
  }Ok(())
 }
 pub fn undelivered_manager_questions(&self)->Result<Vec<Value>,String>{self.with_connection(|c|{
 let mut q=c.prepare("SELECT n.id,s.thread_id,s.receiver_sid,n.request_id,n.question_summary,n.created_at,n.status,s.management_zone_id,n.verified_at,COALESCE((SELECT w.label FROM codex_watches w WHERE w.thread_id=s.thread_id),s.thread_id),s.receiver_provider FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.status='ACTIVE' AND s.receiver_provider NOT IN ('CODEX','PI') AND s.management_zone_id IS NOT NULL AND n.kind IN ('QUESTION','PI_QUESTION') AND n.status IN ('READY','BACKLOG','UNKNOWN') AND (n.verified_at>?1 OR n.status IN ('BACKLOG','UNKNOWN')) ORDER BY n.created_at LIMIT 128").map_err(db_error)?;
 let rows=q.query_map([now()-3*60*1000],|r|Ok(serde_json::json!({"noticeId":r.get::<_,String>(0)?,"threadId":r.get::<_,String>(1)?,"receiverId":if r.get::<_,String>(10)?=="CLAUDE_CODE"{format!("claude_code:{}",r.get::<_,String>(2)?)}else{r.get::<_,String>(2)?},"requestId":r.get::<_,Option<String>>(3)?,"summary":r.get::<_,Option<String>>(4)?,"createdAt":r.get::<_,i64>(5)?,"status":r.get::<_,String>(6)?,"zoneId":r.get::<_,String>(7)?,"verifiedAt":r.get::<_,Option<i64>>(8)?,"threadLabel":r.get::<_,String>(9)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)
 })}
 pub fn undelivered_manager_events(&self)->Result<Vec<Value>,String>{self.with_connection(|c|{
  let mut q=c.prepare("SELECT n.id,s.thread_id,s.receiver_sid,n.created_at,n.status,s.management_zone_id,n.kind,s.receiver_provider,n.turn_id,n.offer_count,r.target_zone_id FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id LEFT JOIN management_report_routes r ON r.subscription_id=s.id WHERE s.status='ACTIVE' AND (s.receiver_provider NOT IN ('CLAUDE_CODE','CODEX','PI') OR (s.receiver_provider='CLAUDE_CODE' AND ((r.subscription_id IS NOT NULL AND n.created_at<=?1-60000) OR NOT EXISTS(SELECT 1 FROM claude_sessions cs JOIN claude_connections a ON a.id=cs.connection_id WHERE cs.session_id=s.receiver_sid AND cs.lease_until>?1 AND a.revoked_at IS NULL AND a.expires_at>?1)))) AND s.expires_at>?1 AND s.management_zone_id IS NOT NULL AND n.kind NOT IN ('QUESTION','PI_QUESTION') AND n.status IN ('READY','BACKLOG','UNKNOWN') ORDER BY n.created_at LIMIT 128").map_err(db_error)?;
  let at=now();let mut rows=q.query_map([at],|r|Ok(serde_json::json!({"noticeId":r.get::<_,String>(0)?,"threadId":r.get::<_,String>(1)?,"threadLabel":r.get::<_,String>(1)?,"receiverId":if r.get::<_,String>(7)?=="CLAUDE_CODE"{format!("claude_code:{}",r.get::<_,String>(2)?)}else{r.get::<_,String>(2)?},"createdAt":r.get::<_,i64>(3)?,"status":r.get::<_,String>(4)?,"zoneId":r.get::<_,String>(5)?,"noticeKind":r.get::<_,String>(6)?,"turnId":r.get::<_,String>(8)?,"offerCount":r.get::<_,i64>(9)?,"targetZoneId":r.get::<_,Option<String>>(10)?,"summary":format!("{} 通知尚未确认送达，请核对原对话",r.get::<_,String>(6)?)}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
  let mut health=std::collections::HashMap::new();
  for row in &mut rows {
    let Some(sid)=row["receiverId"].as_str().and_then(|v|v.strip_prefix("claude_code:")) else{continue};
    if !health.contains_key(sid){health.insert(sid.to_owned(),receiver_health(c,sid,at)?.0);}
    let blocker=if row["status"]=="UNKNOWN" {"NATIVE_RECEIPT_UNKNOWN"}
      else if let Some(code)=health[sid]{code}
      else if row["offerCount"].as_i64().unwrap_or(0)>=REPORT_OFFER_LIMIT {"CLAUDE_NOTICE_OFFER_EXHAUSTED"}
      else {"CLAUDE_NOTICE_UNCLAIMED"};
    row["blocker"]=json!(blocker);
  }
  Ok(rows)
 })}
 pub fn reconcile_answered_notice_question(&self,thread:&str,generation:i64,request:&str)->Result<(),String>{self.with_connection(|c|{
 let w=codex_watch::chat_context(c,thread)?;if !w.enabled||w.generation!=generation{return Err("CLAUDE_NOTICE_SOURCE_CHANGED".into())}
 c.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE kind='QUESTION' AND request_id=?3 AND status IN ('READY','BACKLOG') AND claimed_at IS NULL AND native_message_id IS NULL AND subscription_id IN(SELECT id FROM claude_codex_subscriptions WHERE thread_id=?1 AND generation=?2) AND NOT EXISTS(SELECT 1 FROM claude_codex_notice_claims cl WHERE cl.notice_id=claude_codex_notices.id)",params![thread,generation,request]).map_err(db_error)?;Ok(())
 })}
 pub fn notice_question_summary(&self,thread:&str,generation:i64,request:&str,summary:&str)->Result<(),String>{self.with_connection(|c|{
 let summary:String=summary.chars().filter(|c|!c.is_control()).take(240).collect();
 c.execute("UPDATE claude_codex_notices SET question_summary=?4 WHERE kind='QUESTION' AND request_id=?3 AND subscription_id IN(SELECT id FROM claude_codex_subscriptions WHERE thread_id=?1 AND generation=?2 AND status='ACTIVE')",params![thread,generation,request,summary]).map_err(db_error)?;Ok(())
 })}
 pub fn codex_notice_auth(&self,token:&str,p:&Command)->Result<(),String>{self.with_connection(|c|{
  // The authenticated native publisher's cwd is a working directory, not its
  // registered session root. Desktop can reload a plugin while cwd is elsewhere.
  // Receiver routing always uses claude_sessions.cwd; subscription validation
  // still pins that exact root, source generation and original receiver.
  super::claude_manual::verify_publisher(c,token,&p.session_id,&p.instance_id,&p.cwd)?;
  let cwd:String=c.query_row("SELECT cwd FROM claude_sessions WHERE session_id=?1",[&p.session_id],|r|r.get(0)).map_err(db_error)?;
  if crate::claude_code::root_key(&cwd).is_none(){return Err("CLAUDE_ROOT_UNAVAILABLE".into());}Ok(())
 })}
 pub fn codex_notice_sync(&self,token:&str,p:&Command)->Result<Value,String>{self.codex_notice_auth(token,p)?;
 if p.exclude_notice_ids.as_ref().is_some_and(|ids|ids.len()>16||ids.iter().any(|id|id.len()!=64||!id.bytes().all(|b|b.is_ascii_hexdigit()))){return Err("CLAUDE_NOTICE_RECEIPT_INVALID".into());}
 let excluded=serde_json::to_string(&p.exclude_notice_ids.clone().unwrap_or_default()).map_err(|_|"CLAUDE_NOTICE_RECEIPT_INVALID")?;let receiver_root=self.claude_session(&p.session_id)?.cwd;self.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
  super::claude_manual::verify_publisher(&tx,token,&p.session_id,&p.instance_id,&p.cwd)?;
  super::notice_batches::prepare(&tx,"CLAUDE_CODE",&p.session_id,&receiver_root,now())?;
  if p.action=="OFFER" {
   let mut q=tx.prepare(CLAUDE_NOTICE_BACKLOG_SQL).map_err(db_error)?;
   let rows=q.query_map(params![p.session_id,receiver_root],notice).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
   for n in rows { let s=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],subscription).map_err(db_error)?;if notice_binding(&tx,&s,&n).is_ok(){tx.execute("UPDATE claude_codex_notices SET status='READY',verified_at=?2 WHERE id=?1 AND status='BACKLOG'",params![n.id,now()]).map_err(db_error)?;} }
  }
  if matches!(p.action.as_str(),"STATUS"|"OFFER"|"SYNC"){
   let mut q=tx.prepare("SELECT * FROM claude_codex_subscriptions WHERE receiver_sid=?1 AND receiver_cwd=?2 AND status='ACTIVE' AND expires_at<=?3").map_err(db_error)?;
   let expired=q.query_map(params![p.session_id,receiver_root,now()],subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
   for s in expired{enqueue(&tx,&s,&s.binding.anchor_turn,"SOURCE_CHANGED","SUBSCRIPTION_EXPIRED",None,now())?;tx.execute("UPDATE claude_codex_subscriptions SET status='EXPIRED' WHERE id=?1",[&s.id]).map_err(db_error)?;}
  }
  if p.action=="RELEASE_PREPARED"{
   let id=p.notice_id.as_deref().ok_or("CLAUDE_NOTICE_RECEIPT_INVALID")?;
   let n=tx.query_row("SELECT n.* FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE n.id=?1 AND s.receiver_sid=?2 AND s.receiver_cwd=?3",params![id,p.session_id,receiver_root],notice).map_err(db_error)?;
   let source=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],subscription).map_err(db_error)?;
   if n.status!="UNKNOWN"||n.native_message_id.is_some()||(!is_stale_notice(&n,now())&&notice_binding(&tx,&source,&n).is_ok()){return Err("CLAUDE_NOTICE_RELEASE_UNAVAILABLE".into());}
   let matches:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_notice_claims WHERE notice_id=?1 AND claim_id=?2 AND proof_nonce IS ?3 AND released_at IS NULL)",params![id,p.claim_id,p.proof_nonce],|r|r.get(0)).map_err(db_error)?;
   if !matches{return Err("CLAUDE_NOTICE_RELEASE_UNAVAILABLE".into());}
   tx.execute("UPDATE claude_codex_notice_claims SET released_at=?2 WHERE notice_id=?1",params![id,now()]).map_err(db_error)?;
   tx.execute("UPDATE claude_codex_notices SET status=?2 WHERE id=?1 AND status='UNKNOWN'",params![id,if is_stale_notice(&n,now()){"BACKLOG"}else{"READY"}]).map_err(db_error)?;
   tx.commit().map_err(db_error)?;return Ok(serde_json::json!({"accepted":true,"disposition":"NO_NATIVE_ATTEMPT_OLD_ROUTE"}));
  }
  if matches!(p.action.as_str(),"STATUS"|"OFFER"|"SYNC"){
   tx.execute("UPDATE claude_codex_notices SET status='BACKLOG' WHERE status='READY' AND COALESCE(verified_at,created_at)<=?3 AND subscription_id IN (SELECT id FROM claude_codex_subscriptions WHERE receiver_provider='CLAUDE_CODE' AND receiver_sid=?1 AND receiver_cwd=?2)",params![p.session_id,receiver_root,now()-NOTICE_MAX_AGE_MS]).map_err(db_error)?;
  }
  if p.action=="CLAIM"{
   let id=p.notice_id.as_deref().ok_or("CLAUDE_NOTICE_RECEIPT_INVALID")?;let claim=p.claim_id.as_deref().filter(|s|crate::claude_code::native_id(s)).ok_or("CLAUDE_NOTICE_CLAIM_INVALID")?;
   let n=tx.query_row("SELECT n.* FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE n.id=?1 AND s.receiver_sid=?2 AND s.receiver_cwd=?3 AND n.status IN ('READY','UNKNOWN')",params![id,p.session_id,receiver_root],notice).optional().map_err(db_error)?.ok_or("CLAUDE_NOTICE_CLAIM_UNAVAILABLE")?;
   // An old prepared retry is also fenced. Keep UNKNOWN untouched so a
   // native receipt can still reconcile an attempt that already took place.
   if is_stale_notice(&n,now()){return Err("CLAUDE_NOTICE_CLAIM_UNAVAILABLE".into());}
   let source=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],subscription).map_err(db_error)?;notice_binding(&tx,&source,&n)?;super::notice_batches::require_idle(&tx,id)?;
   let channel=p.delivery_channel.as_deref().unwrap_or("PROMPT");if !matches!(channel,"PROMPT"|"INLINE_OR_PROMPT")||channel=="INLINE_OR_PROMPT"&&!p.proof_nonce.as_deref().is_some_and(crate::claude_code::native_id){return Err("CLAUDE_NOTICE_CLAIM_INVALID".into());}
   let old_claim:Option<(String,String,Option<String>,Option<i64>)>=tx.query_row("SELECT claim_id,delivery_channel,proof_nonce,released_at FROM claude_codex_notice_claims WHERE notice_id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(db_error)?;
   if n.status=="UNKNOWN"&&!old_claim.as_ref().is_some_and(|(old,mode,nonce,released)|old==claim&&mode==channel&&nonce.as_deref()==p.proof_nonce.as_deref()&&released.is_none()){return Err("CLAUDE_NOTICE_CLAIM_UNAVAILABLE".into());}
   if n.status=="READY"{tx.execute("INSERT INTO claude_codex_notice_claims(notice_id,claim_id,delivery_channel,proof_nonce) VALUES(?1,?2,?3,?4)",params![id,claim,channel,p.proof_nonce]).map_err(db_error)?;}
   tx.execute("UPDATE claude_codex_notices SET status='UNKNOWN',claimed_at=COALESCE(claimed_at,?2) WHERE id=?1 AND status='READY'",params![id,now()]).map_err(db_error)?;tx.commit().map_err(db_error)?;return Ok(serde_json::json!({"accepted":true,"noticeId":id}));
  }
  if p.action=="ACK"{let id=p.notice_id.as_deref().ok_or("CLAUDE_NOTICE_RECEIPT_INVALID")?;let message=p.message_id.as_deref().filter(|id|crate::claude_code::native_id(id)).ok_or("CLAUDE_NOTICE_RECEIPT_INVALID")?;let row:Option<(String,String)>=tx.query_row("SELECT n.status,COALESCE(n.native_message_id,'') FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE n.id=?1 AND s.receiver_sid=?2 AND s.receiver_cwd=?3",params![id,p.session_id,receiver_root],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;let Some((status,old))=row else{return Err("CLAUDE_NOTICE_RECEIPT_INVALID".into())};if !matches!(status.as_str(),"UNKNOWN"|"DELIVERED")||!old.is_empty()&&old!=message{return Err("CLAUDE_NOTICE_RECEIPT_CONFLICT".into());}let via=p.delivery_channel.as_deref().unwrap_or("PROMPT");if !matches!(via,"PROMPT"|"INLINE_TOOL_RESULT"){return Err("CLAUDE_NOTICE_RECEIPT_INVALID".into());}
   if via=="INLINE_TOOL_RESULT"{let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_notice_claims WHERE notice_id=?1 AND delivery_channel='INLINE_OR_PROMPT' AND proof_nonce=?2 AND released_at IS NULL)",params![id,p.proof_nonce],|r|r.get(0)).map_err(db_error)?;if !valid{return Err("CLAUDE_NOTICE_RECEIPT_INVALID".into());}}
   tx.execute("UPDATE claude_codex_notices SET status='DELIVERED',native_message_id=?2,confirmed_at=COALESCE(confirmed_at,?3),delivered_via=?4 WHERE id=?1",params![id,message,now(),via]).map_err(db_error)?;super::notice_batches::settle(&tx,id)?;tx.commit().map_err(db_error)?;return Ok(serde_json::json!({"accepted":true}));}
  if !matches!(p.action.as_str(),"SYNC"|"STATUS"|"OFFER"){return Err("CLAUDE_NOTICE_ACTION_INVALID".into());}
  let mut q=tx.prepare("SELECT * FROM claude_codex_subscriptions WHERE receiver_sid=?1 AND receiver_cwd=?2 AND (expires_at>?3 OR status!='ACTIVE') ORDER BY created_at DESC LIMIT 128").map_err(db_error)?;let sources=q.query_map(params![p.session_id,receiver_root,now()],subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  let mut q=tx.prepare("SELECT n.id,n.native_message_id FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.receiver_sid=?1 AND s.receiver_cwd=?2 AND n.status IN ('DELIVERED','OBSOLETE','BACKLOG','BATCHED') ORDER BY n.created_at DESC LIMIT 128").map_err(db_error)?;let settled=q.query_map(params![p.session_id,receiver_root],|r|Ok(serde_json::json!({"id":r.get::<_,String>(0)?,"messageId":r.get::<_,Option<String>>(1)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  if p.action=="STATUS"{
   let (backlog,total)=backlog_for_receiver(&tx,&p.session_id,&receiver_root)?;
   tx.commit().map_err(db_error)?;
   return Ok(serde_json::json!({"subscriptions":sources,"notice":null,"settled":settled,"backlog":backlog,"backlogTotal":total}));
  }
  let mut selected=None;
  // A lost poll response can retry the same unclaimed upward report after 5s
  // and 30s. Filter before LIMIT so failed reports cannot starve later work.
  let mut q=tx.prepare("SELECT n.* FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id
    WHERE s.receiver_sid=?1 AND s.receiver_cwd=?2 AND (s.expires_at>?3 OR n.kind='SOURCE_CHANGED')
    AND n.status='READY' AND NOT EXISTS(SELECT 1 FROM management_notice_pending pending WHERE pending.notice_id=n.id) AND NOT EXISTS(SELECT 1 FROM json_each(?5) WHERE value=n.id)
    AND (?4='OFFER' OR s.mode IN ('GOAL','TURN'))
    AND (s.management_revision IS NOT 0 OR n.kind!='TURN_RESULT' OR
      (n.offer_count<?6 AND (n.last_offer_at IS NULL OR n.last_offer_at<=?3-CASE WHEN n.offer_count=1 THEN 5000 ELSE 30000 END)
       AND n.claimed_at IS NULL AND n.native_message_id IS NULL
       AND NOT EXISTS(SELECT 1 FROM claude_codex_notice_claims cl WHERE cl.notice_id=n.id)))
    ORDER BY CASE n.kind WHEN 'QUESTION' THEN 0 WHEN 'PI_QUESTION' THEN 0 ELSE 1 END,n.created_at LIMIT 32").map_err(db_error)?;
  let rows=q.query_map(params![p.session_id,receiver_root,now(),p.action,excluded,REPORT_OFFER_LIMIT],notice).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
  for mut n in rows{
   let source=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],subscription).optional().map_err(db_error)?;
   let Some(s)=source.as_ref()else{continue};if notice_binding(&tx,s,&n).is_err(){continue;}
   if p.action=="OFFER"{
    let report=s.management_revision==Some(0)&&n.kind=="TURN_RESULT";
    if report && p.exclude_notice_ids.as_ref().is_some_and(|ids|ids.len()>=8){continue;}
    let offer_at=now();
    if n.claimed_at.is_none() && n.native_message_id.is_none() {
     if let Some(annotated)=annotate_late_notice(&n.text,n.created_at,offer_at) {
      let updated=tx.execute("UPDATE claude_codex_notices SET text=?2 WHERE id=?1 AND status='READY' AND claimed_at IS NULL AND native_message_id IS NULL",params![n.id,&annotated]).map_err(db_error)?;
      if updated>0 { n.text=annotated; }
     }
    }
    tx.execute("UPDATE claude_codex_notices SET offered_at=COALESCE(offered_at,?2),last_offer_at=?2,
        offer_count=offer_count+?3 WHERE id=?1",params![n.id,offer_at,report]).map_err(db_error)?;
    selected=Some(n);break;
   }
   if tx.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE id=?1 AND status='READY'",[&n.id]).map_err(db_error)?==1{n.status="UNKNOWN".into();selected=Some(n);break;}
  }
  let invalidated={let mut query=tx.prepare("SELECT n.id FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.receiver_sid=?1 AND s.receiver_cwd=?2 AND n.status='UNKNOWN' AND (s.status IN ('CANCELLED','REBOUND','REPLACED','EXPIRED') OR COALESCE(n.verified_at,n.created_at)<=?3) ORDER BY n.created_at LIMIT 128").map_err(db_error)?;
  let rows=query.query_map(params![p.session_id,receiver_root,now()-NOTICE_MAX_AGE_MS],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;rows};
  tx.commit().map_err(db_error)?;Ok(serde_json::json!({"subscriptions":sources,"notice":selected,"settled":settled,"inlineNoticeProtocol":1,"invalidatedNoticeIds":invalidated}))
 })}
 pub fn cancel_codex_notice(&self,token:&str,p:&Command)->Result<(),String>{self.codex_notice_auth(token,p)?;let receiver_root=self.claude_session(&p.session_id)?.cwd;self.with_connection(|c|{c.execute("UPDATE claude_codex_subscriptions SET status='CANCELLED' WHERE receiver_sid=?1 AND receiver_cwd=?2 AND ((?5 IS NOT NULL AND id=?5) OR (?5 IS NULL AND thread_id=?3 AND anchor_turn=?4))",params![p.session_id,receiver_root,p.thread_id,p.turn_id,p.subscription_id]).map_err(db_error)?;Ok(())})}
 pub fn pending_codex_native_receipts(&self)->Result<Vec<(Notice,Subscription)>,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT n.* FROM claude_codex_notices n WHERE n.status='UNKNOWN' ORDER BY created_at DESC LIMIT 128").map_err(db_error)?;let rows=q.query_map([],notice).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);rows.into_iter().map(|n|{let s=c.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],subscription).map_err(db_error)?;Ok((n,s))}).collect()})}
 pub fn pending_codex_native_receipts_page(&self,after:Option<&str>)->Result<Vec<(Notice,Subscription)>,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT * FROM claude_codex_notices WHERE status='UNKNOWN' AND (?1 IS NULL OR id>?1) ORDER BY id LIMIT 16").map_err(db_error)?;let rows=q.query_map([after],notice).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);rows.into_iter().map(|n|{let source=c.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],subscription).map_err(db_error)?;Ok((n,source))}).collect()})}
 pub fn codex_notice_claim_evidence(&self,id:&str)->Result<Option<ClaimEvidence>,String>{self.with_connection(|c|c.query_row("SELECT delivery_channel,proof_nonce,released_at FROM claude_codex_notice_claims WHERE notice_id=?1",[id],|r|Ok(ClaimEvidence{delivery_channel:r.get(0)?,proof_nonce:r.get(1)?,released_at:r.get(2)?})).optional().map_err(db_error))}
 pub fn reconcile_codex_notice(&self,id:&str,message:&str)->Result<(),String>{self.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='DELIVERED',native_message_id=?2,confirmed_at=COALESCE(confirmed_at,?3) WHERE id=?1 AND status='UNKNOWN'",params![id,message,now()]).map_err(db_error)?;super::notice_batches::settle(c,id)?;Ok(())})}
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn explicit_owner_delivery_uses_local_notice_and_original_id_once(){
  let(_d,s,token,mut command,mut b)=fixture();b.mode="TASK".into();b.goal_key=None;b.expires_at=253402300799000;s.register_codex_notice(&b).unwrap();
  let request=id();let manager=format!("claude_code:{}",b.receiver_sid);
  let first=s.owner_delivery_notice(&b.thread_id,b.generation,"owner-turn",&manager,&request,false).unwrap();
  assert_eq!(first["noticeId"],s.owner_delivery_notice(&b.thread_id,b.generation,"owner-turn",&manager,&request,false).unwrap()["noticeId"]);
  assert!(s.owner_delivery_notice(&b.thread_id,b.generation,"owner-turn",&manager,&request,true).is_err());
  command.action="OFFER".into();let offer=s.codex_notice_sync(&token,&command).unwrap();assert_eq!(offer["notice"]["kind"],"OWNER_DELIVERY");assert!(offer["notice"]["text"].as_str().unwrap().contains("ReadConversation"));
  assert_ne!(s.owner_delivery_notice_receipt(first["noticeId"].as_str().unwrap()).unwrap()["status"],"DELIVERED");
 }
 #[test]fn verified_pending_question_recovers_original_backlog_but_unknown_is_not_reoffered(){
  let(_d,s,token,mut p,mut b)=fixture();b.mode="TASK".into();b.goal_key=None;b.expires_at=253402300799000;
  let sub=s.register_codex_notice(&b).unwrap();
  s.with_connection(|c|enqueue(c,&sub,"old-turn","QUESTION","ACTION_REQUIRED",Some("same-request"),now()-3*60*60*1000)).unwrap();
  p.action="STATUS".into();assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["backlogTotal"],1);
  let questions=[Question{request_id:"same-request".into(),turn_id:"old-turn".into(),kind:"USER_INPUT".into()}];
  s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"new-turn","completed",None,None,&questions).unwrap();
  p.action="OFFER".into();let offered=s.codex_notice_sync(&token,&p).unwrap();assert_eq!(offered["notice"]["requestId"],"same-request");
  let original=offered["notice"]["id"].as_str().unwrap().to_owned();p.notice_id=Some(original.clone());p.claim_id=Some(id());p.action="CLAIM".into();s.codex_notice_sync(&token,&p).unwrap();
  s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"new-turn","completed",None,None,&questions).unwrap();
  p.action="OFFER".into();let next=s.codex_notice_sync(&token,&p).unwrap();assert_ne!(next["notice"]["id"],original);
  assert!(!next["invalidatedNoticeIds"].as_array().unwrap().contains(&serde_json::json!(original)),"fresh source proof must not invalidate a recovered claim");let pending=s.pending_codex_native_receipts().unwrap();assert_eq!(pending.len(),1);assert_eq!(pending[0].0.id,original);assert_eq!(pending[0].0.status,"UNKNOWN");
 }
 #[test]fn answered_unclaimed_backlog_question_is_obsolete_without_delivery(){
  let(_d,s,token,mut p,mut b)=fixture();b.mode="TASK".into();b.goal_key=None;b.expires_at=253402300799000;let sub=s.register_codex_notice(&b).unwrap();
  s.with_connection(|c|enqueue(c,&sub,"old-turn","QUESTION","ACTION_REQUIRED",Some("answered"),now()-3*60*60*1000)).unwrap();
  p.action="STATUS".into();assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["backlogTotal"],1);
  s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"old-turn","completed",None,None,&[]).unwrap();
  assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["backlogTotal"],1,"absence alone does not prove an answer");
  s.reconcile_answered_notice_question(&b.thread_id,b.generation,"answered").unwrap();
  assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["backlogTotal"],0);assert!(s.pending_codex_native_receipts().unwrap().is_empty());
 }
 #[test]fn hybrid_claim_nonce_receipts_and_pre_submit_release_are_fenced(){
  let(_d,s,token,mut p,mut b)=fixture();b.mode="TASK".into();b.goal_key=None;b.expires_at=253402300799000;s.register_codex_notice(&b).unwrap();
  s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"running","inProgress",None,None,&[Question{request_id:"exact-question".into(),turn_id:String::new(),kind:"USER_INPUT".into()}]).unwrap();
  p.action="OFFER".into();let offered=s.codex_notice_sync(&token,&p).unwrap();assert_eq!(offered["inlineNoticeProtocol"],1);
  let notice=offered["notice"]["id"].as_str().unwrap().to_string();p.notice_id=Some(notice.clone());p.claim_id=Some(id());p.delivery_channel=Some("INLINE_OR_PROMPT".into());p.proof_nonce=Some(id());p.action="CLAIM".into();assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["accepted"],true);
  p.action="RELEASE_PREPARED".into();assert!(s.codex_notice_sync(&token,&p).is_err());
  let nonce=p.proof_nonce.clone();p.action="ACK".into();p.delivery_channel=Some("INLINE_TOOL_RESULT".into());p.message_id=Some(id());p.proof_nonce=Some(id());assert!(s.codex_notice_sync(&token,&p).is_err());
  p.proof_nonce=nonce;assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["accepted"],true);
  let settled=s.with_connection(|c|c.query_row("SELECT * FROM claude_codex_notices WHERE id=?1",[&notice],notice_row).map_err(db_error));
  fn notice_row(r:&rusqlite::Row<'_>)->rusqlite::Result<(String,Option<i64>,Option<i64>)>{Ok((r.get("delivered_via")?,r.get("claimed_at")?,r.get("confirmed_at")?))}
  let(via,claimed,confirmed)=settled.unwrap();assert_eq!(via,"INLINE_TOOL_RESULT");assert!(claimed.is_some()&&confirmed>=claimed);
 }
 #[test]
 fn stale_backlog_is_read_only_and_recent_notifications_are_still_offered(){
  let(_d,s,token,mut p,mut b)=fixture();b.mode="TASK".into();b.goal_key=None;b.expires_at=253402300799000;
  let sub=s.register_codex_notice(&b).unwrap();let at=now();
  s.with_connection(|c|{
   enqueue(c,&sub,"old","TURN_RESULT","completed",None,at-NOTICE_MAX_AGE_MS-1000)?;
   enqueue(c,&sub,"old-question","QUESTION","ACTION_REQUIRED",Some("pending"),at-2*NOTICE_MAX_AGE_MS)?;
   enqueue(c,&sub,"recent","TURN_RESULT","completed",None,at-1000)?;
   Ok(())
  }).unwrap();
  p.action="CLAIM".into();p.notice_id=Some(identifier(&["codex-notice-v1",&sub.id,"old","TURN_RESULT","completed",""]));p.claim_id=Some(id());
  assert_eq!(s.codex_notice_sync(&token,&p).unwrap_err(),"CLAUDE_NOTICE_CLAIM_UNAVAILABLE");
  p.action="OFFER".into();
  let result=s.codex_notice_sync(&token,&p).unwrap();
  assert_eq!(result["notice"]["turnId"],"recent");
  assert!(result.get("backlog").is_none());
  p.exclude_notice_ids=Some(vec![result["notice"]["id"].as_str().unwrap().into()]);
  assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());
  p.action="STATUS".into();
  let status=s.codex_notice_sync(&token,&p).unwrap();
  assert_eq!(status["backlogTotal"],2);
  assert_eq!(status["backlog"][0]["status"],"BACKLOG");
  assert_eq!(status["backlog"][1]["requestId"],"pending");
  assert!(status["notice"].is_null());
  assert!(s.pending_codex_native_receipts().unwrap().is_empty());
 }
 fn fixture()->(tempfile::TempDir,RouterStore,String,Command,Binding){let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("state.db")).unwrap();let pair=s.create_claude_connection().unwrap();let sid=id();let instance=id();let cwd=d.path().to_str().unwrap().to_string();s.ingest_claude_event(&pair.token,&crate::claude_code::Event{event_id:id(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:cwd.clone(),version:"2.1.309".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();s.enable_codex_watch("source-thread","source",&cwd,&codex_watch::WatchSnapshot{state:"RUNNING".into(),turn_id:Some("anchor-turn".into()),item_id:None,text:"private source body".into()}).unwrap();let w=s.registered_codex_watch("source-thread").unwrap();let p:Command=serde_json::from_value(serde_json::json!({"sessionId":sid,"instanceId":instance,"cwd":cwd,"action":"SYNC"})).unwrap();let b=Binding{receiver_sid:sid,receiver_cwd:cwd.clone(),thread_id:w.thread_id,generation:w.generation,source_cwd:cwd,anchor_turn:"anchor-turn".into(),mode:"GOAL".into(),goal_key:Some("a".repeat(64)),expires_at:now()+86400000};(d,s,pair.token,p,b)}
 #[test]fn unconfirmed_turn_task_question_notifies_once_without_inventing_or_replaying_turn(){
  let(_d,s,token,mut p,mut b)=fixture();b.mode="TASK".into();b.goal_key=None;b.expires_at=253402300799000;s.register_codex_notice(&b).unwrap();let q=Question{request_id:"stable-request".into(),turn_id:String::new(),kind:"USER_INPUT".into()};
  s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"later-running","inProgress",None,None,&[q.clone()]).unwrap();p.action="OFFER".into();let n=s.codex_notice_sync(&token,&p).unwrap()["notice"].clone();assert_eq!(n["kind"],"QUESTION");assert_eq!(n["requestId"],"stable-request");assert_eq!(n["turnId"],"");assert!(n["text"].as_str().unwrap().contains("never infer the latest turn"));
  p.action="CLAIM".into();p.notice_id=n["id"].as_str().map(str::to_owned);p.claim_id=Some(p.instance_id.clone());s.codex_notice_sync(&token,&p).unwrap();let mut known=q;known.turn_id="recovered-original".into();s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"later-running","inProgress",None,None,&[known]).unwrap();p.action="OFFER".into();assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());assert_eq!(s.pending_codex_native_receipts().unwrap().len(),1);
 }
 #[test]fn reloaded_publisher_working_directory_cannot_change_durable_receiver_root(){
  let(d,s,token,mut p,mut b)=fixture();b.mode="TASK".into();b.goal_key=None;b.expires_at=253402300799000;let sub=s.register_codex_notice(&b).unwrap();
  let elsewhere=tempfile::tempdir().unwrap();p.cwd=elsewhere.path().to_string_lossy().into();p.action="OFFER".into();
  s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"new-turn","inProgress",None,None,&[Question{request_id:"new-question".into(),turn_id:"new-turn".into(),kind:"USER_INPUT".into()}]).unwrap();
  assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["notice"]["requestId"],"new-question");drop(s);
  let s=RouterStore::open_at(d.path().join("state.db")).unwrap();assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["notice"]["requestId"],"new-question");
  assert_eq!(s.codex_notice_sources(None).unwrap()[0].binding.receiver_cwd,b.receiver_cwd);assert_eq!(s.codex_notice_sources(None).unwrap()[0].id,sub.id);
  let original=p.instance_id.clone();p.instance_id=id();assert!(s.codex_notice_sync(&token,&p).is_err());p.instance_id=original;assert!(s.codex_notice_sync("invalid",&p).is_err());
  // A real registered root change still refuses the old bound receiver.
  s.with_connection(|c|{c.execute("UPDATE claude_sessions SET cwd=?2 WHERE session_id=?1",params![p.session_id,p.cwd]).map_err(db_error)?;Ok(())}).unwrap();assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());
 }
 #[test]fn offered_notice_does_not_consume_attempt_and_claim_is_idempotent(){let(_d,s,token,mut p,b)=fixture();s.register_codex_notice(&b).unwrap();s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"t","inProgress",b.goal_key.as_deref(),Some("blocked"),&[]).unwrap();p.action="OFFER".into();let n=s.codex_notice_sync(&token,&p).unwrap()["notice"].clone();assert!(!n.is_null());assert!(s.pending_codex_native_receipts().unwrap().is_empty());assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["notice"]["id"],n["id"]);p.action="CLAIM".into();p.claim_id=Some(id());p.notice_id=n["id"].as_str().map(str::to_owned);assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["accepted"],true);assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["accepted"],true);assert_eq!(s.pending_codex_native_receipts().unwrap().len(),1);p.action="OFFER".into();assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());}
 #[test]fn legacy_unknown_without_a_v2_claim_can_never_be_claimed_again(){let(_d,s,token,mut p,b)=fixture();s.register_codex_notice(&b).unwrap();s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"t","inProgress",b.goal_key.as_deref(),Some("blocked"),&[]).unwrap();let n=s.codex_notice_sync(&token,&p).unwrap()["notice"].clone();p.action="CLAIM".into();p.notice_id=n["id"].as_str().map(str::to_owned);p.claim_id=Some(id());assert_eq!(s.codex_notice_sync(&token,&p).unwrap_err(),"CLAUDE_NOTICE_CLAIM_UNAVAILABLE");}
 #[test]fn durable_task_subscription_survives_multiple_turns_and_explicit_renewal(){
  let(_d,s,token,p,mut b)=fixture();b.mode="TASK".into();b.goal_key=None;b.expires_at=253402300799000;let first=s.register_codex_notice(&b).unwrap();let mut next=b.clone();next.anchor_turn="different-turn".into();assert_eq!(first.id,s.register_codex_notice(&next).unwrap().id);
  for turn in ["first","second"]{s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,turn,"completed",None,None,&[]).unwrap();let n=sync_v2(&s,&token,&p)["notice"].clone();assert_eq!(n["turnId"],turn);assert_eq!(s.codex_notice_sources(None).unwrap().len(),1);}
  assert_eq!(s.pending_codex_native_receipts().unwrap().len(),2);
 }
 #[test]fn reviewed_pi_parent_receives_deduplicated_result_metadata_without_body(){
  let(_d,s,token,p,b)=fixture();s.observe_pi_manager_notices().unwrap();let scope=s.pi_authorize_directory(&b.source_cwd,false,false).unwrap();
  let task=s.pi_begin_create("pi-create","grant",&scope.id,scope.generation,&b.source_cwd,"test",super::pi::Parent{provider:"CLAUDE_CODE".into(),external_id:b.receiver_sid.clone(),cwd:b.receiver_cwd.clone()},None).unwrap();
  s.with_connection(|c|{c.execute("UPDATE pi_tasks SET native_session_id='pi-native',file_verified=1,state='RESULT_READY',result_json=?2 WHERE id=?1",params![task.id,serde_json::json!({"nativeTerminalReceiptId":"terminal-1","lastAssistant":{"text":"PRIVATE_RESULT_BODY"}}).to_string()]).map_err(db_error)?;Ok(())}).unwrap();
  s.with_connection(|c|{c.execute("UPDATE pi_tasks SET runtime_epoch='epoch' WHERE id=?1",[&task.id]).map_err(db_error)?;Ok(())}).unwrap();
  s.pi_record_owner_question(&task.id,"epoch",&serde_json::json!({"id":"question-1","method":"input","title":"Review","message":"QUESTION_BODY_ONLY_IN_READ_CHAT"})).unwrap();
  s.observe_pi_manager_notices().unwrap();assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());let question=sync_v2(&s,&token,&p)["notice"].clone();assert_eq!(question["kind"],"PI_QUESTION");assert!(!question.to_string().contains("QUESTION_BODY_ONLY_IN_READ_CHAT"));assert_eq!(s.pi_owner_questions(&task.id).unwrap()[0]["message"],"QUESTION_BODY_ONLY_IN_READ_CHAT");
  s.observe_pi_manager_notices().unwrap();let n=sync_v2(&s,&token,&p)["notice"].clone();assert_eq!(n["threadId"],Value::Null);assert!(n["text"].as_str().unwrap().contains("pi:pi-native"));assert!(!n.to_string().contains("PRIVATE_RESULT_BODY"));assert_eq!(n["sourceState"],"RESULT_READY");s.observe_pi_manager_notices().unwrap();assert!(sync_v2(&s,&token,&p)["notice"].is_null());s.with_connection(|c|{c.execute("UPDATE pi_tasks SET state='RUNNING' WHERE id=?1",[&task.id]).map_err(db_error)?;Ok(())}).unwrap();s.notify_pi_terminal(&task.id,"ended-prior-round","RESULT_READY",Some(now())).unwrap();assert_eq!(sync_v2(&s,&token,&p)["notice"]["turnId"],"ended-prior-round");assert_eq!(s.pi_task(&task.id).unwrap().state,"RUNNING");
 }
 fn sync_v2(s:&RouterStore,token:&str,p:&Command)->Value{let mut q:Command=serde_json::from_value(serde_json::json!({"sessionId":p.session_id,"instanceId":p.instance_id,"cwd":p.cwd,"action":"OFFER"})).unwrap();let result=s.codex_notice_sync(token,&q).unwrap();if let Some(id)=result["notice"]["id"].as_str(){q.action="CLAIM".into();q.notice_id=Some(id.into());q.claim_id=Some(super::id());s.codex_notice_sync(token,&q).unwrap();}result}
 #[test]fn goal_checkpoints_are_silent_questions_and_goal_status_are_independent_and_durable(){let(d,s,token,mut p,b)=fixture();let source=s.register_codex_notice(&b).unwrap();let mut other=b.clone();other.anchor_turn="later-turn".into();assert_eq!(s.register_codex_notice(&other).unwrap().id,source.id);
  s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"checkpoint","completed",b.goal_key.as_deref(),Some("active"),&[]).unwrap();assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());
  let question=Question{request_id:"question-1".into(),turn_id:"question-turn".into(),kind:"USER_INPUT".into()};s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"later-turn","inProgress",b.goal_key.as_deref(),Some("active"),&[question.clone()]).unwrap();let n=s.codex_notice_sync(&token,&p).unwrap()["notice"].clone();assert_eq!(n["kind"],"QUESTION");assert_eq!(n["turnId"],"question-turn");assert!(!n["text"].as_str().unwrap().contains("private source body"));assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());
  p.action="ACK".into();p.notice_id=n["id"].as_str().map(str::to_owned);p.message_id=Some(id());s.codex_notice_sync(&token,&p).unwrap();p.action="SYNC".into();p.notice_id=None;p.message_id=None;
  s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"final-turn","completed",b.goal_key.as_deref(),Some("blocked"),&[]).unwrap();let last=s.codex_notice_sync(&token,&p).unwrap()["notice"].clone();assert_eq!(last["kind"],"GOAL_STATUS");assert_eq!(last["sourceState"],"blocked");drop(s);let s=RouterStore::open_at(d.path().join("state.db")).unwrap();assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());assert_eq!(s.pending_codex_native_receipts().unwrap().len(),1);
 }
 #[test]fn status_does_not_claim_and_answered_questions_rebinding_and_foreign_publisher_fail_closed(){let(_d,s,token,mut p,b)=fixture();s.register_codex_notice(&b).unwrap();let q=Question{request_id:"q".into(),turn_id:"t".into(),kind:"USER_INPUT".into()};s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"t","inProgress",b.goal_key.as_deref(),Some("active"),&[q]).unwrap();p.action="STATUS".into();assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());assert!(s.pending_codex_native_receipts().unwrap().is_empty());s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"t","inProgress",b.goal_key.as_deref(),Some("active"),&[]).unwrap();p.action="SYNC".into();assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());assert!(s.codex_notice_sync("invalid",&p).is_err());let original=p.instance_id.clone();p.instance_id=id();assert!(s.codex_notice_sync(&token,&p).is_err());p.instance_id=original;s.pause_codex_watch(&b.thread_id).unwrap();assert!(s.register_codex_notice(&b).is_err());}
 #[test]fn cancelled_or_changed_goals_cannot_deliver_new_questions(){let(_d,s,token,mut p,b)=fixture();let source=s.register_codex_notice(&b).unwrap();s.observe_codex_notices(&b.thread_id,b.generation,&b.source_cwd,"turn","completed",Some(&"b".repeat(64)),Some("active"),&[]).unwrap();let n=s.codex_notice_sync(&token,&p).unwrap()["notice"].clone();assert_eq!(n["kind"],"SOURCE_CHANGED");p.action="CANCEL".into();p.subscription_id=Some(source.id);s.cancel_codex_notice(&token,&p).unwrap();p.action="SYNC".into();assert!(s.codex_notice_sync(&token,&p).unwrap()["notice"].is_null());}
 #[test]fn rebound_and_expired_subscriptions_deliver_metadata_invalidation_without_following_new_source(){
  for expired in [false,true]{let(_d,s,token,mut p,mut b)=fixture();b.mode="TASK".into();b.goal_key=None;b.expires_at=253402300799000;let sub=s.register_codex_notice(&b).unwrap();
   if expired{s.with_connection(|c|{c.execute("UPDATE claude_codex_subscriptions SET expires_at=?2 WHERE id=?1",params![sub.id,now()-1]).map_err(db_error)?;Ok(())}).unwrap();}
   else{s.with_connection(|c|{c.execute("UPDATE codex_watches SET generation=2 WHERE thread_id=?1",[&b.thread_id]).map_err(db_error)?;Ok(())}).unwrap();s.observe_codex_notices(&b.thread_id,2,&b.source_cwd,"new-turn","completed",None,None,&[]).unwrap();}
   p.action="STATUS".into();let status=s.codex_notice_sync(&token,&p).unwrap();assert_eq!(status["subscriptions"][0]["status"],if expired{"EXPIRED"}else{"REBOUND"});
   p.action="OFFER".into();let offered=s.codex_notice_sync(&token,&p).unwrap();assert_eq!(offered["notice"]["kind"],"SOURCE_CHANGED");assert!(!offered["notice"]["text"].as_str().unwrap().contains("private source body"));p.notice_id=offered["notice"]["id"].as_str().map(str::to_owned);p.claim_id=Some(id());p.action="CLAIM".into();assert_eq!(s.codex_notice_sync(&token,&p).unwrap()["accepted"],true);
  }
 }

}

#[cfg(test)]
mod backfill_query_regression {
 use super::*;
 #[test]
 fn latest_receipt_uses_index_without_scanning_reply_history_after_reopen() {
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");
  drop(RouterStore::open_at(&path).unwrap());let s=RouterStore::open_at(&path).unwrap();
  s.with_connection(|c|{
   let mut q=c.prepare(&format!("EXPLAIN QUERY PLAN {AGY_NOTICE_BACKFILL_SQL}")).unwrap();
   let plans=q.query_map([now()],|r|r.get::<_,String>(3)).unwrap().collect::<Result<Vec<_>,_>>().unwrap();
   assert!(plans.iter().any(|p|p.contains("watch_replies_latest_generation")),"{plans:?}");
   assert!(!plans.iter().any(|p|p=="SCAN r"||p.contains("TEMP B-TREE")),"{plans:?}");Ok(())
  }).unwrap();
 }
}

#[cfg(test)]mod receiver_index_regression{
 use super::*;
 #[test]fn receiver_backlog_does_not_scan_all_notices_after_reopen(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");drop(RouterStore::open_at(&path).unwrap());let s=RouterStore::open_at(&path).unwrap();
  s.with_connection(|c|{let mut q=c.prepare(&format!("EXPLAIN QUERY PLAN {CLAUDE_NOTICE_BACKLOG_SQL}")).unwrap();let plan=q.query_map(["exact-native-session","D:/fixture"],|r|r.get::<_,String>(3)).unwrap().collect::<Result<Vec<_>,_>>().unwrap();assert!(plan.iter().any(|v|v.contains("codex_subscription_receiver")),"{plan:?}");assert!(!plan.iter().any(|v|v.starts_with("SCAN n")||v.starts_with("SCAN s")),"{plan:?}");Ok(())}).unwrap();
 }
 #[test]fn worker_exited_escalates_to_parent_zone_when_zone_manager_also_exited(){
  let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("router.db")).unwrap();
  let cwd=d.path().to_string_lossy().to_string();
  let pair=s.create_claude_connection().unwrap();
  let top_sid=id();let top_inst=id();
  s.ingest_claude_event(&pair.token,&crate::claude_code::Event{event_id:id(),session_id:top_sid.clone(),instance_id:top_inst.clone(),sequence:1,cwd:cwd.clone(),version:"2.1.309".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();super::super::management_zones::tests::observed_idle(&s,&top_sid);
  let snap=codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
  let mgr_tid="antigravity:zone-mgr";
  let exec_tid="antigravity:zone-exec";
  for(tid,nid,title)in [(mgr_tid,"zone-mgr","Zone Mgr"),(exec_tid,"zone-exec","Zone Exec")]{
   s.enable_codex_watch(tid,title,&cwd,&snap).unwrap();
   s.with_connection(|c|{c.execute("INSERT INTO managed_conversations(thread_id,provider,native_id,cwd,epoch,configuration) VALUES(?1,'ANTIGRAVITY',?2,?3,'epoch','{}')",params![tid,nid,&cwd]).map_err(db_error)?;Ok(())}).unwrap();
  }
  let change=|v:Value|s.change_management_zone(&serde_json::from_value(v).unwrap()).unwrap();
  let top_zone=change(serde_json::json!({"requestId":id(),"action":"CREATE","name":"Top","managerId":format!("claude_code:{top_sid}")}))["zoneId"].as_str().unwrap().to_string();
  let sub_res=change(serde_json::json!({"requestId":id(),"action":"CREATE","name":"Sub","managerId":mgr_tid}));
  let sub_zone=sub_res["zoneId"].as_str().unwrap().to_string();
  let exec_w=s.codex_chat_context(exec_tid).unwrap();
  change(serde_json::json!({"requestId":id(),"action":"ADD","zoneId":sub_zone,"revision":1,"threadId":exec_tid,"generation":exec_w.generation}));
  change(serde_json::json!({"requestId":id(),"action":"REPORTING","zoneId":sub_zone,"revision":2,"reportTargetZoneId":top_zone,"reportMode":"ALL"}));
  // Simulate zone manager also exited with ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED.
  let mgr_w=s.codex_chat_context(mgr_tid).unwrap();
  s.codex_watch_unavailable_reason(mgr_tid,mgr_w.generation,"ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED").unwrap();
  s.notify_antigravity_event(exec_tid,exec_w.generation,"managed:acp-agent:r1","TURN_FAILURE","WORKER_EXITED",None,now()).unwrap();
  let offer:Command=serde_json::from_value(serde_json::json!({"sessionId":top_sid,"instanceId":top_inst,"cwd":cwd,"action":"OFFER"})).unwrap();
  let offered=s.codex_notice_sync(&pair.token,&offer).unwrap();
  assert_eq!(offered["notice"]["kind"],"TURN_FAILURE");
  assert_eq!(offered["notice"]["sourceState"],"WORKER_EXITED");
  assert!(offered["notice"]["turnId"].as_str().unwrap().contains(exec_tid));
 }
 #[test]fn backlog_and_delayed_notices_carry_late_annotation_without_mutating_unknown(){
  let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("router.db")).unwrap();
  let cwd=d.path().to_string_lossy().to_string();
  let pair=s.create_claude_connection().unwrap();
  let sid=id();let inst=id();
  s.ingest_claude_event(&pair.token,&crate::claude_code::Event{event_id:id(),session_id:sid.clone(),instance_id:inst.clone(),sequence:1,cwd:cwd.clone(),version:"2.1.352".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();super::super::management_zones::tests::observed_idle(&s,&sid);
  let snap=codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
  let exec="01a28541-d8b7-7e63-a335-bf8a9fec8573";
  s.enable_codex_watch(exec,"PM",&cwd,&snap).unwrap();
  let zone=s.change_management_zone(&serde_json::from_value(serde_json::json!({"requestId":id(),"action":"CREATE","name":"Top","managerId":format!("claude_code:{sid}")})).unwrap()).unwrap()["zoneId"].as_str().unwrap().to_owned();
  let w=s.codex_chat_context(exec).unwrap();
  s.change_management_zone(&serde_json::from_value(serde_json::json!({"requestId":id(),"action":"ADD","zoneId":zone,"revision":1,"threadId":exec,"generation":w.generation})).unwrap()).unwrap();
  let old_at=now()-90*60_000;
  let fresh_at=now()-5_000;
  s.publish_management_event(exec,w.generation,"late-turn","TURN_RESULT","completed",None,old_at).unwrap();
  s.publish_management_event(exec,w.generation,"fresh-turn","TURN_RESULT","completed",None,fresh_at).unwrap();
  // Force the delayed notice through BACKLOG just like after an overnight outage.
  s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='BACKLOG' WHERE turn_id='late-turn'",[]).map_err(db_error)?;Ok(())}).unwrap();
  let mut cmd:Command=serde_json::from_value(serde_json::json!({"sessionId":sid,"instanceId":inst,"cwd":cwd,"action":"OFFER"})).unwrap();
  let first=s.codex_notice_sync(&pair.token,&cmd).unwrap()["notice"].clone();
  assert_eq!(first["turnId"],"late-turn");
  let late_text=first["text"].as_str().unwrap();
  assert!(late_text.starts_with("Starling Codex task notice (metadata only)\n"));
  assert!(late_text.contains("【迟到通知】"));
  assert!(late_text.contains("延迟约"));
  // Claiming turns it UNKNOWN; later sync must never mutate UNKNOWN text.
  let late_id=first["id"].as_str().unwrap().to_owned();
  cmd.action="CLAIM".into();cmd.notice_id=Some(late_id.clone());cmd.claim_id=Some(inst.clone());
  s.codex_notice_sync(&pair.token,&cmd).unwrap();
  // Next OFFER returns the fresh notice WITHOUT late annotation.
  cmd.action="OFFER".into();cmd.notice_id=None;cmd.claim_id=None;
  let second=s.codex_notice_sync(&pair.token,&cmd).unwrap()["notice"].clone();
  assert_eq!(second["turnId"],"fresh-turn");
  assert!(!second["text"].as_str().unwrap().contains("【迟到通知】"));
  let stored_unknown:String=s.with_connection(|c|c.query_row("SELECT text FROM claude_codex_notices WHERE id=?1",[&late_id],|r|r.get(0)).map_err(db_error)).unwrap();
  assert_eq!(stored_unknown,late_text);
 }
}
