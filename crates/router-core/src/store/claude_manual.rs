//! Claude native input transport. Reviewed assistant messages have a separate
//! durable provenance record; owner-authored messages retain their old route.
use super::*;
const CLAUDE_MANUAL_OFFER_SQL:&str="SELECT r.id,r.thread_id,r.text FROM claude_manual_commands m JOIN watch_replies r ON r.id=m.request_id WHERE m.session_id=?1 AND r.status='QUEUED' AND m.offered_at IS NULL AND (r.mode!='QUEUE' OR NOT EXISTS(SELECT 1 FROM claude_sessions s WHERE s.session_id=m.session_id AND s.state='RUNNING')) AND COALESCE((SELECT retry_at FROM claude_manual_offer_heads h WHERE h.request_id=r.id),0)<=CAST((julianday('now')-2440587.5)*86400000 AS INTEGER) ORDER BY r.created_at,r.rowid LIMIT 1";
use crate::claude_code::Event;
use super::watch_reply::WatchReply;
use serde::Deserialize;

pub const PREFIX: &str = "claude_code:";
pub fn native_id(key: &str) -> Result<&str, String> {
    let value=key.strip_prefix(PREFIX).ok_or("CLAUDE_TARGET_INVALID")?;
    if !Uuid::parse_str(value).is_ok_and(|id|id.to_string()==value) {return Err("CLAUDE_TARGET_INVALID".into());}
    Ok(value)
}
pub(super) fn migrate(c:&mut Connection)->Result<(),String>{
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
    let done:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM router_feature_migrations WHERE key='claude-manual-input-v1')",[],|r|r.get(0)).map_err(db_error)?;
    if !done {
        tx.execute_batch(include_str!("../../migrations/normal/018_claude_manual_commands.sql")).map_err(db_error)?;
        tx.execute("INSERT INTO router_feature_migrations(key,applied_at) VALUES('claude-manual-input-v1',?1)",[now()]).map_err(db_error)?;
    }
    let bridge:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM router_feature_migrations WHERE key='claude-bridge-input-v1')",[],|r|r.get(0)).map_err(db_error)?;
    if !bridge {
        tx.execute_batch(include_str!("../../migrations/normal/020_claude_bridge_commands.sql")).map_err(db_error)?;
        tx.execute("INSERT INTO router_feature_migrations(key,applied_at) VALUES('claude-bridge-input-v1',?1)",[now()]).map_err(db_error)?;
    }
    tx.commit().map_err(db_error)
}

