//! Reviewed instance-assistant text sends through the existing native transport.
use crate::{host_application::RouterCore,watch_chat::{ChatCommand,ReplyOptions}};
use serde_json::{json,Value};

pub(crate) fn validate(core:&RouterCore,thread:&str,generation:i64,mode:&str,queue:bool,expected:Option<&str>,options:&ReplyOptions)->Result<(),String>{
 let watch=core.store.send_chat_context(thread)?;
 if watch.generation!=generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into());}
 if !matches!(mode,"AUTO"|"SEND"|"STEER"|"QUEUE")||queue!=(mode=="QUEUE"){return Err("CLAUDE_SEND_MODE_INVALID".into());}
 if options.model.is_some()||options.effort.is_some()||!options.attachments.is_empty(){return Err("CLAUDE_ASSISTANT_TEXT_ONLY".into());}
 let sid=router_core::store::claude_manual::native_id(thread)?;
 let session=crate::claude_code::observed_session(core,sid,Some(&watch.cwd))?;
 if session.state=="WAITING_DECISION"{return Err("CLAUDE_NATIVE_APPROVAL_PENDING".into());}
 if mode!="QUEUE"&&expected.is_some_and(|turn|session.turn_id.as_deref()!=Some(turn)){return Err("REPLY_TURN_CHANGED_REFRESH".into());}
 if mode!="QUEUE"{
  if !core.store.claude_manual_ready(sid,&session.instance_id)?{return Err("CLAUDE_INPUT_PLUGIN_NOT_READY".into());}
  if session.state=="RUNNING"{if mode=="SEND"{return Err("CLAUDE_BUSY_USE_AUTO_OR_STEER".into())}if session.turn_id.is_none(){return Err("REPLY_TURN_UNCONFIRMED".into())}}else if mode=="STEER"||!matches!(session.state.as_str(),"COMPLETE"|"FAILED"|"INTERRUPTED"|"EMPTY"|"LIMITED"){return Err("CLAUDE_NATIVE_STATE_UNCONFIRMED".into())}
 }else if let Some(code)=crate::claude_queue_policy::blocker(Some(session.state.as_str())){return Err(code.into());}
 Ok(())
}
pub(crate) fn send(core:&RouterCore,id:&str,thread:String,generation:i64,sequence:Option<i64>,mode:String,queue:bool,expected:Option<String>,text:String,options:ReplyOptions)->Result<Value,String>{
 validate(core,&thread,generation,&mode,queue,expected.as_deref(),&options)?;
 let watch=core.store.send_chat_context(&thread)?;
 let session=crate::claude_code::observed_session(core,router_core::store::claude_manual::native_id(&thread)?,Some(&watch.cwd))?;
 crate::claude_chat::assistant_send(core,ChatCommand::Send{thread_id:thread,id:id.into(),generation,source_sequence:sequence,expected_turn_id:expected.or(session.turn_id),mode:if mode=="AUTO"{if session.state=="RUNNING"{"STEER".into()}else{"SEND".into()}}else{mode},queue_requested:queue,text,options})
}

#[cfg(test)]
#[path="assistant_claude_tests.rs"]
mod tests;
pub(crate) fn read(core:&RouterCore,thread:String,cursor:Option<String>)->Result<Value,String>{
 let state=crate::claude_chat::state(core,&thread)?;
 let history=crate::claude_chat::command(core,ChatCommand::History{thread_id:thread.clone(),cursor})?;
 Ok(json!({"state":state,"history":history,"sendContext":{"threadId":thread,"generation":state["watch"]["generation"],"sourceSequence":null,"mode":"AUTO","queueRequested":false,"expectedTurnId":state["watch"]["snapshot"]["turnId"]},"sendCapabilities":{"text":true,"steer":true,"queueRequiresExplicitRequest":true,"defaultMode":"AUTO","nativeApprovalBypass":false}}))
}
