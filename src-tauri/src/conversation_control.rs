//! Same owner conversation actions as desktop/PWA, exposed to the local CLI.
use crate::{host_application::RouterCore,watch_chat::{self,ChatCommand}};
use serde::Deserialize;
use serde_json::{json,Value};
#[derive(Deserialize)]#[serde(tag="action",rename_all="SCREAMING_SNAKE_CASE",rename_all_fields="camelCase",deny_unknown_fields)]
enum Input {
 Read{thread_id:String},
 Continue{thread_id:String,#[serde(default)]generation:Option<i64>},
 CancelQueued{thread_id:String,generation:i64,reply_id:String,expected_hash:String},
}
fn read(core:&RouterCore,id:&str)->Result<Value,String>{
 if id.starts_with("claude_code:"){crate::claude_chat::state(core,id)}else{watch_chat::read_value(core,id)}
}
pub(crate) fn command(core:&RouterCore,request_id:&str,input:Value)->Result<Value,String>{
 let input:Input=serde_json::from_value(input).map_err(|_|"CONVERSATION_COMMAND_INVALID")?;
 match input {
  Input::Read{thread_id}=>read(core,&thread_id),
  Input::CancelQueued{thread_id,generation,reply_id,expected_hash}=>{
   let w=core.store.codex_chat_context(&thread_id)?;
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
   let view=read(core,&thread_id)?;let w=core.store.codex_chat_context(&thread_id)?;
   if generation.is_some_and(|g|g!=w.generation){return Err("REPLY_TARGET_CHANGED_REFRESH".into())}
   if !w.enabled{return Err("WATCH_PAUSED".into())}
   if view["externalBusy"]==true||view["ownedTurnId"].is_string(){return Ok(json!({"state":"ALREADY_RUNNING","threadId":thread_id,"nativeSendPerformed":false}));}
   let queue=thread_id.starts_with("claude_code:")||core.store.watch_replies(&thread_id)?.iter().any(|r|r.status=="QUEUED");
   let command=ChatCommand::Send{thread_id:thread_id.clone(),id:request_id.into(),generation:w.generation,source_sequence:None,expected_turn_id:view["watch"]["snapshot"]["turnId"].as_str().map(str::to_owned),mode:if queue{"QUEUE"}else{"SEND"}.into(),queue_requested:queue,text:"继续".into(),options:Default::default()};
   if thread_id.starts_with("claude_code:"){crate::claude_chat::command(core,command)}else{watch_chat::command(core,command)}
  }
 }
}
