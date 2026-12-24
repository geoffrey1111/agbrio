//! Owner-authored follow-ups, separate from cross-provider Handoffs.
use super::*;
use serde::Deserialize;
use serde_json::json;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchReply {
    pub id: String,
    pub thread_id: String,
    pub cwd: String,
    pub generation: i64,
    pub source_sequence: Option<i64>,
    pub expected_turn_id: Option<String>,
    pub mode: String,
    pub text: String,
    pub options: Value,
    pub payload_hash: String,
    pub status: String,
    pub turn_id: Option<String>,
    pub error_code: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}
pub(super) fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<WatchReply> {
    let raw: String = r.get(8)?;
    Ok(WatchReply { id:r.get(0)?,thread_id:r.get(1)?,cwd:r.get(2)?,generation:r.get(3)?,source_sequence:r.get(4)?,expected_turn_id:r.get(5)?,mode:r.get(6)?,text:r.get(7)?,options:serde_json::from_str(&raw).map_err(|e|rusqlite::Error::FromSqlConversionFailure(8,rusqlite::types::Type::Text,Box::new(e)))?,payload_hash:r.get(9)?,status:r.get(10)?,turn_id:r.get(11)?,error_code:r.get(12)?,created_at:r.get(13)?,updated_at:r.get(14)? })
}
pub(super) const COLS:&str="id,thread_id,cwd,generation,source_sequence,expected_turn_id,mode,text,options_json,payload_hash,status,turn_id,error_code,created_at,updated_at";
pub(super) fn prepare_watch_reply_at(c:&Connection,input:&WatchReply)->Result<WatchReply,String>{
    prepare_watch_reply_queue_at(c,input,false)
}
pub(super) fn prepare_watch_reply_queue_at(c:&Connection,input:&WatchReply,known_running_queue:bool)->Result<WatchReply,String>{
        if Uuid::parse_str(&input.id).is_err()||input.text.trim().is_empty()||input.text.len()>100_000||!matches!(input.mode.as_str(),"SEND"|"QUEUE"|"STEER"){return Err("REPLY_INPUT_INVALID".into());}
        let raw=serde_json::to_string(&input.options).map_err(|_|"REPLY_OPTIONS_INVALID")?;
        if raw.len()>4096{return Err("REPLY_OPTIONS_INVALID".into());}
        let hash=length_prefixed_hash(&[&input.thread_id,&input.cwd,&input.generation.to_string(),&input.source_sequence.map(|n|n.to_string()).unwrap_or_default(),input.expected_turn_id.as_deref().unwrap_or_default(),&input.mode,&input.text,&raw].map(str::as_bytes));
            if let Some(prior)=c.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[&input.id],row).optional().map_err(db_error)?{if prior.payload_hash!=hash{return Err("REPLY_ID_REUSED_WITH_DIFFERENT_CONTENT".into());}return Ok(prior);}
            if c.query_row("SELECT 1 FROM watch_reply_cancellations WHERE id=?1",[&input.id],|r|r.get::<_,i64>(0)).optional().map_err(db_error)?.is_some(){return Err("REPLY_CANCELLED".into());}
            let current=codex_watch::send_context(c,&input.thread_id)?;
            if current.cwd!=input.cwd||current.generation!=input.generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into());}
            if let Some(seq)=input.source_sequence{let target:Option<String>=c.query_row("SELECT thread_id FROM codex_watch_events WHERE sequence=?1",[seq],|r|r.get(0)).optional().map_err(db_error)?;if target.as_deref()!=Some(&input.thread_id){return Err("WATCH_EVENT_NOT_FOUND".into());}}
            super::member_auto_continue::before_reply(c,input)?;
            // Claude explicit QUEUE admits a new intent behind an outstanding
            // offer; offer_claude_manual still fences its physical dispatch.
            // Claude QUEUE may retain a new independent intent behind uncertainty.
            // UNKNOWN still fences physical offers; it is never a retry signal.
            let queue_behind_offer=(input.mode=="QUEUE"||(input.mode=="STEER"&&known_running_queue))&&(known_running_queue||input.thread_id.starts_with(super::claude_manual::PREFIX));
            let claude_queue=input.mode=="QUEUE"&&input.thread_id.starts_with(super::claude_manual::PREFIX);
            let conflict:i64=c.query_row("SELECT COUNT(*) FROM watch_replies WHERE thread_id=?1 AND ((status='UNKNOWN' AND NOT (?4 AND generation=?5)) OR (status='SENDING' AND NOT ?3) OR (status='QUEUED' AND NOT (?4 OR (?2 AND mode='QUEUE'))))",params![input.thread_id,input.mode=="QUEUE"||(input.mode=="STEER"),queue_behind_offer,claude_queue,input.generation],|r|r.get(0)).map_err(db_error)?;if conflict>0{return Err("REPLY_PREVIOUS_PENDING_CHECK_FIRST".into());}
            let _=super::queue_batch::prepare_metadata(c,input)?;
            let depth:i64=c.query_row("SELECT COUNT(*) FROM watch_replies WHERE thread_id=?1 AND status='QUEUED'",[&input.thread_id],|r|r.get(0)).map_err(db_error)?;if input.mode=="QUEUE"&&depth>=32{return Err("REPLY_QUEUE_LIMIT".into());}
            let at=now();c.execute("INSERT INTO watch_replies(id,thread_id,cwd,generation,source_sequence,expected_turn_id,mode,text,options_json,payload_hash,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,'QUEUED',?11,?11)",params![input.id,input.thread_id,input.cwd,input.generation,input.source_sequence,input.expected_turn_id,input.mode,input.text,raw,hash,at]).map_err(db_error)?;
            let reply=c.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[&input.id],row).map_err(db_error)?;Ok(reply)
}

