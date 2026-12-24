//! Global application operations reuse existing services; no shell/credentials.
use crate::host_application::RouterCore;
use router_core::store::role_bridge::RoleBindingInput;
use serde::Deserialize;
use serde_json::{json,Value};
#[derive(Deserialize)]
#[serde(tag="operation",rename_all="SCREAMING_SNAKE_CASE",rename_all_fields="camelCase",deny_unknown_fields)]
pub(crate) enum Operation{
 CreateChat{#[serde(default="codex_provider")]provider:String,directory:String,label:Option<String>,model:Option<String>,effort:Option<String>,service_tier:Option<String>,pi:Option<crate::pi::application::CreateInput>},
 CreateBridge{name:String},
 RenameBridge{workstream_id:String,binding_revision:i64,name:String},
 BindBridge{workstream_id:String,binding_revision:i64,decision:RoleBindingInput,execution:RoleBindingInput},
 BridgeLifecycle{workstream_id:String,binding_revision:i64,lifecycle:String},
 PinBridge{workstream_id:String,binding_revision:i64,pinned:bool},
 EnableWatch{thread_id:String,pi_access:Option<crate::pi::application::AccessChange>,management:Option<ManagementJoin>},PauseWatch{thread_id:String,generation:i64},
 RemoveWatchItem{kind:String,id:String,removed:bool,generation:Option<i64>},
 MarkNotificationRead{sequence:i64},
 SendChat{thread_id:String,generation:i64,source_sequence:Option<i64>,expected_turn_id:Option<String>,#[serde(default="automatic_mode")]mode:String,#[serde(default)]queue_requested:bool,text:String,#[serde(default)]options:crate::watch_chat::ReplyOptions},
 PauseGoal{target:crate::goal_control::GoalTarget,expected_goal_fingerprint:String},
 ResumeGoal{target:crate::goal_control::GoalTarget,expected_goal_fingerprint:String},
 StopChat{thread_id:String,turn_id:String},
 RespondChat{thread_id:String,request_id:String,input:crate::host_application::MobileCodexResponseInput},
 AcknowledgeUnknownChat{thread_id:String,reply_id:String,generation:i64},
 RecoverUnknownChat{thread_id:String,reply_id:String,generation:i64},
 DismissChatQuestion{thread_id:String,generation:i64,request_id:String,revision:i64},
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct ManagementJoin {zone_id:String,revision:i64,manager_id:String,generation:i64}
fn validate_management_join(core:&RouterCore,thread:&str,m:&ManagementJoin)->Result<(),String>{
 if m.revision<1||m.generation<1||uuid::Uuid::parse_str(&m.zone_id).is_err(){return Err("MANAGEMENT_REQUEST_INVALID".into());}
 let view=core.store.management_zones()?;
 let zone=view["zones"].as_array().and_then(|v|v.iter().find(|z|z["id"]==m.zone_id)).ok_or("MANAGEMENT_ZONE_NOT_FOUND")?;
 if zone["revision"]!=m.revision||zone["managerId"]!=m.manager_id{return Err("MANAGEMENT_ZONE_CHANGED_REFRESH".into());}
 let w=core.store.send_chat_context(thread)?;
 if !w.enabled||w.generation!=m.generation{return Err("MANAGEMENT_SOURCE_CHANGED_REFRESH".into());}Ok(())
}
fn codex_provider()->String{"CODEX".into()}
fn automatic_mode()->String{"AUTO".into()}
pub(crate) fn create_directory(value:&str)->Result<String,String>{
 if value.trim().is_empty()||value.len()>4096||value.starts_with("\\\\")||value.contains('\0'){return Err("ASSISTANT_CREATE_DIRECTORY_INVALID".into());}
 let path=std::path::Path::new(value);
 if !path.is_absolute()||!path.is_dir(){return Err("ASSISTANT_CREATE_DIRECTORY_INVALID".into());}
 let canonical=std::fs::canonicalize(path).map_err(|_|"ASSISTANT_CREATE_DIRECTORY_UNAVAILABLE")?;
 let value=canonical.to_string_lossy();let value=value.strip_prefix("\\\\?\\").unwrap_or(&value);
 if value.starts_with("UNC\\")||value.starts_with("\\\\"){return Err("ASSISTANT_CREATE_DIRECTORY_INVALID".into());}Ok(value.into())
}
fn normalize_pi_control(operation:&str,input:&mut Value)->Result<(),String>{
 if operation=="STOP_CHAT"&&input["threadId"].as_str().is_some_and(|id|id.starts_with("pi:"))&&input.get("runtimeEpoch").is_some(){
  let epoch=input["runtimeEpoch"].as_str().filter(|s|!s.is_empty()).ok_or("PI_RUNTIME_EPOCH_INVALID")?.to_owned();
  if input.get("turnId").is_some_and(|v|v.as_str()!=Some(&epoch)){return Err("PI_RUNTIME_EPOCH_CONFLICT".into());}
  let object=input.as_object_mut().ok_or("ASSISTANT_ARGUMENTS_INVALID")?;object.remove("runtimeEpoch");object.insert("turnId".into(),json!(epoch));
 }Ok(())
}
fn reject_unoffered_pi(input:&Value)->Result<(),String>{
 if !crate::platform::pi_offered()&&(input["provider"]=="PI"||input["threadId"].as_str().is_some_and(|s|s.starts_with("pi:"))||input.get("pi").is_some_and(|v|!v.is_null())||input.get("piAccess").is_some_and(|v|!v.is_null())){return Err("PI_NOT_OFFERED_ON_MAC".into());}Ok(())
}
pub(crate) fn normalize(input:&mut router_core::store::assistant_actions::ActionInput)->Result<(),String>{
 reject_unoffered_pi(&input.input)?;
 normalize_pi_control(&input.operation,&mut input.input)?;
 let op=decode(&input.operation,input.input.clone())?;
 match op {
  Operation::CreateChat{provider,directory,..}=>input.input["directory"]=json!(if provider=="PI"{crate::pi::application::normalize_directory(&directory)?}else{create_directory(&directory)?}),
  Operation::SendChat{mode,queue_requested,..}=>{
   if !queue_requested&&matches!(mode.as_str(),"AUTO"|"QUEUE"){input.input["mode"]=json!("AUTO");}
  },_=>{}
 }Ok(())
}
pub(crate) fn decode(operation:&str,mut input:Value)->Result<Operation,String>{
 reject_unoffered_pi(&input)?;
 normalize_pi_control(operation,&mut input)?;
 if operation=="RESPOND_CHAT"&&input.pointer("/input/closeOptional").is_some(){
  #[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]struct Close{thread_id:String,request_id:String,input:Body}
  #[derive(Deserialize)]#[serde(rename_all="camelCase",deny_unknown_fields)]struct Body{generation:i64,revision:i64,close_optional:bool}
  let close:Close=serde_json::from_value(input).map_err(|_|"ASSISTANT_ARGUMENTS_INVALID: closeOptional requires only generation/revision and true, never answers or decision")?;
  if !close.input.close_optional||close.input.generation<1||close.input.revision<1{return Err("ASSISTANT_ARGUMENTS_INVALID: exact optional card identity required".into())}
  return Ok(Operation::DismissChatQuestion{thread_id:close.thread_id,generation:close.input.generation,request_id:close.request_id,revision:close.input.revision});
 }
 if operation=="RESPOND_CHAT"{validate_response_shape(&input)?;}
 if operation=="CREATE_CHAT"{validate_create_shape(&input)?;}
 let mut obj=input.as_object().cloned().ok_or("ASSISTANT_ARGUMENTS_INVALID")?;
 if obj.contains_key("operation"){return Err("ASSISTANT_ARGUMENTS_INVALID".into());}obj.insert("operation".into(),json!(operation));
 serde_json::from_value(Value::Object(obj)).map_err(|_|"ASSISTANT_OPERATION_OR_ARGUMENTS_INVALID".into())
}
fn validate_create_shape(value:&Value)->Result<(),String>{
 let fail=|field:&str|format!("ASSISTANT_ARGUMENTS_INVALID: CREATE_CHAT.{field}; allowed fields: provider, directory, label, model, effort, serviceTier, pi; call starling_list_codex_models for supported settings");
 let obj=value.as_object().ok_or_else(||fail("input must be an object"))?;
 for key in obj.keys(){if !matches!(key.as_str(),"provider"|"directory"|"label"|"model"|"effort"|"serviceTier"|"pi"){return Err(fail("input contains an unknown field"));}}
 if value["directory"].as_str().is_none(){return Err(fail("directory must be an existing absolute directory"));}
 for key in ["label","model","effort","serviceTier"]{if obj.get(key).is_some_and(|v|!v.is_null()&&!v.is_string()){return Err(fail(key));}}
 if obj.get("provider").is_some_and(|v|!v.is_string()){return Err(fail("provider must be CODEX or PI"));}Ok(())
}
fn validate_response_shape(value:&Value)->Result<(),String>{
 let fail=|field:&str,expected:&str|format!("ASSISTANT_ARGUMENTS_INVALID: RESPOND_CHAT.{field} {expected}; use requestId/revision and questions[].id from read_chat; answers is a question-ID to answer-string map");
 let outer=value.as_object().ok_or_else(||fail("input","must be an object"))?;
 for key in outer.keys(){if !matches!(key.as_str(),"threadId"|"requestId"|"input"){return Err(fail("input","has an unknown field; allowed: threadId, requestId, input"));}}
 for key in ["threadId","requestId"]{if value[key].as_str().is_none_or(|s|s.trim().is_empty()||s.len()>256){return Err(fail(key,"must be a nonempty string"));}}
 let input=value["input"].as_object().ok_or_else(||fail("input","must be an object with revision and answers or decision"))?;
 for key in input.keys(){if !matches!(key.as_str(),"revision"|"answers"|"decision"){return Err(fail("input","has an unknown field; allowed: revision, answers, decision"));}}
 if input.get("revision").and_then(Value::as_u64).is_none_or(|n|n==0){return Err(fail("input.revision","must be the positive integer revision from read_chat"));}
 let answers=input.get("answers").filter(|v|!v.is_null());let decision=input.get("decision").filter(|v|!v.is_null());
 if answers.is_some()==decision.is_some(){return Err(fail("input","requires exactly one of answers or decision"));}
 if let Some(answers)=answers{if answers.as_object().is_none_or(|a|a.is_empty()||a.len()>12||a.values().any(|v|v.as_str().is_none_or(|s|s.trim().is_empty()||s.len()>16000))){return Err(fail("input.answers","must be a nonempty object mapping exact question IDs to nonempty answer strings"));}}
 if decision.is_some_and(|v|v.as_str().is_none_or(|s|s.trim().is_empty())){return Err(fail("input.decision","must be a decision string offered by the request"));}Ok(())
}
#[cfg(test)]
mod scope_tests {
 use super::*;
 #[test]fn respond_chat_errors_identify_fields_without_echoing_answer_text(){
  let valid=json!({"threadId":"thread","requestId":"call","input":{"revision":1,"answers":{"[\"request_user_input_async\",\"call\",0]":"A"}}});assert!(decode("RESPOND_CHAT",valid.clone()).is_ok());
  for (value,field) in [(json!({"threadId":"thread","requestId":"call","answers":{"q":"secret-answer"}}),"input"),(json!({"threadId":"thread","requestId":"call","input":{"answers":{"q":"secret-answer"}}}),"input.revision"),(json!({"threadId":"thread","requestId":"call","input":{"revision":1,"answers":["secret-answer"]}}),"input.answers"),(json!({"threadId":"thread","requestId":"call","input":{"revision":1,"answers":{"q":["secret-answer"]}}}),"input.answers")]{let error=decode("RESPOND_CHAT",value).err().unwrap();assert!(error.contains(field),"{error}");assert!(!error.contains("secret-answer"));}
  let mut both=valid;both["input"]["decision"]=json!("accept");assert!(decode("RESPOND_CHAT",both).is_err());
  assert!(decode("RESPOND_CHAT",json!({"threadId":"thread","requestId":"call","input":{"revision":1,"decision":"accept"}})).is_ok());
 }
 #[test]
 fn global_bridge_operation_checks_exact_project_independently_of_selection(){
  let dir=tempfile::tempdir().unwrap();let store=std::sync::Arc::new(crate::RouterStore::open_at(dir.path().join("test.db")).unwrap());
  let first=store.create_project("first".into(),None).unwrap();let a=store.create_workstream(&first.id,"a".into()).unwrap();
  let second=store.create_project("second".into(),None).unwrap();store.create_workstream(&second.id,"b".into()).unwrap();
  let core=RouterCore{store:store.clone(),session:std::sync::Arc::new(std::sync::Mutex::new(crate::host_application::Session::default())),};
  let operation=Operation::RenameBridge{workstream_id:a.id.clone(),binding_revision:a.binding_revision,name:"new".into()};
  assert!(validate(&core,&operation).is_ok());
  assert!(validate(&core,&Operation::RenameBridge{workstream_id:a.id.clone(),binding_revision:a.binding_revision+1,name:"wrong".into()}).is_err());
  store.trash_workstream(&a.id).unwrap();assert!(validate(&core,&operation).is_err());
 }
}
fn bridge(core:&RouterCore,id:&str,revision:i64)->Result<(),String>{
 let w=core.store.snapshot_for_workstream(id)?.workstreams.into_iter().find(|w|w.id==id).ok_or("ASSISTANT_BRIDGE_UNAVAILABLE")?;
 if w.binding_revision!=revision||w.trashed_at.is_some()||w.archived_at.is_some(){return Err("ASSISTANT_BRIDGE_CHANGED_OR_REMOVED".into());}Ok(())
}
fn watch(core:&RouterCore,id:&str,generation:i64)->Result<(),String>{
 if !core.store.codex_watches()?.iter().any(|w|w.thread_id==id&&w.generation==generation){return Err("REPLY_TARGET_CHANGED_REFRESH".into());}Ok(())
}
fn chat_context(core:&RouterCore,id:&str,generation:i64)->Result<(),String>{if crate::watch_chat::send_context(core,id)?.generation!=generation{return Err("REPLY_TARGET_CHANGED_REFRESH".into());}Ok(())}
pub(crate) fn validate(core:&RouterCore,op:&Operation)->Result<(),String>{
 if matches!(op,Operation::CreateChat{provider,..} if router_core::acp::can_be_woken(provider)){core.store.require_watch_capacity()?;}
 match op{
  Operation::CreateChat{provider,directory,label,model,effort,service_tier,pi}=>{if label.as_ref().is_some_and(|s|s.trim().is_empty()||s.chars().count()>120||s.chars().any(char::is_control)){return Err("WATCH_LABEL_INVALID".into());}if provider=="PI"{if model.is_some()||effort.is_some()||service_tier.is_some(){return Err("PI_SETTINGS_USE_PI_OBJECT".into());}crate::pi::application::validate_create(core,directory,pi.as_ref().ok_or("PI_CREATE_INPUT_REQUIRED")?)?;return Ok(());}if pi.is_some(){return Err("PI_SETTINGS_REQUIRE_PI_PROVIDER".into());}if let Some(agent)=router_core::acp::by_id(provider){if service_tier.is_some(){return Err("ANTIGRAVITY_SERVICE_TIER_UNSUPPORTED".into());}if create_directory(directory)?!=*directory{return Err("ASSISTANT_CREATE_DIRECTORY_CHANGED".into());}return if agent.id=="ANTIGRAVITY"{crate::antigravity::preflight(model.as_deref(),effort.as_deref())}else{crate::antigravity::available(agent)};}if provider!="CODEX"{return Err("ASSISTANT_CREATE_PROVIDER_UNSUPPORTED".into());}if create_directory(directory)?!=*directory{return Err("ASSISTANT_CREATE_DIRECTORY_CHANGED".into());}if label.as_ref().is_some_and(|s|s.trim().is_empty()||s.chars().count()>120||s.chars().any(char::is_control)){return Err("WATCH_LABEL_INVALID".into());}core.validate_codex_creation_settings(&crate::codex::creation::Settings{model:model.clone(),effort:effort.clone(),service_tier:service_tier.clone()})?;},
  Operation::CreateBridge{name}=>if name.trim().is_empty()||name.chars().count()>100{return Err("BRIDGE_NAME_INVALID".into());},
  Operation::RenameBridge{workstream_id,binding_revision,name}=>{bridge(core,workstream_id,*binding_revision)?;if name.trim().is_empty()||name.chars().count()>100{return Err("BRIDGE_NAME_INVALID".into());}},
  Operation::BindBridge{workstream_id,binding_revision,..}|Operation::PinBridge{workstream_id,binding_revision,..}=>bridge(core,workstream_id,*binding_revision)?,
  Operation::BridgeLifecycle{workstream_id,binding_revision,lifecycle}=>{bridge(core,workstream_id,*binding_revision)?;if !matches!(lifecycle.as_str(),"ACTIVE"|"TRASHED"){return Err("ASSISTANT_LIFECYCLE_INVALID".into());}},
  Operation::PauseGoal{target,expected_goal_fingerprint}|Operation::ResumeGoal{target,expected_goal_fingerprint}=>crate::goal_control::validate(core,&crate::goal_control::GoalInput{target:target.clone(),expected_goal_fingerprint:expected_goal_fingerprint.clone()},if matches!(op,Operation::PauseGoal{..}){"PAUSE_GOAL"}else{"RESUME_GOAL"})?,
  Operation::PauseWatch{thread_id,generation}=>watch(core,thread_id,*generation)?,
  Operation::SendChat{thread_id,generation,source_sequence,mode,queue_requested,expected_turn_id,options,..}=>{if crate::antigravity::owns(&thread_id){if source_sequence.is_some()||(mode!="STEER"&&expected_turn_id.is_some())||*queue_requested!=(mode=="QUEUE"){return Err("ANTIGRAVITY_SEND_CONTEXT_CHANGED".into());}return crate::antigravity::validate_send_with_turn(core,thread_id,*generation,mode,expected_turn_id.as_deref(),options);}if thread_id.starts_with("pi:"){let t=core.store.pi_task(thread_id)?;if t.generation!=*generation{return Err("PI_TASK_GENERATION_CHANGED".into());}if source_sequence.is_some()||expected_turn_id.is_some()||options.model.is_some()||options.effort.is_some(){return Err("PI_SEND_OPTIONS_UNSUPPORTED".into());}if !matches!(mode.as_str(),"AUTO"|"SEND"|"STEER"|"QUEUE")||(*queue_requested&&mode!="QUEUE"){return Err("PI_SEND_MODE_INVALID".into());}return Ok(());}if thread_id.starts_with(router_core::store::claude_manual::PREFIX){crate::assistant_claude::validate(core,thread_id,*generation,mode,*queue_requested,expected_turn_id.as_deref(),options)?;}else{if !matches!(mode.as_str(),"AUTO"|"SEND"|"QUEUE"|"STEER")||(*queue_requested&&mode!="QUEUE"){return Err("REPLY_INPUT_INVALID".into());}chat_context(core,thread_id,*generation)?;}
   if let Some(sequence)=source_sequence{
    let invalid=||"ASSISTANT_ARGUMENTS_INVALID: SEND_CHAT.sourceSequence must be an existing positive notification sequence for this exact thread; omit it or use null for a new conversation or a direct message. It is not generation, turnId or a message index. Read starling_read_chat.sendContext before preparing again.".to_string();
    if *sequence<=0{return Err(invalid());}
    match core.store.codex_watch_event(*sequence){Ok(event) if event.thread_id==*thread_id=>{},Ok(_)=>return Err(invalid()),Err(e) if e=="WATCH_EVENT_NOT_FOUND"=>return Err(invalid()),Err(e)=>return Err(e)}
   }
  },
  Operation::RecoverUnknownChat{thread_id,reply_id,generation}=>{crate::watch_chat::recovery_original(core,thread_id,reply_id,*generation)?;},
  Operation::AcknowledgeUnknownChat{thread_id,reply_id,generation}=>{if thread_id.starts_with("pi:"){let task=core.store.pi_task(thread_id)?;if task.generation!=*generation||core.store.pi_command_receipt(&task.id,reply_id)?.status!="UNKNOWN"{return Err("PI_UNKNOWN_RECEIPT_REQUIRED".into());}return Ok(());}chat_context(core,thread_id,*generation)?;let r=core.store.watch_reply(reply_id)?.ok_or("REPLY_NOT_FOUND")?;if r.thread_id!=*thread_id||r.status!="UNKNOWN"{return Err("ASSISTANT_UNKNOWN_RECEIPT_REQUIRED".into());}},
  Operation::RemoveWatchItem{kind,id,generation,removed}=>{if kind=="WATCH"{let expected=generation.ok_or("ASSISTANT_WATCH_GENERATION_REQUIRED")?;if *removed{watch(core,id,expected)?;}else if core.store.registered_codex_watch(id)?.generation!=expected{return Err("REPLY_TARGET_CHANGED_REFRESH".into());}}else if kind=="EVENT"{core.store.codex_watch_event(id.parse().map_err(|_|"WATCH_SEQUENCE_INVALID")?)?;}else{return Err("WATCH_REMOVAL_INVALID".into());}},
  Operation::MarkNotificationRead{sequence}=>{core.store.codex_watch_event(*sequence)?;},
  Operation::DismissChatQuestion{thread_id,generation,request_id,revision}=>{crate::conversation_control::validate_optional_dismissal(core,thread_id,*generation,request_id,*revision)?;},
  Operation::RespondChat{thread_id,request_id,input}=>{crate::watch_chat::assistant_response_command(core,thread_id,request_id,input)?;},
  Operation::EnableWatch{thread_id,pi_access,management}=>{if let Some(m)=management {if pi_access.is_some(){return Err("MANAGEMENT_JOIN_ACCESS_CHANGE_UNSUPPORTED".into());}return validate_management_join(core,thread_id,m);}if thread_id.trim().is_empty()||thread_id.len()>256{return Err("ASSISTANT_ARGUMENTS_INVALID".into());}if let Some(access)=pi_access{if !thread_id.starts_with("pi:"){return Err("PI_ACCESS_REQUIRES_PI_TASK".into());}crate::pi::application::validate_access_change(core,thread_id,access)?;}},
  Operation::StopChat{thread_id,..}=>if thread_id.trim().is_empty()||thread_id.len()>256{return Err("ASSISTANT_ARGUMENTS_INVALID".into());},
 }Ok(())
}
pub(crate) fn execute(core:&RouterCore,aid:&str,op:Operation)->Result<Value,String>{
 match op{
  Operation::CreateChat{provider,directory,label,model,effort,service_tier,pi}=>{
   if provider!="PI"{core.store.require_watch_capacity()?;}
   if provider=="PI"{return crate::pi::application::create(core,aid,&directory,label.as_deref().unwrap_or("新 Pi 对话"),pi.ok_or("PI_CREATE_INPUT_REQUIRED")?);}
   if let Some(agent)=router_core::acp::by_id(&provider){let mut result=crate::antigravity::create_empty_for(core,agent,aid,&directory,model.as_deref(),effort.as_deref(),label.as_deref(),true)?;result["nextAction"]=json!("SEND_CHAT");result["nextActionInput"]=json!({"threadId":result["threadId"],"generation":result["watch"]["generation"],"mode":"AUTO","sourceSequence":null,"expectedTurnId":null});return Ok(result);}
   let directory=create_directory(&directory)?;
   let requested=crate::codex::creation::Settings{model,effort,service_tier};
   let mut slot=core.store.reserve_watch_slot()?;
   let created=core.start_configured_codex_thread(&directory,&requested)?;
   let id=created.pointer("/thread/id").and_then(Value::as_str).filter(|v|uuid::Uuid::parse_str(v).is_ok()).ok_or("ASSISTANT_CREATE_IDENTITY_INVALID_CHECK_RECEIPT")?;
   let settings=crate::codex::creation::effective(&created);
   // Checkpoint even a mismatched effective setting before any later failure.
   core.store.checkpoint_assistant_created_chat(aid,&json!({"provider":"CODEX","threadId":id,"directory":directory,"settings":settings,"requestedSettings":requested.requested(),"firstMessageSent":false,"registration":"PENDING","automaticRetry":false}))?;
   crate::codex::creation::verify(&created,&requested)?;
   core.store.enable_codex_watch_with_slot(id,label.as_deref().or(created.pointer("/thread/name").and_then(Value::as_str)).unwrap_or("新 Codex 对话"),&directory,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()},&mut slot)?;
   let w=core.store.send_chat_context(id)?;
   let next_action_input=json!({"threadId":id,"generation":w.generation,"mode":"AUTO","sourceSequence":null,"expectedTurnId":null});
   Ok(json!({"provider":"CODEX","threadId":id,"directory":directory,"settings":settings,"requestedSettings":requested.requested(),"settingsVerification":if ["model","reasoningEffort","serviceTier"].iter().all(|key|created.get(*key).is_some()){"NATIVE_THREAD_START_RESPONSE"}else{"PARTIAL_NATIVE_RESPONSE"},"watch":w,"firstMessageSent":false,"durability":"SESSION_ONLY_UNTIL_FIRST_TURN","nextAction":"SEND_CHAT","nextActionInput":next_action_input,"nextActionRequiredFields":["text"],"automaticRetry":false}))
  },
  Operation::CreateBridge{name}=>Ok(json!({"workstreamId":crate::role_bridge::create(core,&name)?})),
  Operation::RenameBridge{workstream_id,name,..}=>serde_json::to_value(core.store.rename_workstream(&workstream_id,&name)?).map_err(|_|"ASSISTANT_RESPONSE_UNAVAILABLE".into()),
  Operation::BindBridge{workstream_id,binding_revision,decision,execution}=>serde_json::to_value(crate::role_bridge::bind(core,&workstream_id,binding_revision,decision,execution)?).map_err(|_|"ASSISTANT_RESPONSE_UNAVAILABLE".into()),
  Operation::BridgeLifecycle{workstream_id,lifecycle,..}=>serde_json::to_value(if lifecycle=="TRASHED"{core.store.trash_workstream(&workstream_id)?}else{core.store.restore_workstream(&workstream_id)?}).map_err(|_|"ASSISTANT_RESPONSE_UNAVAILABLE".into()),
  Operation::PinBridge{workstream_id,pinned,..}=>{core.store.set_workstream_pinned(&workstream_id,pinned)?;Ok(json!({"ok":true}))},
  Operation::EnableWatch{thread_id,pi_access,management}=>{if let Some(m)=management {if pi_access.is_some(){return Err("MANAGEMENT_JOIN_ACCESS_CHANGE_UNSUPPORTED".into());}validate_management_join(core,&thread_id,&m)?;return core.store.add_assistant_created_management_executor(aid,&m.zone_id,m.revision,&m.manager_id,&thread_id,m.generation);}if thread_id.starts_with("pi:"){return crate::pi::application::restore_managed(core,aid,&thread_id,pi_access);}if pi_access.is_some(){return Err("PI_ACCESS_REQUIRES_PI_TASK".into());}crate::codex_watch::enable(core,&thread_id)?;Ok(json!({"ok":true}))},
  Operation::PauseWatch{thread_id,..}=>{core.store.pause_codex_watch(&thread_id)?;Ok(json!({"ok":true}))},
  Operation::RemoveWatchItem{kind,id,removed,..}=>{core.store.set_watch_item_removed(&kind,&id,removed)?;Ok(json!({"ok":true}))},
  Operation::MarkNotificationRead{sequence}=>{core.store.mark_codex_watch_event_seen(sequence)?;Ok(json!({"ok":true}))},
  Operation::SendChat{thread_id,generation,source_sequence,expected_turn_id,mode,queue_requested,text,options}=>{
   if crate::antigravity::owns(&thread_id){return crate::antigravity::send_with_turn(core,&thread_id,aid,generation,&mode,expected_turn_id,text,options,true);}
   if thread_id.starts_with("pi:"){return crate::pi::application::send(core,&thread_id,aid,generation,&mode,queue_requested,text,&options);}
   if thread_id.starts_with(router_core::store::claude_manual::PREFIX){return crate::assistant_claude::send(core,aid,thread_id,generation,source_sequence,mode,queue_requested,expected_turn_id,text,options);}
   let (mode,expected_turn_id)=if matches!(mode.as_str(),"SEND"|"STEER")||(mode=="QUEUE"&&queue_requested){(mode,expected_turn_id)}else{
    crate::watch_chat::automatic_reply_target(core,&thread_id,generation,expected_turn_id)?
   };
   crate::watch_chat::command(core,crate::watch_chat::ChatCommand::Send{thread_id,id:aid.into(),generation,source_sequence,expected_turn_id,mode,queue_requested,text,options})
  },
  Operation::PauseGoal{target,expected_goal_fingerprint}=>{let r=crate::goal_control::apply(core,aid,crate::goal_control::GoalInput{target,expected_goal_fingerprint},"PAUSE_GOAL",false)?;if r.status!="APPLIED"{return Err("GOAL_CONTROL_UNCERTAIN_CHECK_RECEIPT".into());}serde_json::to_value(r).map_err(|_|"ASSISTANT_RESPONSE_UNAVAILABLE".into())},
  Operation::ResumeGoal{target,expected_goal_fingerprint}=>{let owner=core.store.assistant_action_has_owner_answer(aid)?;let r=crate::goal_control::apply(core,aid,crate::goal_control::GoalInput{target,expected_goal_fingerprint},"RESUME_GOAL",owner)?;if r.status!="APPLIED"{return Err("GOAL_CONTROL_UNCERTAIN_CHECK_RECEIPT".into());}serde_json::to_value(r).map_err(|_|"ASSISTANT_RESPONSE_UNAVAILABLE".into())},
  Operation::StopChat{thread_id,turn_id}=>{if thread_id.starts_with("pi:"){crate::pi::application::stop(core,&thread_id,aid,&turn_id)}else{crate::watch_chat::command(core,crate::watch_chat::ChatCommand::Stop{thread_id,turn_id})}},
  Operation::RespondChat{thread_id,request_id,input}=>{let command=crate::watch_chat::assistant_response_command(core,&thread_id,&request_id,&input)?;crate::watch_chat::command(core,command)},
  Operation::RecoverUnknownChat{thread_id,reply_id,generation}=>crate::watch_chat::recover_unknown(core,aid,&thread_id,&reply_id,generation),
  Operation::DismissChatQuestion{thread_id,generation,request_id,revision}=>crate::conversation_control::dismiss_optional(core,&thread_id,generation,&request_id,revision),
  Operation::AcknowledgeUnknownChat{thread_id,reply_id,..}=>crate::watch_chat::command(core,crate::watch_chat::ChatCommand::AcknowledgeUnknown{thread_id,id:reply_id,confirmed:true}),
 }
}

#[cfg(test)] mod maintenance_tests {
 use super::*;
 #[test]fn full_watch_capacity_blocks_preparation_and_execution_before_native_creation(){
  let d=tempfile::tempdir().unwrap();let store=std::sync::Arc::new(router_core::store::RouterStore::open_at(d.path().join("db")).unwrap());let cwd=d.path().to_string_lossy().into_owned();
  for i in 0..router_core::store::codex_watch::MAX_ACTIVE_WATCHES{store.enable_codex_watch(&format!("capacity-{i}"),"fixture",&cwd,&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();}
  let core=RouterCore{store,session:std::sync::Arc::new(std::sync::Mutex::new(Default::default()))};let operation=||decode("CREATE_CHAT",json!({"provider":"CODEX","directory":cwd})).unwrap();
  assert_eq!(validate(&core,&operation()).unwrap_err(),"WATCH_LIMIT_REACHED");assert_eq!(execute(&core,"not-admitted",operation()).unwrap_err(),"WATCH_LIMIT_REACHED");assert!(core.session.lock().unwrap().adapter.is_none());
 }
 #[test] fn optional_close_works_with_cached_operation_enum_and_rejects_answers() {
  let good=json!({"threadId":"exact","requestId":"q","input":{"generation":1,"revision":2,"closeOptional":true}});
  assert!(matches!(decode("RESPOND_CHAT",good.clone()).unwrap(),Operation::DismissChatQuestion{generation:1,revision:2,..}));
  for key in ["answers","decision"] {let mut v=good.clone();v["input"][key]=json!({"q":"invented"});assert!(decode("RESPOND_CHAT",v).is_err());}
  let mut v=good;v["input"]["closeOptional"]=json!(false);assert!(decode("RESPOND_CHAT",v).is_err());
 }
 #[test] fn explicit_send_keeps_idle_only_semantics_and_never_resolves_auto() {
  let mut input:router_core::store::assistant_actions::ActionInput=serde_json::from_value(json!({"requestId":"fixture","operation":"SEND_CHAT","input":{"threadId":"exact","generation":1,"mode":"SEND","text":"continue fixture"}})).unwrap();
  normalize(&mut input).unwrap();assert_eq!(input.input["mode"],"SEND");
  let d=tempfile::tempdir().unwrap();let store=std::sync::Arc::new(router_core::store::RouterStore::open_at(d.path().join("db")).unwrap());
  store.enable_codex_watch("exact","isolated",&d.path().to_string_lossy(),&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
  let core=RouterCore{store,session:std::sync::Arc::new(std::sync::Mutex::new(Default::default()))};let id=uuid::Uuid::new_v4().to_string();
  assert!(execute(&core,&id,decode("SEND_CHAT",input.input).unwrap()).is_err());
  assert_eq!(core.store.watch_reply(&id).unwrap().unwrap().mode,"SEND");
 }
}
