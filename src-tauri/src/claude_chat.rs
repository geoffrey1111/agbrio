//! Claude input surface. Owner messages and reviewed assistant messages share
//! native safeguards but keep distinct durable provenance.
use crate::host_application::RouterCore;
use router_core::store::{claude_manual::{native_id,PREFIX},codex_watch::WatchSnapshot,watch_reply::WatchReply};
use serde_json::{json,Value};
use crate::watch_chat::ChatCommand;
#[cfg(all(test,windows))]
#[path="watch_group_tests.rs"]
mod watch_group_tests;

#[derive(serde::Serialize)]
#[serde(rename_all="camelCase")]
pub(crate) struct WatchView {
    #[serde(flatten)] pub watch:router_core::store::codex_watch::CodexWatch,
    #[serde(skip_serializing_if="Option::is_none")] pub task_tree:Option<crate::claude_task_tree::TaskTree>,
    pub last_message_at:Option<i64>,
    #[serde(skip_serializing_if="Option::is_none")] pub pi_parent:Option<router_core::store::pi::Parent>,
}
/// Directory projection; a child's activity is not a parent sending state.
pub(crate) fn list(core:&RouterCore)->Result<Vec<WatchView>,String>{
    let mut watches=core.store.codex_watches()?;
    let desktop=if watches.iter().any(|w|w.thread_id.starts_with(PREFIX)){crate::claude_code_desktop::sessions()}else{Vec::new()};
    if crate::platform::pi_offered(){for task in core.store.pi_tasks()?{if let Ok(watch)=crate::pi::presentation::watch(&task){if !core.store.is_codex_watch_removed(&watch.thread_id)?&&!watches.iter().any(|w|w.thread_id==watch.thread_id){watches.push(watch);}}}}
    watches.retain(|w|crate::platform::pi_offered()||!w.thread_id.starts_with("pi:"));
    Ok(watches.into_iter().map(|mut watch|{
        crate::codex_watch::refresh_display_label(&mut watch);
        if crate::antigravity::owns(&watch.thread_id) {
            watch.runtime=crate::antigravity::observed_runtime(&core.store,&watch.thread_id);
            let last_message_at=core.store.managed_message_at(&watch.thread_id).ok().flatten();
            return WatchView{watch,task_tree:None,last_message_at,pi_parent:None};
        }
        let desktop_title=native_id(&watch.thread_id).ok().and_then(|sid|desktop.iter().find(|s|s.session_id==sid&&!s.archived&&(router_core::claude_code::same_root(&s.cwd,&watch.cwd)||router_core::claude_code::spare_root(&watch.cwd)))).and_then(|s|s.title.as_deref());
        if let Some(title)=desktop_title{watch.label=title.to_owned();}
        let mut tree=None;
        if watch.thread_id.starts_with("pi:"){
            if let Ok(task)=core.store.pi_task(&watch.thread_id){
                if let Ok(view)=crate::pi::presentation::watch(&task){watch.runtime=view.runtime;watch.snapshot=view.snapshot;watch.snapshot.text=watch.snapshot.text.chars().take(6000).collect();watch.error_code=view.error_code;}
                let loaded=core.session.lock().ok().is_some_and(|s|s.pi.loaded(&task.id));
                if !loaded&&matches!(task.state.as_str(),"RUNNING"|"WAITING_DECISION"){watch.snapshot.state="UNKNOWN".into();}
                let last_message_at=core.store.pi_public_history_page(&task.id,None,1).ok().and_then(|p|p.first().cloned()).and_then(|v|v["timestamp"].as_str().and_then(|s|time::OffsetDateTime::parse(s,&time::format_description::well_known::Rfc3339).ok()).map(|t|(t.unix_timestamp_nanos()/1_000_000)as i64));
                return WatchView{watch,task_tree:None,last_message_at,pi_parent:Some(task.parent)};
            }
        }
        if watch.enabled {if let Ok(sid)=native_id(&watch.thread_id){
            watch.runtime=crate::native_runtime::claude(sid);if let Some(v)=watch.runtime.clone(){router_core::store::codex_watch::record_runtime(&watch.thread_id,&watch.cwd,v);}
            if let Ok(s)=crate::claude_code::observed_session(core,sid,Some(&watch.cwd)){if let Some(title)=s.title.as_deref().filter(|t|desktop_title.is_none()&&!t.trim().is_empty()){watch.label=title.chars().take(120).collect();}watch.snapshot=snapshot(&s);watch.checked_at=s.checked_at;}
            tree=Some(crate::claude_task_tree::read(core,sid,&watch.cwd));
        }}
        let last_message_at=core.store.conversation_message_at(&watch.thread_id,&watch.cwd).ok().flatten();
        WatchView{watch,task_tree:tree,last_message_at,pi_parent:None}
    }).collect())
}