impl RouterStore {
    /// Expire only never-claimed Claude follow-ups. An uncertain native write
    /// remains fenced; expiration never sends or acknowledges it.
    pub fn expire_claude_queued_replies(&self,at:i64)->Result<usize,String>{self.with_connection(|c|{
        c.execute("UPDATE watch_replies SET status='CANCELLED',error_code='CLAUDE_QUEUE_EXPIRED_30_MIN_NOT_SENT',removed_at=?2,text='',options_json='{}',updated_at=?2 WHERE id IN (SELECT id FROM watch_replies WHERE thread_id LIKE 'claude_code:%' AND mode='QUEUE' AND status='QUEUED' AND turn_id IS NULL AND created_at<=?1 AND id NOT IN(SELECT request_id FROM claude_manager_queue_intents) AND thread_id NOT IN(SELECT manager_id FROM management_zones WHERE manager_id IS NOT NULL) ORDER BY rowid LIMIT 128) AND status='QUEUED' AND turn_id IS NULL",params![at.saturating_sub(30*60*1000),at]).map_err(db_error)
    })}
    pub fn reply_recovery_checkpoint(&self,id:&str)->Result<Value,String>{self.with_connection(|c|{
        let raw:String=c.query_row("SELECT result_json FROM assistant_actions WHERE id=?1 AND operation='RECOVER_UNKNOWN_CHAT'",[id],|r|r.get(0)).map_err(db_error)?;
        serde_json::from_str(&raw).map_err(|_|"REPLY_RECOVERY_RECEIPT_INVALID".into())
    })}
    pub fn watch_reply(&self,id:&str)->Result<Option<WatchReply>,String>{ self.with_connection(|c| c.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[id],row).optional().map_err(db_error)) }
    pub fn unconfirmed_watch_writers(&self)->Result<Vec<(String,String,String)>,String>{self.with_connection(|c|{
        let mut q=c.prepare("SELECT id,thread_id,status FROM watch_replies WHERE status IN ('SENDING','UNKNOWN') ORDER BY rowid").map_err(db_error)?;
        let result=q.query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(result)
    })}
    pub fn stale_sending_watch_replies(&self,prefix:&str,older_than_ms:i64)->Result<Vec<(String,String)>,String>{self.with_connection(|c|{
        let pattern=format!("{prefix}%");
        let mut q=c.prepare("SELECT id,thread_id FROM watch_replies WHERE status IN ('SENDING','UNKNOWN') AND status='SENDING' AND thread_id LIKE ?1 AND updated_at<=?2 ORDER BY rowid LIMIT 64").map_err(db_error)?;
        let result=q.query_map(params![pattern,older_than_ms],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(result)
    })}
    pub fn watch_replies(&self,thread:&str)->Result<Vec<WatchReply>,String>{self.with_connection(|c|{let mut s=c.prepare(&format!("SELECT {COLS} FROM watch_replies WHERE thread_id=?1 AND removed_at IS NULL AND status!='CANCELLED' AND (status IN ('QUEUED','SENDING','UNKNOWN') OR id IN (SELECT id FROM watch_replies WHERE thread_id=?1 AND removed_at IS NULL AND status NOT IN ('QUEUED','SENDING','UNKNOWN','CANCELLED') ORDER BY created_at DESC,rowid DESC LIMIT 20)) ORDER BY created_at DESC,rowid DESC")).map_err(db_error)?;let out=s.query_map([thread],row).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(out)})}
    /// Record intent before any external mutation. Duplicate IDs must match bytes.
    pub fn prepare_watch_reply(&self,input:&WatchReply)->Result<WatchReply,String>{
        self.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let reply=prepare_watch_reply_at(&tx,input)?;tx.commit().map_err(db_error)?;Ok(reply)})
    }
    pub fn queued_watch_replies(&self)->Result<Vec<WatchReply>,String>{self.with_connection(|c|{let mut q=c.prepare(&format!("SELECT {COLS} FROM watch_replies WHERE status='QUEUED' AND mode='QUEUE' AND NOT EXISTS (SELECT 1 FROM watch_replies p WHERE p.thread_id=watch_replies.thread_id AND (p.status IN ('SENDING','UNKNOWN') OR (p.status='QUEUED' AND p.rowid<watch_replies.rowid))) ORDER BY rowid LIMIT 100")).map_err(db_error)?;let rows=q.query_map([],row).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows)})}
    pub fn queued_watch_reply_target(&self,id:&str)->Result<Option<String>,String>{self.with_connection(|c|{
        let reply=c.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[id],row).map_err(db_error)?;
        let previous:Option<String>=c.query_row("SELECT turn_id FROM watch_replies WHERE thread_id=?1 AND generation=?2 AND mode='QUEUE' AND status='SENT' AND turn_id IS NOT NULL AND expected_turn_id IS ?3 AND rowid<(SELECT rowid FROM watch_replies WHERE id=?4) ORDER BY rowid DESC LIMIT 1",params![reply.thread_id,reply.generation,reply.expected_turn_id,id],|r|r.get(0)).optional().map_err(db_error)?;
        Ok(previous.or(reply.expected_turn_id))
    })}
    pub fn claim_watch_reply(&self,id:&str)->Result<WatchReply,String>{self.claim_watch_reply_with_recovery(id,None)}
    pub fn claim_watch_reply_with_recovery(&self,id:&str,recovery:Option<(&WatchReply,&WatchReply,&Value)>)->Result<WatchReply,String>{self.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        if let Some((original,replacement,evidence))=recovery{
            if original.text.is_empty()||original.status!="UNKNOWN"||replacement.source_sequence.is_some(){return Err("REPLY_RECOVERY_ORIGINAL_CHANGED".into());}
            if replacement.id!=id||replacement.thread_id!=original.thread_id||replacement.cwd!=original.cwd||replacement.generation!=original.generation||replacement.mode!="SEND"||replacement.options!=original.options||evidence["kind"]!="NATIVE_ROLLOUT_SUFFIX"{return Err("REPLY_RECOVERY_TARGET_CHANGED".into());}

            let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM assistant_actions a WHERE id=?1 AND operation='RECOVER_UNKNOWN_CHAT' AND status='EXECUTING' AND result_json IS NULL AND json_extract(input_json,'$.replyId')=?2 AND json_extract(input_json,'$.threadId')=?3 AND json_extract(input_json,'$.generation')=?4)",params![id,original.id,original.thread_id,original.generation],|r|r.get(0)).map_err(db_error)?;
            if !valid{return Err("REPLY_RECOVERY_NOT_AUTHORIZED".into());}
            if tx.execute("UPDATE watch_replies SET status='ACKNOWLEDGED',error_code='RECOVERY_ORIGINAL_NOT_OBSERVED',updated_at=?6 WHERE id=?1 AND thread_id=?2 AND generation=?3 AND payload_hash=?4 AND updated_at=?5 AND status='UNKNOWN' AND removed_at IS NULL AND NOT EXISTS(SELECT 1 FROM assistant_actions WHERE id=?1 AND operation='RECOVER_UNKNOWN_CHAT')",params![original.id,original.thread_id,original.generation,original.payload_hash,original.updated_at,now()]).map_err(db_error)?!=1{return Err("REPLY_RECOVERY_ORIGINAL_CHANGED".into());}
            // If the recovered UNKNOWN was a system management notice, retire the original
            // notice row so background notice polling does not re-attempt it alongside the replacement.
            tx.execute("UPDATE claude_codex_notices SET status='OBSOLETE' WHERE status='UNKNOWN' AND id IN (SELECT notice_id FROM management_codex_attempts WHERE reply_id=?1)",[&original.id]).map_err(db_error)?;
            prepare_watch_reply_at(&tx,replacement)?;
            let checkpoint=json!({"replyId":original.id,"replacementId":id,"evidence":evidence,"authorization":"INSTANCE_RECOVERY_POLICY","delivery":"UNCONFIRMED","automaticRetry":false});
            tx.execute("UPDATE assistant_actions SET result_json=?2 WHERE id=?1",params![id,checkpoint.to_string()]).map_err(db_error)?;
        }
        super::member_auto_continue::validate(&tx,id)?;
        super::management_zones::validate_reply_route(&tx,id)?;let reply=tx.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[id],row).map_err(db_error)?;if reply.status!="QUEUED"{return Err("REPLY_ALREADY_ATTEMPTED".into());}let agy_steer=reply.mode=="STEER"&&reply.thread_id.starts_with("antigravity:");let pending:i64=tx.query_row("SELECT COUNT(*) FROM watch_replies WHERE thread_id=?1 AND id!=?2 AND (status='UNKNOWN' OR (status='SENDING' AND NOT ?4) OR (status='QUEUED' AND NOT ?3 AND rowid<(SELECT rowid FROM watch_replies WHERE id=?2)))",params![reply.thread_id,id,reply.mode=="STEER",agy_steer],|r|r.get(0)).map_err(db_error)?;if pending>0{return Err("REPLY_PREVIOUS_PENDING_CHECK_FIRST".into());}
        super::goal_control::require_no_goal_writer(&tx,&reply.thread_id)?;
        let current=codex_watch::send_context(&tx,&reply.thread_id)?;
        if current.cwd!=reply.cwd||current.generation!=reply.generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into());}
        let busy:i64=tx.query_row("SELECT (SELECT COUNT(*) FROM provider_runs r JOIN endpoints e ON e.id=r.endpoint_id WHERE e.provider='CODEX' AND e.external_id=?1 AND r.status IN ('STARTING','RUNNING','UNKNOWN') AND NOT COALESCE(?2 AND r.status='RUNNING' AND r.external_run_id=?3,0)) + (SELECT COUNT(*) FROM handoffs h JOIN endpoints e ON e.id=h.destination_endpoint_id WHERE e.provider='CODEX' AND e.external_id=?1 AND h.status='SENDING')",params![reply.thread_id,reply.mode=="STEER",reply.expected_turn_id],|r|r.get(0)).map_err(db_error)?;if busy>0{return Err("REPLY_OTHER_WRITER_PENDING".into());}
        // Instance-delegated direct replies, including delayed QUEUE dispatch,
        // revalidate authority in the physical writer's own claim transaction.
        let delegated:Option<(String,String)>=tx.query_row("SELECT grant_id,status FROM assistant_actions WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
        if let Some((gid,status))=delegated{let g=assistant::active(&tx,&gid)?;if g.scope!="INSTANCE"||!matches!(status.as_str(),"EXECUTING"|"APPLIED"){return Err("ASSISTANT_ACTION_NOT_AUTHORIZED_FOR_SEND".into());}}
        tx.execute("UPDATE watch_replies SET status='SENDING',updated_at=?2 WHERE id=?1 AND status='QUEUED'",params![id,now()]).map_err(db_error)?;super::member_auto_continue::seal(&tx,id)?;let out=tx.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[id],row).map_err(db_error)?;tx.commit().map_err(db_error)?;Ok(out)})}
    pub fn finish_watch_reply(&self,id:&str,status:&str,turn:Option<&str>,error:Option<&str>)->Result<(),String>{if !matches!(status,"SENT"|"UNKNOWN"|"FAILED"){return Err("REPLY_STATUS_INVALID".into());}self.with_connection(|c|{let changed=c.execute("UPDATE watch_replies SET status=CASE WHEN removed_at IS NOT NULL AND ?2='UNKNOWN' THEN 'ACKNOWLEDGED' ELSE ?2 END,turn_id=?3,error_code=CASE WHEN removed_at IS NOT NULL AND ?2='UNKNOWN' THEN 'OWNER_DISCARDED_UNCONFIRMED_REPLY' ELSE ?4 END,text=CASE WHEN removed_at IS NULL THEN text ELSE '' END,options_json=CASE WHEN removed_at IS NULL THEN options_json ELSE CASE WHEN json_type(options_json,'$.attachments')='array' AND json_array_length(options_json,'$.attachments')>0 THEN json_object('attachments',json_extract(options_json,'$.attachments')) ELSE '{}' END END,updated_at=?5 WHERE id=?1 AND status IN ('QUEUED','SENDING') AND (?2!='FAILED' OR status='QUEUED')",params![id,status,turn,error,now()]).map_err(db_error)?;if changed!=1{return Err("REPLY_ALREADY_ATTEMPTED".into());}Ok(())})}
    /// Owner deletes local feedback and ends waiting, never attests delivery or
    /// replays/withdraws a native input. In-flight bytes survive until settlement.
    pub fn discard_watch_reply(&self,thread:&str,id:&str)->Result<(),String>{
        if Uuid::parse_str(id).is_err(){return Err("REPLY_INPUT_INVALID".into());}
        self.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let prior=tx.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[id],row).optional().map_err(db_error)?;
        if let Some(r)=prior{if r.thread_id!=thread{return Err("REPLY_TARGET_CHANGED_REFRESH".into());}
          tx.execute("UPDATE watch_replies SET removed_at=COALESCE(removed_at,?3),status=CASE WHEN status IN('QUEUED','FAILED') THEN 'CANCELLED' WHEN status='UNKNOWN' THEN 'ACKNOWLEDGED' ELSE status END,error_code=CASE WHEN status='UNKNOWN' THEN 'OWNER_DISCARDED_UNCONFIRMED_REPLY' ELSE error_code END,text=CASE WHEN status='SENDING' THEN text ELSE '' END,options_json=CASE WHEN status='SENDING' THEN options_json WHEN status IN('QUEUED','FAILED','CANCELLED') THEN '{}' ELSE CASE WHEN json_type(options_json,'$.attachments')='array' AND json_array_length(options_json,'$.attachments')>0 THEN json_object('attachments',json_extract(options_json,'$.attachments')) ELSE '{}' END END,updated_at=?3 WHERE id=?2 AND thread_id=?1",params![thread,id,now()]).map_err(db_error)?;
        }else{tx.execute("INSERT OR IGNORE INTO watch_reply_cancellations(id,thread_id,created_at) VALUES(?1,?2,?3)",params![id,thread,now()]).map_err(db_error)?;}
        tx.commit().map_err(db_error)})
    }
    pub fn cancel_watch_reply(&self,thread:&str,id:&str)->Result<(),String>{self.with_connection(|c|{if c.execute("UPDATE watch_replies SET status='CANCELLED',removed_at=?3,text='',options_json='{}',updated_at=?3 WHERE id=?2 AND thread_id=?1 AND status='QUEUED'",params![thread,id,now()]).map_err(db_error)?!=1{return Err("REPLY_ALREADY_ATTEMPTED".into());}Ok(())})}
    pub fn recover_watch_replies(&self)->Result<usize,String>{self.with_connection(|c|{
        let at=now();
        c.execute("UPDATE codex_queue_batches SET status='UNKNOWN',wire_text='',error_code='HOST_RESTART_ACK_UNKNOWN',updated_at=?1 WHERE status='SENDING'",[at]).map_err(db_error)?;
        let n=c.execute("UPDATE watch_replies SET status=CASE WHEN removed_at IS NULL THEN 'UNKNOWN' ELSE 'ACKNOWLEDGED' END,error_code=CASE WHEN removed_at IS NULL THEN 'HOST_RESTART_ACK_UNKNOWN' ELSE 'OWNER_DISCARDED_UNCONFIRMED_REPLY' END,text=CASE WHEN removed_at IS NULL THEN text ELSE '' END,options_json=CASE WHEN removed_at IS NULL THEN options_json ELSE CASE WHEN json_type(options_json,'$.attachments')='array' AND json_array_length(options_json,'$.attachments')>0 THEN json_object('attachments',json_extract(options_json,'$.attachments')) ELSE '{}' END END,updated_at=?1 WHERE status='SENDING'",[at]).map_err(db_error)?;
        // Settle stale EXECUTING SEND_CHAT actions left behind by a restart or deadlock.
        let _=c.execute("UPDATE assistant_actions SET status='APPLIED',error_code=NULL,updated_at=?1 WHERE status='EXECUTING' AND operation='SEND_CHAT' AND EXISTS(SELECT 1 FROM watch_replies w WHERE w.id=assistant_actions.id AND w.status IN ('QUEUED','SENT'))",[at]);
        let _=c.execute("UPDATE assistant_actions SET status='FAILED',error_code='HOST_RESTART_ACK_UNKNOWN',updated_at=?1 WHERE status='EXECUTING' AND operation='SEND_CHAT' AND EXISTS(SELECT 1 FROM watch_replies w WHERE w.id=assistant_actions.id AND w.status='UNKNOWN')",[at]);
        let _=c.execute("UPDATE assistant_actions SET status='FAILED',error_code='HOST_RESTART_BEFORE_WRITE',updated_at=?1 WHERE status='EXECUTING' AND operation='SEND_CHAT' AND NOT EXISTS(SELECT 1 FROM watch_replies w WHERE w.id=assistant_actions.id)",[at]);
        Ok(n)
    })}
    pub fn acknowledge_restart_unknown_replies(&self)->Result<Vec<(String,String,String)>,String>{self.with_connection(|c|{
        let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let mut q=tx.prepare("SELECT thread_id,id,COALESCE(error_code,'') FROM watch_replies WHERE status IN ('SENDING','UNKNOWN') AND status='UNKNOWN' AND error_code IN ('HOST_RESTART_ACK_UNKNOWN','ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED') AND removed_at IS NULL ORDER BY created_at").map_err(db_error)?;
        let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
        drop(q);
        let at=now();
        for (thread_id,id,_) in &rows{
            tx.execute("UPDATE watch_replies SET status='ACKNOWLEDGED',error_code='OWNER_CHECKED_DELIVERY_STILL_UNKNOWN',updated_at=?3 WHERE id=?1 AND thread_id=?2 AND status='UNKNOWN' AND error_code IN ('HOST_RESTART_ACK_UNKNOWN','ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED')",params![id,thread_id,at]).map_err(db_error)?;
        }
        tx.commit().map_err(db_error)?;
        Ok(rows)
    })}
    /// Only an exact native question-answer envelope settles this special send.
    /// A turn/steer acknowledgement can precede native input consumption by minutes.
    pub fn reconcile_async_answer_replies(&self,thread:&str,generation:i64,cards:&[Value])->Result<usize,String>{self.with_connection(|c|{
        let context=codex_watch::send_context(c,thread)?;if context.generation!=generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
        let mut changed=0;
        for card in cards.iter().filter(|q|q["responseSent"]==true){
            let Some(request)=card["requestId"].as_str()else{continue};
            let id=crate::codex::async_questions::answer_id(thread,request);
            let prior=c.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1 AND thread_id=?2 AND generation=?3 AND status='UNKNOWN'"),params![id,thread,generation],row).optional().map_err(db_error)?;
            let Some(prior)=prior else{continue};let Some(expected)=crate::codex::async_questions::response_hash(&prior.text)else{continue};
            let matched=card["responseHash"].as_str()==Some(expected.as_str())||card["responseHashes"].as_array().is_some_and(|hashes|hashes.iter().any(|hash|hash.as_str()==Some(expected.as_str())));
            if !matched{continue}
            changed+=c.execute("UPDATE watch_replies SET status='SENT',error_code=NULL,updated_at=?2 WHERE id=?1 AND status='UNKNOWN'",params![id,now()]).map_err(db_error)?;
        }Ok(changed)
    })}
    pub fn require_no_watch_reply_writer(&self,thread:&str)->Result<(),String>{self.with_connection(|c|{let count:i64=c.query_row("SELECT COUNT(*) FROM watch_replies WHERE thread_id=?1 AND status IN ('QUEUED','SENDING','UNKNOWN')",[thread],|r|r.get(0)).map_err(db_error)?;if count>0{return Err("REPLY_PREVIOUS_PENDING_CHECK_FIRST".into());}Ok(())})}
    pub fn acknowledge_watch_reply_unknown(&self,thread:&str,id:&str,confirmed:bool)->Result<(),String>{if !confirmed{return Err("REPLY_OWNER_CONFIRMATION_REQUIRED".into());}self.with_connection(|c|{if c.execute("UPDATE watch_replies SET status='ACKNOWLEDGED',error_code='OWNER_CHECKED_DELIVERY_STILL_UNKNOWN',updated_at=?3 WHERE id=?2 AND thread_id=?1 AND status='UNKNOWN'",params![thread,id,now()]).map_err(db_error)?!=1{return Err("REPLY_STATUS_CHANGED_REFRESH".into());}Ok(())})}
    /// Explicitly revoke an unacknowledged request ID, including a delayed HTTP
    /// request that has not reached this Host. Never withdraw an attempted write.
    pub fn abandon_watch_reply(&self,thread:&str,id:&str)->Result<bool,String>{if Uuid::parse_str(id).is_err(){return Err("REPLY_INPUT_INVALID".into());}self.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let prior=tx.query_row(&format!("SELECT {COLS} FROM watch_replies WHERE id=?1"),[id],row).optional().map_err(db_error)?;if let Some(r)=prior{if r.thread_id!=thread{return Err("REPLY_TARGET_CHANGED_REFRESH".into());}if matches!(r.status.as_str(),"SENT"|"SENDING"|"UNKNOWN"|"ACKNOWLEDGED"){return Ok(false);}tx.execute("UPDATE watch_replies SET status='CANCELLED',removed_at=?2,text='',options_json='{}',updated_at=?2 WHERE id=?1 AND status IN('QUEUED','FAILED','CANCELLED')",params![id,now()]).map_err(db_error)?;}tx.execute("INSERT OR IGNORE INTO watch_reply_cancellations(id,thread_id,created_at) VALUES(?1,?2,?3)",params![id,thread,now()]).map_err(db_error)?;tx.commit().map_err(db_error)?;Ok(true)})}
}

