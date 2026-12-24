//! Same owner conversation actions as desktop/PWA, exposed to the local CLI.
use crate::{host_application::RouterCore,watch_chat::{self,ChatCommand}};
use serde::Deserialize;
use serde_json::{json,Value};
#[derive(Deserialize)]#[serde(tag="action",rename_all="SCREAMING_SNAKE_CASE",rename_all_fields="camelCase",deny_unknown_fields)]
enum Input {
 TurnOutcomes{previous_turns:Vec<crate::watch_status::PreviousTurn>},
 WatchStatus{#[serde(default)]previous_turns:Vec<crate::watch_status::PreviousTurn>},
 NotifyManager{thread_id:String,generation:i64,turn_id:String,manager_id:String,#[serde(default)]blocked:bool},
 NoticeReceipt{notice_id:String},
 RespondQuestion{thread_id:String,request_id:String,revision:i64,answers:std::collections::HashMap<String,String>},
 CloseQuestion{thread_id:String,generation:i64,request_id:String,revision:i64},
 McpTools{thread_id:String,#[serde(default)]status_only:bool},
 SendFallback{thread_id:String,text:String,queue_requested:bool,prior_mcp:PriorMcp},
 Read{thread_id:String,#[serde(default)]compact:bool,#[serde(default)]brief:bool},
 ReadGoal{thread_id:String},
 ResumeGoal{thread_id:String,input:crate::goal_control::GoalInput},
 ReplaceGoal{thread_id:String,input:crate::goal_control::ReplaceInput},
 GoalReceipt{thread_id:String,goal_request_id:String},
 Send{thread_id:String,generation:i64,expected_turn_id:Option<String>,mode:String,#[serde(default)]queue_requested:bool,text:String,#[serde(default)]options:watch_chat::ReplyOptions},
 Receipt{thread_id:String,reply_id:String},
 Continue{thread_id:String,#[serde(default)]generation:Option<i64>},
 CancelQueued{thread_id:String,generation:i64,reply_id:String,expected_hash:String},
 AcknowledgeUnknown{thread_id:String,#[serde(default)]reply_id:Option<String>,confirmed:bool},
 AcknowledgeRestartUnknowns{confirmed:bool},
 Archive{thread_ids:Vec<String>},
 Unarchive{thread_ids:Vec<String>},
 ListArchived,
 UnloadIdleAntigravity{#[serde(default)]idle_minutes:Option<u64>},
 SetStallExemption{thread_id:String,#[serde(default)]until:Option<Value>,#[serde(default)]minutes:Option<i64>,#[serde(default)]reason:Option<String>,#[serde(default)]clear:bool},
 StallStatus,
 HandoffCheck{#[serde(default)]thread_id:Option<String>,#[serde(default)]zone_id:Option<String>,#[serde(default)]max_compactions:Option<u64>},
 TeamFolderCheck{folder:String},
}
#[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]
struct PriorMcp{phase:String,prepare_attempts:u32,execute_attempts:u32,action_id:Option<String>}
fn fallback_result(id:&str,thread:&str,receipt:Option<Value>,error:Option<String>)->Value{
 let status=receipt.as_ref().and_then(|r|r["status"].as_str()).unwrap_or("NOT_SENT");
 json!({"replyId":id,"threadId":thread,"status":status,"delivery":receipt,"errorCode":error,"transport":"CURRENT_USER_LOCAL_OWNER","automaticRetry":false,"requiredNextAction":match status{"QUEUED"|"SENT"=>"READ_ORIGINAL_RECEIPT","UNKNOWN"|"SENDING"=>"RECONCILE_ORIGINAL_NO_RESEND",_=>"REPORT_BLOCKED_WITH_ERROR_AND_REPLY_ID_DO_NOT_SILENTLY_FINISH"}})
}
fn fallback(core:&RouterCore,id:&str,thread:&str,text:String,queue:bool,prior:PriorMcp)->Result<Value,String>{
 if prior.phase!="READ_ONLY_FAILED"||prior.prepare_attempts!=0||prior.execute_attempts!=0||prior.action_id.is_some(){return Err("FALLBACK_FORBIDDEN_RECONCILE_ORIGINAL_MCP_ACTION".into())}
 if let Some(r)=core.store.watch_reply(id)?{
  if r.thread_id!=thread||r.text!=text||if queue{r.mode!="QUEUE"}else{!matches!(r.mode.as_str(),"SEND"|"STEER")}{return Err("REPLY_ID_REUSED_WITH_DIFFERENT_CONTENT".into())}
  return Ok(fallback_result(id,thread,Some(receipt_summary(&serde_json::to_value(r).map_err(|_|"REPLY_RESPONSE_INVALID")?)),None))
 }
 watch_chat::clear_unobserved_management_notices_for_send(core,thread);
 if core.store.watch_replies(thread)?.iter().any(|r|matches!(r.status.as_str(),"UNKNOWN"|"SENDING")){
  return Ok(fallback_result(id,thread,None,Some("REPLY_PREVIOUS_PENDING_CHECK_FIRST".into())))
 }
 let attempt=(||{
  let view=read(core,thread)?;if !queue&&!thread.starts_with("claude_code:")&&(view["externalBusy"]==true||view["ownedTurnId"].is_string()){return Err("REPLY_TARGET_ALREADY_RUNNING".into())}let watch=core.store.send_chat_context(thread)?;
  let expected_turn_id = if crate::antigravity::owns(&thread) { None } else { view["watch"]["snapshot"]["turnId"].as_str().map(str::to_owned) };
  let cmd=ChatCommand::Send{thread_id:thread.into(),id:id.into(),generation:watch.generation,source_sequence:None,expected_turn_id,mode:if queue{"QUEUE"}else if thread.starts_with("claude_code:"){"AUTO"}else{"SEND"}.into(),queue_requested:queue,text,options:Default::default()};
  if thread.starts_with("claude_code:"){crate::claude_chat::command(core,cmd)}else{watch_chat::command(core,cmd)}
 })();
 let receipt=core.store.watch_reply(id)?.map(serde_json::to_value).transpose().map_err(|_|"REPLY_RESPONSE_INVALID")?.map(|r|receipt_summary(&r));
 Ok(fallback_result(id,thread,receipt,attempt.err()))
}
fn read(core:&RouterCore,id:&str)->Result<Value,String>{
 if id.starts_with("claude_code:"){crate::claude_chat::state(core,id)}else{watch_chat::read_value(core,id)}
}
fn optional_card<'a>(generation:i64,request:&str,revision:i64,view:&'a Value)->Result<&'a Value,String>{
 if view["watch"]["generation"]!=generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
 let card=["asyncQuestions","closedAsyncQuestions"].into_iter().filter_map(|key|view[key].as_array()).flatten().find(|q|q["requestId"]==request&&q["revision"]==revision).ok_or("REPLY_REQUEST_EXPIRED")?;
 if card["isBlocking"]!=false{return Err("QUESTION_BLOCKING_CANNOT_DISMISS".into())}Ok(card)
}
fn close_question(core:&RouterCore,thread:&str,generation:i64,request:&str,revision:i64,view:&Value)->Result<Value,String>{
 let card=optional_card(generation,request,revision,view)?;
 core.store.close_async_question(thread,generation,request,revision)?;
 Ok(json!({"threadId":thread,"requestId":request,"ownerDismissed":true,"resolution":"CLOSED_LOCALLY","responseSent":card["responseSent"],"nativeSendPerformed":false}))
}
pub(crate) fn validate_optional_dismissal(core:&RouterCore,thread:&str,generation:i64,request:&str,revision:i64)->Result<(),String>{optional_card(generation,request,revision,&read(core,thread)?)?;Ok(())}
pub(crate) fn dismiss_optional(core:&RouterCore,thread:&str,generation:i64,request:&str,revision:i64)->Result<Value,String>{
 close_question(core,thread,generation,request,revision,&read(core,thread)?)
}
pub(crate) fn command(core:&RouterCore,request_id:&str,input:Value)->Result<Value,String>{
 let input:Input=serde_json::from_value(input).map_err(|_|"CONVERSATION_COMMAND_INVALID")?;
 match input {
  Input::ReplaceGoal{thread_id,input}=>{
   if input.target.thread_id!=thread_id{return Err("GOAL_TARGET_CHANGED".into())}
   Ok(json!({"kind":"GOAL_CONTROL","receipt":crate::goal_control::replace_owner(core,request_id,input)?}))
  },
  Input::ReadGoal{thread_id}=>crate::goal_control::read_owner(core,&thread_id),
  Input::GoalReceipt{thread_id,goal_request_id}=>{
   core.store.send_chat_context(&thread_id)?;
   if let Some(r)=core.store.goal_control_receipt(&thread_id,&goal_request_id)?{return Ok(json!({"kind":"GOAL_CONTROL","receipt":r}))}
   let r=core.store.watch_reply(&goal_request_id)?.filter(|r|r.thread_id==thread_id&&r.text=="继续");
   Ok(r.map(|r|json!({"kind":"CONTINUE_ACTIVE_GOAL","receipt":r})).unwrap_or(Value::Null))
  },
  Input::ResumeGoal{thread_id,input}=>{
   if input.target.thread_id!=thread_id{return Err("GOAL_TARGET_CHANGED".into())}
   if let Some(r)=core.store.goal_control_receipt(&thread_id,request_id)?{
    // Reuse the shared payload check and original durable receipt, without another offer.
    let _=r;return Ok(json!({"kind":"GOAL_CONTROL","receipt":crate::goal_control::apply(core,request_id,input,"RESUME_GOAL",true)?}))
   }
   let current=crate::goal_control::read_owner(core,&thread_id)?;
   if current["goal"]["fingerprint"]!=input.expected_goal_fingerprint||serde_json::to_value(crate::goal_control::target(core,&thread_id)?).map_err(|_|"GOAL_TARGET_CHANGED")?!=serde_json::to_value(&input.target).map_err(|_|"GOAL_TARGET_CHANGED")?{return Err("GOAL_CHANGED_REFRESH".into())}
   if current["watchEnabled"]!=true{return Err("GOAL_WATCH_PAUSED".into())}
   if current["running"]==true{return Ok(json!({"state":"ALREADY_RUNNING","threadId":thread_id,"nativeWritePerformed":false}))}
   if current["goal"]["status"]=="active"{
    if !current["goal"]["tokenBudget"].is_null(){return Err("GOAL_FINITE_BUDGET_REQUIRES_OWNER_CLEAR".into())}
    core.store.require_goal_control_clear(&thread_id)?;
    let r=command(core,request_id,json!({"action":"CONTINUE","threadId":thread_id,"generation":input.target.generation}))?;
    return Ok(json!({"kind":"CONTINUE_ACTIVE_GOAL","receipt":r}))
   }
   Ok(json!({"kind":"GOAL_CONTROL","receipt":crate::goal_control::apply(core,request_id,input,"RESUME_GOAL",true)?}))
  },
  Input::TurnOutcomes{previous_turns}=>crate::watch_status::turn_outcomes(core,&previous_turns),
  Input::WatchStatus{previous_turns}=>crate::watch_status::owner_running(core,&previous_turns),
  Input::NotifyManager{thread_id,generation,turn_id,manager_id,blocked}=>core.store.owner_delivery_notice(&thread_id,generation,&turn_id,&manager_id,request_id,blocked),
  Input::NoticeReceipt{notice_id}=>core.store.owner_delivery_notice_receipt(&notice_id),
  Input::RespondQuestion{thread_id,request_id,revision,answers}=>{
   let id=router_core::codex::adapter::CodexAdapter::async_answer_id(&thread_id,&request_id);
   watch_chat::command(core,ChatCommand::AsyncRespond{thread_id,id,request_id,revision,answers})
  },
  Input::CloseQuestion{thread_id,generation,request_id,revision}=>{
   close_question(core,&thread_id,generation,&request_id,revision,&read(core,&thread_id)?)
  },
  Input::McpTools{thread_id,status_only}=>{
   if uuid::Uuid::parse_str(&thread_id).is_err(){return Err("CODEX_EXACT_NATIVE_ID_REQUIRED".into());}
   let watch=core.store.send_chat_context(&thread_id)?;if !watch.enabled{return Err("WATCH_PAUSED".into());}
   let mut session=core.session.try_lock().map_err(|_|"CODEX_CONNECTION_BUSY_RETRY_AT_BOUNDARY")?;
   let adapter=session.adapter.as_mut().ok_or("CODEX_ORIGINAL_CONNECTION_UNAVAILABLE")?;
   adapter.request(if status_only{"agbrio/mcpTools/status"}else{"agbrio/mcpTools/refresh"},json!({"threadId":thread_id}))
  },
  Input::SendFallback{thread_id,text,queue_requested,prior_mcp}=>fallback(core,request_id,&thread_id,text,queue_requested,prior_mcp),
  Input::Read{thread_id,compact,brief}=>{
   let mut value=read(core,&thread_id)?;
   if brief{
    return Ok(brief_view(&thread_id,&value));
   }
   if compact{
    if let Some(obj)=value.as_object_mut(){obj.remove("publicMessages");obj.remove("messages");}
    if let Some(obj)=value.pointer_mut("/watch/snapshot").and_then(Value::as_object_mut){obj.remove("text");}
    if let Some(rows)=value["replies"].as_array_mut(){for r in rows{*r=receipt_summary(r);}}
   }
   Ok(value)
  },
  Input::Receipt{thread_id,reply_id}=>{
   let r=core.store.watch_reply(&reply_id)?.ok_or("REPLY_NOT_FOUND_NOT_PROOF_OF_NONDELIVERY")?;
   if r.thread_id!=thread_id{return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
   Ok(receipt_summary(&serde_json::to_value(r).map_err(|_|"REPLY_RESPONSE_INVALID")?))
  },
  Input::Send{thread_id,generation,expected_turn_id,mode,queue_requested,text,options}=>{
   if !matches!(mode.as_str(),"AUTO"|"SEND"|"QUEUE"|"STEER")|| (mode=="QUEUE")!=queue_requested{return Err("REPLY_EXPLICIT_MODE_REQUIRED".into())}
   let (mode,expected_turn_id)=if mode=="AUTO"&&uuid::Uuid::parse_str(&thread_id).is_ok(){crate::watch_chat::automatic_reply_target(core,&thread_id,generation,expected_turn_id)?}else{(mode,expected_turn_id)};
   let mut expected_turn_id=expected_turn_id;
   if mode=="SEND"&&expected_turn_id.is_none()&&!crate::antigravity::owns(&thread_id)&&!thread_id.starts_with("claude_code:"){
    if let Some(r)=core.store.watch_reply(request_id)?{
     if r.thread_id!=thread_id||r.generation!=generation||r.mode!="SEND"||r.text!=text||r.options!=serde_json::to_value(&options).map_err(|_|"REPLY_OPTIONS_INVALID")?{return Err("REPLY_ID_REUSED_WITH_DIFFERENT_CONTENT".into())}
     return serde_json::to_value(r).map_err(|_|"REPLY_RESPONSE_INVALID".into())
    }
    if let Ok(view)=read(core,&thread_id){
     if view["externalBusy"]==true||view["ownedTurnId"].is_string(){return Err("REPLY_TARGET_ALREADY_RUNNING".into())}
     expected_turn_id=view["watch"]["snapshot"]["turnId"].as_str().map(str::to_owned);
    }
   }
   let cmd=ChatCommand::Send{thread_id:thread_id.clone(),id:request_id.into(),generation,source_sequence:None,expected_turn_id,mode,queue_requested,text,options};
   if thread_id.starts_with("claude_code:"){crate::claude_chat::command(core,cmd)}else{watch_chat::command(core,cmd)}
  },
  Input::CancelQueued{thread_id,generation,reply_id,expected_hash}=>{
   let w=core.store.send_chat_context(&thread_id)?;
   if w.generation!=generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
   let r=core.store.watch_reply(&reply_id)?.ok_or("REPLY_NOT_FOUND")?;
   if r.thread_id!=thread_id||r.generation!=generation||r.payload_hash!=expected_hash{return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
   if r.status=="CANCELLED"{return Ok(json!({"status":"CANCELLED","delivery":"NOT_SENT","replyId":reply_id}));}
   core.store.cancel_watch_reply(&thread_id,&reply_id)?;
   Ok(json!({"status":"CANCELLED","delivery":"NOT_SENT","replyId":reply_id}))
  },
  Input::Continue{thread_id,generation}=>{
   if let Some(r)=core.store.watch_reply(request_id)?{
    if r.thread_id!=thread_id{return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
    return Ok(json!(r));
   }
   let view=read(core,&thread_id)?;let w=core.store.send_chat_context(&thread_id)?;
   if generation.is_some_and(|g|g!=w.generation){return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
   if view["externalBusy"]==true||view["ownedTurnId"].is_string(){return Ok(json!({"state":"ALREADY_RUNNING","threadId":thread_id,"nativeSendPerformed":false}));}
   let queue=core.store.watch_replies(&thread_id)?.iter().any(|r|r.status=="QUEUED");
   let expected_turn_id = if crate::antigravity::owns(&thread_id) { None } else { view["watch"]["snapshot"]["turnId"].as_str().map(str::to_owned) };
   let command=ChatCommand::Send{thread_id:thread_id.clone(),id:request_id.into(),generation:w.generation,source_sequence:None,expected_turn_id,mode:if queue{"QUEUE"}else{"SEND"}.into(),queue_requested:queue,text:"继续".into(),options:Default::default()};
   if thread_id.starts_with("claude_code:"){crate::claude_chat::command(core,command)}else{watch_chat::command(core,command)}
  },
  Input::AcknowledgeUnknown{thread_id,reply_id,confirmed}=>{
   if !confirmed{return Err("REPLY_OWNER_CONFIRMATION_REQUIRED".into())}
   core.store.send_chat_context(&thread_id)?;
   let mut acknowledged_ids=Vec::new();
   if let Some(id)=reply_id{
    core.store.acknowledge_watch_reply_unknown(&thread_id,&id,true)?;
    acknowledged_ids.push(id);
   }else{
    for r in core.store.watch_replies(&thread_id)?.into_iter().filter(|r|r.status=="UNKNOWN"){
     core.store.acknowledge_watch_reply_unknown(&thread_id,&r.id,true)?;
     acknowledged_ids.push(r.id);
    }
   }
   let after=core.store.watch_replies(&thread_id)?;
   let remaining_unknown=after.iter().filter(|r|r.status=="UNKNOWN").count();
   let queued_count=after.iter().filter(|r|r.status=="QUEUED").count();
   if remaining_unknown==0&&crate::antigravity::owns(&thread_id){
    if queued_count>0{
     let core_bg=core.clone();
     let tid_bg=thread_id.clone();
     let _=std::thread::Builder::new().name("agy-unlock-dispatch".into()).spawn(move||{
      if let Ok(rows)=core_bg.store.queued_watch_replies(){
       let filtered:Vec<_>=rows.into_iter().filter(|r|r.thread_id==tid_bg).collect();
       crate::antigravity::dispatch_queue(&core_bg,&filtered);
      }
     });
    }else if let Ok(w)=core.store.codex_chat_context(&thread_id){
     if w.snapshot.state=="RUNNING"&&!core.session.try_lock().is_ok_and(|s|crate::antigravity::active_in(&s.antigravity,&thread_id)){
      let mut snap=w.snapshot;
      snap.state="IDLE".into();
      let _=core.store.record_codex_watch(&thread_id,w.generation,&snap);
     }
    }
   }
   Ok(json!({
    "threadId":thread_id,
    "acknowledgedIds":acknowledged_ids,
    "remainingUnknownCount":remaining_unknown,
    "queuedRepliesCount":queued_count,
    "queuedRepliesPreserved":true,
    "automaticResend":false
   }))
  },
  Input::AcknowledgeRestartUnknowns{confirmed}=>{
   if !confirmed{return Err("REPLY_OWNER_CONFIRMATION_REQUIRED".into())}
   let rows=core.store.acknowledge_restart_unknown_replies()?;
   let mut threads=Vec::new();
   let mut seen=std::collections::HashSet::new();
   for (tid,_,_) in &rows{if seen.insert(tid.clone()){threads.push(tid.clone());}}
   for tid in &threads{
    if crate::antigravity::owns(&tid){
     if let Ok(w)=core.store.codex_chat_context(tid){
      if w.snapshot.state=="RUNNING"&&!core.session.try_lock().is_ok_and(|s|crate::antigravity::active_in(&s.antigravity,tid)){
       let mut snap=w.snapshot;
       snap.state="IDLE".into();
       let _=core.store.record_codex_watch(tid,w.generation,&snap);
      }
     }
    }
   }
   if !threads.is_empty(){
    let core_bg=core.clone();
    let _=std::thread::Builder::new().name("agy-restart-unlock-dispatch".into()).spawn(move||{
     if let Ok(queued)=core_bg.store.queued_watch_replies(){
      crate::antigravity::dispatch_queue(&core_bg,&queued);
     }
    });
   }
   Ok(json!({
    "acknowledgedCount":rows.len(),
    "acknowledged":rows.iter().map(|(t,id,code)|json!({"threadId":t,"replyId":id,"errorCode":code})).collect::<Vec<_>>(),
    "unlockedThreads":threads,
    "queuedRepliesPreserved":true,
    "automaticResend":false
   }))
  },
  Input::Archive{thread_ids}=>{
   if thread_ids.is_empty()||thread_ids.len()>128{return Err("ARCHIVE_THREAD_IDS_INVALID".into())}
   let mut archived=Vec::new();
   let mut unloaded=Vec::new();
   let mut skipped=Vec::new();
   for tid in thread_ids{
    let tid=tid.trim().to_owned();
    if tid.is_empty(){continue}
    if crate::antigravity::owns(&tid)&&core.session.try_lock().is_ok_and(|s|crate::antigravity::active_in(&s.antigravity,&tid)){
     skipped.push(json!({"threadId":tid,"reason":"CURRENTLY_RUNNING"}));
     continue;
    }
    match core.store.set_watch_item_removed("WATCH",&tid,true){
     Ok(())=>{
      if crate::antigravity::owns(&tid)&&crate::antigravity::unload_session(core,&tid).unwrap_or(false){
       unloaded.push(tid.clone());
      }
      archived.push(tid);
     }
     Err(e)=>skipped.push(json!({"threadId":tid,"reason":e})),
    }
   }
   Ok(json!({"archivedCount":archived.len(),"archivedThreadIds":archived,"unloadedWorkers":unloaded,"skipped":skipped,"reversible":true}))
  },
  Input::Unarchive{thread_ids}=>{
   if thread_ids.is_empty()||thread_ids.len()>128{return Err("UNARCHIVE_THREAD_IDS_INVALID".into())}
   let mut restored=Vec::new();
   let mut failed=Vec::new();
   for tid in thread_ids{
    let tid=tid.trim().to_owned();
    if tid.is_empty(){continue}
    match core.store.set_watch_item_removed("WATCH",&tid,false){
     Ok(())=>restored.push(tid),
     Err(e)=>failed.push(json!({"threadId":tid,"reason":e})),
    }
   }
   Ok(json!({"restoredCount":restored.len(),"restoredThreadIds":restored,"failed":failed}))
  },
  Input::ListArchived=>{
   let items=core.store.archived_codex_watches()?;
   Ok(json!({"count":items.len(),"archived":items}))
  },
  Input::UnloadIdleAntigravity{idle_minutes}=>{
   let ms=(idle_minutes.unwrap_or(0) as i64).saturating_mul(60_000);
   crate::antigravity::unload_idle_sessions(core,ms)
  },
  Input::SetStallExemption{thread_id,until,minutes,reason,clear}=>crate::stalled_runs::set_exemption(core,json!({"threadId":thread_id,"until":until,"minutes":minutes,"reason":reason,"clear":clear})),
  Input::StallStatus=>crate::stalled_runs::status(core),
  Input::HandoffCheck{thread_id,zone_id,max_compactions}=>crate::harness_checks::handoff(&router_core::platform::user_home()?,&crate::management_zones::read(core,false)?,thread_id.as_deref(),zone_id.as_deref(),max_compactions),
  Input::TeamFolderCheck{folder}=>crate::harness_checks::team_folder(&folder),
 }
}
fn receipt_summary(v:&Value)->Value{
 let mut out=serde_json::Map::new();
 for key in ["id","threadId","generation","payloadHash","mode","status","turnId","errorCode","createdAt","updatedAt"]{out.insert(key.into(),v[key].clone());}
 Value::Object(out)
}
fn truncate_chars(text:&str,limit:usize)->(String,bool){
 let mut chars=text.chars();
 let taken:String=chars.by_ref().take(limit).collect();
 (taken,chars.next().is_some())
}
fn brief_view(thread_id:&str,value:&Value)->Value{
 let watch_brief=value.get("watch").map(|w|{
  let mut out=serde_json::Map::new();
  for k in ["threadId","title","cwd","enabled","generation","errorCode","updatedAt"]{
   if let Some(v)=w.get(k){out.insert(k.into(),v.clone());}
  }
  if let Some(snap)=w.get("snapshot"){
   let mut s=serde_json::Map::new();
   for k in ["state","turnId","itemId"]{
    if let Some(v)=snap.get(k){s.insert(k.into(),v.clone());}
   }
   out.insert("snapshot".into(),Value::Object(s));
  }
  Value::Object(out)
 }).unwrap_or(Value::Null);
 let progress_brief=value.get("progress").and_then(|p|{
  if p.is_null(){return None;}
  let mut out=serde_json::Map::new();
  for k in ["phase","replyId","processingAt","lastNativeEventAt","lastPublicTextAt","activeTools","latestToolStatus"]{
   if let Some(v)=p.get(k){out.insert(k.into(),v.clone());}
  }
  Some(Value::Object(out))
 }).unwrap_or(Value::Null);
 let all_replies=value["replies"].as_array().map(Vec::as_slice).unwrap_or(&[]);
 let mut pending_replies=Vec::new();
 let mut terminal_replies=Vec::new();
 for r in all_replies{
  if matches!(r["status"].as_str(),Some("QUEUED"|"SENDING"|"UNKNOWN")){
   pending_replies.push(receipt_summary(r));
  }else{
   terminal_replies.push(receipt_summary(r));
  }
 }
 let recent_terminal:Vec<Value>=if terminal_replies.len()>2{
  terminal_replies.split_off(terminal_replies.len()-2)
 }else{
  terminal_replies
 };
 let raw_messages=value.get("publicMessages").and_then(Value::as_array)
  .or_else(||value.get("messages").and_then(Value::as_array))
  .map(Vec::as_slice)
  .unwrap_or(&[]);
 let total_messages=raw_messages.len();
 let last_messages:Vec<Value>=raw_messages.iter().rev().take(2).rev().map(|m|{
  let text=m["text"].as_str().or_else(||m["content"].as_str()).unwrap_or("");
  let (trimmed,truncated)=truncate_chars(text,1000);
  json!({
   "id":m["id"],
   "role":m["role"],
   "createdAt":m["createdAt"],
   "text":trimmed,
   "truncated":truncated
  })
 }).collect();
 let requests=value.get("requests").and_then(Value::as_array).map(|a|{
  let skip=a.len().saturating_sub(16);
  Value::Array(a[skip..].to_vec())
 }).unwrap_or_else(||json!([]));
 let async_questions=value.get("asyncQuestions").cloned().unwrap_or_else(||json!([]));
 json!({
  "threadId":thread_id,
  "brief":true,
  "watch":watch_brief,
  "externalBusy":value["externalBusy"],
  "ownedTurnId":value["ownedTurnId"],
  "inputReady":value["inputReady"],
  "inputBlocker":value["inputBlocker"],
  "activeTurnId":value["activeTurnId"],
  "progress":progress_brief,
  "pendingReplies":pending_replies,
  "recentTerminalReplies":recent_terminal,
  "totalRepliesCount":all_replies.len(),
  "lastMessages":last_messages,
  "totalMessagesCount":total_messages,
  "requests":requests,
  "asyncQuestions":async_questions
 })
}

#[cfg(test)]mod tests{
 use super::*;use std::sync::{Arc,Mutex};use uuid::Uuid;
 fn fixture()->(tempfile::TempDir,RouterCore){
  let d=tempfile::tempdir().unwrap();let store=Arc::new(router_core::store::RouterStore::open_at(d.path().join("router.db")).unwrap());
  store.enable_codex_watch("exact","isolated",&d.path().to_string_lossy(),&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
  (d,RouterCore{store,session:Arc::new(Mutex::new(Default::default()))})
 }
 fn fallback_input()->Value{json!({"action":"SEND_FALLBACK","threadId":"exact","text":"authorized report","queueRequested":true,"priorMcp":{"phase":"READ_ONLY_FAILED","prepareAttempts":0,"executeAttempts":0,"actionId":null}})}
 #[test]fn local_close_hides_only_exact_optional_card_and_never_answers(){
  let(_d,c)=fixture();let view=json!({"watch":{"generation":1},"asyncQuestions":[{"requestId":"q","revision":1,"isBlocking":false,"responseSent":false}]});
  let first=close_question(&c,"exact",1,"q",1,&view).unwrap();assert_eq!(first["responseSent"],false);assert_eq!(first["nativeSendPerformed"],false);assert_eq!(close_question(&c,"exact",1,"q",1,&view).unwrap(),first);assert_eq!(c.store.closed_async_questions().unwrap().len(),1);assert!(c.store.watch_replies("exact").unwrap().is_empty());
  let mut blocking=view.clone();blocking["asyncQuestions"][0]["isBlocking"]=json!(true);assert_eq!(close_question(&c,"exact",1,"q",1,&blocking).unwrap_err(),"QUESTION_BLOCKING_CANNOT_DISMISS");assert!(close_question(&c,"exact",2,"q",1,&view).is_err());assert!(close_question(&c,"exact",1,"other",1,&view).is_err());assert_eq!(c.store.closed_async_questions().unwrap().len(),1);
 }
 #[test]fn fallback_rejects_any_prior_write_and_immediate_read_failure_is_actionable(){let(_d,c)=fixture();for field in ["prepareAttempts","executeAttempts","actionId","phase"]{let mut v=fallback_input();v["priorMcp"][field]=match field{"actionId"=>json!(Uuid::new_v4().to_string()),"phase"=>json!("EXECUTE_FAILED"),_=>json!(1)};let id=Uuid::new_v4().to_string();assert!(command(&c,&id,v).is_err());assert!(c.store.watch_reply(&id).unwrap().is_none());}let mut v=fallback_input();v["queueRequested"]=json!(false);assert_eq!(command(&c,&Uuid::new_v4().to_string(),v).unwrap()["status"],"NOT_SENT");}
 #[test]fn fallback_read_failure_returns_an_actionable_not_sent_result(){let(_d,c)=fixture();let id=Uuid::new_v4().to_string();let v=command(&c,&id,fallback_input()).unwrap();assert_eq!(v["status"],"NOT_SENT");assert!(v["errorCode"].is_string());assert_eq!(v["automaticRetry"],false);assert!(v["requiredNextAction"].as_str().unwrap().starts_with("REPORT_BLOCKED"));assert!(c.store.watch_reply(&id).unwrap().is_none());}
 #[test]fn owner_send_keeps_failed_intent_and_receipt_without_retry(){
  let(_d,c)=fixture();let id=Uuid::new_v4().to_string();let input=json!({"action":"SEND","threadId":"exact","generation":1,"expectedTurnId":null,"mode":"SEND","text":"isolated bytes"});
  assert!(command(&c,&id,input.clone()).is_err());let r=c.store.watch_reply(&id).unwrap().unwrap();assert_eq!(r.status,"FAILED");
  let receipt=command(&c,"read",json!({"action":"RECEIPT","threadId":"exact","replyId":id})).unwrap();assert_eq!(receipt["status"],"FAILED");assert!(receipt.get("text").is_none());
  assert_eq!(command(&c,&id,input.clone()).unwrap()["id"],id);let mut changed=input;changed["text"]=json!("different bytes");assert!(command(&c,&id,changed).is_err());
  assert!(command(&c,"read",json!({"action":"RECEIPT","threadId":"other","replyId":id})).is_err());assert_eq!(c.store.watch_reply(&id).unwrap().unwrap().payload_hash,r.payload_hash);
 }
 #[test]fn fallback_cannot_bypass_existing_unknown(){
  let(_d,c)=fixture();let id=Uuid::new_v4().to_string();let send=|text:&str|json!({"action":"SEND","threadId":"exact","generation":1,"mode":"SEND","text":text});
  let w=c.store.codex_chat_context("exact").unwrap();
  c.store.prepare_watch_reply(&router_core::store::watch_reply::WatchReply{id:id.clone(),thread_id:"exact".into(),cwd:w.cwd,generation:w.generation,source_sequence:None,expected_turn_id:None,mode:"SEND".into(),text:"original".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0}).unwrap();
  c.store.claim_watch_reply(&id).unwrap();c.store.finish_watch_reply(&id,"UNKNOWN",None,Some("REPLY_ACK_UNOBSERVED")).unwrap();
  let next=Uuid::new_v4().to_string();assert!(command(&c,&next,send("replacement")).is_err());assert_eq!(c.store.watch_reply(&id).unwrap().unwrap().status,"UNKNOWN");assert!(c.store.watch_reply(&next).unwrap().is_none());
  let blocked=command(&c,&next,fallback_input()).unwrap();assert_eq!(blocked["errorCode"],"REPLY_PREVIOUS_PENDING_CHECK_FIRST");assert_eq!(c.store.watch_reply(&id).unwrap().unwrap().status,"UNKNOWN");assert!(c.store.watch_reply(&next).unwrap().is_none());
 }
 #[test]fn owner_send_requires_explicit_queue_and_original_generation(){
  let(_d,c)=fixture();for input in [json!({"action":"SEND","threadId":"exact","generation":1,"mode":"QUEUE","text":"x"}),json!({"action":"SEND","threadId":"exact","generation":999,"mode":"SEND","text":"x"}),json!({"action":"SEND","threadId":"claude_code:isolated","generation":1,"mode":"SEND","text":"x"})]{let id=Uuid::new_v4().to_string();assert!(command(&c,&id,input).is_err());assert!(c.store.watch_reply(&id).unwrap().is_none());}
 }
 #[test]fn local_acknowledge_unknown_unlocks_fence_and_preserves_queued_replies_after_restart(){
  let(_d,c)=fixture();let w=c.store.codex_chat_context("exact").unwrap();
  let send_id=Uuid::new_v4().to_string();
  let queued_id=Uuid::new_v4().to_string();
  let mk=|id:&str,mode:&str,text:&str|router_core::store::watch_reply::WatchReply{id:id.into(),thread_id:"exact".into(),cwd:w.cwd.clone(),generation:w.generation,source_sequence:None,expected_turn_id:None,mode:mode.into(),text:text.into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
  c.store.prepare_watch_reply(&mk(&send_id,"SEND","in-flight before restart")).unwrap();
  c.store.claim_watch_reply(&send_id).unwrap();
  c.store.prepare_managed_owner_reply(&mk(&queued_id,"QUEUE","queued before restart")).unwrap();
  // Simulate host restart recovery: SENDING becomes UNKNOWN, QUEUED stays intact.
  assert_eq!(c.store.recover_watch_replies().unwrap(),1);
  assert_eq!(c.store.watch_reply(&send_id).unwrap().unwrap().status,"UNKNOWN");
  assert_eq!(c.store.watch_reply(&queued_id).unwrap().unwrap().status,"QUEUED");
  assert!(c.store.queued_watch_replies().unwrap().is_empty(),"UNKNOWN fences queued dispatch");
  assert_eq!(command(&c,&Uuid::new_v4().to_string(),json!({"action":"ACKNOWLEDGE_UNKNOWN","threadId":"exact","confirmed":false})).unwrap_err(),"REPLY_OWNER_CONFIRMATION_REQUIRED");
  let res=command(&c,&Uuid::new_v4().to_string(),json!({"action":"ACKNOWLEDGE_UNKNOWN","threadId":"exact","confirmed":true})).unwrap();
  assert_eq!(res["acknowledgedIds"],json!([send_id]));
  assert_eq!(res["remainingUnknownCount"],0);
  assert_eq!(res["queuedRepliesCount"],1);
  assert_eq!(res["automaticResend"],false);
  assert_eq!(c.store.watch_reply(&send_id).unwrap().unwrap().status,"ACKNOWLEDGED");
  assert_eq!(c.store.watch_reply(&queued_id).unwrap().unwrap().status,"QUEUED");
  assert_eq!(c.store.queued_watch_replies().unwrap().iter().map(|r|r.id.as_str()).collect::<Vec<_>>(),vec![queued_id.as_str()]);
 }
 #[test]fn archive_list_unarchive_and_unload_idle_agy_cli_roundtrip(){
  let(_d,c)=fixture();
  let archived=command(&c,&Uuid::new_v4().to_string(),json!({"action":"ARCHIVE","threadIds":["exact"]})).unwrap();
  assert_eq!(archived["archivedCount"],1);
  assert_eq!(archived["archivedThreadIds"],json!(["exact"]));
  assert!(c.store.codex_watches().unwrap().is_empty());
  let listed=command(&c,&Uuid::new_v4().to_string(),json!({"action":"LIST_ARCHIVED"})).unwrap();
  assert_eq!(listed["count"],1);
  assert_eq!(listed["archived"][0]["threadId"],"exact");
  let restored=command(&c,&Uuid::new_v4().to_string(),json!({"action":"UNARCHIVE","threadIds":["exact"]})).unwrap();
  assert_eq!(restored["restoredCount"],1);
  assert_eq!(c.store.codex_watches().unwrap().len(),1);
  let idle=command(&c,&Uuid::new_v4().to_string(),json!({"action":"UNLOAD_IDLE_ANTIGRAVITY","idleMinutes":0})).unwrap();
  assert_eq!(idle["unloadedCount"],0);
  assert_eq!(idle["clientRunning"],false);
 }
 #[test]fn batch_acknowledge_restart_unknowns_unlocks_restart_and_worker_exited_only(){
  let(_d,c)=fixture();let w=c.store.codex_chat_context("exact").unwrap();
  let mk=|id:&str,mode:&str,text:&str|router_core::store::watch_reply::WatchReply{id:id.into(),thread_id:"exact".into(),cwd:w.cwd.clone(),generation:w.generation,source_sequence:None,expected_turn_id:None,mode:mode.into(),text:text.into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0};
  let s_restart=Uuid::new_v4().to_string();
  let s_worker=Uuid::new_v4().to_string();
  let s_generic=Uuid::new_v4().to_string();
  let q1=Uuid::new_v4().to_string();
  c.store.prepare_watch_reply(&mk(&s_restart,"SEND","interrupted by upgrade")).unwrap();
  c.store.claim_watch_reply(&s_restart).unwrap();
  c.store.prepare_managed_owner_reply(&mk(&q1,"QUEUE","preserved queue")).unwrap();
  assert_eq!(c.store.recover_watch_replies().unwrap(),1);
  let snap=router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()};
  c.store.enable_codex_watch("worker-thread","w",&w.cwd,&snap).unwrap();
  let ww=c.store.codex_chat_context("worker-thread").unwrap();
  c.store.prepare_watch_reply(&router_core::store::watch_reply::WatchReply{id:s_worker.clone(),thread_id:"worker-thread".into(),cwd:ww.cwd.clone(),generation:ww.generation,source_sequence:None,expected_turn_id:None,mode:"SEND".into(),text:"worker died".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0}).unwrap();
  c.store.claim_watch_reply(&s_worker).unwrap();
  c.store.finish_watch_reply(&s_worker,"UNKNOWN",None,Some("ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED")).unwrap();
  c.store.enable_codex_watch("generic-thread","g",&w.cwd,&snap).unwrap();
  let gw=c.store.codex_chat_context("generic-thread").unwrap();
  c.store.prepare_watch_reply(&router_core::store::watch_reply::WatchReply{id:s_generic.clone(),thread_id:"generic-thread".into(),cwd:gw.cwd.clone(),generation:gw.generation,source_sequence:None,expected_turn_id:None,mode:"SEND".into(),text:"generic unknown".into(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0}).unwrap();
  c.store.claim_watch_reply(&s_generic).unwrap();
  c.store.finish_watch_reply(&s_generic,"UNKNOWN",None,Some("ANTIGRAVITY_NATIVE_RESULT_UNCONFIRMED")).unwrap();
  let res=command(&c,&Uuid::new_v4().to_string(),json!({"action":"ACKNOWLEDGE_RESTART_UNKNOWNS","confirmed":true})).unwrap();
  assert_eq!(res["acknowledgedCount"],2);
  assert_eq!(res["automaticResend"],false);
  let acked=res["acknowledged"].as_array().unwrap();
  assert!(acked.iter().any(|r|r["replyId"]==s_restart&&r["errorCode"]=="HOST_RESTART_ACK_UNKNOWN"));
  assert!(acked.iter().any(|r|r["replyId"]==s_worker&&r["errorCode"]=="ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED"));
  assert_eq!(c.store.watch_reply(&s_restart).unwrap().unwrap().status,"ACKNOWLEDGED");
  assert_eq!(c.store.watch_reply(&s_worker).unwrap().unwrap().status,"ACKNOWLEDGED");
  assert_eq!(c.store.watch_reply(&s_generic).unwrap().unwrap().status,"UNKNOWN","generic unknown must stay fenced");
  assert_eq!(c.store.watch_reply(&q1).unwrap().unwrap().status,"QUEUED");
 }
 #[test]fn brief_view_bounds_replies_messages_and_thought_text(){
  let long_text="x".repeat(5000);
  let replies:Vec<Value>=(0..200).map(|i|json!({"id":format!("r-{i}"),"threadId":"t","generation":1,"payloadHash":"h","mode":"SEND","status":if i==198{"UNKNOWN"}else if i==199{"QUEUED"}else{"SENT"},"turnId":null,"errorCode":if i==198{json!("ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED")}else{Value::Null},"text":"huge body","createdAt":i,"updatedAt":i})).collect();
  let messages:Vec<Value>=(0..100).map(|i|json!({"id":format!("m-{i}"),"role":if i%2==0{"user"}else{"assistant"},"createdAt":i,"text":&long_text})).collect();
  let full=json!({
   "watch":{"threadId":"t","title":"long","cwd":"D:/x","enabled":true,"generation":2,"errorCode":"ANTIGRAVITY_WORKER_EXITED_UNCONFIRMED","updatedAt":999,"snapshot":{"state":"UNKNOWN","turnId":"turn-1","itemId":"item-1","text":&long_text}},
   "externalBusy":false,
   "ownedTurnId":null,
   "inputReady":true,
   "activeTurnId":null,
   "progress":{"phase":"RUNNING","replyId":"r-198","thoughtText":&long_text,"publicPlan":[{"a":1}],"activeTools":["t1"],"latestToolStatus":"running"},
   "replies":replies,
   "publicMessages":messages,
   "requests":[],
   "asyncQuestions":[]
  });
  let brief=brief_view("t",&full);
  assert_eq!(brief["brief"],true);
  assert_eq!(brief["totalRepliesCount"],200);
  assert_eq!(brief["pendingReplies"].as_array().unwrap().len(),2);
  assert_eq!(brief["recentTerminalReplies"].as_array().unwrap().len(),2);
  assert_eq!(brief["recentTerminalReplies"][1]["id"],"r-197");
  assert_eq!(brief["totalMessagesCount"],100);
  let last=brief["lastMessages"].as_array().unwrap();
  assert_eq!(last.len(),2);
  assert_eq!(last[0]["id"],"m-98");
  assert_eq!(last[1]["id"],"m-99");
  assert_eq!(last[1]["text"].as_str().unwrap().chars().count(),1000);
  assert_eq!(last[1]["truncated"],true);
  assert!(brief["watch"]["snapshot"].get("text").is_none());
  assert!(brief["progress"].get("thoughtText").is_none());
  assert!(serde_json::to_vec(&brief).unwrap().len()<16_384);
 }
}
