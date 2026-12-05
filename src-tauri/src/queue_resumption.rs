use crate::{host_application::RouterCore,watch_chat};
use serde::Deserialize;
use serde_json::{json,Value};
#[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Input{thread_id:String,generation:i64,turn_id:String,reply_id:String,payload_hash:String}
pub(crate) fn release(core:&RouterCore,input:Value)->Result<Value,String>{
 let input:Input=serde_json::from_value(input).map_err(|_|"QUEUE_RESUME_INPUT_INVALID")?;
 if uuid::Uuid::parse_str(&input.thread_id).is_err(){return Err("QUEUE_RESUME_CODEX_ONLY".into())}
 let view=watch_chat::read_value(core,&input.thread_id)?;
 let w=core.store.codex_chat_context(&input.thread_id)?;
 if view["watch"]["enabled"]!=true||view["watch"]["generation"]!=input.generation||view["watch"]["snapshot"]["turnId"]!=input.turn_id||view["watch"]["snapshot"]["state"]!="INTERRUPTED"||view["externalBusy"]!=false||!view["ownedTurnId"].is_null()||view["requests"].as_array().is_none_or(|q|!q.is_empty())||view["asyncQuestions"].as_array().is_some_and(|qs|qs.iter().any(|q|q["responseSent"]!=true))||view["latestTurn"]["confirmedTerminal"]!=true||view["latestTurn"]["status"]!="interrupted"{return Err("QUEUE_RESUME_NATIVE_STATE_CHANGED".into())}
 let original=core.store.watch_reply(&input.reply_id)?.ok_or("QUEUE_RESUME_HEAD_CHANGED")?;
 if original.payload_hash!=input.payload_hash||original.cwd!=w.cwd{return Err("QUEUE_RESUME_ORIGINAL_BYTES_CHANGED".into())}
 let mut session=core.session.lock().map_err(|_|"QUEUE_RESUME_NATIVE_STATE_CHANGED")?;
 if session.pending_codex_requests.values().any(|q|q.thread_id==input.thread_id&&!q.responded){return Err("QUEUE_RESUME_NATIVE_STATE_CHANGED".into())}
 let a=session.adapter.as_mut().ok_or("QUEUE_RESUME_NATIVE_STATE_CHANGED")?;
 let m=watch_chat::metadata(a,&w)?;
 if a.read_async_owner_questions(&input.thread_id,m.pointer("/thread/path").and_then(Value::as_str)).iter().any(|q|q["responseSent"]!=true){return Err("QUEUE_RESUME_NATIVE_STATE_CHANGED".into())}
 let(_,cwd,fresh)=crate::codex_watch::inspect(a,&input.thread_id)?;
 if cwd!=w.cwd||a.is_turn_active(&input.thread_id)||m.pointer("/thread/status/type").and_then(Value::as_str)==Some("active")||fresh.turn_id.as_deref()!=Some(&input.turn_id)||a.terminal_turn_status(&input.thread_id,&input.turn_id).as_deref()!=Some("interrupted"){return Err("QUEUE_RESUME_NATIVE_STATE_CHANGED".into())}
 crate::role_bridge::require_idle_goal(&input.thread_id,&a.get_goal(&input.thread_id)?)?;
 core.store.resume_interrupted_queue(&input.thread_id,input.generation,&input.turn_id,&input.reply_id)?;
 Ok(json!({"state":"RELEASED_TO_ORIGINAL_FIFO","threadId":input.thread_id,"generation":input.generation,"turnId":input.turn_id,"originalReplyId":input.reply_id,"originalPayloadHash":input.payload_hash,"automaticReplay":false,"nativeSendPerformed":false}))
}