#[cfg(test)] mod tests {
use super::*;
fn setup()->(tempfile::TempDir,RouterStore,WatchReply){let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("router.db")).unwrap();let root=d.path().to_string_lossy().to_string();s.enable_codex_watch("exact","name",&root,&crate::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();let i=WatchReply{id:Uuid::new_v4().to_string(),thread_id:"exact".into(),cwd:root,generation:s.codex_watches().unwrap()[0].generation,source_sequence:None,expected_turn_id:None,mode:"SEND".into(),text:"original bytes".into(),options:serde_json::json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};(d,s,i)}
#[test]fn claude_queue_expiry_discards_only_old_never_attempted_entries(){
 let(_d,s,i)=setup();let at=now();let mut ids=Vec::new();
 for(status,age,thread)in [("QUEUED",31,"claude_code:one"),("QUEUED",29,"claude_code:two"),("SENDING",31,"claude_code:three"),("UNKNOWN",31,"claude_code:four"),("SENT",31,"claude_code:five"),("QUEUED",31,"codex-old")]{
  let mut r=i.clone();r.id=Uuid::new_v4().to_string();s.prepare_watch_reply(&r).unwrap();
  s.with_connection(|c|{c.execute("UPDATE watch_replies SET thread_id=?2,mode='QUEUE',status=?3,created_at=?4 WHERE id=?1",params![r.id,thread,status,at-age*60000]).map_err(db_error)?;Ok(())}).unwrap();ids.push((r.id,status));
 }
 assert_eq!(s.expire_claude_queued_replies(at).unwrap(),1);
 let expired=s.watch_reply(&ids[0].0).unwrap().unwrap();assert_eq!(expired.status,"CANCELLED");assert_eq!(expired.error_code.as_deref(),Some("CLAUDE_QUEUE_EXPIRED_30_MIN_NOT_SENT"));
 for(id,status)in ids.iter().skip(1){assert_eq!(&s.watch_reply(id).unwrap().unwrap().status,status);}
 assert_eq!(s.expire_claude_queued_replies(at).unwrap(),0);
}
#[test]fn deleted_attempted_feedback_keeps_only_attachment_ids_protecting_original_files(){let(_d,s,mut i)=setup();i.options=serde_json::json!({"attachments":["protected-file"],"model":"private model options"});s.prepare_watch_reply(&i).unwrap();s.claim_watch_reply(&i.id).unwrap();s.finish_watch_reply(&i.id,"UNKNOWN",None,None).unwrap();s.discard_watch_reply(&i.thread_id,&i.id).unwrap();let row=s.watch_reply(&i.id).unwrap().unwrap();assert!(row.text.is_empty());assert_eq!(row.options,serde_json::json!({"attachments":["protected-file"]}));assert!(s.watch_replies(&i.thread_id).unwrap().is_empty());}
#[test]fn upgrade_removes_legacy_cancelled_bodies_without_changing_replay_identity(){let(d,s,i)=setup();let prior=s.prepare_watch_reply(&i).unwrap();s.with_connection(|c|{c.execute("UPDATE watch_replies SET status='CANCELLED' WHERE id=?1",[&i.id]).map_err(db_error)?;c.execute_batch("DELETE FROM router_feature_migrations WHERE key='removed-reply-presentations-v1';ALTER TABLE watch_replies DROP COLUMN removed_at;ALTER TABLE pi_commands DROP COLUMN removed_at;").map_err(db_error)?;Ok(())}).unwrap();drop(s);let s=RouterStore::open_at(d.path().join("router.db")).unwrap();let r=s.watch_reply(&i.id).unwrap().unwrap();assert!(r.text.is_empty());assert_eq!(r.payload_hash,prior.payload_hash);assert_eq!(r.status,"CANCELLED");assert!(s.watch_replies(&i.thread_id).unwrap().is_empty());assert_eq!(s.prepare_watch_reply(&i).unwrap().status,"CANCELLED");}
#[test]fn cancelled_payload_is_deleted_but_its_id_cannot_be_replayed(){
 let(_d,s,i)=setup();let r=s.prepare_watch_reply(&i).unwrap();s.cancel_watch_reply(&i.thread_id,&i.id).unwrap();let old=s.watch_reply(&i.id).unwrap().unwrap();assert_eq!(old.status,"CANCELLED");assert!(old.text.is_empty());assert_eq!(old.options,serde_json::json!({}));assert_eq!(old.payload_hash,r.payload_hash);assert!(s.watch_replies(&i.thread_id).unwrap().is_empty());assert!(s.claim_watch_reply(&i.id).is_err());assert_eq!(s.prepare_watch_reply(&i).unwrap().status,"CANCELLED");
}
#[test]fn deleting_unknown_feedback_is_not_a_delivery_or_owner_checked_attestation(){
 let(_d,s,i)=setup();s.prepare_watch_reply(&i).unwrap();s.claim_watch_reply(&i.id).unwrap();s.finish_watch_reply(&i.id,"UNKNOWN",None,None).unwrap();s.discard_watch_reply(&i.thread_id,&i.id).unwrap();let r=s.watch_reply(&i.id).unwrap().unwrap();assert_eq!(r.status,"ACKNOWLEDGED");assert_eq!(r.error_code.as_deref(),Some("OWNER_DISCARDED_UNCONFIRMED_REPLY"));assert!(r.text.is_empty());assert!(s.watch_replies(&i.thread_id).unwrap().is_empty());s.require_no_watch_reply_writer(&i.thread_id).unwrap();assert!(s.claim_watch_reply(&i.id).is_err());let mut next=i.clone();next.id=Uuid::new_v4().to_string();next.text="new independent owner request".into();assert_eq!(s.prepare_watch_reply(&next).unwrap().status,"QUEUED");
}
#[test]fn deleting_an_in_flight_receipt_does_not_withdraw_or_repeat_its_native_attempt(){
 for terminal in ["SENT","UNKNOWN"]{let(_d,s,i)=setup();s.prepare_watch_reply(&i).unwrap();s.claim_watch_reply(&i.id).unwrap();s.discard_watch_reply(&i.thread_id,&i.id).unwrap();assert_eq!(s.watch_reply(&i.id).unwrap().unwrap().text,i.text);assert!(s.require_no_watch_reply_writer(&i.thread_id).is_err());s.finish_watch_reply(&i.id,terminal,Some("native"),None).unwrap();let r=s.watch_reply(&i.id).unwrap().unwrap();assert!(r.text.is_empty());assert_eq!(r.status,if terminal=="SENT"{"SENT"}else{"ACKNOWLEDGED"});assert!(s.watch_replies(&i.thread_id).unwrap().is_empty());assert!(s.claim_watch_reply(&i.id).is_err());}
}
#[test]fn removal_cannot_change_another_thread_and_blocks_a_late_request(){
 let(_d,s,i)=setup();s.prepare_watch_reply(&i).unwrap();assert!(s.discard_watch_reply("other",&i.id).is_err());assert_eq!(s.watch_reply(&i.id).unwrap().unwrap().text,i.text);let mut late=i.clone();late.id=Uuid::new_v4().to_string();s.discard_watch_reply(&late.thread_id,&late.id).unwrap();assert_eq!(s.prepare_watch_reply(&late).unwrap_err(),"REPLY_CANCELLED");
}
#[test]fn steering_a_bridge_owned_turn_shares_only_the_exact_known_running_writer(){
 for (status,mode,expected,allowed) in [("RUNNING","STEER",Some("known-turn"),true),("RUNNING","STEER",Some("other-turn"),false),("STARTING","STEER",Some("known-turn"),false),("UNKNOWN","STEER",Some("known-turn"),false),("RUNNING","STEER",None,false),("RUNNING","SEND",Some("known-turn"),false)]{
  let(_d,s,mut input)=setup();let p=s.create_project("Bridge QA".into(),None).unwrap();let w=s.create_workstream(&p.id,"Existing executor".into()).unwrap();let e=s.bind_endpoint(&w.id,Provider::Codex,"exact".into(),"Executor".into(),false).unwrap();let run=s.create_provider_run(&w.id,&e.id,"CODEX",None,Some("known-turn"),if status=="STARTING"{"STARTING"}else{"RUNNING"}).unwrap();
  if status=="UNKNOWN"{s.with_connection(|c|{c.execute("UPDATE provider_runs SET status='UNKNOWN' WHERE id=?1",[&run.id]).map_err(db_error)?;Ok(())}).unwrap();}
  input.mode=mode.into();input.expected_turn_id=expected.map(str::to_owned);s.prepare_watch_reply(&input).unwrap();let result=s.claim_watch_reply(&input.id);assert_eq!(result.is_ok(),allowed,"status={status} mode={mode} expected={expected:?}");let runs=s.provider_runs_for_workstream(&w.id).unwrap();assert_eq!(runs.len(),1);assert_eq!(runs[0].id,run.id);assert_eq!(runs[0].status,status);
 }
}
#[test]fn replay_and_unknown_never_claim_again(){let(_d,s,mut i)=setup();let a=s.prepare_watch_reply(&i).unwrap();s.claim_watch_reply(&a.id).unwrap();assert_eq!(s.recover_watch_replies().unwrap(),1);assert_eq!(s.prepare_watch_reply(&i).unwrap().status,"UNKNOWN");assert!(s.claim_watch_reply(&i.id).is_err());i.text.push('!');assert!(s.prepare_watch_reply(&i).unwrap_err().contains("DIFFERENT_CONTENT"));}
#[test]fn concurrent_intent_and_target_change_fail_closed(){let(_d,s,mut i)=setup();let first=s.prepare_watch_reply(&i).unwrap();i.id=Uuid::new_v4().to_string();assert!(s.prepare_watch_reply(&i).is_err());s.pause_codex_watch("exact").unwrap();assert!(s.claim_watch_reply(&first.id).is_err());s.cancel_watch_reply("exact",&first.id).unwrap();assert!(s.prepare_watch_reply(&i).is_err());}
#[test]fn delayed_http_attempt_is_revoked_and_uncertainty_needs_owner_check(){let(_d,s,mut i)=setup();assert!(s.abandon_watch_reply("exact",&i.id).unwrap());assert_eq!(s.prepare_watch_reply(&i).unwrap_err(),"REPLY_CANCELLED");i.id=Uuid::new_v4().to_string();s.prepare_watch_reply(&i).unwrap();s.claim_watch_reply(&i.id).unwrap();assert!(s.finish_watch_reply(&i.id,"FAILED",None,None).is_err());s.finish_watch_reply(&i.id,"UNKNOWN",None,Some("ACK_LOST")).unwrap();assert!(!s.abandon_watch_reply("exact",&i.id).unwrap());assert!(s.acknowledge_watch_reply_unknown("exact",&i.id,false).is_err());s.acknowledge_watch_reply_unknown("exact",&i.id,true).unwrap();assert_eq!(s.prepare_watch_reply(&i).unwrap().status,"ACKNOWLEDGED");assert!(s.claim_watch_reply(&i.id).is_err());i.id=Uuid::new_v4().to_string();assert!(s.prepare_watch_reply(&i).is_ok());}
#[test]fn explicit_queue_is_fifo_and_unknown_predecessors_never_allow_a_later_claim(){
 let(_d,s,mut a)=setup();a.mode="QUEUE".into();a.expected_turn_id=Some("owner-turn".into());let first=s.prepare_watch_reply(&a).unwrap();
 let mut b=a.clone();b.id=Uuid::new_v4().to_string();b.text="second distinct message".into();s.prepare_watch_reply(&b).unwrap();
 assert_eq!(s.queued_watch_replies().unwrap().len(),1);assert_eq!(s.queued_watch_replies().unwrap()[0].id,first.id);assert!(s.claim_watch_reply(&b.id).is_err());
 s.claim_watch_reply(&a.id).unwrap();assert!(s.queued_watch_replies().unwrap().is_empty());s.finish_watch_reply(&a.id,"SENT",Some("ack-first"),None).unwrap();
 assert_eq!(s.queued_watch_reply_target(&b.id).unwrap().as_deref(),Some("ack-first"));assert_eq!(s.watch_reply(&b.id).unwrap().unwrap().expected_turn_id.as_deref(),Some("owner-turn"));
 s.claim_watch_reply(&b.id).unwrap();s.finish_watch_reply(&b.id,"UNKNOWN",None,Some("lost-ack")).unwrap();
 let mut c=b.clone();c.id=Uuid::new_v4().to_string();assert_eq!(s.prepare_watch_reply(&c).unwrap_err(),"REPLY_PREVIOUS_PENDING_CHECK_FIRST");assert!(s.queued_watch_replies().unwrap().is_empty());assert!(s.claim_watch_reply(&b.id).is_err());
}
#[test]fn queue_capacity_and_different_anchor_do_not_rebase_onto_unrelated_turns(){
 let(_d,s,mut a)=setup();a.mode="QUEUE".into();a.expected_turn_id=Some("first-anchor".into());s.prepare_watch_reply(&a).unwrap();s.claim_watch_reply(&a.id).unwrap();s.finish_watch_reply(&a.id,"SENT",Some("first-ack"),None).unwrap();
 a.expected_turn_id=Some("different-owner-turn".into());a.id=Uuid::new_v4().to_string();s.prepare_watch_reply(&a).unwrap();assert_eq!(s.queued_watch_reply_target(&a.id).unwrap(),a.expected_turn_id);
 for _ in 1..32{a.id=Uuid::new_v4().to_string();s.prepare_watch_reply(&a).unwrap();}a.id=Uuid::new_v4().to_string();assert_eq!(s.prepare_watch_reply(&a).unwrap_err(),"REPLY_QUEUE_LIMIT");let mut guide=a.clone();guide.id=Uuid::new_v4().to_string();guide.mode="STEER".into();s.prepare_watch_reply(&guide).unwrap();s.claim_watch_reply(&guide.id).unwrap();assert_eq!(s.watch_replies("exact").unwrap().iter().filter(|r|matches!(r.status.as_str(),"QUEUED"|"SENDING"|"UNKNOWN")).count(),33,"all32 queue intents plus active guidance stay inspectable");
}