#[derive(Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct ManualCommand {
    pub request_id:String, pub session_id:String, pub instance_id:String,
    pub cwd:String, pub text:String, pub mode:String, pub expected_turn_id:Option<String>, pub text_sha256:String, pub offer_id:Option<String>,pub retry_of_offer_id:Option<String>,
}
#[derive(Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ManualReceipt {
    pub request_id:String,pub session_id:String,pub instance_id:String,pub cwd:String,
    pub status:String,pub message_id:Option<String>,pub text_sha256:String,pub offer_id:Option<String>,pub reason:Option<String>,pub native_attempted:Option<bool>,
}
pub(super) fn verify_publisher(c:&Connection,token:&str,sid:&str,instance:&str,cwd:&str)->Result<(),String>{
    let owner=super::claude_code::auth(c,token,now())?;
    // Token, session and plugin instance prove the publisher; the working directory may
    // differ from the session's root during a turn.
    let _=cwd;
    let lease:Option<i64>=c.query_row("SELECT lease_until FROM claude_sessions WHERE session_id=?1 AND instance_id=?2 AND connection_id=?3 AND state!='SESSION_END'",params![sid,instance,owner],|r|r.get(0)).optional().map_err(db_error)?;
    let Some(lease)=lease else{return Err("CLAUDE_COMMAND_PUBLISHER_CHANGED".into())};
    if lease<=now(){return Err("CLAUDE_SESSION_LEASE_EXPIRED".into());} Ok(())
}
impl RouterStore {
    /// Atomically journal a reviewed assistant send and its distinct origin.
    /// This must precede any native offer; no caller supplies a grant identity.
    pub fn prepare_claude_assistant_reply(&self,input:&WatchReply,instance:&str)->Result<WatchReply,String>{
        let sid=native_id(&input.thread_id)?;
        self.with_connection(|c|{
            let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
            let (gid,hash,target,generation):(String,String,String,i64)=tx.query_row("SELECT grant_id,payload_hash,json_extract(input_json,'$.threadId'),json_extract(input_json,'$.generation') FROM assistant_actions WHERE id=?1 AND operation='SEND_CHAT' AND status='EXECUTING' AND basis IS NOT NULL",[&input.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|_|"CLAUDE_ASSISTANT_REVIEW_REQUIRED")?;
            if super::assistant::active(&tx,&gid)?.scope!="INSTANCE"||target!=input.thread_id||generation!=input.generation{return Err("CLAUDE_ASSISTANT_TARGET_CHANGED".into());}
            let (text,mode,queue):(String,String,bool)=tx.query_row("SELECT json_extract(input_json,'$.text'),COALESCE(json_extract(input_json,'$.mode'),'AUTO'),COALESCE(json_extract(input_json,'$.queueRequested'),0) FROM assistant_actions WHERE id=?1",[&input.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(db_error)?;
            if text!=input.text||!(if mode=="AUTO"{matches!(input.mode.as_str(),"SEND"|"STEER")}else{input.mode==mode})||queue!=(input.mode=="QUEUE")||input.options.get("attachments").and_then(Value::as_array).is_some_and(|a|!a.is_empty())||input.options.get("model").is_some_and(|v|!v.is_null())||input.options.get("effort").is_some_and(|v|!v.is_null()){return Err("CLAUDE_ASSISTANT_PAYLOAD_CHANGED".into());}
            let cwd:Option<String>=tx.query_row("SELECT s.cwd FROM claude_sessions s JOIN claude_connections a ON a.id=s.connection_id WHERE s.session_id=?1 AND a.revoked_at IS NULL AND a.expires_at>?2",params![sid,now()],|r|r.get(0)).optional().map_err(db_error)?;
            if !cwd.is_some_and(|cwd|crate::claude_code::same_root(&cwd,&input.cwd)){return Err("CLAUDE_TARGET_CHANGED".into());}
            let reply=super::watch_reply::prepare_watch_reply_at(&tx,input)?;
            tx.execute("INSERT INTO claude_manual_commands(request_id,session_id,instance_id,cwd) VALUES(?1,?2,?3,?4)",params![reply.id,sid,instance,reply.cwd]).map_err(db_error)?;
            tx.execute("INSERT OR IGNORE INTO claude_manager_queue_intents SELECT ?1 WHERE EXISTS(SELECT 1 FROM management_zones WHERE manager_id=?2)",params![reply.id,reply.thread_id]).map_err(db_error)?;
            tx.execute("INSERT INTO claude_assistant_commands(request_id,grant_id,action_hash,created_at) VALUES(?1,?2,?3,?4)",params![reply.id,gid,hash,now()]).map_err(db_error)?;
            tx.commit().map_err(db_error)?;Ok(reply)
        })
    }
    /// Only independently acknowledged native rows identify a rendered owner prompt.
    pub fn claude_manual_message_ids(&self,key:&str)->Result<std::collections::HashMap<String,String>,String>{self.with_connection(|c|{let mut q=c.prepare("SELECT r.id,m.message_id FROM claude_manual_commands m JOIN watch_replies r ON r.id=m.request_id WHERE r.thread_id=?1 AND r.status='SENT' AND m.message_id IS NOT NULL ORDER BY r.created_at DESC LIMIT 100").map_err(db_error)?;let rows=q.query_map([key],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?.collect::<Result<std::collections::HashMap<_,_>,_>>().map_err(db_error)?;Ok(rows)})}
    pub fn claude_manual_ready(&self,sid:&str,instance:&str)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT EXISTS(SELECT 1 FROM claude_control_leases WHERE session_id=?1 AND instance_id=?2 AND checked_at>?3 AND NOT EXISTS(SELECT 1 FROM claude_manual_health h WHERE h.session_id=?1 AND h.instance_id=?2 AND h.error_code IS NOT NULL))",params![sid,instance,now()-30_000],|r|r.get(0)).map_err(db_error))}
    pub fn enqueue_claude_manual(&self,r:&WatchReply,instance:&str)->Result<(),String>{
        let sid=native_id(&r.thread_id)?;
        self.with_connection(|c|{
            let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
            // Accept the owner's durable intent before the plugin loads. Native
            // transcripts are often readable several seconds before its first
            // heartbeat. A live publisher is required at offer time, not enqueue.
            // Never infer a destination from titles or silently change its root.
            let cwd:Option<String>=tx.query_row("SELECT s.cwd FROM claude_sessions s JOIN claude_connections a ON a.id=s.connection_id WHERE s.session_id=?1 AND a.revoked_at IS NULL AND a.expires_at>?2",params![sid,now()],|r|r.get(0)).optional().map_err(db_error)?;
            if !cwd.is_some_and(|cwd|crate::claude_code::same_root(&cwd,&r.cwd)){return Err("CLAUDE_TARGET_CHANGED".into());}
            tx.execute("INSERT INTO claude_manual_commands(request_id,session_id,instance_id,cwd) VALUES(?1,?2,?3,?4)",params![r.id,sid,instance,r.cwd]).map_err(db_error)?;
            tx.execute("INSERT OR IGNORE INTO claude_manager_queue_intents SELECT ?1 WHERE EXISTS(SELECT 1 FROM management_zones WHERE manager_id=?2)",params![r.id,r.thread_id]).map_err(db_error)?;
            tx.commit().map_err(db_error)
        })
    }
    /// Piggyback the existing authenticated heartbeat. No provider/model polling.
    /// An offer is claimed BEFORE the HTTP reply; it is never offered twice.
    pub fn offer_claude_manual(&self,token:&str,event:&Event)->Result<Option<ManualCommand>,String>{self.with_connection(|c|{
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        verify_publisher(&tx,token,&event.session_id,&event.instance_id,&event.cwd)?;
        tx.execute("INSERT INTO claude_control_leases(session_id,instance_id,checked_at) VALUES(?1,?2,?3) ON CONFLICT(session_id) DO UPDATE SET instance_id=excluded.instance_id,checked_at=excluded.checked_at",params![event.session_id,event.instance_id,now()]).map_err(db_error)?;
        if event.kind!="HEARTBEAT" {tx.commit().map_err(db_error)?;return Ok(None);}
        let candidate:Option<(String,String,String)>=tx.query_row(CLAUDE_MANUAL_OFFER_SQL,[&event.session_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(db_error)?;
        let Some((request,key,text))=candidate else{let offer=bridge_offer(&tx,event)?;tx.commit().map_err(db_error)?;return Ok(offer)};
        if super::member_auto_continue::validate(&tx,&request).is_err(){super::member_auto_continue::cancel_one(&tx,&request,"AUTO_CONTINUE_GUARD_CHANGED")?;tx.commit().map_err(db_error)?;return Ok(None)}
        // Revocation/expiry and changed review evidence cancel an unattempted
        // assistant command. Never touch an offered or ambiguous native write.
        let origin:Option<(String,String)>=tx.query_row("SELECT grant_id,action_hash FROM claude_assistant_commands WHERE request_id=?1",[&request],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
        if let Some((gid,hash))=origin{
            let valid=super::assistant::active(&tx,&gid).is_ok_and(|g|g.scope=="INSTANCE")&&tx.query_row("SELECT EXISTS(SELECT 1 FROM assistant_actions WHERE id=?1 AND grant_id=?2 AND payload_hash=?3 AND operation='SEND_CHAT' AND status IN ('EXECUTING','APPLIED') AND basis IS NOT NULL AND json_extract(input_json,'$.threadId')=?4)",params![request,gid,hash,key],|r|r.get::<_,bool>(0)).map_err(db_error)?;
            if !valid{tx.execute("UPDATE watch_replies SET status='FAILED',error_code='CLAUDE_ASSISTANT_AUTHORITY_CHANGED',updated_at=?2 WHERE id=?1 AND status='QUEUED'",params![request,now()]).map_err(db_error)?;tx.commit().map_err(db_error)?;return Ok(None);}
        }
        let (instance,cwd,generation,mode,expected):(String,String,i64,String,Option<String>)=tx.query_row("SELECT m.instance_id,m.cwd,r.generation,r.mode,r.expected_turn_id FROM claude_manual_commands m JOIN watch_replies r ON r.id=m.request_id WHERE r.id=?1",[&request],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(db_error)?;
        let context=codex_watch::send_context(&tx,&key);
        // Same exact session and root; a reloaded plugin (new instance) still delivers.
        let _=instance;
        let valid=context.is_ok_and(|w|w.generation==generation&&crate::claude_code::same_root(&w.cwd,&cwd))&&crate::claude_code::within_root(&cwd,&event.cwd);
        if !valid{
            tx.execute("UPDATE watch_replies SET status='FAILED',error_code='CLAUDE_TARGET_CHANGED',updated_at=?2 WHERE id=?1 AND status='QUEUED'",params![request,now()]).map_err(db_error)?;
            tx.commit().map_err(db_error)?;return Ok(None);
        }
        let (state,turn):(String,Option<String>)=tx.query_row("SELECT state,turn_id FROM claude_sessions WHERE session_id=?1",[&event.session_id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?;
        // After reload, SESSION_START proves identity, not idle. Explicit QUEUE
        // may use the native prompt queue (which never aborts a running turn).
        // It is not an idle/goal-recovery claim. Known approvals never dispatch.
        if !matches!(state.as_str(),"SESSION_START"|"COMPLETE"|"FAILED"|"INTERRUPTED"|"EMPTY"|"LIMITED") && !(mode=="STEER"&&state=="RUNNING") {
            if mode=="SEND"{tx.execute("UPDATE watch_replies SET status='FAILED',error_code='CLAUDE_BUSY_BEFORE_DELIVERY',updated_at=?2 WHERE id=?1 AND status='QUEUED'",params![request,now()]).map_err(db_error)?;}
            tx.commit().map_err(db_error)?;return Ok(None);
        }
        if mode=="QUEUE"&&!matches!(state.as_str(),"SESSION_START"|"COMPLETE"|"EMPTY") {tx.commit().map_err(db_error)?;return Ok(None);}
        if mode=="SEND"&&state=="SESSION_START" {tx.commit().map_err(db_error)?;return Ok(None);}
        if mode=="STEER"&&(state!="RUNNING"||expected.is_none()){tx.execute("UPDATE watch_replies SET status='FAILED',error_code='CLAUDE_STEER_TURN_CHANGED',updated_at=?2 WHERE id=?1",params![request,now()]).map_err(db_error)?;tx.commit().map_err(db_error)?;return Ok(None)}
        if matches!(mode.as_str(),"SEND"|"STEER") && expected!=turn {
            tx.execute("UPDATE watch_replies SET status='FAILED',error_code='CLAUDE_TURN_CHANGED',updated_at=?2 WHERE id=?1",params![request,now()]).map_err(db_error)?;
            tx.commit().map_err(db_error)?;return Ok(None);
        }
        // Multiple explicit queues are accepted, but only one native offer may
        // be outstanding. UNKNOWN remains a fence for every later intent.
        let outstanding:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM watch_replies WHERE thread_id=?1 AND status IN ('SENDING','UNKNOWN'))",[&key],|r|r.get(0)).map_err(db_error)?;
        if outstanding{tx.commit().map_err(db_error)?;return Ok(None);}
        let busy:i64=tx.query_row("SELECT (SELECT count(*) FROM provider_runs r JOIN endpoints e ON e.id=r.endpoint_id WHERE e.provider='CLAUDE_CODE' AND e.external_id=?1 AND r.status IN ('STARTING','RUNNING','UNKNOWN'))+(SELECT count(*) FROM handoffs h JOIN endpoints e ON e.id=h.destination_endpoint_id WHERE e.provider='CLAUDE_CODE' AND e.external_id=?1 AND h.status IN ('SENDING','UNKNOWN','APPROVED'))",[&event.session_id],|r|r.get(0)).map_err(db_error)?;
        if busy>0{tx.commit().map_err(db_error)?;return Ok(None);}
        tx.execute("UPDATE watch_replies SET status='SENDING',updated_at=?2 WHERE id=?1 AND status='QUEUED'",params![request,now()]).map_err(db_error)?;
        super::member_auto_continue::seal(&tx,&request)?;
        // Bind the command to the plugin instance that receives it; receipts match it.
        tx.execute("UPDATE claude_manual_commands SET offered_at=?2,instance_id=?3,cwd=?4 WHERE request_id=?1",params![request,now(),event.instance_id,event.cwd]).map_err(db_error)?;
        let (offer_id,retry_of_offer_id)=super::claude_manual_lifecycle::stamp(&tx,&request)?;
        tx.commit().map_err(db_error)?;
        Ok(Some(ManualCommand{mode,expected_turn_id:expected,offer_id:Some(offer_id),retry_of_offer_id,request_id:request,session_id:event.session_id.clone(),instance_id:event.instance_id.clone(),cwd:event.cwd.clone(),text_sha256:format!("{:x}",Sha256::digest(text.as_bytes())),text}))
    })}
    pub fn accept_claude_manual_receipt(&self,token:&str,input:&ManualReceipt)->Result<(),String>{self.with_connection(|c|{
        if !matches!(input.status.as_str(),"SENT"|"NOT_SENT"|"UNKNOWN"|"SUBMITTED") || (input.status=="SENT"&&input.message_id.as_deref().is_none_or(|v|Uuid::parse_str(v).is_err())) {return Err("CLAUDE_RECEIPT_INVALID".into());}
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        verify_publisher(&tx,token,&input.session_id,&input.instance_id,&input.cwd)?;
        let bridge:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM claude_bridge_commands WHERE handoff_id=?1)",[&input.request_id],|r|r.get(0)).map_err(db_error)?;
        if bridge {bridge_receipt(&tx,input)?;return tx.commit().map_err(db_error);}
        let (sid,instance,cwd,text,status,offered,message):(String,String,String,String,String,Option<i64>,Option<String>)=tx.query_row("SELECT m.session_id,m.instance_id,m.cwd,r.text,r.status,m.offered_at,m.message_id FROM claude_manual_commands m JOIN watch_replies r ON r.id=m.request_id WHERE m.request_id=?1",[&input.request_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))).map_err(db_error)?;
        if sid!=input.session_id||instance!=input.instance_id||cwd!=input.cwd||format!("{:x}",Sha256::digest(text.as_bytes()))!=input.text_sha256{return Err("CLAUDE_RECEIPT_TARGET_MISMATCH".into());}
        if super::claude_manual_lifecycle::pre_rejection(&tx,input)?{tx.commit().map_err(db_error)?;return Ok(())}
        if offered.is_none(){return Err("CLAUDE_RECEIPT_TARGET_MISMATCH".into())}
        super::claude_manual_lifecycle::receipt_offer(&tx,input)?;
        if input.status=="SUBMITTED"{
            if input.native_attempted!=Some(true)||input.message_id.is_some(){return Err("CLAUDE_RECEIPT_INVALID".into())}
            if status=="SENT"||status=="ACKNOWLEDGED"{tx.commit().map_err(db_error)?;return Ok(())}
            if !matches!(status.as_str(),"SENDING"|"UNKNOWN"){return Err("CLAUDE_RECEIPT_CONFLICT".into())}
            tx.execute("UPDATE claude_manual_offer_heads SET disposition='NATIVE_SUBMITTED' WHERE request_id=?1",[&input.request_id]).map_err(db_error)?;
            tx.execute("UPDATE watch_replies SET status='SENDING',error_code='CLAUDE_NATIVE_RECEIPT_PENDING',updated_at=?2 WHERE id=?1",params![input.request_id,now()]).map_err(db_error)?;
            tx.commit().map_err(db_error)?;return Ok(())
        }
        let final_status=if input.status=="NOT_SENT"{"FAILED"}else{&input.status};
        if status==final_status&&message==input.message_id{tx.commit().map_err(db_error)?;return Ok(());}
        if !matches!(status.as_str(),"SENDING"|"UNKNOWN"){return Err("CLAUDE_RECEIPT_CONFLICT".into());}
        tx.execute("UPDATE watch_replies SET status=?2,error_code=?3,updated_at=?4 WHERE id=?1",params![input.request_id,final_status,if input.status=="SENT"{None}else{Some("CLAUDE_DELIVERY_UNCONFIRMED")},now()]).map_err(db_error)?;
        tx.execute("UPDATE claude_manual_commands SET message_id=?2 WHERE request_id=?1",params![input.request_id,input.message_id]).map_err(db_error)?;
        tx.commit().map_err(db_error)
    })}
    pub fn expire_claude_manual_offers(&self)->Result<usize,String>{self.with_connection(|c|{
        let manual=c.execute("UPDATE watch_replies SET status='UNKNOWN',error_code='CLAUDE_RECEIPT_NOT_OBSERVED',updated_at=?1 WHERE status IN ('SENDING','UNKNOWN') AND status='SENDING' AND EXISTS(SELECT 1 FROM claude_manual_commands m WHERE m.request_id=watch_replies.id AND m.offered_at<?2 AND (NOT EXISTS(SELECT 1 FROM claude_manual_offer_heads h WHERE h.request_id=m.request_id AND h.disposition='NATIVE_SUBMITTED') OR NOT EXISTS(SELECT 1 FROM claude_sessions s WHERE s.session_id=m.session_id AND s.instance_id=m.instance_id AND s.state!='SESSION_END' AND s.lease_until>?1)))",params![now(),now()-30_000]).map_err(db_error)?;
        // An offered relay without a receipt is UNKNOWN (reconcile only, never resent);
        // one never offered because the session stayed busy is a proven pre-write failure.
        // Handoffs have no UNKNOWN status: like a lost Codex acknowledgement, the
        // relay stays SENDING (unresolved) with an error code; only a receipt settles it.
        let offered=c.execute("UPDATE handoffs SET error_code='CLAUDE_RECEIPT_NOT_OBSERVED',error_message='Claude Code 是否收到尚未确认，不会自动重发。' WHERE status='SENDING' AND error_code IS NULL AND id IN (SELECT handoff_id FROM claude_bridge_commands WHERE offered_at<?1)",params![now()-30_000]).map_err(db_error)?;
        let idle=c.execute("UPDATE handoffs SET status='FAILED',failed_at=?1,error_code='CLAUDE_TARGET_NOT_IDLE',error_message='Claude Code 对话一直没有空下来，本次没有发送，可以重新转发。' WHERE status='SENDING' AND id IN (SELECT handoff_id FROM claude_bridge_commands WHERE offered_at IS NULL AND enqueued_at<?2)",params![now(),now()-CLAUDE_BRIDGE_WAIT_MS]).map_err(db_error)?;
        Ok(manual+offered+idle)
    })}
}

#[cfg(test)] mod tests {
    use super::*;
    fn event(root:&Path,kind:&str,n:i64,turn:Option<String>)->Event{Event{event_id:id(),session_id:"10000000-0000-4000-8000-000000000001".into(),instance_id:"20000000-0000-4000-8000-000000000001".into(),sequence:n,cwd:root.to_string_lossy().into(),version:"2.1.295".into(),kind:kind.into(),turn_id:turn,text:if kind=="COMPLETE"{Some("original complete answer".into())}else{None},completed_at:if kind=="COMPLETE"{Some(now())}else{None}}}
    fn intent(store:&RouterStore,start:&Event,turn:&str)->WatchReply {
        let key=format!("{PREFIX}{}",start.session_id);
        let w=store.codex_chat_context(&key).unwrap();
        WatchReply{id:id(),thread_id:key,cwd:start.cwd.clone(),generation:w.generation,source_sequence:None,expected_turn_id:Some(turn.into()),mode:"SEND".into(),text:"Approved exact text\n中文\n```code```".into(),options:serde_json::json!({"attachments":[]}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0}
    }

    #[test]fn pre_admission_rejection_requeues_same_intent_and_stale_offer_cannot_cancel_new_attempt(){
        let d=tempfile::tempdir().unwrap();let store=RouterStore::open_at(d.path().join("router.db")).unwrap();let pair=store.create_claude_connection().unwrap();let start=event(d.path(),"SESSION_START",1,None);store.ingest_claude_event(&pair.token,&start).unwrap();let key=format!("{PREFIX}{}",start.session_id);store.enable_codex_watch(&key,"fixture",&start.cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();let mut input=intent(&store,&start,"");input.mode="QUEUE".into();input.expected_turn_id=None;let reply=store.prepare_watch_reply(&input).unwrap();store.enqueue_claude_manual(&reply,&start.instance_id).unwrap();let beat=event(d.path(),"HEARTBEAT",2,None);let first=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();
        let receipt=ManualReceipt{offer_id:first.offer_id.clone(),reason:Some("AGBRIO_COMMAND_WRITER_BUSY".into()),native_attempted:Some(false),request_id:reply.id.clone(),session_id:start.session_id.clone(),instance_id:start.instance_id.clone(),cwd:start.cwd.clone(),status:"NOT_SENT".into(),message_id:None,text_sha256:first.text_sha256.clone()};store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();assert_eq!(store.watch_reply(&reply.id).unwrap().unwrap().status,"QUEUED");store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();store.with_connection(|c|{c.execute("UPDATE claude_manual_offer_heads SET retry_at=0",[]).map_err(db_error)?;Ok(())}).unwrap();let second=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_ne!(second.offer_id,first.offer_id);assert_eq!(second.retry_of_offer_id,first.offer_id);store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();assert_eq!(store.watch_reply(&reply.id).unwrap().unwrap().status,"SENDING");
        let mut stale=receipt.clone();stale.status="UNKNOWN".into();stale.reason=None;stale.native_attempted=None;assert!(store.accept_claude_manual_receipt(&pair.token,&stale).is_err());stale.offer_id=second.offer_id;store.accept_claude_manual_receipt(&pair.token,&stale).unwrap();assert_eq!(store.watch_reply(&reply.id).unwrap().unwrap().status,"UNKNOWN");assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
    }
    #[test]fn manual_error_is_visible_and_blocks_only_the_current_publisher_readiness(){
        let d=tempfile::tempdir().unwrap();let store=RouterStore::open_at(d.path().join("router.db")).unwrap();let pair=store.create_claude_connection().unwrap();let start=event(d.path(),"SESSION_START",1,None);store.ingest_claude_event(&pair.token,&start).unwrap();let beat=event(d.path(),"HEARTBEAT",2,None);store.offer_claude_manual(&pair.token,&beat).unwrap();assert!(store.claude_manual_ready(&start.session_id,&start.instance_id).unwrap());
        let mut status=super::super::claude_manual_lifecycle::Health{session_id:start.session_id.clone(),instance_id:start.instance_id.clone(),cwd:start.cwd.clone(),manual_error:Some("AGBRIO_COMMAND_WRITER_BUSY".into()),writer_busy:true,compacted:vec![]};store.accept_claude_manual_health(&pair.token,&status).unwrap();assert!(!store.claude_manual_ready(&start.session_id,&start.instance_id).unwrap());assert_eq!(store.claude_receiver_blocker(&start.session_id).unwrap(),Some("CLAUDE_MANUAL_PLUGIN_ERROR"));assert_eq!(store.claude_manual_health_view(Some(&start.session_id)).unwrap()[0]["manualError"],"AGBRIO_COMMAND_WRITER_BUSY");status.instance_id=id();assert!(store.accept_claude_manual_health(&pair.token,&status).is_err());status.instance_id=start.instance_id.clone();status.manual_error=None;status.writer_busy=false;store.accept_claude_manual_health(&pair.token,&status).unwrap();assert!(store.claude_manual_ready(&start.session_id,&start.instance_id).unwrap());
    }
    #[test]fn manager_queue_retains_original_text_after_thirty_minutes_and_after_transfer(){
        let d=tempfile::tempdir().unwrap();let store=RouterStore::open_at(d.path().join("router.db")).unwrap();let pair=store.create_claude_connection().unwrap();let start=event(d.path(),"SESSION_START",1,None);store.ingest_claude_event(&pair.token,&start).unwrap();let key=format!("{PREFIX}{}",start.session_id);store.enable_codex_watch(&key,"manager",&start.cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();let zone=super::super::management_zones::tests::create(&store,"manager retention",&key);let mut input=intent(&store,&start,"");input.mode="QUEUE".into();input.expected_turn_id=None;let row=store.prepare_watch_reply(&input).unwrap();store.enqueue_claude_manual(&row,&start.instance_id).unwrap();store.with_connection(|c|{c.execute("UPDATE watch_replies SET created_at=?1",[now()-31*60*1000]).map_err(db_error)?;c.execute("UPDATE management_zones SET manager_id=NULL WHERE id=?1",[zone]).map_err(db_error)?;Ok(())}).unwrap();assert_eq!(store.expire_claude_queued_replies(now()).unwrap(),0);let kept=store.watch_reply(&row.id).unwrap().unwrap();assert_eq!(kept.status,"QUEUED");assert_eq!(kept.text,input.text);assert!(store.claude_manager_queue_retained(&key).unwrap());
    }
    #[test] fn expired_heartbeat_is_distinguished_from_a_changed_publisher_without_accepting_either(){
        let temp=tempfile::tempdir().unwrap();let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();let pair=store.create_claude_connection().unwrap();let start=event(temp.path(),"SESSION_START",1,None);
        store.ingest_claude_event(&pair.token,&start).unwrap();
        store.with_connection(|c|{
            c.execute("UPDATE claude_sessions SET lease_until=0 WHERE session_id=?1",[&start.session_id]).map_err(db_error)?;
            assert_eq!(verify_publisher(c,&pair.token,&start.session_id,&start.instance_id,&start.cwd).unwrap_err(),"CLAUDE_SESSION_LEASE_EXPIRED");
            assert_eq!(verify_publisher(c,&pair.token,&start.session_id,&id(),&start.cwd).unwrap_err(),"CLAUDE_COMMAND_PUBLISHER_CHANGED");
            Ok(())
        }).unwrap();
        let heartbeat=event(temp.path(),"HEARTBEAT",2,None);store.ingest_claude_event(&pair.token,&heartbeat).unwrap();
        store.with_connection(|c|verify_publisher(c,&pair.token,&start.session_id,&start.instance_id,&start.cwd)).unwrap();
    }
    #[test] fn explicit_queues_are_fifo_and_unknown_blocks_every_later_offer(){
        let temp=tempfile::tempdir().unwrap();let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();let pair=store.create_claude_connection().unwrap();let start=event(temp.path(),"SESSION_START",1,None);let turn=id();
        for e in [&start,&event(temp.path(),"RUNNING",2,Some(turn.clone())),&event(temp.path(),"COMPLETE",3,Some(turn.clone()))]{store.ingest_claude_event(&pair.token,e).unwrap();}
        let key=format!("{PREFIX}{}",start.session_id);store.enable_codex_watch(&key,"Fixture",&start.cwd,&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(turn.clone()),item_id:None,text:String::new()}).unwrap();
        let mut rows=vec![];for n in 0..3{let mut input=intent(&store,&start,&turn);input.mode="QUEUE".into();input.text=format!("Independent message {n}");let reply=store.prepare_watch_reply(&input).unwrap();store.enqueue_claude_manual(&reply,&start.instance_id).unwrap();rows.push(reply);}
        let beat=event(temp.path(),"HEARTBEAT",4,Some(turn));store.ingest_claude_event(&pair.token,&beat).unwrap();
        let first=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_eq!(first.request_id,rows[0].id);assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        let mut after_offer=rows[2].clone();after_offer.id=id();after_offer.text="Independent queue while prior offer is SENDING".into();
        let after_offer=store.prepare_watch_reply(&after_offer).unwrap();store.enqueue_claude_manual(&after_offer,&start.instance_id).unwrap();rows.push(after_offer);
        assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        store.accept_claude_manual_receipt(&pair.token,&ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:first.request_id,session_id:start.session_id.clone(),instance_id:start.instance_id.clone(),cwd:start.cwd.clone(),status:"SENT".into(),message_id:Some(id()),text_sha256:first.text_sha256}).unwrap();
        let second=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_eq!(second.request_id,rows[1].id);
        store.with_connection(|c|{c.execute("UPDATE claude_manual_commands SET offered_at=?2 WHERE request_id=?1",params![second.request_id,now()-31_000]).map_err(db_error)?;Ok(())}).unwrap();
        assert_eq!(store.expire_claude_manual_offers().unwrap(),1);assert_eq!(store.watch_reply(&rows[1].id).unwrap().unwrap().status,"UNKNOWN");assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());assert_eq!(store.watch_reply(&rows[2].id).unwrap().unwrap().status,"QUEUED");
        let mut later=rows[2].clone();later.id=id();let later=store.prepare_watch_reply(&later).unwrap();store.enqueue_claude_manual(&later,&start.instance_id).unwrap();assert_eq!(later.status,"QUEUED");assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());assert_eq!(store.prepare_watch_reply(&rows[2]).unwrap().id,rows[2].id);
        let receipt=ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:second.request_id,session_id:start.session_id.clone(),instance_id:start.instance_id.clone(),cwd:start.cwd.clone(),status:"SENT".into(),message_id:Some(id()),text_sha256:second.text_sha256};
        store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();
        let third=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_eq!(third.request_id,rows[2].id);assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        store.accept_claude_manual_receipt(&pair.token,&ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:third.request_id,session_id:start.session_id.clone(),instance_id:start.instance_id.clone(),cwd:start.cwd.clone(),status:"SENT".into(),message_id:Some(id()),text_sha256:third.text_sha256}).unwrap();
        assert_eq!(store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap().request_id,rows[3].id);
    }
    #[test] fn manual_offer_receipt_restart_and_replays_are_at_most_once(){
        let temp=tempfile::tempdir().unwrap();let path=temp.path().join("router.db");let store=RouterStore::open_at(&path).unwrap();let pair=store.create_claude_connection().unwrap();let start=event(temp.path(),"SESSION_START",1,None);let turn=id();
        store.ingest_claude_event(&pair.token,&start).unwrap();let active=event(temp.path(),"RUNNING",2,Some(turn.clone()));store.ingest_claude_event(&pair.token,&active).unwrap();
        let end=event(temp.path(),"COMPLETE",3,Some(turn.clone()));store.ingest_claude_event(&pair.token,&end).unwrap();
        store.enable_codex_watch(&format!("{PREFIX}{}",start.session_id),"Claude",&start.cwd,&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(turn.clone()),item_id:None,text:String::new()}).unwrap();
        let beat=event(temp.path(),"HEARTBEAT",4,Some(turn.clone()));store.ingest_claude_event(&pair.token,&beat).unwrap();assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        let r=store.prepare_watch_reply(&intent(&store,&start,&turn)).unwrap();store.enqueue_claude_manual(&r,&start.instance_id).unwrap();let cmd=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_eq!(cmd.text,r.text);assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        let receipt=ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:r.id.clone(),session_id:start.session_id.clone(),instance_id:start.instance_id.clone(),cwd:start.cwd.clone(),status:"SENT".into(),message_id:Some(id()),text_sha256:cmd.text_sha256.clone()};
        let mut forged=receipt.clone();forged.text_sha256="0".repeat(64);assert!(store.accept_claude_manual_receipt(&pair.token,&forged).is_err());forged=receipt.clone();forged.instance_id=id();assert!(store.accept_claude_manual_receipt(&pair.token,&forged).is_err());
        drop(store);let store=RouterStore::open_at(path).unwrap();store.recover_watch_replies().unwrap();assert_eq!(store.watch_reply(&r.id).unwrap().unwrap().status,"UNKNOWN");assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();assert_eq!(store.watch_reply(&r.id).unwrap().unwrap().status,"SENT");assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        let mut conflict=r.clone();conflict.text.push('!');assert!(store.prepare_watch_reply(&conflict).is_err());
        store.revoke_claude_connection(&pair.connection_id).unwrap();assert!(store.accept_claude_manual_receipt(&pair.token,&receipt).is_err());
    }
    #[test] fn assistant_requires_exact_review_and_rechecks_revocation_before_native_offer(){
        use super::super::{assistant::AssistantConnectionInput,assistant_actions::{ActionInput,ActionApproval}};
        for revoke in [false,true]{
            let temp=tempfile::tempdir().unwrap();let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();
            let pair=store.create_claude_connection().unwrap();let start=event(temp.path(),"SESSION_START",1,None);let turn=id();
            for e in [&start,&event(temp.path(),"RUNNING",2,Some(turn.clone())),&event(temp.path(),"COMPLETE",3,Some(turn.clone()))]{store.ingest_claude_event(&pair.token,e).unwrap();}
            let key=format!("{PREFIX}{}",start.session_id);
            store.enable_codex_watch(&key,"Fixture",&start.cwd,&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some(turn.clone()),item_id:None,text:String::new()}).unwrap();
            let grant=store.connect_assistant_instance(AssistantConnectionInput{label:"Fixture".into(),expires_at:now()+600000}).unwrap();
            let mut input=intent(&store,&start,&turn);
            let action=store.prepare_assistant_action(&grant.id,ActionInput{request_id:id(),operation:"SEND_CHAT".into(),input:serde_json::json!({"threadId":key,"generation":input.generation,"text":input.text,"mode":"AUTO"})}).unwrap();input.id=action.id.clone();
            assert_eq!(store.prepare_claude_assistant_reply(&input,&start.instance_id).unwrap_err(),"CLAUDE_ASSISTANT_REVIEW_REQUIRED");assert!(store.watch_reply(&input.id).unwrap().is_none());
            store.claim_assistant_action(&grant.id,ActionApproval{action_id:action.id.clone(),expected_hash:action.payload_hash,rule_id:None,use_owner_answer:false,assessment:"Authorized exact fixture text".into()}).unwrap();
            let mut changed=input.clone();changed.text.push('!');assert_eq!(store.prepare_claude_assistant_reply(&changed,&start.instance_id).unwrap_err(),"CLAUDE_ASSISTANT_PAYLOAD_CHANGED");assert!(store.watch_reply(&input.id).unwrap().is_none());
            let reply=store.prepare_claude_assistant_reply(&input,&start.instance_id).unwrap();store.finish_assistant_action(&reply.id,Ok(serde_json::json!({"status":"QUEUED"}))).unwrap();
            if revoke{store.revoke_assistant_grant(&grant.id).unwrap();}
            let beat=event(temp.path(),"HEARTBEAT",4,Some(turn));store.ingest_claude_event(&pair.token,&beat).unwrap();let offer=store.offer_claude_manual(&pair.token,&beat).unwrap();
            if revoke{assert!(offer.is_none());assert_eq!(store.watch_reply(&reply.id).unwrap().unwrap().error_code.as_deref(),Some("CLAUDE_ASSISTANT_AUTHORITY_CHANGED"));}
            else{let offer=offer.unwrap();assert_eq!(offer.text,input.text);assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());store.recover_watch_replies().unwrap();assert_eq!(store.watch_reply(&reply.id).unwrap().unwrap().status,"UNKNOWN");assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());let native=id();store.accept_claude_manual_receipt(&pair.token,&ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:reply.id.clone(),session_id:start.session_id,instance_id:start.instance_id,cwd:start.cwd,status:"SENT".into(),message_id:Some(native.clone()),text_sha256:offer.text_sha256}).unwrap();assert_eq!(store.claude_manual_message_ids(&key).unwrap()[&reply.id],native);}
        }
    }
    #[test]fn pause_or_pending_native_approval_never_dispatches_a_command(){
        let temp=tempfile::tempdir().unwrap();let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();let pair=store.create_claude_connection().unwrap();let start=event(temp.path(),"SESSION_START",1,None);store.ingest_claude_event(&pair.token,&start).unwrap();let turn=id();let active=event(temp.path(),"RUNNING",2,Some(turn.clone()));store.ingest_claude_event(&pair.token,&active).unwrap();let key=format!("{PREFIX}{}",start.session_id);
        store.enable_codex_watch(&key,"Claude",&start.cwd,&codex_watch::WatchSnapshot{state:"RUNNING".into(),turn_id:Some(turn.clone()),item_id:None,text:String::new()}).unwrap();
        let beat=event(temp.path(),"HEARTBEAT",3,Some(turn.clone()));store.ingest_claude_event(&pair.token,&beat).unwrap();store.offer_claude_manual(&pair.token,&beat).unwrap();let mut r=intent(&store,&start,&turn);r.mode="QUEUE".into();let r=store.prepare_watch_reply(&r).unwrap();store.enqueue_claude_manual(&r,&start.instance_id).unwrap();assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        let decision=event(temp.path(),"WAITING_DECISION",4,Some(turn.clone()));store.ingest_claude_event(&pair.token,&decision).unwrap();assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());store.pause_codex_watch(&key).unwrap();let end=event(temp.path(),"COMPLETE",5,Some(turn));store.ingest_claude_event(&pair.token,&end).unwrap();assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());assert_eq!(store.watch_reply(&r.id).unwrap().unwrap().status,"FAILED");
    }
    #[test]fn queue_survives_a_new_turn_and_plugin_reload_but_send_keeps_turn_fence(){
        let temp=tempfile::tempdir().unwrap();let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();let pair=store.create_claude_connection().unwrap();let start=event(temp.path(),"SESSION_START",1,None);
        store.ingest_claude_event_owned(&pair.token,&start,true).unwrap();let key=format!("{PREFIX}{}",start.session_id);
        store.apply_claude_transcript(&start.session_id,&start.cwd,"RUNNING",Some("claude_turn:p1"),None).unwrap();
        store.enable_codex_watch(&key,"Claude",&start.cwd,&codex_watch::WatchSnapshot{state:"RUNNING".into(),turn_id:Some("claude_turn:p1".into()),item_id:None,text:String::new()}).unwrap();
        let mut beat=event(temp.path(),"HEARTBEAT",2,None);store.ingest_claude_event_owned(&pair.token,&beat,true).unwrap();store.offer_claude_manual(&pair.token,&beat).unwrap();
        let mut queued=intent(&store,&start,"claude_turn:p1");queued.mode="QUEUE".into();let queued=store.prepare_watch_reply(&queued).unwrap();store.enqueue_claude_manual(&queued,&start.instance_id).unwrap();
        assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        store.ingest_claude_event_owned(&pair.token,&event(temp.path(),"SESSION_END",3,None),true).unwrap();
        let mut next=event(temp.path(),"SESSION_START",1,None);next.instance_id=id();store.ingest_claude_event_owned(&pair.token,&next,true).unwrap();
        let reply=crate::claude_code::CompleteReply{turn_id:"claude_turn:p2".into(),text:"answer".into(),completed_at:now()};
        store.apply_claude_transcript(&start.session_id,&start.cwd,"COMPLETE",Some(&reply.turn_id),Some(&reply)).unwrap();
        beat.instance_id=next.instance_id.clone();beat.event_id=id();store.ingest_claude_event_owned(&pair.token,&beat,true).unwrap();
        let offered=store.offer_claude_manual(&pair.token,&beat).unwrap().unwrap();assert_eq!(offered.request_id,queued.id);assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        let receipt=ManualReceipt{offer_id:None,reason:None,native_attempted:None,request_id:queued.id.clone(),session_id:start.session_id.clone(),instance_id:next.instance_id.clone(),cwd:start.cwd.clone(),status:"SENT".into(),message_id:Some(id()),text_sha256:offered.text_sha256};
        store.accept_claude_manual_receipt(&pair.token,&receipt).unwrap();assert_eq!(store.watch_reply(&queued.id).unwrap().unwrap().status,"SENT");
        let stale=store.prepare_watch_reply(&intent(&store,&start,"claude_turn:p1")).unwrap();store.enqueue_claude_manual(&stale,&next.instance_id).unwrap();assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());
        assert_eq!(store.watch_reply(&stale.id).unwrap().unwrap().error_code.as_deref(),Some("CLAUDE_TURN_CHANGED"));
    }
    #[test]fn newly_reloaded_exact_session_uses_explicit_native_queue_without_claiming_idle(){
        let temp=tempfile::tempdir().unwrap();let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();let pair=store.create_claude_connection().unwrap();let start=event(temp.path(),"SESSION_START",1,None);store.ingest_claude_event(&pair.token,&start).unwrap();let key=format!("{PREFIX}{}",start.session_id);
        store.enable_codex_watch(&key,"Claude",&start.cwd,&codex_watch::WatchSnapshot{state:"UNKNOWN".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
        let beat=event(temp.path(),"HEARTBEAT",2,None);store.ingest_claude_event(&pair.token,&beat).unwrap();store.offer_claude_manual(&pair.token,&beat).unwrap();
        let mut r=intent(&store,&start,"unconfirmed");r.mode="QUEUE".into();r.expected_turn_id=None;let r=store.prepare_watch_reply(&r).unwrap();store.enqueue_claude_manual(&r,&start.instance_id).unwrap();assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_some());assert!(store.offer_claude_manual(&pair.token,&beat).unwrap().is_none());assert_eq!(store.claude_session(&start.session_id).unwrap().state,"SESSION_START");
    }
}