pub(crate) fn snapshot(s:&router_core::claude_code::Session)->WatchSnapshot{
    let state=if s.state=="COMPLETE"&&s.turn_id.as_ref().is_some_and(|t|crate::claude_transcript::awaiting_reply(&s.session_id,t)){"ACTION_REQUIRED"}else{match s.state.as_str(){"COMPLETE"=>"RESULT_READY","WAITING_DECISION"=>"ACTION_REQUIRED","SESSION_START"=>"UNKNOWN","EMPTY"=>"IDLE","LIMITED"=>"INCOMPLETE",v @ ("RUNNING"|"FAILED"|"INTERRUPTED")=>v,_=>"UNKNOWN"}};
    let reply=s.latest_reply.as_ref().filter(|r|s.state=="COMPLETE"&&Some(&r.turn_id)==s.turn_id.as_ref());
    let native=crate::claude_transcript::latest(&s.session_id).filter(|p|p.cwd.as_ref().is_some_and(|cwd|router_core::claude_code::same_root(cwd,&s.cwd))).and_then(|p|p.turns.into_iter().find(|t|Some(&t.id)==s.turn_id.as_ref())).and_then(|t|t.messages.into_iter().rev().find(|m|m.role=="assistant"&&m.kind=="PUBLIC"));
    WatchSnapshot{state:state.into(),turn_id:s.turn_id.clone(),item_id:native.as_ref().map(|m|m.id.clone()).or_else(||reply.map(|r|format!("claude_reply:{}",r.turn_id))),text:native.map(|m|m.text).or_else(||reply.map(|r|r.text.clone())).unwrap_or_default()}
}
pub(crate) fn enable(core:&RouterCore,key:&str)->Result<(),String>{
    let sid=native_id(key)?;
    let title=crate::claude_code::catalog(core)?.sessions.into_iter().find(|s|s.session_id==sid).and_then(|s|s.title).unwrap_or_else(||"未命名 Claude Code 对话".into());
    match crate::claude_code::observed_session(core,sid,None) {
        Ok(session)=>core.store.enable_codex_watch(key,&title,&session.cwd,&snapshot(&session)),
        // Not reported yet: watch the exact desktop conversation; events fill it in.
        Err(_)=>core.store.enable_codex_watch(key,&title,&crate::claude_code::selectable_cwd(core,sid)?,&WatchSnapshot{state:"UNKNOWN".into(),turn_id:None,item_id:None,text:String::new()}),
    }
}
pub(crate) fn state(core:&RouterCore,key:&str)->Result<Value,String>{
    core.store.expire_claude_manual_offers()?;
    let mut watch=core.store.send_chat_context(key)?;watch.runtime=crate::native_runtime::claude(native_id(key)?);
    // Before the conversation reports, the watch shows what it has and input stays off.
    let session=crate::claude_code::observed_session(core,native_id(key)?,Some(&watch.cwd)).ok();
    if let Some(s)=&session {watch.snapshot=snapshot(s);watch.checked_at=s.checked_at;}
    let blocker=core.store.claude_receiver_blocker(native_id(key)?)?;
    let ready=blocker.is_none()&&match &session {Some(s)=>core.store.claude_manual_ready(&s.session_id,&s.instance_id)?,None=>false};
    let blocker=blocker.or_else(||match &session {
        None=>Some("CLAUDE_SESSION_UNAVAILABLE"),
        Some(_) if !ready=>Some("CLAUDE_INPUT_LEASE_EXPIRED"),
        _=>None,
    });
    let state=session.as_ref().map(|s|s.state.as_str()).unwrap_or("");
    let queue_state_blocker=crate::claude_queue_policy::blocker(session.as_ref().map(|s|s.state.as_str()));
    let task_tree=crate::claude_task_tree::read(core,native_id(key)?,&watch.cwd);
    let page=crate::claude_transcript::latest(native_id(key)?).filter(|p|p.cwd.as_ref().is_some_and(|cwd|router_core::claude_code::same_root(cwd,&watch.cwd)));
    let messages:Vec<Value>=page.as_ref().map(|p|p.turns.iter().rev().flat_map(|t|t.messages.iter().map(|m|json!({"id":m.id,"turnId":t.id,"role":m.role,"text":m.text,"kind":m.kind,"card":m.card,"timestamp":m.at,"order":m.order,"revision":p.version}))).collect()).unwrap_or_default();
    let history_revision={use std::hash::{Hash,Hasher};let mut hash=std::collections::hash_map::DefaultHasher::new();json!(messages).to_string().hash(&mut hash);format!("claude-label-actions-v2:{:x}",hash.finish())};
    let native_ids=core.store.claude_manual_message_ids(key)?;
    let replies=core.store.watch_replies(key)?.into_iter().map(|r|{let native=native_ids.get(&r.id);let mut row=json!(r);if let Some(id)=native{row["nativeMessageId"]=json!(id);}if row["errorCode"]=="CLAUDE_NATIVE_RECEIPT_PENDING"{row["deliveryPhase"]=json!("NATIVE_SUBMITTED_WAITING_FOR_ROW");row["deliveryMessage"]=json!("已交给 Claude 提交接口，等待原生回执");}row}).collect::<Vec<_>>();
    let queued=replies.iter().filter(|r|r["status"]=="QUEUED").min_by_key(|r|r["createdAt"].as_i64().unwrap_or(0));
    let manager_queue=core.store.claude_manager_queue_retained(key)?;
    let queue_status=queued.map(|r|json!({"oldestReplyId":r["id"],"queuedCount":replies.iter().filter(|r|r["status"]=="QUEUED").count(),"waitingSince":r["createdAt"],"expiresAt":if manager_queue{Value::Null}else{json!(r["createdAt"].as_i64().unwrap_or(0)+30*60*1000)},"reason":if replies.iter().any(|r|matches!(r["status"].as_str(),Some("UNKNOWN"|"SENDING"))){"PREVIOUS_WRITE_UNCONFIRMED"}else if matches!(state,"RUNNING"|"WAITING_DECISION"){"NATIVE_TURN_RUNNING"}else{"WAITING_FOR_NATIVE_DELIVERY"},"expiryMinutes":if manager_queue{Value::Null}else{json!(30)}}));
    Ok(json!({"runtime":crate::native_runtime::claude(native_id(key)?),"piChildren":crate::pi::presentation::children(core,key,&watch.cwd)?,"watch":watch,"provider":"CLAUDE_CODE","inputReady":ready,"inputBlocker":blocker,"manualStatus":core.store.claude_manual_health_view(Some(native_id(key)?))?,"inputReadyBasis":"CONTROL_LEASE_AND_RECEIVER_BLOCKERS","nativeSessionState":session.as_ref().map(|s|s.state.as_str()),"nativeSessionTurnId":session.as_ref().and_then(|s|s.turn_id.as_deref()),"queueStateAllowed":queue_state_blocker.is_none(),"queueStateBlocker":queue_state_blocker,"queueStatus":queue_status,"host":std::env::var("COMPUTERNAME").unwrap_or_default(),"ownedTurnId":null,"controllableTurnId":if state=="RUNNING"{session.as_ref().and_then(|s|s.turn_id.as_deref())}else{None},"externalBusy":matches!(state,"RUNNING"|"WAITING_DECISION"),"replies":replies,"requests":[],"goal":null,"publicMessages":messages,"historyRevision":history_revision,"taskTree":task_tree,"ownerRequests":core.store.claude_owner_requests(key,watch.generation,native_id(key)?)?,"childResultsEnabled":core.store.child_results_enabled(key)?,"activity":if state=="RUNNING"{Some("EXECUTING")}else{None},"checkedAt":session.as_ref().map(|s|s.checked_at).unwrap_or(watch.checked_at)}))
}
pub(crate) fn command(core:&RouterCore,c:ChatCommand)->Result<Value,String>{
    command_with_assistant(core,c,false)
}
pub(crate) fn assistant_send(core:&RouterCore,c:ChatCommand)->Result<Value,String>{
    if !matches!(&c,ChatCommand::Send{..}){return Err("CLAUDE_ASSISTANT_OPERATION_UNSUPPORTED".into());}
    command_with_assistant(core,c,true)
}
fn command_with_assistant(core:&RouterCore,c:ChatCommand,assistant:bool)->Result<Value,String>{
    let _cache=if matches!(&c,ChatCommand::Send{..}|ChatCommand::Upload{..}){Some(crate::attachment_cache::guard()?)}else{None};
    let encode=|r:WatchReply|serde_json::to_value(r).map_err(|_|"CLAUDE_RESPONSE_INVALID".to_string());
    match c {
        ChatCommand::Send{thread_id,id,generation,source_sequence,expected_turn_id,mode,queue_requested,text,options}=>{
            let w=core.store.send_chat_context(&thread_id)?;
            let session=crate::claude_code::observed_session(core,native_id(&thread_id)?,Some(&w.cwd))?;
            if generation!=w.generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into());}
            if !matches!(mode.as_str(),"AUTO"|"SEND"|"STEER"|"QUEUE")||options.model.is_some()||options.effort.is_some(){return Err("CLAUDE_REPLY_OPTIONS_UNSUPPORTED".into());}
            // 2026-12-23 owner policy: AUTO steers a running native turn.
            // An explicitly queued/previously reviewed request retains its bytes.
            let prior=core.store.watch_reply(&id)?;
            let mode=if mode=="AUTO"{prior.as_ref().map(|r|r.mode.clone()).unwrap_or_else(||if session.state=="RUNNING"{"STEER".into()}else{"SEND".into()})}else{mode};
            let expected_turn_id=if mode=="QUEUE"{expected_turn_id}else{expected_turn_id.or_else(||prior.as_ref().and_then(|r|r.expected_turn_id.clone())).or_else(||session.turn_id.clone())};
            let text=crate::watch_chat::claude_attachment_text(&w,&text,&options)?;
            let input=WatchReply{id,thread_id,cwd:w.cwd,generation,source_sequence,expected_turn_id,mode,text,options:serde_json::to_value(options).map_err(|_|"CLAUDE_RESPONSE_INVALID")?,payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
            // A duplicate ID checks the exact payload and returns its old receipt;
            // it never re-enqueues or grants a second physical submission.
            if core.store.watch_reply(&input.id)?.is_some(){return encode(core.store.prepare_watch_reply(&input)?);}
            if input.mode=="QUEUE"&&!queue_requested{return Err("REPLY_EXPLICIT_QUEUE_REQUIRED: 排队需要明确选择，请重新打开对话后重试。".into());}
            if session.state=="WAITING_DECISION"{return Err("CLAUDE_NATIVE_APPROVAL_PENDING".into());}
            if input.mode!="QUEUE"&&!core.store.claude_manual_ready(&session.session_id,&session.instance_id)?{return Err("CLAUDE_INPUT_PLUGIN_NOT_READY".into());}
            if input.mode!="QUEUE"&&input.expected_turn_id!=session.turn_id{return Err("REPLY_TURN_CHANGED_REFRESH".into());}
            if input.mode=="SEND"&&!matches!(session.state.as_str(),"COMPLETE"|"FAILED"|"INTERRUPTED"|"EMPTY"|"LIMITED"){return Err("REPLY_EXTERNAL_STATE_UNCONFIRMED".into());}
            if input.mode=="STEER"&&(session.state!="RUNNING"||session.turn_id.is_none()){return Err("REPLY_TURN_CHANGED_REFRESH".into());}
            if input.mode=="QUEUE"{if let Some(code)=crate::claude_queue_policy::blocker(Some(session.state.as_str())){return Err(code.into());}}
            if assistant{return encode(core.store.prepare_claude_assistant_reply(&input,&session.instance_id)?);}
            let r=core.store.prepare_watch_reply(&input)?;
            if let Err(error)=core.store.enqueue_claude_manual(&r,&session.instance_id){
                let code=match error.as_str(){"CLAUDE_TARGET_CHANGED"=>"CLAUDE_TARGET_CHANGED",_=>"CLAUDE_PREWRITE_FAILED"};
                let _=core.store.finish_watch_reply(&r.id,"FAILED",None,Some(code));
                crate::claude_event_log::record(&session.session_id,"MANUAL_ENQUEUE",code);
                return Err(error);
            }
            encode(r)
        },
        ChatCommand::Upload{thread_id,name,data}=>crate::watch_chat::upload(core,&thread_id,&name,&data),
        ChatCommand::Restore{..}|ChatCommand::AsyncRespond{..}=>Err("CLAUDE_OPERATION_NOT_SUPPORTED".into()),
        ChatCommand::ChildOpen{thread_id,generation,child_id}=>crate::claude_child_contexts::open(core,&thread_id,generation,&child_id),
        ChatCommand::ClaudeDecision{thread_id,generation,child_id,id,revision,answer}=>crate::claude_owner_requests::answer(core,&thread_id,generation,child_id.as_deref(),&id,revision,&answer),
        ChatCommand::ChildHistory{thread_id,generation,child_id,cursor}=>{
            let w=core.store.send_chat_context(&thread_id)?;
            if !w.enabled||w.generation!=generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
            let tree=crate::claude_task_tree::read(core,native_id(&thread_id)?,&w.cwd);
            let node=tree.nodes.iter().find(|n|n.session_id==child_id).ok_or("CLAUDE_CHILD_NOT_IN_TREE")?;
            let before=cursor.as_deref().map(|v|v.strip_prefix("claude:").and_then(|n|n.parse::<u64>().ok()).ok_or("CLAUDE_HISTORY_CURSOR_INVALID")).transpose()?;
            let path=crate::claude_transcript::projects_root().and_then(|r|crate::claude_transcript::find(&r,&child_id)).ok_or("CLAUDE_HISTORY_UNAVAILABLE")?;
            let page=crate::claude_transcript::page(&path,&child_id,before).map_err(|_|"CLAUDE_HISTORY_UNAVAILABLE")?;
            if !page.cwd.as_ref().is_some_and(|cwd|router_core::claude_code::same_root(cwd,&node.cwd)){return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
            let messages:Vec<_>=page.turns.iter().flat_map(|turn|turn.messages.iter().map(|m|json!({"id":m.id,"turnId":turn.id,"role":m.role,"text":m.text,"kind":m.kind,"card":m.card,"timestamp":m.at,"order":m.order,"revision":page.version}))).collect();
            Ok(json!({"messages":messages,"ownerRequests":core.store.claude_owner_requests(&thread_id,generation,&child_id)?,"nextCursor":page.next.map(|n|format!("claude:{n}")),"coverage":"SESSION_TRANSCRIPT"}))
        },
        ChatCommand::ChildNotifications{thread_id,generation,enabled}=>{
            let w=core.store.send_chat_context(&thread_id)?;
            if w.generation!=generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
            let tree=crate::claude_task_tree::read(core,native_id(&thread_id)?,&w.cwd);
            if enabled&&(tree.limited||tree.unknown>0){return Err("CLAUDE_TREE_UNCONFIRMED".into())}
            let baseline=tree.nodes.iter().filter_map(|node|child_snapshot(node).map(|s|(node.session_id.clone(),serde_json::to_string(&(s.state,s.turn_id,s.item_id)).unwrap()))).collect::<Vec<_>>();
            core.store.set_child_results(&thread_id,generation,enabled,&baseline)?;
            Ok(json!({"enabled":enabled}))
        },
        ChatCommand::Receipt{thread_id,id}=>{native_id(&thread_id)?;let r=core.store.watch_reply(&id)?;if r.as_ref().is_some_and(|r|r.thread_id!=thread_id){return Err("REPLY_TARGET_CHANGED_REFRESH".into());}Ok(json!(r))},
        ChatCommand::DiscardReply{thread_id,id}=>{native_id(&thread_id)?;core.store.send_chat_context(&thread_id)?;core.store.discard_watch_reply(&thread_id,&id)?;Ok(json!({"removed":true}))},
        ChatCommand::Cancel{thread_id,id}=>{native_id(&thread_id)?;core.store.send_chat_context(&thread_id)?;core.store.cancel_watch_reply(&thread_id,&id)?;Ok(json!({"ok":true}))},
        ChatCommand::Abandon{thread_id,id}=>{native_id(&thread_id)?;core.store.send_chat_context(&thread_id)?;Ok(json!({"cancelled":core.store.abandon_watch_reply(&thread_id,&id)?}))},
        ChatCommand::Options{thread_id}=>{native_id(&thread_id)?;core.store.send_chat_context(&thread_id)?;Ok(json!({"models":[],"permissions":"INHERITED"}))},
        ChatCommand::History{thread_id,cursor}=>{
            let before=match cursor.as_deref(){None=>None,Some(c)=>Some(c.strip_prefix("claude:").and_then(|v|v.parse::<u64>().ok()).ok_or("CLAUDE_HISTORY_CURSOR_INVALID")?)};
            let current=state(core,&thread_id)?;let snap=&current["watch"]["snapshot"];
            // Owner-requested full flow: the exact session's own transcript, user
            // prompts and assistant text only (see claude_transcript).
            let sid=native_id(&thread_id)?;
            let path=crate::claude_transcript::projects_root().and_then(|root|crate::claude_transcript::find(&root,sid));
            let Some(path)=path else {
                let mut messages=vec![];
                if let (Some(id),Some(turn),Some(text))=(snap["itemId"].as_str(),snap["turnId"].as_str(),snap["text"].as_str()) {if !text.is_empty(){messages.push(json!({"id":id,"turnId":turn,"role":"assistant","text":text}));}}
                return Ok(json!({"messages":messages,"nextCursor":null,"coverage":"ADAPTER_RECEIVED_ONLY"}));
            };
            let page=if before.is_none(){crate::claude_transcript::latest(sid).ok_or("CLAUDE_HISTORY_UNAVAILABLE")?}else{crate::claude_transcript::page(&path,sid,before).map_err(|_|"CLAUDE_HISTORY_UNAVAILABLE")?};
            let mut messages=vec![];
            // Transcript ids are permanent; the client matches a notification of the
            // same reply by its text, so turns never change identity between pages.
            for turn in &page.turns {
                for m in &turn.messages {messages.push(json!({"id":m.id,"turnId":turn.id,"role":m.role,"text":m.text,"kind":m.kind,"card":m.card,"timestamp":m.at,"order":m.order,"revision":page.version}));}
            }
            Ok(json!({"messages":messages,"nextCursor":page.next.map(|n|format!("claude:{n}")),"coverage":"SESSION_TRANSCRIPT","order":"NEWEST_TURNS_FIRST"}))
        },
        _=>Err("CLAUDE_OPERATION_NOT_SUPPORTED".into()),
    }
}
/// A delivery whose receipt never arrived is settled as SENT only when the session's
/// own transcript holds the exact row the plugin submitted. Never resends anything.
pub(crate) fn reconcile_deliveries(core:&RouterCore,sid:&str)->Result<usize,String>{
    let pending=core.store.claude_unconfirmed_deliveries(sid)?;
    if pending.is_empty(){return Ok(0);}
    let Some(path)=crate::claude_transcript::projects_root().and_then(|root|crate::claude_transcript::find(&root,sid)) else {return Ok(0)};
    let mut settled=0;
    for delivery in pending {
        if let Some(message)=crate::claude_transcript::find_plugin_prompt(&path,sid,&delivery.text,delivery.offered_at) {
            if core.store.settle_claude_delivery_from_transcript(&delivery,&message)?{settled+=1;}
        }
    }
    Ok(settled)
}
pub(crate) fn update_watch(core:&RouterCore,sid:&str)->Result<(),String>{
    let key=format!("{PREFIX}{sid}");
    let Ok(w)=core.store.registered_codex_watch(&key)else{return Ok(())};
    if !w.enabled{return Ok(());}
    let s=crate::claude_code::observed_session(core,sid,Some(&w.cwd))?;
    if let Some(v)=crate::native_runtime::claude(sid){router_core::store::codex_watch::record_runtime(&key,&w.cwd,v);}
    core.store.record_codex_watch(&key,w.generation,&snapshot(&s))?;Ok(())
}

fn child_snapshot(node:&crate::claude_task_tree::Node)->Option<WatchSnapshot>{
 let page=crate::claude_transcript::latest(&node.session_id)?;
 if !page.cwd.as_ref().is_some_and(|cwd|router_core::claude_code::same_root(cwd,&node.cwd)){return None}
 let turn=page.turns.first()?;
 let message=turn.messages.iter().rev().find(|m|m.role=="assistant"&&m.kind=="PUBLIC");
 Some(WatchSnapshot{state:if node.state=="TURN_ENDED"{"RESULT_READY"}else{"RUNNING"}.into(),turn_id:Some(turn.id.clone()),item_id:message.map(|m|m.id.clone()),text:message.map(|m|m.text.clone()).unwrap_or_default()})
}
pub(crate) fn observe_children(core:&RouterCore,key:&str)->Result<(),String>{
 if !core.store.child_results_enabled(key)?{return Ok(())}
 let w=core.store.send_chat_context(key)?;
 for node in crate::claude_task_tree::read(core,native_id(key)?,&w.cwd).nodes {
  if let Some(snapshot)=child_snapshot(&node){core.store.record_child_result(key,w.generation,&node.session_id,&node.title,&snapshot,node.updated_at)?;}
 }
 Ok(())
}