#[test]fn guidance_overtakes_unattempted_queue_without_reordering_or_cancelling_it(){
 let(_d,s,mut queued)=setup();queued.mode="QUEUE".into();queued.expected_turn_id=Some("active-turn".into());let original=s.prepare_watch_reply(&queued).unwrap();
 let mut steer=queued.clone();steer.id=Uuid::new_v4().to_string();steer.mode="STEER".into();steer.text="guide the current turn".into();s.prepare_watch_reply(&steer).unwrap();s.claim_watch_reply(&steer.id).unwrap();assert!(s.queued_watch_replies().unwrap().is_empty());assert!(s.claim_watch_reply(&queued.id).is_err());
 s.finish_watch_reply(&steer.id,"SENT",Some("active-turn"),None).unwrap();assert_eq!(serde_json::to_value(s.watch_reply(&queued.id).unwrap().unwrap()).unwrap(),serde_json::to_value(original).unwrap());assert_eq!(s.queued_watch_replies().unwrap()[0].id,queued.id);assert_eq!(s.queued_watch_reply_target(&queued.id).unwrap().as_deref(),Some("active-turn"));
}

#[test]fn async_answer_ack_stays_unknown_until_matching_native_record_even_after_reopen(){
 let(d,s,mut r)=setup();let request="exact-question";r.id=crate::codex::async_questions::answer_id(&r.thread_id,request);r.text=format!("<send_user_message_question_reply>{}</send_user_message_question_reply>",serde_json::json!([{"questionItemId":"question-key","answer":"A"}]));s.prepare_watch_reply(&r).unwrap();s.claim_watch_reply(&r.id).unwrap();s.finish_watch_reply(&r.id,"UNKNOWN",Some("turn"),Some("REPLY_ASYNC_ACCEPTED_UNCONFIRMED")).unwrap();
 let hash=crate::codex::async_questions::response_hash(&r.text).unwrap();let wrong=serde_json::json!({"requestId":request,"responseSent":true,"responseHash":"different"});assert_eq!(s.reconcile_async_answer_replies(&r.thread_id,r.generation,&[wrong]).unwrap(),0);assert_eq!(s.watch_reply(&r.id).unwrap().unwrap().status,"UNKNOWN");assert!(s.claim_watch_reply(&r.id).is_err());
 drop(s);let s=RouterStore::open_at(d.path().join("router.db")).unwrap();let card=serde_json::json!({"requestId":request,"responseSent":true,"responseHash":hash});assert!(s.reconcile_async_answer_replies(&r.thread_id,r.generation+1,&[card.clone()]).is_err());assert_eq!(s.reconcile_async_answer_replies(&r.thread_id,r.generation,&[card.clone()]).unwrap(),1);assert_eq!(s.watch_reply(&r.id).unwrap().unwrap().status,"SENT");assert_eq!(s.reconcile_async_answer_replies(&r.thread_id,r.generation,&[card]).unwrap(),0);drop(s);drop(d);
}