/// An offered relay or manual reply whose receipt never arrived.
#[derive(Clone, Debug, PartialEq)]
pub struct UnconfirmedDelivery { pub id: String, pub bridge: bool, pub text: String, pub offered_at: i64 }
impl RouterStore {
    /// Offered deliveries into one session that are still unconfirmed.
    pub fn claude_unconfirmed_deliveries(&self, session: &str) -> Result<Vec<UnconfirmedDelivery>, String> { self.with_connection(|c| {
        let mut out = Vec::new();
        let mut q = c.prepare("SELECT r.id,r.text,m.offered_at FROM claude_manual_commands m JOIN watch_replies r ON r.id=m.request_id WHERE m.session_id=?1 AND m.offered_at IS NOT NULL AND r.status IN ('SENDING','UNKNOWN')").map_err(db_error)?;
        for row in q.query_map([session], |r| Ok(UnconfirmedDelivery { id: r.get(0)?, bridge: false, text: r.get(1)?, offered_at: r.get(2)? })).map_err(db_error)? { out.push(row.map_err(db_error)?); }
        let mut q = c.prepare("SELECT b.handoff_id,h.approved_text,b.offered_at FROM claude_bridge_commands b JOIN handoffs h ON h.id=b.handoff_id WHERE b.session_id=?1 AND b.offered_at IS NOT NULL AND h.status='SENDING'").map_err(db_error)?;
        for row in q.query_map([session], |r| Ok(UnconfirmedDelivery { id: r.get(0)?, bridge: true, text: r.get(1)?, offered_at: r.get(2)? })).map_err(db_error)? { out.push(row.map_err(db_error)?); }
        Ok(out)
    })}
    /// Settles an unconfirmed delivery as SENT from the native transcript row the
    /// plugin's submission produced (exact session, plugin origin, exact text).
    pub fn settle_claude_delivery_from_transcript(&self, delivery: &UnconfirmedDelivery, message_id: &str) -> Result<bool, String> { self.with_connection(|c| {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let changed = if delivery.bridge {
            let n = tx.execute("UPDATE handoffs SET status='SENT',sent_at=?2,error_code=NULL,error_message=NULL WHERE id=?1 AND status='SENDING'", params![delivery.id, now()]).map_err(db_error)?;
            if n > 0 { tx.execute("UPDATE claude_bridge_commands SET message_id=?2 WHERE handoff_id=?1", params![delivery.id, message_id]).map_err(db_error)?; super::bridge_notifications::mark_sent_source_handled(&tx, &delivery.id, now())?; }
            n
        } else {
            let n = tx.execute("UPDATE watch_replies SET status='SENT',error_code=NULL,updated_at=?2 WHERE id=?1 AND status IN ('SENDING','UNKNOWN')", params![delivery.id, now()]).map_err(db_error)?;
            if n > 0 { tx.execute("UPDATE claude_manual_commands SET message_id=?2 WHERE request_id=?1", params![delivery.id, message_id]).map_err(db_error)?; }
            n
        };
        tx.commit().map_err(db_error)?; Ok(changed > 0)
    })}
}
/// A relay waits at most this long for the Claude Code session to become idle.
pub const CLAUDE_BRIDGE_WAIT_MS: i64 = 15 * 60_000;
fn fail_bridge(c:&Connection,handoff:&str,code:&str,message:&str)->Result<(),String>{
    c.execute("UPDATE handoffs SET status='FAILED',failed_at=?2,error_code=?3,error_message=?4 WHERE id=?1 AND status='SENDING'",params![handoff,now(),code,message]).map_err(db_error)?;Ok(())
}
/// Owner-approved Bridge relays ride the same authenticated heartbeat as manual
/// replies, only when the exact session is idle and no manual reply is open.
fn bridge_offer(c:&Connection,event:&Event)->Result<Option<ManualCommand>,String>{
    let row:Option<(String,String,String,String)>=c.query_row("SELECT b.handoff_id,h.approved_text,b.instance_id,b.cwd FROM claude_bridge_commands b JOIN handoffs h ON h.id=b.handoff_id WHERE b.session_id=?1 AND h.status='SENDING' AND b.offered_at IS NULL ORDER BY b.enqueued_at LIMIT 1",[&event.session_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(db_error)?;
    let Some((handoff,text,instance,cwd))=row else {return Ok(None)};
    let _=&instance;
    if !crate::claude_code::within_root(&cwd,&event.cwd) {fail_bridge(c,&handoff,"CLAUDE_TARGET_CHANGED","Claude Code 会话已变化，本次没有发送。")?;return Ok(None);}
    let state:String=c.query_row("SELECT state FROM claude_sessions WHERE session_id=?1",[&event.session_id],|r|r.get(0)).map_err(db_error)?;
    if !matches!(state.as_str(),"COMPLETE"|"FAILED"|"INTERRUPTED"|"EMPTY"|"LIMITED") {return Ok(None);}
    let manual:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM claude_manual_commands m JOIN watch_replies r ON r.id=m.request_id WHERE m.session_id=?1 AND r.status IN ('SENDING','UNKNOWN'))",[&event.session_id],|r|r.get(0)).map_err(db_error)?;
    if manual {return Ok(None);}
    c.execute("UPDATE claude_bridge_commands SET offered_at=?2,instance_id=?3,cwd=?4 WHERE handoff_id=?1 AND offered_at IS NULL",params![handoff,now(),event.instance_id,event.cwd]).map_err(db_error)?;
    Ok(Some(ManualCommand{mode:"SEND".into(),expected_turn_id:None,offer_id:None,retry_of_offer_id:None,request_id:handoff,session_id:event.session_id.clone(),instance_id:event.instance_id.clone(),cwd:event.cwd.clone(),text_sha256:format!("{:x}",Sha256::digest(text.as_bytes())),text}))
}
fn bridge_receipt(c:&Connection,input:&ManualReceipt)->Result<(),String>{
    let (sid,instance,cwd,text,status,offered,message):(String,String,String,String,String,Option<i64>,Option<String>)=c.query_row("SELECT b.session_id,b.instance_id,b.cwd,h.approved_text,h.status,b.offered_at,b.message_id FROM claude_bridge_commands b JOIN handoffs h ON h.id=b.handoff_id WHERE b.handoff_id=?1",[&input.request_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))).map_err(db_error)?;
    if sid!=input.session_id||instance!=input.instance_id||cwd!=input.cwd||offered.is_none()||format!("{:x}",Sha256::digest(text.as_bytes()))!=input.text_sha256{return Err("CLAUDE_RECEIPT_TARGET_MISMATCH".into());}
    let target=match input.status.as_str(){"SENT"=>"SENT","NOT_SENT"=>"FAILED",_=>"SENDING"};
    if status!="SENDING"{return if status==target&&message==input.message_id{Ok(())}else{Err("CLAUDE_RECEIPT_CONFLICT".into())};}
    match target {
        "SENT"=>{c.execute("UPDATE handoffs SET status='SENT',sent_at=?2,error_code=NULL,error_message=NULL WHERE id=?1",params![input.request_id,now()]).map_err(db_error)?;super::bridge_notifications::mark_sent_source_handled(c,&input.request_id,now())?;}
        "FAILED"=>{c.execute("UPDATE handoffs SET status='FAILED',failed_at=?2,error_code='CLAUDE_NOT_SENT',error_message='Claude Code 没有接收这条转发，可以重新转发。' WHERE id=?1",params![input.request_id,now()]).map_err(db_error)?;}
        _=>{c.execute("UPDATE handoffs SET error_code='CLAUDE_DELIVERY_UNCONFIRMED',error_message='Claude Code 是否收到尚未确认，不会自动重发。' WHERE id=?1",params![input.request_id]).map_err(db_error)?;}
    }
    c.execute("UPDATE claude_bridge_commands SET message_id=?2 WHERE handoff_id=?1",params![input.request_id,input.message_id]).map_err(db_error)?;
    Ok(())
}

#[cfg(test)]mod pending_offer_index_regression{
 use super::*;
 #[test]fn heartbeat_offer_does_not_scan_all_reply_history_after_reopen(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");drop(RouterStore::open_at(&path).unwrap());let s=RouterStore::open_at(&path).unwrap();
  s.with_connection(|c|{let mut q=c.prepare(&format!("EXPLAIN QUERY PLAN {CLAUDE_MANUAL_OFFER_SQL}")).unwrap();let plan=q.query_map(["exact-native-session"],|r|r.get::<_,String>(3)).unwrap().collect::<Result<Vec<_>,_>>().unwrap();assert!(plan.iter().any(|v|v.contains("claude_manual_pending_session")),"{plan:?}");assert!(!plan.iter().any(|v|v.starts_with("SCAN r")),"{plan:?}");Ok(())}).unwrap();
 }
}
