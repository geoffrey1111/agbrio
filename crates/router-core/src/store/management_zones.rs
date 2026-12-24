//! Owner-local responsibility metadata. Does not alter native parents or grants.
use super::*;
use serde::Deserialize;
use serde_json::json;

#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Conversation {
    pub thread_id:String,pub label:String,pub provider:String,pub cwd:String,
    pub generation:i64,pub state:String,pub checked_at:i64,pub available:bool,pub watch_enabled:bool,
}
#[derive(Clone,PartialEq,Eq,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Change {
    pub request_id:String,pub action:String,
    pub zone_id:Option<String>,pub revision:Option<i64>,pub name:Option<String>,
    pub manager_id:Option<String>,pub thread_id:Option<String>,
    pub generation:Option<i64>,pub from_revision:Option<i64>,pub from_zone_id:Option<String>,pub thread_ids:Option<Vec<String>>,
    #[serde(skip_serializing_if="Option::is_none")]pub report_mode:Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]pub report_target_zone_id:Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]pub auto_continue:Option<bool>,
    #[serde(skip_serializing_if="Option::is_none")]pub auto_continue_review:Option<bool>,
}
#[derive(Clone,PartialEq,Eq,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ExecutorTarget {pub thread_id:String,pub generation:i64}
fn detach_member(tx: &rusqlite::Transaction<'_>, zone: &str, thread: &str) -> Result<bool,String> {
    if tx.execute("DELETE FROM management_members WHERE thread_id=?1 AND zone_id=?2", params![thread,zone]).map_err(db_error)? == 0 {
        return Ok(false);
    }
    tx.execute("UPDATE claude_codex_subscriptions SET status='CANCELLED' WHERE thread_id=?1 AND management_zone_id=?2", params![thread,zone]).map_err(db_error)?;
    tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE status='READY' AND subscription_id IN(SELECT id FROM claude_codex_subscriptions WHERE thread_id=?1 AND management_zone_id=?2)", params![thread,zone]).map_err(db_error)?;
    Ok(true)
}

