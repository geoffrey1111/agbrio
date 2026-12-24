//! Narrow owner replacement stages; raw Goal writes remain closed.
use super::*;
#[derive(serde::Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Step{request_id:String,thread_id:String,step:String,expected_goal_fingerprint:Option<String>,objective:Option<String>}
fn refused(id:&Value,code:&str)->Option<Value>{Some(rpc_error(id,-32600,&format!("GOAL_REPLACE_NOT_SENT_{code}")))}
impl Hub{
 pub(super) async fn replace_goal_step(&self,id:&Value,params:&Value)->Option<Value>{
  let input=match serde_json::from_value::<Step>(params.clone()){Ok(v)=>v,Err(_)=>return refused(id,"INPUT_INVALID")};
  let thread=&input.thread_id;
  if uuid::Uuid::parse_str(thread).is_err()||uuid::Uuid::parse_str(&input.request_id).is_err()||!matches!(input.step.as_str(),"PAUSE"|"CLEAR"|"CREATE")||input.step=="CREATE"&&(input.expected_goal_fingerprint.is_some()||input.objective.as_ref().is_none_or(|v|v.trim().is_empty()||v.len()>16000||v.contains('\0')))||input.step!="CREATE"&&(input.expected_goal_fingerprint.as_ref().is_none_or(|v|v.len()!=64)||input.objective.is_some()){return refused(id,"INPUT_INVALID")}
  if self.earlier_holder(thread).is_some(){return refused(id,"CODEX_UPDATED_WAITING")}
  match self.route(thread,true).await{
   Route::Backend=>{},Route::Desktop(..)=>return refused(id,"DESKTOP_OWNER"),Route::HeldElsewhere=>return refused(id,"HELD_ELSEWHERE"),Route::Free=>return refused(id,"LOAD_REQUIRED"),
  }
  let Some(backend)=self.pinned_backend(thread).await else{return refused(id,"OWNER_CHANGED")};
  let metadata=match backend.call("thread/read",json!({"threadId":thread,"includeTurns":false}),READ_TIMEOUT).await{Ok(v)=>v,Err(_)=>return refused(id,"READ_UNAVAILABLE")};
  if metadata.pointer("/result/thread/id").and_then(Value::as_str)!=Some(thread)||metadata.pointer("/result/thread/status/type").and_then(Value::as_str)!=Some("idle"){return refused(id,"TURN_NOT_IDLE")}
  let before=match backend.call("thread/goal/get",json!({"threadId":thread}),READ_TIMEOUT).await{Ok(v)=>v,Err(_)=>return refused(id,"READ_UNAVAILABLE")};
  let goal=match crate::host_application::codex_goal_from_response(thread,&before["result"]){Ok(g)=>g,Err(_)=>return refused(id,"GOAL_READ_UNAVAILABLE")};
  if goal.as_ref().map(|g|g.fingerprint.as_str())!=input.expected_goal_fingerprint.as_deref(){return refused(id,"GOAL_CHANGED")}
  if input.step=="PAUSE"&&goal.as_ref().is_none_or(|g|g.status!="active")||input.step=="CLEAR"&&goal.as_ref().is_some_and(|g|g.status=="active"){return refused(id,"PAUSE_OLD_GOAL_FIRST")}
  // Parent Host journal already holds SENDING with the archived old Goal.
  // Only this original pinned backend may perform the single requested stage.
  let request=match input.step.as_str(){
   "PAUSE"=>json!({"threadId":thread,"status":"paused","origin":"user"}),
   "CLEAR"=>json!({"threadId":thread,"origin":"user"}),
   _=>json!({"threadId":thread,"objective":input.objective,"status":"paused","tokenBudget":null,"origin":"user"}),
  };
  self.cache.lock().unwrap().remove(&format!("thread/goal/get:{}",json!({"threadId":thread})));
  let mut reply=backend.call(if input.step=="CLEAR"{"thread/goal/clear"}else{"thread/goal/set"},request,WRITE_TIMEOUT).await.ok()?;
  self.cache.lock().unwrap().remove(&format!("thread/goal/get:{}",json!({"threadId":thread})));
  // An unexpected active response is not evidence of idle: preserve the
  // native Goal pin while the parent records UNKNOWN and asks for inspection.
  if input.step=="CLEAR"&&reply["result"]["cleared"]==true{backend.set_goal_active(thread,false);}
  else if reply["result"]["goal"]["threadId"]==*thread{
   if let Some(status)=reply["result"]["goal"]["status"].as_str().filter(|s|matches!(*s,"active"|"paused"|"blocked"|"usageLimited"|"budgetLimited"|"complete")){backend.set_goal_active(thread,status=="active");}
  }
  reply["id"]=id.clone();Some(reply)
 }
}