#[test]fn an_earlier_native_answer_unblocks_followup_after_a_later_answer_and_reopen(){
 use serde_json::json;
 let(d,s,mut reply)=setup();let request="same-question";let question_id=json!(["request_user_input_async",request,0]).to_string();
 let text=|answer:&str|format!("<send_user_message_question_reply>{}</send_user_message_question_reply>",json!([{"questionItemId":question_id,"answer":answer}]));
 reply.id=crate::codex::async_questions::answer_id(&reply.thread_id,request);reply.text=text("wait");s.prepare_watch_reply(&reply).unwrap();s.claim_watch_reply(&reply.id).unwrap();s.finish_watch_reply(&reply.id,"UNKNOWN",Some("original-turn"),Some("REPLY_ASYNC_ACCEPTED_UNCONFIRMED")).unwrap();
 let path=d.path().join("native.jsonl");let header=json!({"type":"session_meta","payload":{"id":"exact"}});let question=json!({"type":"response_item","payload":{"type":"function_call","name":"request_user_input_async","call_id":request,"arguments":json!({"questions":[{"title":"Choose"}]}).to_string()}});
 let native_row=|answer:&str|json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"text":text(answer)}]}});
 std::fs::write(&path,format!("{header}\n{question}\n{}\n{}\n",native_row("wait"),native_row("allow"))).unwrap();drop(s);
 let store=RouterStore::open_at(d.path().join("router.db")).unwrap();let cards=crate::codex::async_questions::read(&path,d.path(),"exact");assert_eq!(cards[0]["responseHash"],crate::codex::async_questions::response_hash(&text("allow")).unwrap());assert_eq!(cards[0]["responseHashes"].as_array().unwrap().len(),2);
 assert!(store.reconcile_async_answer_replies("exact",reply.generation+1,&cards).is_err());let mut wrong=cards.clone();wrong[0]["responseHash"]=json!("wrong");wrong[0]["responseHashes"]=json!(["wrong"]);assert_eq!(store.reconcile_async_answer_replies("exact",reply.generation,&wrong).unwrap(),0);assert_eq!(store.watch_reply(&reply.id).unwrap().unwrap().status,"UNKNOWN");
 assert_eq!(store.reconcile_async_answer_replies("exact",reply.generation,&cards).unwrap(),1);assert_eq!(store.watch_reply(&reply.id).unwrap().unwrap().status,"SENT");assert_eq!(store.reconcile_async_answer_replies("exact",reply.generation,&cards).unwrap(),0);assert!(store.claim_watch_reply(&reply.id).is_err(),"the settled original must never be replayed");
 let mut next=reply.clone();next.id=Uuid::new_v4().to_string();next.text="a new independent followup".into();assert!(store.prepare_watch_reply(&next).is_ok());
}

