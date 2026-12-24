use crate::{host_application::RouterCore,watch_chat};
use serde::Deserialize;
use serde_json::{json,Value};
#[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Input{thread_id:String,generation:i64,turn_id:String,reply_id:String,payload_hash:String}
pub(crate) fn release(core:&RouterCore,input:Value)->Result<Value,String>{
 let input:Input=serde_json::from_value(input).map_err(|_|"QUEUE_RESUME_INPUT_INVALID")?;
 if uuid::Uuid::parse_str(&input.thread_id).is_err(){return Err("QUEUE_RESUME_CODEX_ONLY".into())}
 let w=core.store.codex_chat_context(&input.thread_id)?;
 let original=core.store.watch_reply(&input.reply_id)?.ok_or("QUEUE_RESUME_HEAD_CHANGED")?;
 if !w.enabled||w.generation!=input.generation||original.thread_id!=input.thread_id||original.generation!=input.generation||original.mode!="QUEUE"||original.status!="QUEUED"{return Err("QUEUE_RESUME_HEAD_CHANGED".into())}
 if original.payload_hash!=input.payload_hash||original.cwd!=w.cwd{return Err("QUEUE_RESUME_ORIGINAL_BYTES_CHANGED".into())}
 // An explicit owner release may load only this accepted FIFO head. A cold
 // persisted interruption is not terminal evidence until the same backend is idle.
 {
  let mut session=core.session.lock().map_err(|_|"QUEUE_RESUME_NATIVE_STATE_CHANGED")?;
  let a=session.adapter.as_mut().filter(|a|!a.is_closed()).ok_or("QUEUE_RESUME_NATIVE_STATE_CHANGED")?;
  let m=watch_chat::metadata(a,&w)?;
  if m.pointer("/thread/status/type").and_then(Value::as_str)==Some("notLoaded"){
   let head=core.store.queued_watch_replies()?.into_iter().find(|r|r.thread_id==input.thread_id);
   if head.as_ref().map(|r|r.id.as_str())!=Some(input.reply_id.as_str()){return Err("QUEUE_RESUME_PREDECESSOR_PENDING".into())}
   let(_,_,snap)=crate::codex_watch::inspect(a,&input.thread_id)?;
   if snap.turn_id.as_deref()!=Some(input.turn_id.as_str())||!a.latest_turn_diagnostic(&input.thread_id).is_some_and(|d|d.turn_id==input.turn_id&&d.status=="interrupted"&&d.will_retry==Some(false)){return Err("QUEUE_RESUME_NATIVE_STATE_CHANGED".into())}
   crate::role_bridge::require_idle_goal(&input.thread_id,&a.get_goal(&input.thread_id)?)?;
   a.resume_unloaded_for_send(&input.thread_id,&w.cwd)?;
  }
 }
 let view=watch_chat::read_value(core,&input.thread_id)?;
 if view["watch"]["enabled"]!=true||view["watch"]["generation"]!=input.generation||view["watch"]["snapshot"]["turnId"]!=input.turn_id||view["watch"]["snapshot"]["state"]!="INTERRUPTED"||view["externalBusy"]!=false||!view["ownedTurnId"].is_null()||view["requests"].as_array().is_none_or(|qs|watch_chat::blocking_question(qs))||view["asyncQuestions"].as_array().is_some_and(|qs|watch_chat::blocking_question(qs))||view["latestTurn"]["confirmedTerminal"]!=true||view["latestTurn"]["status"]!="interrupted"{return Err("QUEUE_RESUME_NATIVE_STATE_CHANGED".into())}
 let mut session=core.session.lock().map_err(|_|"QUEUE_RESUME_NATIVE_STATE_CHANGED")?;
 if session.pending_codex_requests.values().any(|q|q.thread_id==input.thread_id&&watch_chat::blocking_request(q)){return Err("QUEUE_RESUME_NATIVE_STATE_CHANGED".into())}
 let a=session.adapter.as_mut().ok_or("QUEUE_RESUME_NATIVE_STATE_CHANGED")?;
 let m=watch_chat::metadata(a,&w)?;
 if watch_chat::blocking_question(&a.read_async_owner_questions(&input.thread_id,m.pointer("/thread/path").and_then(Value::as_str))){return Err("QUEUE_RESUME_NATIVE_STATE_CHANGED".into())}
 let(_,cwd,fresh)=crate::codex_watch::inspect(a,&input.thread_id)?;
 if !router_core::codex::identity::same_project(&cwd,&w.cwd)||a.is_turn_active(&input.thread_id)||m.pointer("/thread/status/type").and_then(Value::as_str)==Some("active")||fresh.turn_id.as_deref()!=Some(&input.turn_id)||a.terminal_turn_status(&input.thread_id,&input.turn_id).as_deref()!=Some("interrupted"){return Err("QUEUE_RESUME_NATIVE_STATE_CHANGED".into())}
 crate::role_bridge::require_idle_goal(&input.thread_id,&a.get_goal(&input.thread_id)?)?;
 core.store.resume_interrupted_queue(&input.thread_id,input.generation,&input.turn_id,&input.reply_id)?;
 Ok(json!({"state":"RELEASED_TO_ORIGINAL_FIFO","threadId":input.thread_id,"generation":input.generation,"turnId":input.turn_id,"originalReplyId":input.reply_id,"originalPayloadHash":input.payload_hash,"automaticReplay":false,"nativeSendPerformed":false}))
}