pub(super) fn conversation(c:&Connection,id:&str)->Result<Conversation,String>{
    if let Some(sid)=id.strip_prefix("claude_code:"){
        if !crate::claude_code::native_id(sid){return Err("MANAGEMENT_CONVERSATION_INVALID".into());}
        return c.query_row("SELECT s.cwd,s.state,s.checked_at,s.lease_until,COALESCE(w.generation,1),COALESCE(w.label,''),COALESCE(w.enabled,0)
            FROM (
                SELECT cwd,state,checked_at,lease_until FROM claude_sessions WHERE session_id=?2
                UNION ALL
                SELECT cwd,'DESKTOP',checked_at,0 FROM management_claude_desktop d
                    WHERE d.session_id=?2 AND NOT EXISTS(SELECT 1 FROM claude_sessions WHERE session_id=d.session_id)
            ) s LEFT JOIN codex_watches w ON w.thread_id=?1",params![id,sid],|r|{
            let label:String=r.get(5)?;
            Ok(Conversation{thread_id:id.into(),label:if label.is_empty(){format!("Claude Code · {}",&sid[..8])}else{label},provider:"CLAUDE_CODE".into(),cwd:r.get(0)?,state:r.get(1)?,checked_at:r.get(2)?,available:r.get::<_,i64>(3)?>now(),generation:r.get(4)?,watch_enabled:r.get(6)?})
        }).map_err(|_|"MANAGEMENT_CONVERSATION_UNAVAILABLE".into());
    }
    if let Some((agent,_))=crate::acp::split(id){
      return c.query_row("SELECT w.label,w.cwd,w.generation,COALESCE(json_extract(w.snapshot_json,'$.state'),'UNKNOWN'),w.checked_at,w.enabled,w.error_code FROM codex_watches w JOIN managed_conversations m ON m.thread_id=w.thread_id AND m.cwd=w.cwd AND m.provider=?2 WHERE w.thread_id=?1",[id,agent.id],|r|Ok(Conversation{thread_id:id.into(),label:r.get(0)?,provider:agent.id.into(),cwd:r.get(1)?,generation:r.get(2)?,state:r.get(3)?,checked_at:r.get(4)?,available:r.get::<_,bool>(5)?&&r.get::<_,Option<String>>(6)?.is_none(),watch_enabled:r.get(5)?})).map_err(|_|"MANAGEMENT_CONVERSATION_UNAVAILABLE".into());
    }
    let provider=if id.starts_with("pi:"){"PI"}else{"CODEX"};
    let native=id.strip_prefix("pi:").unwrap_or(id);
    if Uuid::parse_str(native).is_err(){return Err("MANAGEMENT_CONVERSATION_INVALID".into());}
    c.query_row("SELECT label,cwd,generation,COALESCE(json_extract(snapshot_json,'$.state'),'UNKNOWN'),checked_at,enabled,error_code FROM codex_watches WHERE thread_id=?1",[id],|r|Ok(Conversation{thread_id:id.into(),label:r.get(0)?,provider:provider.into(),cwd:r.get(1)?,generation:r.get(2)?,state:r.get(3)?,checked_at:r.get(4)?,available:r.get::<_,bool>(5)?&&r.get::<_,Option<String>>(6)?.is_none(),watch_enabled:r.get(5)?})).map_err(|_|"MANAGEMENT_CONVERSATION_UNAVAILABLE".into())
}
fn revision(c:&Connection,id:&str,expected:Option<i64>)->Result<i64,String>{
    let actual=c.query_row("SELECT revision FROM management_zones WHERE id=?1",[id],|r|r.get::<_,i64>(0)).optional().map_err(db_error)?.ok_or("MANAGEMENT_ZONE_NOT_FOUND")?;
    if Some(actual)!=expected{return Err("MANAGEMENT_CHANGED_REFRESH".into());}Ok(actual)
}
fn change_receipt(c:&Connection,request_id:&str,hash:&str)->Result<Option<Value>,String>{
    let Some((old,receipt))=c.query_row("SELECT payload_hash,receipt_json FROM management_changes WHERE request_id=?1",[request_id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional().map_err(db_error)? else{return Ok(None);};
    if old!=hash{return Err("MANAGEMENT_REQUEST_CONFLICT".into());}
    serde_json::from_str(&receipt).map(Some).map_err(|_|"MANAGEMENT_RECEIPT_INVALID".into())
}
fn name(value:Option<&str>)->Result<&str,String>{
    let name=value.map(str::trim).filter(|n|!n.is_empty()&&n.chars().count()<=80&&!n.chars().any(char::is_control)).ok_or("MANAGEMENT_NAME_INVALID")?;Ok(name)
}
fn manager(c:&Connection,id:&str)->Result<(),String>{
    let row=conversation(c,id)?;
    if row.provider=="PI"{return Err("MANAGEMENT_MANAGER_UNSUPPORTED".into());}
    if c.query_row("SELECT EXISTS(SELECT 1 FROM management_members WHERE thread_id=?1)",[id],|r|r.get::<_,bool>(0)).map_err(db_error)?{return Err("MANAGEMENT_MANAGER_IS_EXECUTOR".into());}
    Ok(())
}
fn manager_has_undelivered_notices(c:&Connection,zone:&str)->Result<bool,String>{
 c.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.management_zone_id=?1 AND n.kind!='AWAITING_MANAGER' AND n.status IN('READY','BACKLOG','BATCHED','UNKNOWN'))",[zone],|r|r.get(0)).map_err(db_error)
}
/// Owner-appointed managers are first-class chat destinations even without a
/// separate visible watch. Pin the seat epoch, native identity and directory;
/// do not create a watch, revive an explicit removal or expand any grant.
pub(super) fn manager_chat_context(c:&Connection,id:&str)->Result<codex_watch::CodexWatch,String>{
    claude_manual::native_id(id)?;
    if c.query_row("SELECT EXISTS(SELECT 1 FROM watch_removed_items WHERE kind='WATCH' AND id=?1)",[id],|r|r.get::<_,bool>(0)).map_err(db_error)?{return Err("WATCH_NOT_FOUND".into());}
    let seat:Option<(String,i64)>=c.query_row("SELECT id,manager_epoch FROM management_zones WHERE manager_id=?1 ORDER BY id LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
    let Some((zone,epoch))=seat else{return Err("WATCH_NOT_FOUND".into())};
    let row=conversation(c,id)?;
    if !Path::new(&row.cwd).is_absolute(){return Err("WATCH_PROJECT_UNAVAILABLE".into());}
    let hash=length_prefixed_hash(&[b"management-claude-chat-v1",zone.as_bytes(),&epoch.to_be_bytes(),id.as_bytes(),row.cwd.as_bytes()]);
    let generation=-(i64::from_str_radix(&hash[..13],16).map_err(|_|"REPLY_CONTEXT_INVALID")?+1);
    Ok(codex_watch::CodexWatch{runtime:codex_watch::observed_runtime(id,&row.cwd),thread_id:id.into(),label:row.label,cwd:row.cwd,enabled:true,generation,snapshot:codex_watch::WatchSnapshot{state:"UNKNOWN".into(),turn_id:None,item_id:None,text:String::new()},checked_at:row.checked_at,error_code:None,retry_after:0,send_count:0,shown_at:0,changed_at:0})
}
pub(super) fn assigned_manager(c:&Connection,thread:&str)->Result<Option<String>,String>{
    c.query_row("SELECT z.manager_id FROM management_members m JOIN management_zones z ON z.id=m.zone_id WHERE m.thread_id=?1",[thread],|r|r.get::<_,Option<String>>(0)).optional().map(Option::flatten).map_err(db_error)
}
pub(super) fn validate_subscription(c:&Connection,s:&codex_notices::Subscription)->Result<(),String>{
    if super::management_reporting::validate(c,s)?.is_some(){return Ok(())}
    if s.status!="ACTIVE"{return Err("MANAGEMENT_ROUTE_CHANGED_REFRESH".into());}
    let zone=s.management_zone_id.as_deref().ok_or("MANAGEMENT_ROUTE_INVALID")?;
    let(row,epoch):(String,i64)=c.query_row("SELECT z.manager_id,z.manager_epoch FROM management_zones z JOIN management_members m ON m.zone_id=z.id WHERE z.id=?1 AND m.thread_id=?2",params![zone,s.binding.thread_id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|"MANAGEMENT_ROUTE_CHANGED_REFRESH")?;
    let expected=if s.receiver_provider=="CLAUDE_CODE"{format!("claude_code:{}",s.binding.receiver_sid)}else{s.binding.receiver_sid.clone()};
    let manager=conversation(c,&row)?;let source=conversation(c,&s.binding.thread_id)?;
    if !source.watch_enabled{return Err("MANAGEMENT_SOURCE_NOT_WATCHED".into());}
    if row!=expected||Some(epoch)!=s.management_revision||manager.cwd!=s.binding.receiver_cwd||source.cwd!=s.binding.source_cwd||source.generation!=s.binding.generation{return Err("MANAGEMENT_ROUTE_CHANGED_REFRESH".into());}
    Ok(())
}
pub(super) fn validate_reply_route(c:&Connection,reply:&str)->Result<(),String>{
    let row=c.query_row("SELECT s.*,n.text AS fixed_text,n.status AS notice_status,w.text AS attempted_text,w.mode AS reply_mode,w.options_json AS reply_options,n.kind AS notice_kind FROM management_codex_attempts a JOIN claude_codex_notices n ON n.id=a.notice_id JOIN claude_codex_subscriptions s ON s.id=n.subscription_id JOIN watch_replies w ON w.id=a.reply_id WHERE a.reply_id=?1",[reply],|r|Ok((codex_notices::subscription(r)?,r.get::<_,String>("fixed_text")?,r.get::<_,String>("notice_status")?,r.get::<_,String>("attempted_text")?,r.get::<_,String>("reply_mode")?,r.get::<_,String>("reply_options")?,r.get::<_,String>("notice_kind")?))).optional().map_err(db_error)?;
    if let Some((subscription,fixed,status,attempted,mode,options,kind))=row{
        let root:String=c.query_row("SELECT notice_id FROM management_codex_attempts WHERE reply_id=?1",[reply],|r|r.get(0)).map_err(db_error)?;super::notice_batches::validate(c,&root)?;super::notice_batches::require_idle(c,&root)?;
        validate_subscription(c,&subscription)?;
        super::management_reminders::validate_native_kind(&kind)?;
        let options:Value=serde_json::from_str(&options).map_err(|_|"MANAGEMENT_RECEIPT_INVALID")?;
        if !crate::acp::can_be_woken(&subscription.receiver_provider)||fixed!=attempted||status!="UNKNOWN"||!(if crate::acp::is_provider(&subscription.receiver_provider){matches!(mode.as_str(),"SEND"|"QUEUE")}else{matches!(mode.as_str(),"SEND"|"STEER")})||options!=json!({"model":null,"effort":null,"attachments":[]}){return Err("MANAGEMENT_RECEIPT_INVALID".into());}
    }Ok(())
}
fn rehome_ready(c:&Connection)->Result<(),String>{
    let mut q=c.prepare("SELECT old.id,current.id FROM claude_codex_notices old JOIN claude_codex_subscriptions previous ON previous.id=old.subscription_id JOIN management_members m ON m.thread_id=previous.thread_id JOIN claude_codex_subscriptions current ON current.thread_id=m.thread_id AND current.management_zone_id=m.zone_id AND current.status='ACTIVE' AND current.generation=previous.generation AND current.source_cwd=previous.source_cwd WHERE old.status='READY' AND NOT EXISTS(SELECT 1 FROM management_notice_batches b WHERE b.root_id=old.id) AND previous.status!='ACTIVE' AND previous.id!=current.id ORDER BY old.created_at LIMIT 512").map_err(db_error)?;
    let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
    for(old,current)in rows{
        let n=c.query_row("SELECT * FROM claude_codex_notices WHERE id=?1",[&old],codex_notices::notice).map_err(db_error)?;
        let s=c.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&current],codex_notices::subscription).map_err(db_error)?;
        if validate_subscription(c,&s).is_err()||n.kind=="AWAITING_MANAGER"{continue;}
        codex_notices::enqueue(c,&s,&n.turn_id,&n.kind,&n.source_state,n.request_id.as_deref(),n.created_at)?;
        let copied:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_notices WHERE subscription_id=?1 AND turn_id=?2 AND kind=?3 AND source_state=?4 AND request_id IS ?5)",params![current,n.turn_id,n.kind,n.source_state,n.request_id],|r|r.get(0)).map_err(db_error)?;
        if copied{c.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE id=?1 AND status='READY'",[old]).map_err(db_error)?;}
    }Ok(())
}
fn sync_zone(c:&Connection,zone:&str)->Result<(),String>{
    let target:Option<(Option<String>,i64)>=c.query_row("SELECT manager_id,manager_epoch FROM management_zones WHERE id=?1",[zone],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
    let Some((Some(target),epoch))=target else{return Ok(())};let Ok(receiver)=conversation(c,&target)else{return Ok(())};
    let sid=target.strip_prefix("claude_code:").unwrap_or(&target);
    let mut q=c.prepare("SELECT thread_id FROM management_members WHERE zone_id=?1 ORDER BY joined_at,thread_id").map_err(db_error)?;
    let sources=q.query_map([zone],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
    for thread in sources{
        let Ok(source)=conversation(c,&thread)else{continue};
        let id=length_prefixed_hash(&[b"management-route-v1",zone.as_bytes(),&epoch.to_be_bytes(),thread.as_bytes(),&source.generation.to_be_bytes(),source.cwd.as_bytes(),receiver.cwd.as_bytes()]);
        // Even an already-current route can have legacy subscriptions created by
        // the manager's registration path. Retire competitors before returning.
        if c.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_subscriptions WHERE id=?1 AND status='ACTIVE')",[&id],|r|r.get::<_,bool>(0)).map_err(db_error)?{
            c.execute("UPDATE claude_codex_subscriptions SET status='CANCELLED' WHERE thread_id=?1 AND id!=?2 AND status='ACTIVE'",params![thread,id]).map_err(db_error)?;
            continue;
        }
        let active:i64=c.query_row("SELECT count(*) FROM claude_codex_subscriptions WHERE receiver_sid=?1 AND receiver_provider=?2 AND status='ACTIVE' AND thread_id!=?3",params![sid,receiver.provider,thread],|r|r.get(0)).map_err(db_error)?;
        if active>=128{return Err("MANAGEMENT_MANAGER_CAPACITY".into());}
        let mut q=c.prepare("SELECT n.* FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.thread_id=?1 AND s.generation=?2 AND s.source_cwd=?3 AND s.status='ACTIVE' AND n.status='READY' AND NOT EXISTS(SELECT 1 FROM management_notice_batches b WHERE b.root_id=n.id) ORDER BY n.created_at").map_err(db_error)?;
        let waiting=q.query_map(params![thread,source.generation,source.cwd],codex_notices::notice).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
        // Retire only unattempted dispatch; UNKNOWN retains its original exact
        // recipient/claim and must settle before the same event is handed over.
        c.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE status='READY' AND subscription_id IN(SELECT id FROM claude_codex_subscriptions WHERE thread_id=?1 AND status='ACTIVE')",[&thread]).map_err(db_error)?;
        c.execute("UPDATE claude_codex_subscriptions SET status='CANCELLED' WHERE thread_id=?1 AND status='ACTIVE'",[&thread]).map_err(db_error)?;
        c.execute("INSERT INTO claude_codex_subscriptions(id,receiver_sid,receiver_cwd,thread_id,generation,source_cwd,anchor_turn,mode,expires_at,created_at,management_zone_id,management_revision,receiver_provider) VALUES(?1,?2,?3,?4,?5,?6,'await-first-turn','TASK',253402300799000,?7,?8,?9,?10) ON CONFLICT(id) DO UPDATE SET status='ACTIVE'",params![id,sid,receiver.cwd,thread,source.generation,source.cwd,now(),zone,epoch,receiver.provider]).map_err(db_error)?;
        c.execute("UPDATE management_members SET generation=?2 WHERE thread_id=?1",params![thread,source.generation]).map_err(db_error)?;
        let subscription=c.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&id],codex_notices::subscription).map_err(db_error)?;
        for n in waiting.into_iter().filter(|n|n.kind!="AWAITING_MANAGER"){codex_notices::enqueue(c,&subscription,&n.turn_id,&n.kind,&n.source_state,n.request_id.as_deref(),n.created_at)?;}
    }
    Ok(())
}
impl RouterStore {
    /// A reviewed explicit join, never native caller attestation or a transfer.
    /// Only conversations durably created by this same active grant are eligible.
    pub fn add_assistant_created_management_executor(&self,action:&str,zone:&str,expected:i64,manager_id:&str,thread:&str,generation:i64)->Result<Value,String>{
        self.add_management_executors_for(action,zone,expected,&[ExecutorTarget{thread_id:thread.into(),generation}],Some((action,manager_id)))
    }
    pub fn require_management_intent(&self,reply:&str)->Result<(),String>{self.with_connection(|c|{
        if !c.query_row("SELECT EXISTS(SELECT 1 FROM management_codex_attempts WHERE reply_id=?1)",[reply],|r|r.get::<_,bool>(0)).map_err(db_error)?{return Err("MANAGEMENT_RECEIPT_INVALID".into());}
        validate_reply_route(c,reply)
    })}
    /// Current-user owner action: attach exact watched conversations and their
    /// notification routes together. Never transfer membership implicitly.
    pub fn add_management_executors(&self,request:&str,zone:&str,expected:i64,targets:&[ExecutorTarget])->Result<Value,String>{
        self.add_management_executors_for(request,zone,expected,targets,None)
    }
    fn add_management_executors_for(&self,request:&str,zone:&str,expected:i64,targets:&[ExecutorTarget],assistant:Option<(&str,&str)>)->Result<Value,String>{
        if Uuid::parse_str(request).is_err()||Uuid::parse_str(zone).is_err()||expected<1||
            targets.is_empty()||targets.len()>32||
            targets.iter().map(|t|&t.thread_id).collect::<std::collections::HashSet<_>>().len()!=targets.len(){
            return Err("MANAGEMENT_REQUEST_INVALID".into());
        }
        let identity=serde_json::to_vec(&("ADD_ZONE_EXECUTORS",zone,expected,targets)).map_err(|_|"MANAGEMENT_REQUEST_INVALID")?;
        let hash=format!("{:x}",Sha256::digest(identity));
        self.with_connection(|c|{
            let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
            if let Some(receipt)=change_receipt(&tx,request,&hash)?{return Ok(receipt);}
            if let Some((action,manager_id))=assistant {
            let (gid,input,basis):(String,String,Option<String>)=tx.query_row("SELECT grant_id,input_json,basis FROM assistant_actions WHERE id=?1 AND operation='ENABLE_WATCH' AND status='EXECUTING'",[action],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"MANAGEMENT_REVIEW_REQUIRED")?;
            if super::assistant::active(&tx,&gid)?.scope!="INSTANCE"||basis.is_none(){return Err("MANAGEMENT_REVIEW_REQUIRED".into());}
            let input:Value=serde_json::from_str(&input).map_err(|_|"MANAGEMENT_REVIEW_REQUIRED")?;
            if input["threadId"]!=targets[0].thread_id||input["management"]!=json!({"zoneId":zone,"revision":expected,"managerId":manager_id,"generation":targets[0].generation}){return Err("MANAGEMENT_REVIEW_PAYLOAD_CHANGED".into());}
            let actual:Option<String>=tx.query_row("SELECT manager_id FROM management_zones WHERE id=?1 AND revision=?2",params![zone,expected],|r|r.get(0)).map_err(|_|"MANAGEMENT_ZONE_CHANGED_REFRESH")?;
            if actual.as_deref()!=Some(manager_id){return Err("MANAGEMENT_ZONE_CHANGED_REFRESH".into());}
            let created:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM assistant_actions WHERE grant_id=?1 AND operation='CREATE_CHAT' AND +status='APPLIED' AND json_extract(result_json,'$.threadId')=?2)",params![gid,targets[0].thread_id],|r|r.get(0)).map_err(db_error)?;
            if !created{return Err("MANAGEMENT_SAME_GRANT_CREATION_REQUIRED".into());}
            }
            let current=revision(&tx,zone,Some(expected))?;
            let manager_id=tx.query_row("SELECT manager_id FROM management_zones WHERE id=?1",[zone],|r|r.get::<_,Option<String>>(0)).map_err(db_error)?.ok_or("MANAGEMENT_MANAGER_REQUIRED")?;
            manager(&tx,&manager_id)?;
            let at=now();
            let mut added=Vec::new();let mut already_assigned=Vec::new();
            for target in targets{
                let thread=&target.thread_id;
                let source=conversation(&tx,thread)?;
                if !source.watch_enabled{return Err("MANAGEMENT_ENABLE_WATCH_FIRST".into());}
                if source.generation!=target.generation{return Err("MANAGEMENT_SOURCE_CHANGED_REFRESH".into());}
                if tx.query_row("SELECT EXISTS(SELECT 1 FROM management_zones WHERE manager_id=?1)",[thread],|r|r.get::<_,bool>(0)).map_err(db_error)?{
                    return Err("MANAGEMENT_EXECUTOR_IS_MANAGER".into());
                }
                let old=tx.query_row("SELECT zone_id FROM management_members WHERE thread_id=?1",[thread],|r|r.get::<_,String>(0)).optional().map_err(db_error)?;
                if let Some(old)=old{
                    if old!=zone{return Err("MANAGEMENT_ALREADY_ASSIGNED_USE_TRANSFER".into());}
                    already_assigned.push(thread);
                }else{
                    tx.execute("INSERT INTO management_members(thread_id,zone_id,generation,joined_at) VALUES(?1,?2,?3,?4)",params![thread,zone,target.generation,at]).map_err(db_error)?;
                    added.push(thread);
                }
            }
            let next=if added.is_empty(){current}else{
                tx.execute("UPDATE management_zones SET revision=revision+1,updated_at=?2 WHERE id=?1",params![zone,at]).map_err(db_error)?;
                current+1
            };
            sync_zone(&tx,zone)?;
            let receipt=json!({"requestId":request,"zoneId":zone,"managerId":manager_id,"revision":next,"addedThreadIds":added,"alreadyAssignedThreadIds":already_assigned,"appliedAt":at});
            tx.execute("INSERT INTO management_changes(request_id,payload_hash,receipt_json,created_at) VALUES(?1,?2,?3,?4)",params![request,hash,receipt.to_string(),at]).map_err(db_error)?;
            tx.commit().map_err(db_error)?;
            Ok(receipt)
        })
    }
    pub fn management_active(&self)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT EXISTS(SELECT 1 FROM management_zones)",[],|r|r.get(0)).map_err(db_error))}
    pub fn management_assignment(&self,thread:&str)->Result<Option<Value>,String>{self.with_connection(|c|{
        let row:Option<(String,Option<String>,i64)>=c.query_row("SELECT z.id,z.manager_id,z.revision FROM management_members m JOIN management_zones z ON z.id=m.zone_id WHERE m.thread_id=?1",[thread],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(db_error)?;
        Ok(row.map(|(id,manager,revision)|{let cwd=manager.as_deref().and_then(|id|conversation(c,id).ok()).map(|r|r.cwd);json!({"zoneId":id,"managerId":manager,"managerCwd":cwd,"revision":revision})}))
    })}
    pub fn management_codex_deliveries(&self)->Result<Vec<(codex_notices::Notice,codex_notices::Subscription,Option<String>,i64)>,String>{self.with_connection(|c|{
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let routes={let mut q=tx.prepare("SELECT DISTINCT receiver_provider,receiver_sid,receiver_cwd FROM claude_codex_subscriptions WHERE receiver_provider NOT IN ('CLAUDE_CODE','PI') AND status='ACTIVE' AND management_zone_id IS NOT NULL").map_err(db_error)?;let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;rows};
        for(provider,sid,cwd)in routes{super::notice_batches::prepare(&tx,&provider,&sid,&cwd,now())?;}
        tx.commit().map_err(db_error)?;

        let mut q=c.prepare("SELECT n.id,a.reply_id,COALESCE(a.attempt,1) FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id LEFT JOIN management_codex_attempts a ON a.notice_id=n.id WHERE s.receiver_provider NOT IN ('CLAUDE_CODE','PI') AND s.management_zone_id IS NOT NULL AND ((n.status='READY' AND s.status='ACTIVE' AND NOT EXISTS(SELECT 1 FROM management_notice_pending pending WHERE pending.notice_id=n.id)) OR n.status='UNKNOWN') AND COALESCE(a.retry_at,0)<=?1 ORDER BY CASE n.kind WHEN 'QUESTION' THEN 0 ELSE 1 END,n.created_at LIMIT 16").map_err(db_error)?;
        let rows=q.query_map([now()],|r|Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,i64>(2)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
        rows.into_iter().map(|(id,reply,attempt)|{let n=c.query_row("SELECT * FROM claude_codex_notices WHERE id=?1",[id],codex_notices::notice).map_err(db_error)?;let s=c.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],codex_notices::subscription).map_err(db_error)?;Ok((n,s,reply,attempt))}).collect()
    })}
    pub fn claim_management_codex_notice(&self,id:&str,intent:&super::watch_reply::WatchReply)->Result<bool,String>{self.with_connection(|c|{
        if Uuid::parse_str(&intent.id).is_err(){return Err("MANAGEMENT_RECEIPT_INVALID".into());}
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let n=tx.query_row("SELECT * FROM claude_codex_notices WHERE id=?1",[id],codex_notices::notice).map_err(db_error)?;
        let s=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],codex_notices::subscription).map_err(db_error)?;
        super::notice_batches::validate(&tx,id)?;super::notice_batches::require_idle(&tx,id)?;
        if !crate::acp::can_be_woken(&s.receiver_provider)||n.status!="READY"{return Ok(false);}validate_subscription(&tx,&s)?;super::management_reminders::validate_native_kind(&n.kind)?;
        let receiver=conversation(&tx,&s.binding.receiver_sid)?;
        if !receiver.available||now()-receiver.checked_at>30000{return Ok(false);}
        if intent.thread_id!=s.binding.receiver_sid||intent.cwd!=receiver.cwd||intent.generation!=receiver.generation||intent.text!=n.text||!(if crate::acp::is_provider(&s.receiver_provider){matches!(intent.mode.as_str(),"SEND"|"QUEUE")}else{intent.mode=="SEND"})||intent.source_sequence.is_some(){return Err("MANAGEMENT_RECEIPT_INVALID".into());}
        super::watch_reply::prepare_watch_reply_queue_at(&tx,intent,crate::acp::is_provider(&s.receiver_provider)&&intent.mode=="QUEUE")?;
        if tx.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE id=?1 AND status='READY'",[id]).map_err(db_error)?!=1{return Ok(false);}
        tx.execute("INSERT INTO management_codex_attempts(notice_id,reply_id) VALUES(?1,?2) ON CONFLICT(notice_id) DO UPDATE SET reply_id=excluded.reply_id",params![id,intent.id]).map_err(db_error)?;
        tx.commit().map_err(db_error)?;Ok(true)
    })}
    pub fn reconcile_management_codex_notice(&self,id:&str,reply:&str)->Result<(),String>{self.with_connection(|c|{
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let row:Option<(String,Option<String>)>=tx.query_row("SELECT status,turn_id FROM watch_replies WHERE id=?1",[reply],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
        if let Some((status,turn))=row{
            if status=="SENT"{tx.execute("UPDATE claude_codex_notices SET status='DELIVERED',native_message_id=?2 WHERE id=?1 AND status='UNKNOWN'",params![id,turn.unwrap_or_else(||reply.into())]).map_err(db_error)?;super::notice_batches::settle(&tx,id)?;}
            else if matches!(status.as_str(),"CANCELLED"|"ACKNOWLEDGED"){tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE id=?1 AND status='UNKNOWN'",[id]).map_err(db_error)?;}
            else if status=="FAILED"{
                let attempt:i64=tx.query_row("SELECT attempt FROM management_codex_attempts WHERE notice_id=?1 AND reply_id=?2",params![id,reply],|r|r.get(0)).map_err(db_error)?;
                if attempt<3{
                    tx.execute("UPDATE management_codex_attempts SET attempt=attempt+1,retry_at=?2 WHERE notice_id=?1",params![id,now()+if attempt==1{5000}else{15000}]).map_err(db_error)?;
                    tx.execute("UPDATE claude_codex_notices SET status='READY' WHERE id=?1 AND status='UNKNOWN'",[id]).map_err(db_error)?;
                }else{
                    tx.execute("UPDATE claude_codex_notices SET status='FAILED' WHERE id=?1 AND status='UNKNOWN'",[id]).map_err(db_error)?;
                }
            }
            // Native SENDING/UNKNOWN is reconciled, never replayed unless explicitly
            // verified unobserved in the native rollout via retry_unobserved_management_codex_notice.
        }
        tx.commit().map_err(db_error)
    })}
    /// Auto-heals a metadata-only management notice whose watch_reply ended in UNKNOWN
    /// (REPLY_ACK_UNOBSERVED / HOST_RESTART_ACK_UNKNOWN) after the caller proved via
    /// native rollout inspection that no turn started for it.
    /// Returns Ok(true) if re-queued for retry, Ok(false) if retry budget is exhausted
    /// (marked FAILED and ready for escalation).
    pub fn retry_unobserved_management_codex_notice(&self,notice_id:&str,reply_id:&str,max_attempts:i64)->Result<bool,String>{self.with_connection(|c|{
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let row:Option<(String,Option<String>)>=tx.query_row("SELECT w.status,w.error_code FROM management_codex_attempts a JOIN watch_replies w ON w.id=a.reply_id WHERE a.notice_id=?1 AND a.reply_id=?2",params![notice_id,reply_id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
        let Some((status,err))=row else{return Ok(false);};
        if status!="UNKNOWN"||!matches!(err.as_deref(),Some("REPLY_ACK_UNOBSERVED"|"HOST_RESTART_ACK_UNKNOWN")){return Ok(false);}
        let at=now();
        tx.execute("UPDATE watch_replies SET status='ACKNOWLEDGED',error_code='NOTICE_AUTO_RECOVERED_NOT_OBSERVED',updated_at=?2 WHERE id=?1 AND status='UNKNOWN'",params![reply_id,at]).map_err(db_error)?;
        let attempt:i64=tx.query_row("SELECT attempt FROM management_codex_attempts WHERE notice_id=?1 AND reply_id=?2",params![notice_id,reply_id],|r|r.get(0)).map_err(db_error)?;
        let requeued=if attempt<max_attempts{
            tx.execute("UPDATE management_codex_attempts SET attempt=attempt+1,retry_at=?2 WHERE notice_id=?1",params![notice_id,at+3000]).map_err(db_error)?;
            tx.execute("UPDATE claude_codex_notices SET status='READY' WHERE id=?1 AND status='UNKNOWN'",[notice_id]).map_err(db_error)?;
            true
        }else{
            tx.execute("UPDATE claude_codex_notices SET status='FAILED' WHERE id=?1 AND status='UNKNOWN'",[notice_id]).map_err(db_error)?;
            false
        };
        tx.commit().map_err(db_error)?;
        Ok(requeued)
    })}
    /// Escalates a failed management notice to parent zones configured in management_report_routes.
    pub fn escalate_failed_management_notice(&self,notice_id:&str,reason:&str,at:i64)->Result<usize,String>{self.with_connection(|c|{
        let zone_id:Option<String>=c.query_row("SELECT s.management_zone_id FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE n.id=?1",[notice_id],|r|r.get(0)).optional().map_err(db_error)?.flatten();
        let Some(zone_id)=zone_id else{return Ok(0);};
        let mut pq=c.prepare("SELECT s.* FROM claude_codex_subscriptions s JOIN management_report_routes r ON r.subscription_id=s.id WHERE r.source_zone_id=?1 AND s.status='ACTIVE' AND s.expires_at>?2").map_err(db_error)?;
        let parents=pq.query_map(params![&zone_id,at],codex_notices::subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(pq);
        let mut count=0usize;
        let turn=format!("notice-failed:{notice_id}");
        for parent in parents{
            if validate_subscription(c,&parent).is_ok(){
                if codex_notices::enqueue(c,&parent,&turn,"TURN_FAILURE",reason,None,at).is_ok(){count+=1;}
            }
        }
        Ok(count)
    })}
    /// Lists unobserved UNKNOWN watch_replies on a thread that belong to system management notices.
    pub fn unobserved_management_codex_unknowns(&self,thread_id:&str)->Result<Vec<(String,super::watch_reply::WatchReply)>,String>{
        let pairs:Vec<(String,String)>=self.with_connection(|c|{
            let mut q=c.prepare("SELECT a.notice_id,w.id FROM management_codex_attempts a JOIN watch_replies w ON w.id=a.reply_id WHERE w.thread_id=?1 AND w.status='UNKNOWN' AND w.removed_at IS NULL AND w.error_code IN ('REPLY_ACK_UNOBSERVED','HOST_RESTART_ACK_UNKNOWN') ORDER BY w.created_at LIMIT 16").map_err(db_error)?;
            let rows=q.query_map([thread_id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
            Ok(rows)
        })?;
        let mut out=Vec::new();
        for (notice_id,reply_id) in pairs{
            if let Some(reply)=self.watch_reply(&reply_id)?{out.push((notice_id,reply));}
        }
        Ok(out)
    }
    /// Clears a rollout-verified unobserved system notice UNKNOWN so an owner/manager SEND is not permanently blocked.
    /// Keeps the underlying notice READY with a short backoff so it can still be delivered once idle again.
    pub fn acknowledge_unobserved_management_notice_for_send(&self,notice_id:&str,reply_id:&str)->Result<bool,String>{self.with_connection(|c|{
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let at=now();
        let changed=tx.execute("UPDATE watch_replies SET status='ACKNOWLEDGED',error_code='NOTICE_AUTO_CLEARED_FOR_SEND',updated_at=?2 WHERE id=?1 AND status='UNKNOWN' AND error_code IN ('REPLY_ACK_UNOBSERVED','HOST_RESTART_ACK_UNKNOWN') AND EXISTS(SELECT 1 FROM management_codex_attempts a WHERE a.notice_id=?3 AND a.reply_id=?1)",params![reply_id,at,notice_id]).map_err(db_error)?;
        if changed==1{
            let attempt:i64=tx.query_row("SELECT attempt FROM management_codex_attempts WHERE notice_id=?1 AND reply_id=?2",params![notice_id,reply_id],|r|r.get(0)).optional().map_err(db_error)?.unwrap_or(1);
            if attempt<3{
                tx.execute("UPDATE management_codex_attempts SET attempt=attempt+1,retry_at=?2 WHERE notice_id=?1",params![notice_id,at+5000]).map_err(db_error)?;
                tx.execute("UPDATE claude_codex_notices SET status='READY' WHERE id=?1 AND status='UNKNOWN'",[notice_id]).map_err(db_error)?;
            }else{
                tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE id=?1 AND status='UNKNOWN'",[notice_id]).map_err(db_error)?;
            }
        }
        tx.commit().map_err(db_error)?;
        Ok(changed==1)
    })}
    /// Stall safeguard: if an executor finished with 【卡住】 or 【交付】 and the zone manager
    /// remained idle with no new turn for `stall_ms`, escalate a metadata alert to parent zones.
    pub fn detect_stalled_manager_zones(&self,stall_ms:i64,at:i64)->Result<usize,String>{self.with_connection(|c|{
        let mut q=c.prepare("SELECT id,manager_id FROM management_zones WHERE manager_id IS NOT NULL").map_err(db_error)?;
        let zones:Vec<(String,String)>=q.query_map([],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
        let mut escalated=0usize;
        let window_start=at.saturating_sub(2*60*60*1000);
        for (zone_id,manager_id) in zones{
            if manager_has_undelivered_notices(c,&zone_id)?{continue;}
            let Ok(mgr)=conversation(c,&manager_id) else{continue;};
            if !matches!(mgr.state.as_str(),"IDLE"|"RESULT_READY"|"COMPLETE"){continue;}
            let mgr_changed:i64=c.query_row("SELECT COALESCE(v.changed_at,0) FROM codex_watches w LEFT JOIN watch_visibility v ON v.thread_id=w.thread_id WHERE w.thread_id=?1",[&manager_id],|r|r.get(0)).optional().map_err(db_error)?.unwrap_or(0);
            let mut mq=c.prepare("SELECT w.thread_id,COALESCE(json_extract(w.snapshot_json,'$.turnId'),''),COALESCE(v.changed_at,0),COALESCE(json_extract(w.snapshot_json,'$.text'),'') FROM management_members m JOIN codex_watches w ON w.thread_id=m.thread_id LEFT JOIN watch_visibility v ON v.thread_id=w.thread_id WHERE m.zone_id=?1 AND w.enabled=1 AND json_extract(w.snapshot_json,'$.state')='RESULT_READY' AND COALESCE(v.changed_at,0)>=?2 AND COALESCE(v.changed_at,0)<=?3 AND (json_extract(w.snapshot_json,'$.text') LIKE '%【交付】%' OR json_extract(w.snapshot_json,'$.text') LIKE '%【卡住】%') AND COALESCE(v.changed_at,0)>?4 ORDER BY v.changed_at DESC").map_err(db_error)?;
            let stalled_member:Option<(String,String,i64)>=mq.query_map(params![&zone_id,window_start,at.saturating_sub(stall_ms),mgr_changed],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,String>(3)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?.into_iter().find(|(_,_,_,text)|super::management_reporting::stalled_trigger_final(text)).map(|(tid,turn,changed,_)|(tid,turn,changed));
            drop(mq);
            let Some((member_tid,member_turn,trigger_at))=stalled_member else{continue;};
            let mgr_sent_after:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM watch_replies WHERE thread_id=?1 AND status='SENT' AND updated_at>?2)",params![&manager_id,trigger_at],|r|r.get(0)).map_err(db_error)?;
            if mgr_sent_after{continue;}
            let mut pq=c.prepare("SELECT s.* FROM claude_codex_subscriptions s JOIN management_report_routes r ON r.subscription_id=s.id WHERE r.source_zone_id=?1 AND s.status='ACTIVE' AND s.expires_at>?2").map_err(db_error)?;
            let parents=pq.query_map(params![&zone_id,at],codex_notices::subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(pq);
            let turn_key=format!("manager-stalled:{zone_id}:{member_tid}:{member_turn}");
            for parent in parents{
                if validate_subscription(c,&parent).is_ok(){
                    if codex_notices::enqueue(c,&parent,&turn_key,"TURN_FAILURE","MANAGER_STALLED",None,at).is_ok(){escalated+=1;}
                }
            }
        }
        Ok(escalated)
    })}
    pub fn management_queued_intent(&self,id:&str,reply:&str)->Result<Option<super::watch_reply::WatchReply>,String>{self.with_connection(|c|{
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let row:Option<String>=tx.query_row("SELECT w.status FROM management_codex_attempts a JOIN watch_replies w ON w.id=a.reply_id WHERE a.notice_id=?1 AND a.reply_id=?2",params![id,reply],|r|r.get(0)).optional().map_err(db_error)?;
        if row.as_deref()!=Some("QUEUED"){return Ok(None);}
        let n=tx.query_row("SELECT * FROM claude_codex_notices WHERE id=?1",[id],codex_notices::notice).map_err(db_error)?;
        let s=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],codex_notices::subscription).map_err(db_error)?;
        if super::management_reminders::validate_native_kind(&n.kind).is_err()||!super::notice_batches::permitted(&tx,&s,&n)?{
            tx.execute("UPDATE watch_replies SET status='CANCELLED',error_code='MANAGEMENT_REMINDER_NO_LONGER_DUE',updated_at=?2 WHERE id=?1 AND status='QUEUED'",params![reply,now()]).map_err(db_error)?;
            tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE id=?1 AND status='UNKNOWN'",[id]).map_err(db_error)?;
            tx.commit().map_err(db_error)?;return Ok(None);
        }
        if validate_subscription(&tx,&s).is_err(){
            tx.execute("UPDATE watch_replies SET status='FAILED',error_code='MANAGEMENT_ROUTE_CHANGED',updated_at=?2 WHERE id=?1 AND status='QUEUED'",params![reply,now()]).map_err(db_error)?;
            tx.execute("UPDATE claude_codex_notices SET status='READY' WHERE id=?1 AND status='UNKNOWN'",[id]).map_err(db_error)?;
            tx.commit().map_err(db_error)?;return Ok(None);
        }
        // The caller reads the immutable intent only after releasing this lock.
        tx.commit().map_err(db_error)?;Ok(Some(()))
    }).and_then(|ready|if ready.is_some(){self.watch_reply(reply)}else{Ok(None)})}
    pub fn management_has_source(&self,thread:&str)->Result<bool,String>{self.with_connection(|c|c.query_row("SELECT EXISTS(SELECT 1 FROM management_members WHERE thread_id=?1)",[thread],|r|r.get(0)).map_err(db_error))}
    pub fn publish_management_event(&self,thread:&str,generation:i64,turn:&str,kind:&str,state:&str,request:Option<&str>,at:i64)->Result<(),String>{self.with_connection(|c|{
        let mut q=c.prepare("SELECT * FROM claude_codex_subscriptions WHERE thread_id=?1 AND generation=?2 AND management_zone_id IS NOT NULL AND status='ACTIVE'").map_err(db_error)?;
        let rows=q.query_map(params![thread,generation],codex_notices::subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
        for row in rows{codex_notices::enqueue(c,&row,turn,kind,state,request,at)?;}Ok(())
    })}
    pub fn sync_management_routes(&self)->Result<(),String>{self.with_connection(|c|{
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let mut q=tx.prepare("SELECT id FROM management_zones ORDER BY created_at LIMIT 32").map_err(db_error)?;
        let zones=q.query_map([],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
        for zone in zones{sync_zone(&tx,&zone)?;}super::management_reporting::sync(&tx)?;super::notice_batches::recover(&tx)?;rehome_ready(&tx)?;tx.commit().map_err(db_error)
    })}
    /// Scalar metadata only. Native Codex questions are observed by the existing
    /// adapter poll. Claude/Pi do not require an extra model or transcript read.
    pub fn observe_management_passive(&self)->Result<(),String>{self.with_connection(|c|{
        let mut q=c.prepare("SELECT m.thread_id,m.generation,COALESCE(json_extract(w.snapshot_json,'$.state'),'UNKNOWN'),json_extract(w.snapshot_json,'$.turnId'),w.checked_at FROM management_members m JOIN codex_watches w ON w.thread_id=m.thread_id WHERE w.enabled=1 AND (m.thread_id LIKE 'claude_code:%' OR m.thread_id LIKE 'pi:%' OR m.thread_id LIKE 'antigravity:%') ORDER BY m.joined_at LIMIT 512").map_err(db_error)?;
        let sources=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,i64>(4)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
        for(thread,generation,state,turn,at)in sources{
            let mut q=c.prepare("SELECT * FROM claude_codex_subscriptions WHERE thread_id=?1 AND generation=?2 AND management_zone_id IS NOT NULL AND status='ACTIVE'").map_err(db_error)?;
            let subscriptions=q.query_map(params![thread,generation],codex_notices::subscription).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
            for sub in subscriptions{
                if validate_subscription(c,&sub).is_err(){continue;}
                if let Some(native)=thread.strip_prefix("pi:"){
                    let record:Option<(String,Option<String>,i64)>=c.query_row("SELECT state,json_extract(result_json,'$.nativeTerminalReceiptId'),updated_at FROM pi_tasks WHERE native_session_id=?1 AND file_verified=1 AND generation=?2",params![native,generation],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(db_error)?;
                    if let Some((state,Some(receipt),at))=record{if matches!(state.as_str(),"RESULT_READY"|"FAILED"|"PARTIAL"|"CANCELLED"){codex_notices::enqueue(c,&sub,&receipt,"PI_RESULT",&state,None,at)?;}}
                    let mut requests=c.prepare("SELECT q.runtime_epoch,q.request_id,q.observed_at FROM pi_owner_questions q JOIN pi_tasks t ON t.id=q.task_id WHERE t.native_session_id=?1 AND q.generation=?2 AND q.runtime_epoch=t.runtime_epoch ORDER BY q.observed_at LIMIT 32").map_err(db_error)?;
                    let requests=requests.query_map(params![native,generation],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
                    for(epoch,request,at)in requests{codex_notices::enqueue(c,&sub,&epoch,"PI_QUESTION","NATIVE_UI_UNAVAILABLE",Some(&request),at)?;}
                }else if crate::acp::is_thread(&thread) {
                    if matches!(state.as_str(),"RESULT_READY"|"INTERRUPTED") {
                        let latest:Option<(String,String,i64)>=c.query_row("SELECT id,status,updated_at FROM watch_replies WHERE thread_id=?1 AND generation=?2 ORDER BY updated_at DESC,rowid DESC LIMIT 1",params![thread,generation],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(db_error)?;
                        if let Some((id,status,completed_at))=latest.filter(|(_,status,_)|status=="SENT") {
                            let _=status;
                            codex_notices::enqueue(c,&sub,&format!("managed:acp-agent:{id}"),"TURN_RESULT",&state,None,completed_at)?;
                        }
                    }
                }else if let Some(sid)=thread.strip_prefix("claude_code:"){
                    if matches!(state.as_str(),"RESULT_READY"|"FAILED"|"INTERRUPTED"){if let Some(turn)=turn.as_deref().filter(|v|!v.is_empty()){codex_notices::enqueue(c,&sub,turn,"TURN_RESULT",&state,None,at)?;}}
                    let mut requests=c.prepare("SELECT id,tool_use_id,created_at FROM claude_owner_requests WHERE root=?1 AND generation=?2 AND status='PENDING' AND session_id IN(SELECT session_id FROM claude_sessions WHERE lease_until>?3) ORDER BY created_at LIMIT 32").map_err(db_error)?;
                    let requests=requests.query_map(params![thread,generation,now()],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
                    let _=sid;
                    for(id,native,at)in requests{codex_notices::enqueue(c,&sub,turn.as_deref().unwrap_or(""),"QUESTION","ACTION_REQUIRED",Some(if native.is_empty(){&id}else{&native}),at)?;}
                }
            }
        }Ok(())
    })}
    pub fn management_zones(&self)->Result<Value,String>{self.with_connection(|connection|{
        let snapshot=connection.transaction().map_err(db_error)?;
        let c=&snapshot;
        let mut statement=c.prepare("SELECT id,name,manager_id,revision,updated_at FROM management_zones ORDER BY created_at,id").map_err(db_error)?;
        let zones=statement.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,Option<String>>(2)?,r.get::<_,i64>(3)?,r.get::<_,i64>(4)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
        let mut result=Vec::new();
        for(id,name,manager_id,revision,updated_at)in zones{
            let mut members=c.prepare("SELECT thread_id,generation,auto_continue,auto_continue_review FROM management_members WHERE zone_id=?1 ORDER BY joined_at,thread_id").map_err(db_error)?;
            let members=members.query_map([&id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,bool>(2)?,r.get::<_,bool>(3)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
            let mut routes=c.prepare("SELECT s.thread_id,s.id,s.receiver_sid,s.receiver_provider,COALESCE((SELECT notification_mode FROM management_members m WHERE m.thread_id=s.thread_id AND m.zone_id=s.management_zone_id),'ALL') FROM claude_codex_subscriptions s WHERE management_zone_id=?1 AND status='ACTIVE' AND expires_at>?2 ORDER BY thread_id,id").map_err(db_error)?;
            let routes=routes.query_map(params![&id,now()],|r|Ok((r.get::<_,String>(0)?,json!({"id":r.get::<_,String>(1)?,"receiverSid":r.get::<_,String>(2)?,"receiverProvider":r.get::<_,String>(3)?,"reportingMode":r.get::<_,String>(4)?})))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
            let mut by_thread=std::collections::HashMap::<String,Vec<Value>>::new();
            for (thread,route) in routes {by_thread.entry(thread).or_default().push(route);}
            let children:Vec<_>=members.into_iter().map(|(thread,generation,auto_continue,auto_continue_review)|{
                let row=conversation(c,&thread).ok();
                let subscriptions=by_thread.remove(&thread).unwrap_or_default();
                json!({"threadId":thread,"generation":generation,"conversation":row,"subscriptions":subscriptions,"autoContinue":auto_continue,"autoContinueReview":auto_continue_review})
            }).collect();
            let manager=manager_id.as_deref().and_then(|id|conversation(c,id).ok());
            // The authorized application read is passive, even before the
            // manager reconnects and the delivery path marks the rows BACKLOG.
            let backlog=codex_notices::backlog_for_zone(c,&id)?;
            let delivery=if let Some(m)=manager.as_ref().filter(|m|m.provider=="CLAUDE_CODE"){
                let sid=m.thread_id.strip_prefix("claude_code:").unwrap_or("");
                codex_notices::receiver_delivery(c,&id,sid,m.checked_at)?
            }else{Value::Null};
            let failed_notices_count:i64=c.query_row("SELECT count(*) FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.management_zone_id=?1 AND n.status='FAILED' AND n.created_at>=?2",params![&id,now().saturating_sub(24*60*60*1000)],|r|r.get(0)).map_err(db_error)?;
            let manager_stalled=if manager_has_undelivered_notices(c,&id)?{false}else if let Some(m)=manager.as_ref().filter(|m|matches!(m.state.as_str(),"IDLE"|"RESULT_READY"|"COMPLETE")){
                let at=now();
                let mgr_changed:i64=c.query_row("SELECT COALESCE(v.changed_at,0) FROM codex_watches w LEFT JOIN watch_visibility v ON v.thread_id=w.thread_id WHERE w.thread_id=?1",[&m.thread_id],|r|r.get(0)).optional().map_err(db_error)?.unwrap_or(0);
                let mut hq=c.prepare("SELECT COALESCE(v.changed_at,0),COALESCE(json_extract(w.snapshot_json,'$.text'),'') FROM management_members mm JOIN codex_watches w ON w.thread_id=mm.thread_id LEFT JOIN watch_visibility v ON v.thread_id=w.thread_id WHERE mm.zone_id=?1 AND w.enabled=1 AND json_extract(w.snapshot_json,'$.state')='RESULT_READY' AND COALESCE(v.changed_at,0)>=?2 AND COALESCE(v.changed_at,0)<=?3 AND (json_extract(w.snapshot_json,'$.text') LIKE '%【交付】%' OR json_extract(w.snapshot_json,'$.text') LIKE '%【卡住】%') AND COALESCE(v.changed_at,0)>?4 ORDER BY v.changed_at DESC").map_err(db_error)?;
                let has_trigger:Option<i64>=hq.query_map(params![&id,at.saturating_sub(2*60*60*1000),at.saturating_sub(10*60*1000),mgr_changed],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?.into_iter().find(|(_,text)|super::management_reporting::stalled_trigger_final(text)).map(|(changed,_)|changed);
                drop(hq);
                has_trigger.is_some_and(|trigger_at|!c.query_row("SELECT EXISTS(SELECT 1 FROM watch_replies WHERE thread_id=?1 AND status='SENT' AND updated_at>?2)",params![&m.thread_id,trigger_at],|r|r.get::<_,bool>(0)).unwrap_or(false))
            }else{false};
            result.push(json!({"autoContinueActions":super::member_auto_continue::history_at(c,&id)?,"reporting":super::management_reporting::view(c,&id)?,"id":id,"name":name,"managerId":manager_id,"manager":manager,"revision":revision,"updatedAt":updated_at,"members":children,"notificationBacklog":backlog,"notificationDelivery":delivery,"failedNoticesCount":failed_notices_count,"managerStalled":manager_stalled}));
        }
        let mut ids=c.prepare("SELECT thread_id FROM codex_watches WHERE enabled=1 UNION SELECT 'claude_code:'||session_id FROM claude_sessions WHERE state!='SESSION_END' ORDER BY 1 LIMIT 1024").map_err(db_error)?;
        let ids=ids.query_map([],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
        let candidates:Vec<_>=ids.into_iter().filter_map(|id|conversation(c,&id).ok()).collect();
        // Existing subscriptions are proposals for adoption, not implicit ownership.
        let mut legacy=c.prepare("SELECT DISTINCT receiver_sid,thread_id FROM claude_codex_subscriptions WHERE status='ACTIVE' AND management_zone_id IS NULL AND expires_at>?1 AND NOT EXISTS(SELECT 1 FROM management_members m WHERE m.thread_id=claude_codex_subscriptions.thread_id) AND NOT EXISTS(SELECT 1 FROM management_zones z WHERE z.manager_id=claude_codex_subscriptions.thread_id) ORDER BY receiver_sid,thread_id LIMIT 1024").map_err(db_error)?;
        let legacy=legacy.query_map([now()],|r|Ok(json!({"managerId":format!("claude_code:{}",r.get::<_,String>(0)?),"threadId":r.get::<_,String>(1)?}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
        Ok(json!({"zones":result,"candidates":candidates,"legacyAssignments":legacy}))
    })}
    /// Call only through an owner surface. Not an MCP operation.
    pub fn change_management_zone(&self,input:&Change)->Result<Value,String>{
        self.change_management_zone_with_desktop(input,None)
    }

    /// The Host may supply a root verified against exact, unarchived native
    /// desktop metadata. This records observation only; it has no publisher lease.
    pub fn change_management_zone_with_desktop(&self,input:&Change,desktop_cwd:Option<&str>)->Result<Value,String>{
        self.change_management_zone_with_identity(input,desktop_cwd,None)
    }

    /// This identity binds the local wire request before resolving its alias.
    pub fn management_change_receipt(&self,request_id:&str,identity:&[u8])->Result<Option<Value>,String>{
        let hash=format!("{:x}",Sha256::digest(identity));
        self.with_connection(|c|change_receipt(c,request_id,&hash))
    }

    pub fn change_management_zone_with_identity(&self,input:&Change,desktop_cwd:Option<&str>,identity:Option<&[u8]>)->Result<Value,String>{self.with_connection(|c|{
        if Uuid::parse_str(&input.request_id).is_err(){return Err("MANAGEMENT_REQUEST_INVALID".into());}
        let payload=serde_json::to_vec(input).map_err(|_|"MANAGEMENT_REQUEST_INVALID")?;
        let hash=format!("{:x}",Sha256::digest(identity.unwrap_or(&payload)));
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        if let Some(receipt)=change_receipt(&tx,&input.request_id,&hash)?{return Ok(receipt);}
        let at=now();let mut source_zone=None;
        if let Some(cwd)=desktop_cwd.filter(|_|matches!(input.action.as_str(),"CREATE"|"APPOINT")) {
            let target=input.manager_id.as_deref().ok_or("MANAGEMENT_CONVERSATION_INVALID")?;
            let sid=target.strip_prefix("claude_code:").filter(|id|crate::claude_code::native_id(id)).ok_or("MANAGEMENT_CONVERSATION_INVALID")?;
            crate::claude_code::root_key(cwd).ok_or("MANAGEMENT_CONVERSATION_UNAVAILABLE")?;
            tx.execute("INSERT INTO management_claude_desktop(session_id,cwd,checked_at) VALUES(?1,?2,?3)
                ON CONFLICT(session_id) DO UPDATE SET cwd=excluded.cwd,checked_at=excluded.checked_at",params![sid,cwd,at]).map_err(db_error)?;
            if !conversation(&tx,target).is_ok_and(|row|crate::claude_code::same_root(&row.cwd,cwd)||crate::claude_code::spare_root(&row.cwd)){
                return Err("MANAGEMENT_CONVERSATION_UNAVAILABLE".into());
            }
        }
        let id=if matches!(input.action.as_str(),"CREATE"|"ADOPT"){
            let existing=if input.action=="ADOPT"{input.zone_id.as_deref()}else{None};
            let label=if existing.is_none(){Some(name(input.name.as_deref())?)}else{None};
            if existing.is_none()&&tx.query_row("SELECT count(*) FROM management_zones",[],|r|r.get::<_,i64>(0)).map_err(db_error)?>=32{return Err("MANAGEMENT_ZONE_LIMIT".into());}
            manager(&tx,input.manager_id.as_deref().ok_or("MANAGEMENT_CONVERSATION_INVALID")?)?;
            let id=if let Some(id)=existing{
                revision(&tx,id,input.revision)?;
                let target:Option<String>=tx.query_row("SELECT manager_id FROM management_zones WHERE id=?1",[id],|r|r.get(0)).map_err(db_error)?;
                if target!=input.manager_id{return Err("MANAGEMENT_ADOPTION_CHANGED_REFRESH".into());}
                tx.execute("UPDATE management_zones SET revision=revision+1,updated_at=?2 WHERE id=?1",params![id,at]).map_err(db_error)?;
                id.to_owned()
            }else{
                let id=Uuid::new_v4().to_string();
                tx.execute("INSERT INTO management_zones(id,name,manager_id,created_at,updated_at) VALUES(?1,?2,?3,?4,?4)",params![id,label,input.manager_id,at]).map_err(db_error)?;
                id
            };
            if input.action=="ADOPT"{
                let manager=input.manager_id.as_deref().and_then(|id|id.strip_prefix("claude_code:")).ok_or("MANAGEMENT_ADOPTION_INVALID")?;
                let threads=input.thread_ids.as_ref().filter(|v|!v.is_empty()&&v.len()<=128).ok_or("MANAGEMENT_ADOPTION_INVALID")?;
                for thread in threads{
                    if tx.query_row("SELECT EXISTS(SELECT 1 FROM management_members WHERE thread_id=?1 UNION SELECT 1 FROM management_zones WHERE manager_id=?1)",[thread],|r|r.get::<_,bool>(0)).map_err(db_error)?{return Err("MANAGEMENT_ALREADY_ASSIGNED_USE_TRANSFER".into());}
                    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM claude_codex_subscriptions WHERE receiver_sid=?1 AND thread_id=?2 AND status='ACTIVE' AND expires_at>?3)",params![manager,thread,at],|r|r.get::<_,bool>(0)).map_err(db_error)?{return Err("MANAGEMENT_ADOPTION_CHANGED_REFRESH".into());}
                    let source=conversation(&tx,thread)?;
                    tx.execute("INSERT INTO management_members(thread_id,zone_id,generation,joined_at) VALUES(?1,?2,?3,?4)",params![thread,id,source.generation,at]).map_err(db_error)?;
                }
            }
            id
        }else{
            let id=input.zone_id.as_deref().ok_or("MANAGEMENT_ZONE_NOT_FOUND")?;
            revision(&tx,id,input.revision)?;
            match input.action.as_str(){
                "REPORTING"=>super::management_reporting::configure(&tx,id,input.report_target_zone_id.as_deref(),input.report_mode.as_deref())?,
                "MEMBER_REPORTING"=>{
                    let thread=input.thread_id.as_deref().ok_or("MANAGEMENT_CONVERSATION_INVALID")?;
                    if input.report_mode.is_none()&&input.auto_continue.is_none()&&input.auto_continue_review.is_none(){return Err("MANAGEMENT_REPORT_INVALID".into())}
                    if input.report_mode.as_deref().is_some_and(|v|!matches!(v,"OFF"|"IMPORTANT"|"ALL")){return Err("MANAGEMENT_REPORT_INVALID".into())}
                    let generation=input.generation.ok_or("MANAGEMENT_SOURCE_CHANGED_REFRESH")?;
                    if tx.execute("UPDATE management_members SET notification_mode=COALESCE(?4,notification_mode) WHERE thread_id=?1 AND zone_id=?2 AND generation=?3",params![thread,id,generation,input.report_mode]).map_err(db_error)?!=1{return Err("MANAGEMENT_SOURCE_CHANGED_REFRESH".into())}
                    if let Some(enabled)=input.auto_continue{
                        if !enabled{super::member_auto_continue::override_pending(&tx,thread,None,"AUTO_CONTINUE_DISABLED")?;}
                        tx.execute("UPDATE management_members SET auto_continue_epoch=auto_continue_epoch+CASE WHEN auto_continue!=?2 THEN 1 ELSE 0 END,auto_continue=?2 WHERE thread_id=?1",params![thread,enabled]).map_err(db_error)?;
                    }
                    if let Some(review)=input.auto_continue_review {
                      let previous:bool=tx.query_row("SELECT auto_continue_review FROM management_members WHERE thread_id=?1",[thread],|r|r.get(0)).map_err(db_error)?;
                      if previous!=review {
                        let mut q=tx.prepare("SELECT id FROM management_auto_actions WHERE thread_id=?1 AND sealed_at IS NULL").map_err(db_error)?;
                        let ids=q.query_map([thread],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
                        for action in ids{super::member_auto_continue::cancel_one(&tx,&action,"AUTO_CONTINUE_POLICY_CHANGED")?;}
                        tx.execute("UPDATE management_members SET auto_continue_epoch=auto_continue_epoch+CASE WHEN auto_continue_review!=?2 THEN 1 ELSE 0 END,auto_continue_review=?2 WHERE thread_id=?1",params![thread,review]).map_err(db_error)?;
                      }
                    }
                    let mut q=tx.prepare("SELECT n.id FROM claude_codex_notices n JOIN claude_codex_subscriptions s ON s.id=n.subscription_id WHERE s.thread_id=?1 AND s.management_zone_id=?2 AND s.management_revision!=0 AND n.status='READY'").map_err(db_error)?;
                    let pending=q.query_map(params![thread,id],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;drop(q);
                    for notice_id in pending{
                        let n=tx.query_row("SELECT * FROM claude_codex_notices WHERE id=?1",[&notice_id],codex_notices::notice).map_err(db_error)?;
                        let sub=tx.query_row("SELECT * FROM claude_codex_subscriptions WHERE id=?1",[&n.subscription_id],codex_notices::subscription).map_err(db_error)?;
                        if !super::notice_batches::permitted(&tx,&sub,&n)?{tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE id=?1 AND status='READY'",[notice_id]).map_err(db_error)?;}
                    }

                },
                "RENAME"=>{tx.execute("UPDATE management_zones SET name=?2 WHERE id=?1",params![id,name(input.name.as_deref())?]).map_err(db_error)?;},
                "APPOINT"=>{let target=input.manager_id.as_deref().ok_or("MANAGEMENT_CONVERSATION_INVALID")?;manager(&tx,target)?;tx.execute("UPDATE management_zones SET manager_epoch=manager_epoch+CASE WHEN manager_id IS ?2 THEN 0 ELSE 1 END,manager_id=?2 WHERE id=?1",params![id,target]).map_err(db_error)?;},
                "ADD"|"MOVE"=>{
                    let thread=input.thread_id.as_deref().ok_or("MANAGEMENT_CONVERSATION_INVALID")?;
                    let source=conversation(&tx,thread)?;
                    if !source.watch_enabled{return Err("MANAGEMENT_ENABLE_WATCH_FIRST".into());}
                    if input.generation.is_none(){return Err("MANAGEMENT_GENERATION_REQUIRED".into());}
                    if Some(source.generation)!=input.generation{return Err("MANAGEMENT_SOURCE_CHANGED_REFRESH".into());}
                    if tx.query_row("SELECT EXISTS(SELECT 1 FROM management_zones WHERE manager_id=?1)",[thread],|r|r.get::<_,bool>(0)).map_err(db_error)?{return Err("MANAGEMENT_EXECUTOR_IS_MANAGER".into());}
                    let old=tx.query_row("SELECT zone_id FROM management_members WHERE thread_id=?1",[thread],|r|r.get::<_,String>(0)).optional().map_err(db_error)?;
                    if input.action=="ADD"&&old.is_some(){return Err("MANAGEMENT_ALREADY_ASSIGNED_USE_TRANSFER".into());}
                    if input.action=="MOVE"{
                        let old=old.ok_or("MANAGEMENT_MEMBERSHIP_NOT_FOUND")?;
                        if input.from_zone_id.as_deref()!=Some(old.as_str()){return Err("MANAGEMENT_CHANGED_REFRESH".into());}
                        if old==id{return Err("MANAGEMENT_ALREADY_ASSIGNED".into());}
                        revision(&tx,&old,input.from_revision)?;source_zone=Some(old);
                    }
                    tx.execute("INSERT INTO management_members(thread_id,zone_id,generation,joined_at) VALUES(?1,?2,?3,?4) ON CONFLICT(thread_id) DO UPDATE SET zone_id=excluded.zone_id,generation=excluded.generation,joined_at=excluded.joined_at",params![thread,id,source.generation,at]).map_err(db_error)?;
                },
                "REMOVE"=>{let thread=input.thread_id.as_deref().ok_or("MANAGEMENT_CONVERSATION_INVALID")?;if !detach_member(&tx,id,thread)?{return Err("MANAGEMENT_MEMBERSHIP_NOT_FOUND".into());}},
                "DELETE"=>{
                    // Delete responsibility metadata in one transaction. Native
                    // tasks/watches and uncertain delivery receipts stay intact.
                    tx.execute("UPDATE claude_codex_subscriptions SET status='CANCELLED' WHERE management_zone_id=?1 OR (status='ACTIVE' AND thread_id IN(SELECT thread_id FROM management_members WHERE zone_id=?1))",[id]).map_err(db_error)?;
                    tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE status='READY' AND subscription_id IN(SELECT id FROM claude_codex_subscriptions WHERE management_zone_id=?1 OR thread_id IN(SELECT thread_id FROM management_members WHERE zone_id=?1))",[id]).map_err(db_error)?;
                    tx.execute("DELETE FROM management_members WHERE zone_id=?1",[id]).map_err(db_error)?;
                    tx.execute("DELETE FROM management_zones WHERE id=?1",[id]).map_err(db_error)?;
                },
                _=>return Err("MANAGEMENT_ACTION_INVALID".into()),
            }
            tx.execute("UPDATE management_zones SET revision=revision+1,updated_at=?2 WHERE id=?1",params![id,at]).map_err(db_error)?;
            if let Some(old)=&source_zone{tx.execute("UPDATE management_zones SET revision=revision+1,updated_at=?2 WHERE id=?1",params![old,at]).map_err(db_error)?;}
            id.to_string()
        };
        sync_zone(&tx,&id)?;
        super::management_reporting::sync(&tx)?;
        if let Some(old)=&source_zone{sync_zone(&tx,old)?;}
        let mut receipt=json!({"requestId":input.request_id,"zoneId":id,"sourceZoneId":source_zone,"appliedAt":at});
        if input.action=="APPOINT" {
            receipt["managerId"]=json!(input.manager_id);
            receipt["revision"]=json!(input.revision.map(|r|r+1));
        }
        tx.execute("INSERT INTO management_changes(request_id,payload_hash,receipt_json,created_at) VALUES(?1,?2,?3,?4)",params![input.request_id,hash,receipt.to_string(),at]).map_err(db_error)?;
        tx.commit().map_err(db_error)?;Ok(receipt)
    })}
}

#[cfg(test)]pub(super) mod tests{
    #[test]fn member_important_filters_normal_results_and_preserves_questions_deliveries_errors(){
        let(_d,s,_claude,manager,source)=fixture();let zone=create(&s,"Member policy",&manager);add(&s,&zone,&source,1).unwrap();
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":zone,"revision":2,"threadId":source,"generation":1,"reportMode":"IMPORTANT"})).unwrap();
        assert!(s.report_needs_final_marker(&source,1,"routine").unwrap());
        s.record_report_final(&source,1,"routine","普通状态检查完成，无新增交付").unwrap();s.publish_management_event(&source,1,"routine","TURN_RESULT","completed",None,now()).unwrap();assert!(s.management_codex_deliveries().unwrap().is_empty());
        s.publish_management_event(&source,1,"question","QUESTION","ACTION_REQUIRED",Some("question-1"),now()).unwrap();assert_eq!(s.management_codex_deliveries().unwrap().len(),1);
        s.record_report_final(&source,1,"delivery","【交付】fixture review artifact").unwrap();s.publish_management_event(&source,1,"delivery","TURN_RESULT","completed",None,now()).unwrap();assert_eq!(s.management_codex_deliveries().unwrap().len(),1);
        // An ordinary delivery waits for the five-minute batch.
        s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET created_at=created_at-300001 WHERE turn_id='delivery'",[]).map_err(db_error)?;Ok(())}).unwrap();assert_eq!(s.management_codex_deliveries().unwrap().len(),2);
        s.publish_management_event(&source,1,"failed","TURN_RESULT","UNKNOWN",None,now()).unwrap();assert_eq!(s.management_codex_deliveries().unwrap().len(),3);
        let view=s.management_zones().unwrap();assert_eq!(view["zones"][0]["members"][0]["subscriptions"][0]["reportingMode"],"IMPORTANT");
        assert!(change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":zone,"revision":3,"threadId":source,"generation":2,"reportMode":"OFF"})).is_err());
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"MEMBER_REPORTING","zoneId":zone,"revision":3,"threadId":source,"generation":1,"reportMode":"OFF"})).unwrap();assert!(s.management_codex_deliveries().unwrap().is_empty());
        s.publish_management_event(&source,1,"later-question","QUESTION","ACTION_REQUIRED",Some("question-2"),now()).unwrap();assert!(s.management_codex_deliveries().unwrap().is_empty());
    }

    use super::*;
    pub(super) fn change(s:&RouterStore,value:Value)->Result<Value,String>{s.change_management_zone(&serde_json::from_value(value).unwrap())}
    pub(in crate::store) fn fixture()->(tempfile::TempDir,RouterStore,String,String,String){
        let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("zones.db")).unwrap();
        let root=d.path().to_string_lossy().to_string();let pair=s.create_claude_connection().unwrap();
        let sid=Uuid::new_v4().to_string();let instance=Uuid::new_v4().to_string();
        s.ingest_claude_event(&pair.token,&crate::claude_code::Event{event_id:Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance,sequence:1,cwd:root.clone(),version:"2.1.317".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();
        let manager=Uuid::new_v4().to_string();let source=Uuid::new_v4().to_string();
        for(id,label)in [(&manager,"Codex manager"),(&source,"Executor")]{s.enable_codex_watch(id,label,&root,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:"must not enter topology".into()}).unwrap();}
        (d,s,format!("claude_code:{sid}"),manager,source)
    }
    /// SESSION_START proves identity only; the transcript watcher then reports the idle turn.
    pub(in crate::store) fn observed_idle(s:&RouterStore,sid:&str){s.with_connection(|c|{assert_eq!(c.execute("UPDATE claude_sessions SET state='COMPLETE',checked_at=?2 WHERE session_id=?1",params![sid,now()]).map_err(db_error)?,1);Ok(())}).unwrap();}
    pub(in crate::store) fn create(s:&RouterStore,label:&str,manager:&str)->String{change(s,json!({"requestId":Uuid::new_v4().to_string(),"action":"CREATE","name":label,"managerId":manager})).unwrap()["zoneId"].as_str().unwrap().into()}
    #[test] fn offline_claude_notices_are_visible_without_mutation_or_resend(){
        let(_d,s,claude,_,source)=fixture();let zone=create(&s,"Offline manager",&claude);add(&s,&zone,&source,1).unwrap();
        s.publish_management_event(&source,1,"finished","TURN_RESULT","completed",None,now()).unwrap();
        s.publish_management_event(&source,1,"ambiguous","TURN_RESULT","completed",None,now()).unwrap();
        s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE turn_id='ambiguous'",[]).map_err(db_error)?;Ok(())}).unwrap();
        assert!(s.undelivered_manager_events().unwrap().is_empty());
        s.with_connection(|c|{c.execute("UPDATE claude_sessions SET lease_until=0",[]).map_err(db_error)?;Ok(())}).unwrap();
        let view=s.management_zones().unwrap();let delivery=&view["zones"][0]["notificationDelivery"];
        assert_eq!(delivery["receiverOnline"],false);assert_eq!(delivery["pending"],1);assert_eq!(delivery["unconfirmed"],1);
        let alerts=s.undelivered_manager_events().unwrap();assert_eq!(alerts.len(),2);assert_eq!(alerts[0]["receiverId"],claude);
        assert_eq!(s.pending_codex_native_receipts().unwrap().len(),1);
        assert_eq!(s.management_zones().unwrap()["zones"][0]["notificationDelivery"],*delivery);
    }
    #[test] fn recovered_receiver_offers_original_backlog_question_first_and_never_replays_unknown(){
        let(d,s,_,_,source)=fixture();let pair=s.create_claude_connection().unwrap();let sid=Uuid::new_v4().to_string();let instance=Uuid::new_v4().to_string();let root=d.path().to_string_lossy().to_string();
        s.ingest_claude_event(&pair.token,&crate::claude_code::Event{event_id:Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:root.clone(),version:"2.1.317".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();observed_idle(&s,&sid);
        let zone=create(&s,"Recovered receiver",&format!("claude_code:{sid}"));add(&s,&zone,&source,1).unwrap();
        for (turn,at) in [("oldest",now()-4*3600000),("later",now()-3*3600000),("ambiguous",now()-2*3600000)] {s.publish_management_event(&source,1,turn,"TURN_RESULT","completed",None,at).unwrap();}
        s.publish_management_event(&source,1,"question-turn","QUESTION","ACTION_REQUIRED",Some("pending-question"),now()).unwrap();
        s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE turn_id='ambiguous'",[]).map_err(db_error)?;Ok(())}).unwrap();
        let mut command:codex_notices::Command=serde_json::from_value(json!({"sessionId":sid,"instanceId":instance,"cwd":root,"action":"STATUS"})).unwrap();
        assert_eq!(s.codex_notice_sync(&pair.token,&command).unwrap()["backlogTotal"],2);
        command.action="OFFER".into();let q=s.codex_notice_sync(&pair.token,&command).unwrap()["notice"].clone();assert_eq!(q["requestId"],"pending-question");
        command.notice_id=q["id"].as_str().map(str::to_owned);command.claim_id=Some(Uuid::new_v4().to_string());command.action="CLAIM".into();s.codex_notice_sync(&pair.token,&command).unwrap();command.action="ACK".into();command.message_id=Some(Uuid::new_v4().to_string());s.codex_notice_sync(&pair.token,&command).unwrap();
        command.action="OFFER".into();let first=s.codex_notice_sync(&pair.token,&command).unwrap()["notice"].clone();assert_eq!(first["turnId"],"oldest");assert_eq!(first["createdAt"].as_i64().unwrap()<now()-3*3600000,true);
        assert_eq!(s.codex_notice_sync(&pair.token,&command).unwrap()["notice"]["id"],first["id"]);
        let pending=s.pending_codex_native_receipts().unwrap();assert_eq!(pending.len(),1);assert_eq!(pending[0].0.turn_id,"ambiguous");
        assert_eq!(s.undelivered_manager_questions().unwrap().len(),0);
    }
    #[test]
    fn expired_idle_receiver_exposes_second_important_report_and_recovers_only_unclaimed_metadata() {
        let (d,s,_,source,_)=fixture();
        let cwd=d.path().to_string_lossy().to_string();
        let sid=Uuid::new_v4().to_string();
        let pair=s.create_claude_connection().unwrap();
        let mut publisher=crate::claude_code::Event{event_id:Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:Uuid::new_v4().to_string(),sequence:1,cwd:cwd.clone(),version:"2.1.317".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None};
        s.ingest_claude_event(&pair.token,&publisher).unwrap();observed_idle(&s,&sid);
        let parent=create(&s,"Parent",&format!("claude_code:{sid}"));
        let child=create(&s,"Child",&source);
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":parent})).unwrap();
        let report=|turn:&str|{
            s.record_report_final(&source,1,turn,"【找总管理】 PRIVATE_BODY").unwrap();
            for _ in 0..2 { s.observe_codex_notices(&source,1,&cwd,turn,"completed",None,None,&[]).unwrap(); }
        };
        let delivery=||s.management_zones().unwrap()["zones"].as_array().unwrap().iter().find(|z|z["id"]==parent).unwrap()["notificationDelivery"].clone();
        let mut p:codex_notices::Command=serde_json::from_value(json!({"sessionId":sid,"instanceId":publisher.instance_id,"cwd":cwd,"action":"OFFER"})).unwrap();
        report("first");
        let first=s.codex_notice_sync(&pair.token,&p).unwrap()["notice"].clone();
        assert_eq!(first["turnId"],"first");
        p.notice_id=first["id"].as_str().map(str::to_owned);
        p.claim_id=Some(Uuid::new_v4().to_string());
        p.action="CLAIM".into();s.codex_notice_sync(&pair.token,&p).unwrap();
        p.action="ACK".into();p.message_id=Some(Uuid::new_v4().to_string());s.codex_notice_sync(&pair.token,&p).unwrap();
        s.with_connection(|c|{
            c.execute("UPDATE claude_sessions SET state='COMPLETE' WHERE session_id=?1",[&sid]).map_err(db_error)?;
            c.execute("UPDATE claude_connections SET expires_at=?1",[now()-1]).map_err(db_error)?;
            Ok(())
        }).unwrap();
        report("second");
        p.action="OFFER".into();
        assert_eq!(s.codex_notice_sync(&pair.token,&p).unwrap_err(),"CLAUDE_CONNECTION_UNAUTHORIZED");
        let blocked=delivery();
        assert_eq!(blocked["pending"],1);
        assert_eq!(blocked["receiverOnline"],false);
        assert_eq!(blocked["blocker"],"CLAUDE_CONNECTION_EXPIRED");
        assert_eq!(blocked["oldestPending"]["turnId"],"second");
        assert_eq!(blocked["oldestPending"]["offerCount"],0);
        let alerts=s.undelivered_manager_events().unwrap();
        assert_eq!(alerts.len(),1);
        assert_eq!(alerts[0]["blocker"],blocked["blocker"]);
        assert_eq!(alerts[0]["targetZoneId"],parent);
        assert_eq!(alerts[0]["noticeId"],blocked["oldestPending"]["noticeId"]);
        let renewed=s.create_claude_connection().unwrap();
        assert_eq!(delivery()["blocker"],"CLAUDE_PUBLISHER_RELOAD_REQUIRED");
        assert!(s.codex_notice_sync(&renewed.token,&p).is_err());
        publisher.event_id=Uuid::new_v4().to_string();publisher.instance_id=Uuid::new_v4().to_string();
        s.ingest_claude_event(&renewed.token,&publisher).unwrap();observed_idle(&s,&sid);
        p.instance_id=publisher.instance_id;
        let second=s.codex_notice_sync(&renewed.token,&p).unwrap()["notice"].clone();
        assert_eq!(second["turnId"],"second");
        assert_eq!(second["id"],blocked["oldestPending"]["noticeId"]);
        assert!(!second.to_string().contains("PRIVATE_BODY"));
        assert!(s.codex_notice_sync(&renewed.token,&p).unwrap()["notice"].is_null());
        for count in 2..=4 {
            s.with_connection(|c|c.execute("UPDATE claude_codex_notices SET last_offer_at=0 WHERE turn_id='second'",[]).map_err(db_error)).unwrap();
            let offered=s.codex_notice_sync(&renewed.token,&p).unwrap()["notice"].clone();
            if count<=3 {assert_eq!(offered["id"],second["id"]);} else {assert!(offered.is_null());}
        }
        assert_eq!(delivery()["exhausted"],1);
        report("third");
        let third=s.codex_notice_sync(&renewed.token,&p).unwrap()["notice"].clone();
        assert_eq!(third["turnId"],"third");
        p.notice_id=third["id"].as_str().map(str::to_owned);
        p.action="CLAIM".into();s.codex_notice_sync(&renewed.token,&p).unwrap();
        p.action="OFFER".into();
        assert!(s.codex_notice_sync(&renewed.token,&p).unwrap()["notice"].is_null());
        assert_eq!(delivery()["unconfirmed"],1);
    }
    #[test] fn upward_backlog_appears_in_source_and_receiving_zone_without_executor_membership(){
        let(_d,s,claude,root,_)=fixture();let parent=create(&s,"Parent",&claude);let child=create(&s,"Child",&root);
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":parent})).unwrap();
        let w=s.codex_chat_context(&root).unwrap();s.observe_codex_notices(&root,w.generation,&w.cwd,"turn","inProgress",None,None,&[codex_notices::Question{turn_id:"turn".into(),request_id:"question".into(),kind:"USER_INPUT".into()}]).unwrap();
        s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='BACKLOG'",[]).map_err(db_error)?;Ok(())}).unwrap();
        let view=s.management_zones().unwrap();for id in [&parent,&child]{let z=view["zones"].as_array().unwrap().iter().find(|z|z["id"]==*id).unwrap();assert_eq!(z["notificationBacklog"]["total"],1);assert_eq!(z["notificationBacklog"]["items"][0]["requestId"],"question");}
    }
    #[test] fn important_manager_reports_filter_normal_turns_and_keep_questions_markers_and_failures(){
        let(_d,s,claude,root,_)=fixture();let parent=create(&s,"Parent",&claude);let child=create(&s,"Child",&root);
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":parent})).unwrap();
        let w=s.codex_chat_context(&root).unwrap();
        for turn in ["ordinary-a","ordinary-b"]{s.record_report_final(&root,w.generation,turn,"ordinary PRIVATE_BODY").unwrap();s.observe_codex_notices(&root,w.generation,&w.cwd,turn,"completed",None,None,&[]).unwrap();}
        s.observe_codex_notices(&root,w.generation,&w.cwd,"working","inProgress",None,None,&[codex_notices::Question{request_id:"question".into(),turn_id:"working".into(),kind:"USER_INPUT".into()}]).unwrap();
        s.record_report_final(&root,w.generation,"marked","【找总管理】 PRIVATE_BODY").unwrap();
        for _ in 0..2{s.observe_codex_notices(&root,w.generation,&w.cwd,"marked","completed",None,None,&[]).unwrap();}
        s.observe_codex_notices(&root,w.generation,&w.cwd,"failed","failed",None,None,&[]).unwrap();
        s.observe_codex_notices(&root,w.generation,&w.cwd,"uncertain","unknown",None,None,&[]).unwrap();
        s.with_connection(|c|{let rows:Vec<(String,String)>=c.prepare("SELECT turn_id,text FROM claude_codex_notices").unwrap().query_map([],|r|Ok((r.get(0)?,r.get(1)?))).unwrap().collect::<Result<_,_>>().unwrap();assert_eq!(rows.len(),4);assert!(!rows.iter().any(|(t,b)|t.starts_with("ordinary")||b.contains("PRIVATE_BODY")));Ok(())}).unwrap();
    }
    #[test] fn agy_upward_important_reports_use_exact_native_answers_and_retire_legacy_waits(){
        let(_d,s,claude,root,source)=fixture();let cwd=s.codex_chat_context(&source).unwrap().cwd;
        let native=Uuid::new_v4().to_string();let key=format!("antigravity:{native}");
        s.enable_codex_watch(&key,"AGY manager",&cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:"【找总管理】 stale preview".into()}).unwrap();
        s.register_managed_conversation(&super::super::managed_conversations::ManagedConversation{thread_id:key.clone(),provider:"ANTIGRAVITY".into(),native_id:native,cwd:cwd.clone(),epoch:"test".into(),configuration:json!({})}).unwrap();
        let parent=create(&s,"Parent",&claude);let child=create(&s,"Child",&key);
        let binding=codex_notices::Binding{receiver_sid:claude.strip_prefix("claude_code:").unwrap().into(),receiver_cwd:cwd.clone(),thread_id:key.clone(),generation:1,source_cwd:cwd.clone(),anchor_turn:"anchor".into(),mode:"TASK".into(),goal_key:None,expires_at:253402300799000};
        s.register_codex_notice(&binding).unwrap();
        s.notify_antigravity_event(&key,1,"already-uncertain","TURN_RESULT","UNKNOWN",None,now()).unwrap();
        s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='UNKNOWN'",[]).map_err(db_error)?;Ok(())}).unwrap();
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":parent})).unwrap();
        assert_eq!(s.management_zones().unwrap()["zones"].as_array().unwrap().iter().find(|z|z["id"]==child).unwrap()["reporting"]["state"],"ON");
        for(label,text,status)in [("ordinary","normal PRIVATE_BODY","SENT"),("marked","【找总管理】 PRIVATE_BODY","SENT"),("unknown-receipt","【找总管理】 PRIVATE_BODY","UNKNOWN"),("user-only","normal PRIVATE_BODY","SENT")] {
            let id=Uuid::new_v4().to_string();let turn=format!("managed:acp-agent:{id}");
            s.with_connection(|c|{c.execute("INSERT INTO watch_replies(id,thread_id,cwd,generation,mode,text,options_json,payload_hash,status,created_at,updated_at) VALUES(?1,?2,?3,1,'SEND','【找总管理】 user input','{}','fixture',?4,?5,?5)",params![id,key,cwd,status,now()+10]).map_err(db_error)?;Ok(())}).unwrap();
            s.managed_append_text(&key,"test",&format!("acp-agent:{id}"),"assistant",text).unwrap();
            for _ in 0..2{s.notify_antigravity_event(&key,1,&turn,"TURN_RESULT","RESULT_READY",None,now()+10).unwrap();}
            s.with_connection(|c|{let count:i64=c.query_row("SELECT count(*) FROM claude_codex_notices WHERE turn_id=?1",[&turn],|r|r.get(0)).map_err(db_error)?;assert_eq!(count,if label=="marked"{1}else{0},"{label}");Ok(())}).unwrap();
        }
        s.notify_antigravity_event(&key,1,"failed","TURN_RESULT","FAILED",None,now()+10).unwrap();
        s.notify_antigravity_event(&key,1,"question","QUESTION","ACTION_REQUIRED",Some("exact-question"),now()+10).unwrap();
        s.sync_management_routes().unwrap();s.sync_management_routes().unwrap();
        s.with_connection(|c|{let body:String=c.query_row("SELECT group_concat(text) FROM claude_codex_notices",[],|r|r.get(0)).map_err(db_error)?;assert!(!body.contains("PRIVATE_BODY"));assert_eq!(c.query_row("SELECT count(*) FROM claude_codex_notices WHERE status='UNKNOWN'",[],|r|r.get::<_,i64>(0)).unwrap(),1);assert_eq!(c.query_row("SELECT count(*) FROM claude_codex_notices WHERE turn_id IN ('failed','question')",[],|r|r.get::<_,i64>(0)).unwrap(),2);Ok(())}).unwrap();
        s.pause_codex_watch(&key).unwrap();
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":2,"reportMode":"IMPORTANT","reportTargetZoneId":parent})).unwrap();
        assert!(!s.codex_chat_context(&key).unwrap().enabled);
        assert_eq!(s.management_zones().unwrap()["zones"].as_array().unwrap().iter().find(|z|z["id"]==child).unwrap()["reporting"]["state"],"PAUSED");
        s.enable_codex_watch(&key,"AGY manager",&cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
        s.sync_management_routes().unwrap();
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":child,"revision":3,"managerId":root})).unwrap();
        assert_eq!(s.management_zones().unwrap()["zones"].as_array().unwrap().iter().find(|z|z["id"]==child).unwrap()["reporting"]["state"],"ON");
    }
    #[test] fn manager_reporting_follows_both_seats_without_replaying_unknown_and_rejects_cycles(){
        let(_d,s,claude,root,next)=fixture();let parent=create(&s,"Parent",&claude);let child=create(&s,"Child",&root);
        let input=json!({"requestId":Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":parent});
        let receipt=change(&s,input.clone()).unwrap();assert_eq!(change(&s,input).unwrap(),receipt);
        s.record_report_final(&root,1,"once","【找总管理】 sensitive").unwrap();s.publish_management_event(&root,1,"once","TURN_RESULT","completed",None,now()).unwrap();
        s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE turn_id='once'",[]).unwrap();Ok(())}).unwrap();
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":parent,"revision":1,"managerId":next})).unwrap();
        s.publish_management_event(&root,1,"once","TURN_RESULT","completed",None,now()).unwrap();
        s.with_connection(|c|{assert_eq!(c.query_row("SELECT count(*) FROM claude_codex_notices WHERE turn_id='once'",[],|r|r.get::<_,i64>(0)).unwrap(),1);Ok(())}).unwrap();
        assert!(change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":parent,"revision":2,"reportMode":"IMPORTANT","reportTargetZoneId":child})).is_err());
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":child,"revision":2,"managerId":claude})).unwrap();
        assert_eq!(s.management_zones().unwrap()["zones"].as_array().unwrap().iter().find(|z|z["id"]==child).unwrap()["reporting"]["state"],"PAUSED");
        assert!(s.codex_notice_sources(Some(&root)).unwrap().is_empty());
    }
    #[test] fn reporting_tracks_a_new_codex_source_and_coalesces_legacy_waits(){
        let(_d,s,claude,root,next)=fixture();let parent=create(&s,"Parent",&claude);let child=create(&s,"Child",&root);
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":1,"reportMode":"IMPORTANT","reportTargetZoneId":parent})).unwrap();
        let w=s.codex_chat_context(&root).unwrap();
        let b=codex_notices::Binding{receiver_sid:claude.strip_prefix("claude_code:").unwrap().into(),receiver_cwd:w.cwd.clone(),thread_id:root.clone(),generation:w.generation,source_cwd:w.cwd,anchor_turn:"anchor".into(),mode:"TASK".into(),goal_key:None,expires_at:253402300799000};
        assert!(s.register_codex_notice(&b).unwrap().management_zone_id.is_some());assert_eq!(s.codex_notice_sources(Some(&root)).unwrap().len(),1);
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":child,"revision":2,"managerId":next})).unwrap();
        assert!(s.codex_notice_sources(Some(&root)).unwrap().is_empty());let current=s.codex_notice_sources(Some(&next)).unwrap();assert_eq!(current.len(),1);assert_eq!(current[0].binding.receiver_sid,claude.strip_prefix("claude_code:").unwrap());
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"REPORTING","zoneId":child,"revision":3,"reportMode":"OFF"})).unwrap();assert!(s.codex_notice_sources(Some(&next)).unwrap().is_empty());
    }
    #[test]
    fn manager_chat_context_follows_owner_seat_epoch_without_a_separate_watch(){
        let(_d,s,claude,codex,source)=fixture();
        assert!(s.codex_chat_context(&claude).is_err());
        let zone=create(&s,"Manager context",&claude);
        let first=s.codex_chat_context(&claude).unwrap();assert!(first.enabled&&first.generation<0);
        assert!(s.codex_watches().unwrap().iter().all(|w|w.thread_id!=claude));
        add(&s,&zone,&source,1).unwrap();assert_eq!(s.codex_chat_context(&claude).unwrap().generation,first.generation);
        let reply=super::super::watch_reply::WatchReply{id:Uuid::new_v4().to_string(),thread_id:claude.clone(),cwd:first.cwd.clone(),generation:first.generation,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),text:"fictional queue entry; never offered".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
        assert_eq!(s.prepare_watch_reply(&reply).unwrap().status,"QUEUED");s.finish_watch_reply(&reply.id,"UNKNOWN",None,Some("FIXTURE_UNCERTAIN")).unwrap();
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":zone,"revision":2,"managerId":codex})).unwrap();
        assert!(s.codex_chat_context(&claude).is_err());
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":zone,"revision":3,"managerId":claude})).unwrap();
        let next=s.codex_chat_context(&claude).unwrap();assert_ne!(next.generation,first.generation);
        assert_eq!(s.watch_reply(&reply.id).unwrap().unwrap().status,"UNKNOWN");
        let mut fresh=reply;fresh.id=Uuid::new_v4().to_string();fresh.generation=next.generation;
        assert_eq!(s.prepare_watch_reply(&fresh).unwrap_err(),"REPLY_PREVIOUS_PENDING_CHECK_FIRST");
    }
    #[test]
    fn manager_chat_context_does_not_revive_an_explicit_watch_pause_or_removal(){
        let(_d,s,claude,_,_)=fixture();create(&s,"Manager context",&claude);
        let initial=s.codex_chat_context(&claude).unwrap();
        s.enable_codex_watch(&claude,"Explicit watch",&initial.cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
        assert_eq!(s.codex_chat_context(&claude).unwrap().generation,1);
        s.pause_codex_watch(&claude).unwrap();assert!(!s.codex_chat_context(&claude).unwrap().enabled);
        s.set_watch_item_removed("WATCH",&claude,true).unwrap();assert!(s.codex_chat_context(&claude).is_err());
    }
    pub(in crate::store) fn add(s:&RouterStore,zone:&str,source:&str,revision:i64)->Result<Value,String>{change(s,json!({"requestId":Uuid::new_v4().to_string(),"action":"ADD","zoneId":zone,"revision":revision,"threadId":source,"generation":1}))}
    #[test]
    fn agy_manager_metadata_queue_is_exact_and_handover_never_replays_unknown(){
        let(_d,s,_,_,source)=fixture();let cwd=s.codex_chat_context(&source).unwrap().cwd;
        let native=Uuid::new_v4().to_string();let key=format!("antigravity:{native}");
        s.enable_codex_watch(&key,"AGY manager",&cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
        s.register_managed_conversation(&super::super::managed_conversations::ManagedConversation{thread_id:key.clone(),provider:"ANTIGRAVITY".into(),native_id:native,cwd:cwd.clone(),epoch:"test".into(),configuration:json!({})}).unwrap();
        let zone=create(&s,"AGY manager",&key);add(&s,&zone,&source,1).unwrap();
        assert!(add(&s,&zone,&key,2).is_err());
        s.publish_management_event(&source,1,"working","QUESTION","ACTION_REQUIRED",Some("question"),now()).unwrap();
        let rows=s.management_codex_deliveries().unwrap();assert_eq!(rows.len(),1);let(n,sub,_,_)=&rows[0];assert_eq!(sub.receiver_provider,"ANTIGRAVITY");
        let r=super::super::watch_reply::WatchReply{id:Uuid::new_v4().to_string(),thread_id:key.clone(),cwd:cwd.clone(),generation:1,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),text:n.text.clone(),options:json!({"model":null,"effort":null,"attachments":[]}),payload_hash:String::new(),status:"QUEUED".into(),turn_id:None,error_code:None,created_at:0,updated_at:0};
        assert!(s.claim_management_codex_notice(&n.id,&r).unwrap());
        assert!(s.management_queued_intent(&n.id,&r.id).unwrap().is_some());
        let claimed=s.claim_watch_reply(&r.id).unwrap();assert_eq!(claimed.status,"SENDING");
        assert!(s.management_queued_intent(&n.id,&r.id).unwrap().is_none());
        s.finish_watch_reply(&r.id,"UNKNOWN",None,Some("TEST_UNKNOWN")).unwrap();
        s.reconcile_management_codex_notice(&n.id,&r.id).unwrap();
        assert!(s.management_queued_intent(&n.id,&r.id).unwrap().is_none());
    }
    #[test]
    fn standalone_agy_task_backfills_only_native_sent_and_preserves_unknown(){
        let(_d,s,claude,_,source)=fixture();let cwd=s.codex_chat_context(&source).unwrap().cwd;
        let native=Uuid::new_v4().to_string();let key=format!("antigravity:{native}");
        s.enable_codex_watch(&key,"AGY",&cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
        s.register_managed_conversation(&super::super::managed_conversations::ManagedConversation{thread_id:key.clone(),provider:"ANTIGRAVITY".into(),native_id:native,cwd:cwd.clone(),epoch:"test".into(),configuration:json!({})}).unwrap();
        let b=codex_notices::Binding{receiver_sid:claude.strip_prefix("claude_code:").unwrap().into(),receiver_cwd:cwd.clone(),thread_id:key.clone(),generation:1,source_cwd:cwd.clone(),anchor_turn:"anchor".into(),mode:"TASK".into(),goal_key:None,expires_at:253402300799000};s.register_codex_notice(&b).unwrap();
        s.record_codex_watch(&key,1,&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:None,item_id:None,text:"PRIVATE".into()}).unwrap();
        let request=Uuid::new_v4().to_string();
        s.with_connection(|c|{c.execute("INSERT INTO watch_replies(id,thread_id,cwd,generation,mode,text,options_json,payload_hash,status,created_at,updated_at) VALUES(?1,?2,?3,1,'SEND','private','{}','fixture','UNKNOWN',?4,?4)",params![request,key,cwd,now()+10]).map_err(db_error)?;Ok(())}).unwrap();
        s.observe_antigravity_notices().unwrap();
        s.with_connection(|c|{assert_eq!(c.query_row("SELECT count(*) FROM claude_codex_notices",[],|r|r.get::<_,i64>(0)).unwrap(),0);c.execute("UPDATE watch_replies SET status='SENT' WHERE id=?1",[&request]).unwrap();Ok(())}).unwrap();
        s.observe_antigravity_notices().unwrap();s.observe_antigravity_notices().unwrap();
        s.with_connection(|c|{let rows=c.query_row("SELECT count(*),min(text) FROM claude_codex_notices",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).unwrap();assert_eq!(rows.0,1);assert!(!rows.1.contains("PRIVATE"));c.execute("UPDATE claude_codex_notices SET status='UNKNOWN'",[]).unwrap();Ok(())}).unwrap();
        s.observe_antigravity_notices().unwrap();assert_eq!(s.pending_codex_native_receipts().unwrap().len(),1);
    }
    #[test]
    fn agy_passive_result_requires_original_sent_receipt_and_deduplicates() {
        let (_d,s,claude,_,source)=fixture();let zone=create(&s,"AGY notices",&claude);
        let native=Uuid::new_v4().to_string();let key=format!("antigravity:{native}");
        let cwd=s.codex_chat_context(&source).unwrap().cwd;
        s.enable_codex_watch(&key,"AGY",&cwd,&codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
        s.register_managed_conversation(&super::super::managed_conversations::ManagedConversation{thread_id:key.clone(),provider:"ANTIGRAVITY".into(),native_id:native,cwd:cwd.clone(),epoch:"test".into(),configuration:json!({})}).unwrap();
        add(&s,&zone,&key,1).unwrap();let request=Uuid::new_v4().to_string();let turn=format!("managed:acp-agent:{request}");
        s.record_codex_watch(&key,1,&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:None,item_id:None,text:"PRIVATE_BODY".into()}).unwrap();
        s.observe_management_passive().unwrap();
        s.with_connection(|c|{assert_eq!(c.query_row("SELECT count(*) FROM claude_codex_notices",[],|r|r.get::<_,i64>(0)).unwrap(),0);Ok(())}).unwrap();
        s.with_connection(|c|{c.execute("INSERT INTO watch_replies(id,thread_id,cwd,generation,mode,text,options_json,payload_hash,status,created_at,updated_at) VALUES(?1,?2,?3,1,'SEND','private','{}','fixture','SENT',?4,?4)",params![request,key,cwd,now()]).map_err(db_error)?;Ok(())}).unwrap();
        s.publish_management_event(&key,1,&turn,"TURN_RESULT","RESULT_READY",None,now()).unwrap();s.observe_management_passive().unwrap();s.observe_management_passive().unwrap();
        s.with_connection(|c|{let rows=c.query_row("SELECT count(*),min(kind),min(text) FROM claude_codex_notices",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).unwrap();assert_eq!(rows.0,1);assert_eq!(rows.1,"TURN_RESULT");assert!(!rows.2.contains("PRIVATE_BODY"));Ok(())}).unwrap();
    }
    #[test]
    fn management_reminder_thresholds_dedupe_filter_and_leave_original_notice() {
        let(d,s,claude,_,source)=fixture();let zone=create(&s,"Reminders",&claude);add(&s,&zone,&source,1).unwrap();
        let at=now();let minute=60_000_i64;
        s.record_codex_watch(&source,1,&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("turn-exact".into()),item_id:Some("final".into()),text:"private delivery body".into()}).unwrap();
        s.publish_management_event(&source,1,"turn-exact","TURN_RESULT","completed",None,at).unwrap();
        let question=super::super::management_reminders::PendingQuestion{turn:"turn-exact",request:"exact-question",observed_at:at};
        let observe=|s:&RouterStore,age,qs:&[_],wait|s.observe_management_reminders(&zone,&source,1,"turn-exact","completed",qs,wait,at+age*minute).unwrap();
        let rows=|s:&RouterStore|s.with_connection(|c|{
            let mut q=c.prepare("SELECT kind,source_state,status,text FROM claude_codex_notices ORDER BY created_at,source_state").map_err(db_error)?;
            let out=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(out)
        }).unwrap();
        observe(&s,9,std::slice::from_ref(&question),None);assert_eq!(rows(&s).len(),1);
        observe(&s,10,std::slice::from_ref(&question),None);assert_eq!(rows(&s)[1].2,"BACKLOG");
        observe(&s,29,&[],None);assert_eq!(rows(&s)[1].2,"OBSOLETE");
        observe(&s,30,&[],None);let current=rows(&s);assert_eq!(current.len(),3);assert_eq!(current[2].1,"COMPLETED_30M");assert_eq!(current[2].2,"BACKLOG");
        assert!(current[2].3.contains("Executor")&&current[2].3.contains("waitingMinutes: 30")&&!current[2].3.contains("private delivery body"));
        drop(s);let s=RouterStore::open_at(d.path().join("zones.db")).unwrap();
        observe(&s,119,&[],None);assert_eq!(rows(&s).len(),3);
        observe(&s,120,&[],None);observe(&s,180,&[],None);let current=rows(&s);assert_eq!(current.len(),4);assert_eq!(current[2].2,"OBSOLETE");assert_eq!(current[3].1,"COMPLETED_120M");assert_eq!(current[3].2,"BACKLOG");
        observe(&s,181,&[],Some(at+1));let current=rows(&s);assert_eq!(current[3].2,"OBSOLETE");assert_eq!(current[0].0,"TURN_RESULT");assert_eq!(current[0].2,"READY");
    }
    #[test]
    fn management_reminder_acknowledges_only_successful_follow_up() {
        let (_d,s,claude,_,source)=fixture();let zone=create(&s,"Reminders",&claude);add(&s,&zone,&source,1).unwrap();
        let at=now()-31*60_000;
        s.record_codex_watch(&source,1,&codex_watch::WatchSnapshot{state:"RESULT_READY".into(),turn_id:Some("turn-exact".into()),item_id:None,text:String::new()}).unwrap();
        s.publish_management_event(&source,1,"turn-exact","TURN_RESULT","completed",None,at).unwrap();
        s.with_connection(|c|{
            c.execute("INSERT INTO assistant_grants(id,source_role,binding_revision,label,brief_json,created_at,expires_at,scope) VALUES('fixture-grant','BOTH',0,'Fixture','[]',?1,?2,'INSTANCE')",params![at,now()+60_000]).map_err(db_error)?;
            c.execute("INSERT INTO assistant_actions(id,grant_id,request_id,payload_hash,operation,input_json,status,result_json,created_at,updated_at) VALUES('action','fixture-grant','req','hash','RESPOND_CHAT',?1,'UNKNOWN',NULL,?2,?2)",params![json!({"threadId":source}).to_string(),at+1]).map_err(db_error)?;
            Ok(())
        }).unwrap();
        let observe=||s.observe_management_reminders(&zone,&source,1,"turn-exact","completed",&[],None,now()).unwrap();
        let backlog=||s.management_zones().unwrap()["zones"][0]["notificationBacklog"]["items"].clone();
        observe();
        assert!(backlog().as_array().unwrap().iter().any(|item|item["kind"]=="AWAITING_MANAGER"&&item["threadLabel"]=="Executor"&&item["waitingMinutes"]==31));
        s.with_connection(|c|{
            c.execute("UPDATE assistant_actions SET status='APPLIED',result_json=?1 WHERE id='action'",[json!({"status":"SENT"}).to_string()]).map_err(db_error)?;Ok(())
        }).unwrap();
        observe();assert!(!backlog().as_array().unwrap().iter().any(|item|item["kind"]=="AWAITING_MANAGER"));
    }
    #[test]fn ownership_is_unique_and_transfer_updates_both_zones_atomically(){
        let(_d,s,claude,codex,source)=fixture();let a=create(&s,"Art",&claude);let b=create(&s,"Engineering",&codex);
        add(&s,&a,&source,1).unwrap();assert_eq!(add(&s,&b,&source,1).unwrap_err(),"MANAGEMENT_ALREADY_ASSIGNED_USE_TRANSFER");
        let mut transfer=json!({"requestId":Uuid::new_v4().to_string(),"action":"MOVE","zoneId":b,"revision":1,"fromZoneId":a,"fromRevision":1,"threadId":source,"generation":1});
        assert_eq!(change(&s,transfer.clone()).unwrap_err(),"MANAGEMENT_CHANGED_REFRESH");
        assert_eq!(s.management_zones().unwrap()["zones"][0]["members"][0]["threadId"],source);
        transfer["fromRevision"]=json!(2);change(&s,transfer).unwrap();
        let view=s.management_zones().unwrap();assert_eq!(view["zones"][0]["revision"],3);assert_eq!(view["zones"][1]["revision"],2);
        assert_eq!(view["zones"][0]["members"],json!([]));assert_eq!(view["zones"][1]["members"][0]["threadId"],source);
        assert!(!view.to_string().contains("must not enter topology"));
    }
    #[test]fn requests_are_idempotent_but_changed_payloads_conflict(){
        let(_d,s,claude,_,_)=fixture();let mut input=json!({"requestId":Uuid::new_v4().to_string(),"action":"CREATE","name":"Zone","managerId":claude});
        let first=change(&s,input.clone()).unwrap();assert_eq!(change(&s,input.clone()).unwrap(),first);
        input["name"]=json!("Another");assert_eq!(change(&s,input).unwrap_err(),"MANAGEMENT_REQUEST_CONFLICT");
        assert_eq!(s.management_zones().unwrap()["zones"].as_array().unwrap().len(),1);
    }
    #[test]fn appointment_keeps_unknown_attempt_fenced_and_retargets_unattempted_questions(){
        let(_d,s,claude,codex,source)=fixture();let zone=create(&s,"Zone",&claude);add(&s,&zone,&source,1).unwrap();
        s.publish_management_event(&source,1,"","QUESTION","ACTION_REQUIRED",Some("question-a"),now()).unwrap();
        s.publish_management_event(&source,1,"turn-b","TURN_RESULT","completed",None,now()).unwrap();
        s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE kind='QUESTION'",[]).map_err(db_error)?;Ok(())}).unwrap();
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":zone,"revision":2,"managerId":codex})).unwrap();
        s.publish_management_event(&source,1,"","QUESTION","ACTION_REQUIRED",Some("question-a"),now()).unwrap();
        let deliveries=s.management_codex_deliveries().unwrap();assert_eq!(deliveries.len(),1);assert_eq!(deliveries[0].0.kind,"TURN_RESULT");
        let unknown=s.with_connection(|c|c.query_row("SELECT id FROM claude_codex_notices WHERE status='UNKNOWN'",[],|r|r.get::<_,String>(0)).map_err(db_error)).unwrap();
        s.reconcile_codex_notice(&unknown,&Uuid::new_v4().to_string()).unwrap();
        s.publish_management_event(&source,1,"","QUESTION","ACTION_REQUIRED",Some("question-a"),now()).unwrap();
        assert_eq!(s.management_codex_deliveries().unwrap().len(),2);
        let topology=s.management_zones().unwrap();assert_eq!(topology["zones"][0]["managerId"],codex);
        assert_eq!(s.registered_codex_watch(&source).unwrap().generation,1);
    }
    #[test]fn cannot_make_an_executor_a_manager_or_form_a_notification_cycle(){
        let(_d,s,claude,codex,source)=fixture();let a=create(&s,"One",&claude);let b=create(&s,"Two",&codex);
        add(&s,&a,&source,1).unwrap();
        assert_eq!(change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":b,"revision":1,"managerId":source})).unwrap_err(),"MANAGEMENT_MANAGER_IS_EXECUTOR");
        assert_eq!(add(&s,&a,&codex,2).unwrap_err(),"MANAGEMENT_EXECUTOR_IS_MANAGER");
    }
    #[test]fn responsibility_and_pending_notices_survive_host_reopen(){
        let(d,s,claude,_,source)=fixture();let zone=create(&s,"Durable",&claude);add(&s,&zone,&source,1).unwrap();
        s.publish_management_event(&source,1,"turn","TURN_RESULT","completed",None,now()).unwrap();drop(s);
        let s=RouterStore::open_at(d.path().join("zones.db")).unwrap();assert_eq!(s.management_zones().unwrap()["zones"][0]["members"].as_array().unwrap().len(),1);
        let subs=s.codex_notice_sources(Some(&source)).unwrap();assert_eq!(subs.len(),1);assert_eq!(subs[0].management_zone_id.as_deref(),Some(zone.as_str()));
    }
    #[test]fn new_claude_manager_offers_claims_and_acks_the_original_pending_question_once(){
        let(d,s,original,_,source)=fixture();let zone=create(&s,"Handover",&original);add(&s,&zone,&source,1).unwrap();
        s.publish_management_event(&source,1,"","QUESTION","ACTION_REQUIRED",Some("exact-request"),now()).unwrap();
        let pair=s.create_claude_connection().unwrap();let sid=Uuid::new_v4().to_string();let instance=Uuid::new_v4().to_string();let root=d.path().to_string_lossy().to_string();
        s.ingest_claude_event(&pair.token,&crate::claude_code::Event{event_id:Uuid::new_v4().to_string(),session_id:sid.clone(),instance_id:instance.clone(),sequence:1,cwd:root.clone(),version:"2.1.317".into(),kind:"SESSION_START".into(),turn_id:None,text:None,completed_at:None}).unwrap();observed_idle(&s,&sid);
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":zone,"revision":2,"managerId":format!("claude_code:{sid}")})).unwrap();
        let mut command:codex_notices::Command=serde_json::from_value(json!({"sessionId":sid,"instanceId":instance,"cwd":root,"action":"OFFER"})).unwrap();
        let offered=s.codex_notice_sync(&pair.token,&command).unwrap();assert_eq!(offered["notice"]["requestId"],"exact-request");assert_eq!(offered["notice"]["turnId"],"");
        command.notice_id=offered["notice"]["id"].as_str().map(str::to_owned);command.claim_id=Some(Uuid::new_v4().to_string());command.action="CLAIM".into();
        assert_eq!(s.codex_notice_sync(&pair.token,&command).unwrap()["accepted"],true);
        command.message_id=Some(Uuid::new_v4().to_string());command.action="ACK".into();s.codex_notice_sync(&pair.token,&command).unwrap();
        command.action="OFFER".into();assert!(s.codex_notice_sync(&pair.token,&command).unwrap()["notice"].is_null());
    }
    #[test]fn restart_resumes_only_exact_unadmitted_metadata_and_handover_fences_its_writer(){
        let(d,s,claude,codex,source)=fixture();let zone=create(&s,"Durable notices",&codex);add(&s,&zone,&source,1).unwrap();
        s.publish_management_event(&source,1,"source-turn","TURN_RESULT","completed",None,now()).unwrap();
        let notice=s.management_codex_deliveries().unwrap()[0].0.clone();
        let context=s.registered_codex_watch(&codex).unwrap();let reply=Uuid::new_v4().to_string();
        let intent=super::super::watch_reply::WatchReply{id:reply.clone(),thread_id:codex,cwd:context.cwd,generation:context.generation,source_sequence:None,expected_turn_id:None,mode:"SEND".into(),text:notice.text,options:json!({"model":null,"effort":null,"attachments":[]}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
        assert!(s.claim_management_codex_notice(&notice.id,&intent).unwrap());drop(s);
        let s=RouterStore::open_at(d.path().join("zones.db")).unwrap();
        assert_eq!(s.management_queued_intent(&notice.id,&reply).unwrap().unwrap().id,reply);
        change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":zone,"revision":2,"managerId":claude})).unwrap();
        assert_eq!(s.claim_watch_reply(&reply).unwrap_err(),"MANAGEMENT_ROUTE_CHANGED_REFRESH");
        assert!(s.management_queued_intent(&notice.id,&reply).unwrap().is_none());
        s.sync_management_routes().unwrap();
        assert_eq!(s.watch_reply(&reply).unwrap().unwrap().status,"FAILED");
        let carried=s.with_connection(|c|c.query_row("SELECT count(*) FROM claude_codex_notices n JOIN claude_codex_subscriptions r ON r.id=n.subscription_id WHERE n.status='READY' AND r.status='ACTIVE' AND r.receiver_provider='CLAUDE_CODE'",[],|r|r.get::<_,i64>(0)).map_err(db_error)).unwrap();assert_eq!(carried,1);
    }
}

#[cfg(test)]mod handover_regressions{
 use super::tests::*;
 use super::*;
 fn binding(s:&RouterStore,manager:&str,source:&str)->codex_notices::Binding{
  let w=s.registered_codex_watch(source).unwrap();
  codex_notices::Binding{receiver_sid:manager.strip_prefix("claude_code:").unwrap().into(),receiver_cwd:w.cwd.clone(),thread_id:source.into(),generation:w.generation,source_cwd:w.cwd,anchor_turn:"first".into(),mode:"TASK".into(),goal_key:None,expires_at:253402300799000}
 }
 #[test]fn registration_and_repair_keep_only_the_current_manager_subscription(){
  let(_d,s,claude,codex,source)=fixture();let b=binding(&s,&claude,&source);
  let legacy=s.register_codex_notice(&b).unwrap();let zone=create(&s,"Work",&claude);add(&s,&zone,&source,1).unwrap();
  let current=s.register_codex_notice(&b).unwrap();assert_ne!(legacy.id,current.id);assert_eq!(current.management_zone_id.as_deref(),Some(zone.as_str()));
  s.with_connection(|c|{c.execute("UPDATE claude_codex_subscriptions SET status='ACTIVE' WHERE id=?1",[&legacy.id]).map_err(db_error)?;Ok(())}).unwrap();
  s.sync_management_routes().unwrap();assert_eq!(s.codex_notice_sources(Some(&source)).unwrap().len(),1);
  change(&s,json!({"requestId":Uuid::new_v4().to_string(),"action":"APPOINT","zoneId":zone,"revision":2,"managerId":codex})).unwrap();
  assert!(matches!(s.register_codex_notice(&b),Err(e) if e=="CLAUDE_NOTICE_MANAGED_BY_OTHER_SESSION"));
  let active=s.codex_notice_sources(Some(&source)).unwrap();assert_eq!(active.len(),1);assert_eq!(active[0].binding.receiver_sid,codex);
  assert!(s.management_zones().unwrap()["legacyAssignments"].as_array().unwrap().is_empty());
 }
}

#[cfg(test)]mod area_delete_adopt_regressions{
 use super::tests::*;use super::*;
 #[test]fn legacy_source_that_is_an_existing_manager_is_not_an_adoption_candidate(){
  let(_d,s,claude,codex,source)=fixture();let w=s.registered_codex_watch(&source).unwrap();
  let b=codex_notices::Binding{receiver_sid:claude.strip_prefix("claude_code:").unwrap().into(),receiver_cwd:w.cwd.clone(),thread_id:source.clone(),generation:w.generation,source_cwd:w.cwd,anchor_turn:"first".into(),mode:"TASK".into(),goal_key:None,expires_at:253402300799000};let sub=s.register_codex_notice(&b).unwrap();
  assert_eq!(s.management_zones().unwrap()["legacyAssignments"].as_array().unwrap().len(),1);
  create(&s,"Manager",&codex);
  // Historical subscription persists even after its source becomes a manager.
  s.with_connection(|c|{c.execute("UPDATE claude_codex_subscriptions SET thread_id=?1 WHERE id=?2",params![codex,sub.id]).map_err(db_error)?;Ok(())}).unwrap();
  assert_eq!(s.management_zones().unwrap()["legacyAssignments"],json!([]));
  assert_eq!(s.codex_notice_sources(Some(&codex)).unwrap().len(),1);
 }
 #[test]fn delete_nonempty_area_is_atomic_replayable_and_preserves_native_watches(){
  let(_d,s,claude,codex,source)=fixture();let zone=create(&s,"Delete",&claude);let other=create(&s,"Keep",&codex);add(&s,&zone,&source,1).unwrap();
  s.publish_management_event(&source,1,"ready","TURN_RESULT","completed",None,now()).unwrap();s.publish_management_event(&source,1,"unknown","TURN_RESULT","completed",None,now()).unwrap();
  s.with_connection(|c|{c.execute("UPDATE claude_codex_notices SET status='UNKNOWN' WHERE turn_id='unknown'",[]).map_err(db_error)?;Ok(())}).unwrap();
  let before=s.registered_codex_watch(&source).unwrap();let mut q=json!({"requestId":Uuid::new_v4().to_string(),"action":"DELETE","zoneId":zone,"revision":1});
  assert!(change(&s,q.clone()).is_err());assert_eq!(s.codex_notice_sources(Some(&source)).unwrap().len(),1);
  q["revision"]=json!(2);let receipt=change(&s,q.clone()).unwrap();assert_eq!(change(&s,q).unwrap(),receipt);
  let view=s.management_zones().unwrap();assert_eq!(view["zones"].as_array().unwrap().len(),1);assert_eq!(view["zones"][0]["id"],other);assert_eq!(view["legacyAssignments"],json!([]));assert!(s.codex_notice_sources(Some(&source)).unwrap().is_empty());
  let after=s.registered_codex_watch(&source).unwrap();assert_eq!(before.generation,after.generation);assert_eq!(before.snapshot,after.snapshot);assert!(after.enabled);
  s.with_connection(|c|{assert_eq!(c.query_row("SELECT status FROM claude_codex_notices WHERE turn_id='ready'",[],|r|r.get::<_,String>(0)).unwrap(),"OBSOLETE");assert_eq!(c.query_row("SELECT status FROM claude_codex_notices WHERE turn_id='unknown'",[],|r|r.get::<_,String>(0)).unwrap(),"UNKNOWN");Ok(())}).unwrap();
 }
 #[test]fn adopt_into_existing_area_does_not_create_another_area(){
  let(_d,s,claude,_,source)=fixture();let w=s.registered_codex_watch(&source).unwrap();
  let b=codex_notices::Binding{receiver_sid:claude.strip_prefix("claude_code:").unwrap().into(),receiver_cwd:w.cwd.clone(),thread_id:source.clone(),generation:w.generation,source_cwd:w.cwd,anchor_turn:"first".into(),mode:"TASK".into(),goal_key:None,expires_at:253402300799000};s.register_codex_notice(&b).unwrap();
  let zone=create(&s,"Original",&claude);let q=json!({"requestId":Uuid::new_v4().to_string(),"action":"ADOPT","zoneId":zone,"revision":1,"managerId":claude,"threadIds":[source]});
  change(&s,q.clone()).unwrap();change(&s,q).unwrap();let view=s.management_zones().unwrap();assert_eq!(view["zones"].as_array().unwrap().len(),1);assert_eq!(view["zones"][0]["name"],"Original");assert_eq!(view["zones"][0]["revision"],2);assert_eq!(view["zones"][0]["members"][0]["threadId"],source);assert_eq!(view["legacyAssignments"],json!([]));
 }
}