#[test]fn rc223_pending_index_preserves_fifo_and_unknown_fence(){
 let(_d,s,mut a)=setup();a.mode="QUEUE".into();s.prepare_watch_reply(&a).unwrap();let mut b=a.clone();b.id=Uuid::new_v4().to_string();s.prepare_watch_reply(&b).unwrap();
 let plan=s.with_connection(|c|{let mut q=c.prepare("EXPLAIN QUERY PLAN SELECT id FROM watch_replies WHERE status='QUEUED' AND mode='QUEUE' AND NOT EXISTS (SELECT 1 FROM watch_replies p WHERE p.thread_id=watch_replies.thread_id AND (p.status IN ('SENDING','UNKNOWN') OR (p.status='QUEUED' AND p.rowid<watch_replies.rowid))) ORDER BY rowid LIMIT 100").map_err(db_error)?;let rows=q.query_map([],|r|r.get::<_,String>(3)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(rows.join("\n"))}).unwrap();assert!(plan.contains("watch_replies_queued_fifo"),"{plan}");
 assert_eq!(s.queued_watch_replies().unwrap().iter().map(|r|r.id.as_str()).collect::<Vec<_>>(),vec![a.id.as_str()]);s.claim_watch_reply(&a.id).unwrap();s.finish_watch_reply(&a.id,"UNKNOWN",None,Some("fixture")).unwrap();assert!(s.queued_watch_replies().unwrap().is_empty());assert!(s.claim_watch_reply(&b.id).is_err());
}

#[test]fn agy_steer_claims_behind_sending_and_queued_but_unknown_still_blocks(){
 let(d,s,_)=setup();let root=d.path().to_string_lossy().to_string();let tid="antigravity:test-steer";
 s.enable_codex_watch(tid,"AGY",&root,&crate::store::codex_watch::WatchSnapshot{state:"RUNNING".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
 let generation=s.codex_chat_context(tid).unwrap().generation;
 let mk=|mode:&str,text:&str|WatchReply{id:Uuid::new_v4().to_string(),thread_id:tid.into(),cwd:root.clone(),generation,source_sequence:None,expected_turn_id:None,mode:mode.into(),text:text.into(),options:serde_json::json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
 let send=mk("SEND","running turn");s.prepare_managed_owner_reply(&send).unwrap();s.claim_watch_reply(&send.id).unwrap();
 let queued=mk("QUEUE","later queued");s.prepare_managed_owner_reply(&queued).unwrap();
 let steer=mk("STEER","concurrent steer");s.prepare_managed_owner_reply(&steer).unwrap();
 let claimed=s.claim_watch_reply(&steer.id).unwrap();assert_eq!(claimed.status,"SENDING");
 s.finish_watch_reply(&steer.id,"SENT",Some("acp-turn"),None).unwrap();
 let steer2=mk("STEER","second concurrent steer");s.prepare_managed_owner_reply(&steer2).unwrap();
 assert_eq!(s.claim_watch_reply(&steer2.id).unwrap().status,"SENDING");
 assert_eq!(s.recover_watch_replies().unwrap(),2);
 assert_eq!(s.watch_reply(&send.id).unwrap().unwrap().status,"UNKNOWN");
 assert_eq!(s.watch_reply(&steer2.id).unwrap().unwrap().status,"UNKNOWN");
 let blocked=mk("STEER","must not pass unknown");
 assert_eq!(s.prepare_managed_owner_reply(&blocked).unwrap_err(),"REPLY_PREVIOUS_PENDING_CHECK_FIRST");
}

}
