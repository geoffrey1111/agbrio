//! Focus findings use the existing Host clock, owner configuration and reply receipts.
use super::*;
#[path="repeat_policy.rs"]mod repeat_policy;
pub(super) const MESSAGE:&str="Starling 主攻巡检：仅在发现异常时给当前区 PM 发状态清单；不改链路、Goal 或执行线。";
const KIND:&str="CHAIN_FOCUS_PATROL";
#[derive(Clone,Default,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct ChainState{
 #[serde(default)]active:BTreeMap<String,i64>,
 #[serde(default)]notified:BTreeMap<String,String>,
 #[serde(default)]subjects:BTreeMap<String,Value>,
 #[serde(default)]plans:Vec<Plan>,
 #[serde(default)]read_errors:Vec<Value>,
 #[serde(default)]rounds:BTreeMap<String,u32>,
 #[serde(default)]idle_since:Option<i64>,
 #[serde(default)]idle_work:String,
}
impl ChainState{pub(super) fn reset_notified(&mut self){self.notified.clear();self.rounds.clear();}
 pub(super) fn empty(&self)->bool{self.active.is_empty()&&self.plans.is_empty()&&self.read_errors.is_empty()}}
#[derive(Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Plan{id:String,zone_id:String,target:String,generation:i64,config_hash:String,text:String,keys:Vec<String>,source_threads:Vec<String>,attempts:u32,created_at:i64}
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub(super) struct Report{schema_version:u32,checked_at:i64,findings:Vec<Value>,read_errors:Vec<Value>,#[serde(default)]truncated:bool,#[serde(default)]focus_work:Option<Value>}
fn hash(v:&impl Serialize)->String{format!("{:x}",Sha256::digest(serde_json::to_vec(v).unwrap_or_default()))}
fn native_id(v:&str)->bool{uuid::Uuid::parse_str(v.strip_prefix(crate::antigravity::PREFIX).unwrap_or(v)).is_ok()}
fn safe(v:&str)->bool{!v.is_empty()&&v.len()<=128&&v.bytes().all(|c|c.is_ascii_alphanumeric()||b"_-:.".contains(&c))}
fn identity(v:&Value)->String{hash(&json!([v["itemId"],v["threadId"],v["zoneId"],v["managerId"],v["kind"],v["seq"],v["at"],v["idleSince"],v["goalIds"],v["goalStatus"],v["window"]]))}
// Share the existing node-reminder identity: either producer may win the durable
// claim, but neither may offer the same checkpoint a second time.
fn node_id(v:&Value)->Option<String>{
 if v["kind"]!="NODE_DUE"{return None}
 let node=router_core::progress_nodes::DueNode{id:v["itemId"].as_str()?.into(),name:"patrol".into(),seq:u32::try_from(v["seq"].as_u64()?).ok()?,at:v["at"].as_str()?.into(),expect:"核对节点".into(),pm:v["managerId"].as_str()?.into(),executor:None,state:"doing".into(),budget:None};if node.seq==0||node.due_at().is_err(){return None}Some(node.request_id())
}
fn description(v:&Value)->&'static str{match v["kind"].as_str().unwrap_or(""){"NODE_DUE"=>"主攻节点到点，尚未记 hit/miss","FOCUS_IDLE"=>"主攻执行线空闲超过30分钟且未记等待","GOAL_MISSING"=>"doing 执行线缺少 Goal","GOAL_BLOCKED"=>"doing 执行线的 Goal 为 blocked","GOAL_MISMATCH"=>"Goal 编号与 doing 件不符","GOAL_INACTIVE"=>"doing 执行线的 Goal 未 active","UNITY_WINDOW_UNUSED"=>"主攻件在等 Unity 窗口，但全机 Unity 为0",_=>""}}
fn route<'a>(zones:&'a Value,zone:&str,target:&str)->Result<&'a Value,String>{
 zones["zones"].as_array().and_then(|zs|zs.iter().find(|z|z["id"]==zone&&z["managerId"]==target&&matches!(z["manager"]["provider"].as_str(),Some("CODEX"|"ANTIGRAVITY")))).ok_or("PATROL_CHAIN_ROUTE_CHANGED_NOT_SENT".into())
}
fn validate(report:&Report,zones:&Value,c:&Config,at:i64)->Result<(),String>{
 if report.schema_version!=1||report.findings.len()>64||report.read_errors.len()>32||report.checked_at>at+60_000||at-report.checked_at>120_000{return Err("PATROL_CHAIN_REPORT_INVALID".into())}
 for f in &report.findings{
  let zone=f["zoneId"].as_str().ok_or("PATROL_CHAIN_REPORT_INVALID")?;let target=f["managerId"].as_str().ok_or("PATROL_CHAIN_REPORT_INVALID")?;
  if !c.zone_ids.iter().any(|z|z==zone)||!native_id(target)||!safe(f["itemId"].as_str().unwrap_or(""))||description(f).is_empty(){return Err("PATROL_CHAIN_REPORT_INVALID".into())}
  let z=route(zones,zone,target)?;if f["kind"]=="NODE_DUE"&&node_id(f).is_none(){return Err("PATROL_CHAIN_NODE_INVALID".into())}
  if let Some(thread)=f["threadId"].as_str(){if !z["members"].as_array().is_some_and(|ms|ms.iter().any(|m|m["threadId"]==thread||m["conversation"]["threadId"]==thread)){return Err("PATROL_CHAIN_SOURCE_MOVED".into())}}
  if f["goalIds"].as_array().is_some_and(|ids|ids.len()>8||ids.iter().any(|id|!id.as_str().is_some_and(safe))){return Err("PATROL_CHAIN_REPORT_INVALID".into())}
 }
 if let Some(work)=&report.focus_work{if work["complete"]==true && !work["items"].as_array().is_some_and(|items|items.len()<=64&&items.iter().all(|i|i["itemId"].as_str().is_some_and(safe)&&matches!(i["state"].as_str(),Some("doing"|"todo"|"sent")))){return Err("PATROL_FOCUS_WORK_INVALID".into())}}
 Ok(())
}
fn running_observation(core:&RouterCore,c:&Config,at:i64)->Result<(bool,usize),String>{
 Ok(running_from_zones(&core.store.management_zones()?,c,at))
}
fn running_from_zones(zones:&Value,c:&Config,at:i64)->(bool,usize){
 let mut count=0;let mut complete=true;let mut seats=0;
 for zone in zones["zones"].as_array().into_iter().flatten().filter(|z|c.zone_ids.iter().any(|id|z["id"]==*id)){
  seats+=1;
  for conversation in std::iter::once(&zone["manager"]).chain(zone["members"].as_array().into_iter().flatten().map(|m|&m["conversation"])){
   if conversation["state"]=="RUNNING"{count+=1;}
   if conversation["available"]!=true||!matches!(conversation["state"].as_str(),Some("RUNNING"|"RESULT_READY"|"IDLE"|"INTERRUPTED"|"FAILED"))||!conversation["checkedAt"].as_i64().is_some_and(|t|t<=at+60_000&&at-t<=120_000){complete=false;}
  }
 }
 (complete&&seats==c.zone_ids.len(),count)
}
// Unrelated PM/build activity cannot hide stopped primary executors.
fn running_from_focus(zones:&Value,c:&Config,work:&Value,at:i64)->(bool,usize){
 let Some(items)=work["items"].as_array()else{return (false,0)};
 let ids:HashSet<&str>=items.iter().filter(|i|i["state"]=="doing").filter_map(|i|i["threadId"].as_str()).collect();
 if ids.is_empty(){return running_from_zones(zones,c,at)}
 let mut seen=HashSet::new();let mut running=0;let mut complete=true;
 for z in zones["zones"].as_array().into_iter().flatten().filter(|z|c.zone_ids.iter().any(|id|z["id"]==*id)){
  for m in z["members"].as_array().into_iter().flatten(){
   let Some(id)=m["threadId"].as_str().or_else(||m["conversation"]["threadId"].as_str())else{continue};if !ids.contains(id){continue}
   seen.insert(id);let v=&m["conversation"];
   if v["state"]=="RUNNING"{running+=1;}
   if v["available"]!=true||!matches!(v["state"].as_str(),Some("RUNNING"|"RESULT_READY"|"IDLE"|"INTERRUPTED"|"FAILED"))||!v["checkedAt"].as_i64().is_some_and(|t|t<=at+60_000&&at-t<=120_000){complete=false;}
  }
 }
 (complete&&seen.len()==ids.len(),running)
}
pub(super) fn read(c:&Config)->Result<Report,String>{
 let cli=std::path::Path::new(c.chain_root.as_deref().ok_or("PATROL_CHAIN_ROOT_REQUIRED")?).join("chain.mjs");
 let v=crate::chain_autosync::invoke_adapter(json!({"queryPatrol":true,"config":{"cli":cli,"zoneIds":c.zone_ids}}).to_string())?;
 serde_json::from_value(v).map_err(|_|"PATROL_CHAIN_READ_FAILED".into())
}
fn render(rows:&[Value],at:i64)->String{
 let mut text=format!("Starling 主攻巡检（截至 {}，仅状态清单，请先复核当前链路）：",chrono::DateTime::<chrono::Utc>::from_timestamp_millis(at).unwrap_or_default().to_rfc3339());
 for row in rows{
  text.push_str(&format!("\n- [{}] {}；执行线 {}",row["itemId"].as_str().unwrap_or("?"),description(row),row["threadId"].as_str().unwrap_or("未挂执行线")));
  if let Some(seq)=row["seq"].as_u64(){text.push_str(&format!("；节点 #{seq} {}",row["at"].as_str().unwrap_or("")));}
  if let Some(ids)=row["goalIds"].as_array(){text.push_str(&format!("；Goal 编号 {}",ids.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(",")));}
 }
 text.push_str("\n请由区 PM 核对并处理或上报；本巡检未给执行线派活，未修改任何件或 Goal。");text
}
fn alert(core:&RouterCore,p:&Plan,at:i64,status:&str)->Result<(),String>{
 let key=format!("focus-undelivered-v2:{}:{status}",p.id);
 let first=core.store.patrol_alert_once(&key,at,&json!({"at":at,"kind":"CHAIN_PATROL_UNDELIVERED","receiverId":p.target,"zoneId":p.zone_id,"replyId":p.id,"status":status,"line":format!("主攻巡检未确认送达区 PM {}：{}；请查原回执 {}，UNKNOWN 不重发。",p.target,status,p.id),"retryPolicy":"BOUNDED_STATUS_ROUNDS_UNKNOWN_NO_RESEND","automaticRetry":false}))?;
 // A Claude digest entry lapses after two minutes when that manager is offline or
 // already had its hourly digest. While the finding persists, offer it again;
 // once the digest is claimed, record that instead and never repeat it.
 let waiting=!first&&core.store.patrol_alert_delivery_state(&key)?.as_deref()==Some("CLAUDE_DIGEST_PENDING");
 if (first||waiting) && status!="NEVER_ADMITTED" && at-p.created_at>=30*MINUTE{
  let delivery=(||->Result<String,String>{
   let (_,value)=core.store.production_monitor_read()?;let config:crate::production_monitor::Config=serde_json::from_value(value).map_err(|_|"PATROL_ESCALATION_CONFIG_UNAVAILABLE")?;
   let target=crate::production_monitor::resolve_escalation_target(core,&config).0;
   let request=crate::production_monitor::notify(core,&config,&key,&target,format!("Starling 主攻巡检需总管理核对：{status}。原消息不重发。\n{}",p.text),at)?;
   Ok(core.store.production_monitor_event(&request)?.and_then(|e|e["state"].as_str().map(str::to_owned)).unwrap_or("ESCALATION_UNCONFIRMED".into()))
  })();
  core.store.patrol_alert_delivery(&key,delivery.as_deref().unwrap_or("ESCALATION_UNAVAILABLE_SEE_PATROL_STATUS"))?;
 }Ok(())
}
pub(super) fn evaluate(core:&RouterCore,at:i64,read:&impl Fn(&Config)->Result<Report,String>,send:&impl Fn(&Plan)->Result<Value,String>)->Result<(),String>{
 let focus=std::cell::RefCell::new(None);
 evaluate_observed(core,at,&|c|{let r=read(c)?;*focus.borrow_mut()=r.focus_work.clone();Ok(r)},send,&|c|{
  if let Some(work)=focus.borrow().as_ref().filter(|v|v["complete"]==true){
   return Ok(running_from_focus(&core.store.management_zones()?,c,work,at));
  }
  running_observation(core,c,at)
 })
}
fn evaluate_observed(core:&RouterCore,at:i64,read:&impl Fn(&Config)->Result<Report,String>,send:&impl Fn(&Plan)->Result<Value,String>,observe:&impl Fn(&Config)->Result<(bool,usize),String>)->Result<(),String>{
 let(rev,mut d)=load(core)?;if !d.enabled{return Ok(())}let c=d.config.clone().ok_or("PATROL_CONFIG_REQUIRED")?;if c.chain_root.is_none(){return Ok(())}
 if d.state.last_check_at>0&&at-d.state.last_check_at<i64::from(c.interval_minutes)*MINUTE{return Ok(())}
 let report=match read(&c).and_then(|r|{validate(&r,&core.store.management_zones()?,&c,at)?;Ok(r)}){Ok(r)=>r,Err(code)=>{
  d.state.last_check_at=at;d.state.chain.read_errors=vec![json!({"reason":code})];save(core,rev,&d,Some(json!({"at":at,"mode":"CHAIN_FOCUS","decision":"读取失败","errorCode":code})))?;return Ok(())
 }};
 let (observed,running)=observe(&c)?;
 let zones=core.store.management_zones()?;
 let scoped:HashSet<String>=zones["zones"].as_array().into_iter().flatten().filter(|z|c.zone_ids.iter().any(|id|z["id"]==*id)).flat_map(|z|std::iter::once(z["managerId"].as_str()).chain(z["members"].as_array().into_iter().flatten().map(|m|m["threadId"].as_str())).flatten().map(str::to_owned)).collect();
 let has_work=report.focus_work.as_ref().is_some_and(|v|v["complete"]==true&&v["items"].as_array().is_some_and(|a|a.iter().any(|i|i["threadId"].is_null()||i["threadId"].as_str().is_some_and(|id|scoped.contains(id)))));
 // Goal read failures cannot turn fresh native zero-running evidence into a
 // permanent silence. The independent focus model must still be complete.
 let idle_complete=observed&&!report.truncated;
 let work_identity=report.focus_work.as_ref().map(hash).unwrap_or_default();
 if idle_complete&&running==0&&has_work{
  if d.state.chain.idle_work!=work_identity{d.state.chain.idle_since=Some(at);d.state.chain.idle_work=work_identity;}
  d.state.chain.idle_since.get_or_insert(at);
 }else{d.state.chain.idle_since=None;d.state.chain.idle_work.clear();}
 // A matching current doing finding already observed for an hour is evidence
 // of aged work. Do not restart its clock just because zero-running is new.
 // Legacy ready-work timestamps are not inferred from assignment or titles.
 let established_due=if idle_complete&&running==0&&has_work{
  report.findings.iter().filter_map(|finding|{
   let exact=report.focus_work.as_ref().and_then(|v|v["items"].as_array()).is_some_and(|items|items.iter().any(|item|item["state"]=="doing"&&item["itemId"]==finding["itemId"]&&item["threadId"]==finding["threadId"]&&item["threadId"].as_str().is_some_and(|id|scoped.contains(id))));
   repeat_policy::established_work_since(d.state.chain.active.get(&identity(finding)).copied(),at,exact)
  }).min()
 }else{None};
 let idle_due=established_due.or_else(||d.state.chain.idle_since.filter(|since|repeat_policy::idle_escalation(at-*since,idle_complete,running,has_work)));
 let cfg_hash=hash(&c);let state=&mut d.state.chain;state.read_errors=report.read_errors.clone();if report.truncated{state.read_errors.push(json!({"reason":"PATROL_REPORT_TRUNCATED"}));}
 let current:HashSet<_>=report.findings.iter().map(identity).collect();
 // A failed or truncated observation cannot prove that an old finding resolved.
 let retained:HashSet<_>=state.active.keys().filter(|k|current.contains(*k)||report.truncated||report.read_errors.iter().any(|e|{
  let subject=state.subjects.get(*k);if e["itemId"].is_null()&&e["threadId"].is_null(){return true}subject.is_some_and(|s|(!e["itemId"].is_null()&&e["itemId"]==s["itemId"])||(!e["threadId"].is_null()&&e["threadId"]==s["threadId"]))
 })).cloned().collect();
 state.active.retain(|k,_|retained.contains(k));state.notified.retain(|k,_|retained.contains(k));state.subjects.retain(|k,_|retained.contains(k));state.rounds.retain(|k,_|retained.contains(k));
 let mut groups:BTreeMap<(String,String,String),Vec<Value>>=BTreeMap::new();
 for finding in report.findings{
  let key=identity(&finding);state.subjects.insert(key.clone(),json!({"itemId":finding["itemId"],"threadId":finding["threadId"]}));state.active.entry(key.clone()).or_insert(at);
  let previous=state.notified.get(&key).map(|id|core.store.watch_reply(id)).transpose()?.flatten();
  let rounds=state.rounds.get(&key).copied().unwrap_or(if state.notified.contains_key(&key){1}else{0});
  let status=previous.as_ref().map(|r|r.status.as_str()).or(if rounds>0{Some("UNKNOWN")}else{None});
  if repeat_policy::next_round(state.active[&key],at,i64::from(c.interval_minutes)*MINUTE,rounds,status){groups.entry((finding["zoneId"].as_str().unwrap().into(),finding["managerId"].as_str().unwrap().into(),node_id(&finding).unwrap_or_default())).or_default().push(finding);}
 }
 for((zone,target,node),rows)in groups{
  let context=match core.store.codex_chat_context(&target){Ok(w)if w.enabled=>w,_=>{state.read_errors.push(json!({"reason":"PATROL_PM_UNAVAILABLE","managerId":target}));continue;}};
  let keys:Vec<_>=rows.iter().map(identity).collect();let episodes:Vec<_>=keys.iter().map(|k|(k,state.active[k],state.rounds.get(k).copied().unwrap_or(if state.notified.contains_key(k){1}else{0}))).collect();let first=keys.iter().all(|k|!state.notified.contains_key(k));let digest=Sha256::digest(serde_json::to_vec(&json!([cfg_hash,zone,target,episodes])).unwrap());let mut bytes=[0;16];bytes.copy_from_slice(&digest[..16]);bytes[6]=(bytes[6]&15)|64;bytes[8]=(bytes[8]&63)|128;let id=if node.is_empty()||!first{uuid::Uuid::from_bytes(bytes).to_string()}else{node};
  for key in &keys{let round=state.rounds.get(key).copied().unwrap_or(if state.notified.contains_key(key){1}else{0})+1;state.rounds.insert(key.clone(),round);state.notified.insert(key.clone(),id.clone());}
  state.plans.push(Plan{id,zone_id:zone,target,generation:context.generation,config_hash:cfg_hash.clone(),text:format!("{}{}",if rows[0]["kind"]=="NODE_DUE"{"【节点到点】"}else{""},render(&rows,report.checked_at)),keys,source_threads:rows.iter().filter_map(|v|v["threadId"].as_str().map(str::to_owned)).collect(),attempts:0,created_at:at});
 }
 // Retain outstanding/uncertain plans; old receipts always remain in their store journals.
 if state.plans.len()>128{state.plans.retain(|p|p.attempts==0||core.store.watch_reply(&p.id).ok().flatten().is_some_and(|r|matches!(r.status.as_str(),"QUEUED"|"SENDING"|"UNKNOWN")));}
 d.state.last_check_at=at;
 let audit=json!({"at":at,"mode":"CHAIN_FOCUS","decision":if !d.state.chain.read_errors.is_empty(){"部分读取失败"}else if current.is_empty(){"不动"}else{"发现异常"},"findingCount":current.len(),"readErrors":d.state.chain.read_errors});
 let mut rev=save(core,rev,&d,Some(audit))?;
 if let Some(since)=idle_due{
  let digest=Sha256::digest(format!("all-idle:{}:{since}",cfg_hash));let mut bytes=[0u8;16];bytes.copy_from_slice(&digest[..16]);
  let p=Plan{id:uuid::Uuid::from_bytes(bytes).to_string(),zone_id:c.zone_ids.first().cloned().unwrap_or_default(),target:c.root_thread_id.clone(),generation:0,config_hash:cfg_hash.clone(),text:if established_due.is_some(){"配置区域当前无人运行，当前主攻在做项已有至少60分钟同身份异常观测证据。请总管理立即复核当前链路并推进；本提醒未改件、Goal或配置。".into()}else{"配置区域连续至少60分钟无人运行，主攻仍有在做或依赖已满足的可领事项。请总管理立即复核当前链路并推进；本提醒未改件、Goal或配置。".into()},keys:vec![],source_threads:vec![],attempts:0,created_at:since};
  alert(core,&p,at,"ALL_AREAS_IDLE_OVER_60_MINUTES")?;
 }
 for i in 0..d.state.chain.plans.len(){
  let p=d.state.chain.plans[i].clone();
  if p.config_hash!=cfg_hash||!p.keys.iter().all(|k|current.contains(k)){continue;}
  if let Some(r)=core.store.watch_reply(&p.id)?{if matches!(r.status.as_str(),"UNKNOWN"|"FAILED"|"CANCELLED"){alert(core,&p,at,&r.status)?;}continue;}
  if p.config_hash!=cfg_hash||!p.keys.iter().all(|k|current.contains(k)){continue;}
  if p.attempts>=2{alert(core,&p,at,"NEVER_ADMITTED_RETRY_EXHAUSTED")?;continue;}
  if core.store.production_monitor_event(&p.id)?.is_some_and(|e|e["state"]!="NEVER_ADMITTED"){alert(core,&p,at,"ORIGINAL_RECEIPT_UNAVAILABLE_NO_RESEND")?;continue;}
  d.state.chain.plans[i].attempts+=1;rev=save(core,rev,&d,None)?;
  let event=json!({"id":p.id,"kind":KIND,"target":p.target,"zoneId":p.zone_id,"generation":p.generation,"configHash":p.config_hash,"sourceThreads":p.source_threads,"text":p.text,"state":"NEVER_ADMITTED","createdAt":p.created_at});
  if core.store.production_monitor_event(&p.id)?.is_none()&&!core.store.production_monitor_claim(&p.id,&event)?{continue;}
  let result=send(&p);let receipt=core.store.watch_reply(&p.id)?;
  let mut event=event;event["state"]=json!(receipt.as_ref().map(|r|r.status.as_str()).unwrap_or("NEVER_ADMITTED"));event["lastError"]=json!(result.as_ref().err());core.store.production_monitor_record(&p.id,&event)?;
  if result.is_err()||receipt.is_none(){alert(core,&p,at,if receipt.is_some(){"ADMITTED_UNCONFIRMED"}else{"NEVER_ADMITTED"})?;}
 }
 Ok(())
}
pub(super) fn send(core:&RouterCore,p:&Plan)->Result<Value,String>{
 let context=core.store.codex_chat_context(&p.target)?;if context.generation!=p.generation||!context.enabled{return Err("PATROL_PM_CHANGED_NOT_SENT".into())}
 if core.store.watch_failure_breaker_tripped(&p.target)?{return Err("PATROL_PM_FAILURE_BREAKER".into())}
 let view=if p.target.starts_with(crate::antigravity::PREFIX){crate::antigravity::state(core,&p.target)?}else{crate::watch_chat::read_value(core,&p.target)?};
 if view["externalBusy"]!=true&&view["ownedTurnId"].is_null()&&view["watch"]["snapshot"]["text"].as_str().is_some_and(|s|s.lines().next().is_some_and(|l|l.starts_with("【停：等用户】")||l.starts_with("【停：等决策】"))){return Err("PATROL_PM_STOPPED_NOT_SENT".into())}
 crate::watch_chat::command(core,crate::watch_chat::ChatCommand::Send{thread_id:p.target.clone(),id:p.id.clone(),generation:p.generation,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),queue_requested:true,text:p.text.clone(),options:Default::default()})
}
pub(super) fn guard(core:&RouterCore,r:&router_core::store::watch_reply::WatchReply)->Result<(),String>{
 let Some(e)=core.store.production_monitor_event(&r.id)? else{return Ok(())};if e["kind"]!=KIND{return Ok(())}
 let(_,d)=load(core)?;let c=d.config.ok_or("PATROL_CONFIG_REQUIRED")?;
 if !d.enabled||c.chain_root.is_none()||e["configHash"]!=hash(&c)||e["target"]!=r.thread_id||e["generation"]!=r.generation||e["text"]!=r.text||!matches!(r.mode.as_str(),"QUEUE"|"SEND"){return Err("PATROL_CHAIN_POLICY_CHANGED_NOT_SENT".into())}
 let watch=core.store.codex_chat_context(&r.thread_id)?;if watch.generation!=r.generation||!watch.enabled||stop_line(&watch.snapshot.text){return Err("PATROL_PM_STOPPED_OR_CHANGED_NOT_SENT".into())}
 let zones=core.store.management_zones()?;let z=route(&zones,e["zoneId"].as_str().ok_or("PATROL_CHAIN_ROUTE_INVALID")?,&r.thread_id)?;
 for source in e["sourceThreads"].as_array().into_iter().flatten(){if !z["members"].as_array().is_some_and(|ms|ms.iter().any(|m|m["threadId"]==*source||m["conversation"]["threadId"]==*source)){return Err("PATROL_CHAIN_SOURCE_MOVED".into())}}Ok(())
}


#[cfg(test)]mod tests{
 use super::*;use std::sync::{Arc,Mutex};
 const PM:&str="00000000-0000-4000-8000-000000000011";
 const EX:&str="00000000-0000-4000-8000-000000000012";
 fn fixture()->(tempfile::TempDir,RouterCore,String){
  let dir=tempfile::tempdir().unwrap();let core=RouterCore{store:Arc::new(crate::RouterStore::open_at(dir.path().join("router.db")).unwrap()),session:Arc::new(Mutex::new(Default::default()))};
  for id in [PM,EX]{core.store.enable_codex_watch(id,id,&dir.path().to_string_lossy(),&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();}
  let created=core.store.change_management_zone_with_desktop(&serde_json::from_value(json!({"action":"CREATE","requestId":uuid::Uuid::new_v4().to_string(),"name":"fixture","managerId":PM})).unwrap(),None).unwrap();let zone=created["zoneId"].as_str().unwrap().to_string();
  let view=core.store.management_zones().unwrap();let revision=view["zones"].as_array().unwrap().iter().find(|z|z["id"]==zone).unwrap()["revision"].as_i64().unwrap();core.store.change_management_zone_with_desktop(&serde_json::from_value(json!({"action":"ADD","requestId":uuid::Uuid::new_v4().to_string(),"zoneId":zone,"revision":revision,"threadId":EX,"generation":1})).unwrap(),None).unwrap();
  let mut c=Config{root_thread_id:PM.into(),zone_ids:vec![zone.clone()],interval_minutes:30,quiet_minutes:10,blocked_alert_minutes:30,..Default::default()};c.chain_root=Some(dir.path().to_string_lossy().into_owned());configure(&core,Some(c),true).unwrap();(dir,core,zone)
 }
 fn report(zone:&str,at:i64,has:bool)->Report{serde_json::from_value(json!({"schemaVersion":1,"checkedAt":at,"findings":if has{json!([{"kind":"GOAL_MISSING","itemId":"t-fixture","threadId":EX,"zoneId":zone,"managerId":PM}])}else{json!([])},"readErrors":[]})).unwrap()}
 fn fake_queue(core:&RouterCore,p:&Plan,status:&str)->Result<Value,String>{let w=core.store.codex_chat_context(&p.target)?;let r=core.store.prepare_watch_reply(&router_core::store::watch_reply::WatchReply{id:p.id.clone(),thread_id:p.target.clone(),cwd:w.cwd,generation:w.generation,source_sequence:None,expected_turn_id:None,mode:"QUEUE".into(),text:p.text.clone(),options:json!({}),payload_hash:String::new(),status:String::new(),turn_id:None,error_code:None,created_at:0,updated_at:0})?;if status=="UNKNOWN"{core.store.claim_watch_reply(&r.id)?;core.store.finish_watch_reply(&r.id,"UNKNOWN",None,Some("fixture"))?;}Ok(json!({"status":status}))}
 #[test]fn clean_checks_never_offer_and_unchanged_findings_queue_once_across_reload(){
  let(_dir,c,z)=fixture();let at=now();let count=std::cell::Cell::new(0);let offer=|p:&Plan|{count.set(count.get()+1);fake_queue(&c,p,"QUEUED")};
  evaluate(&c,at,&|_|Ok(report(&z,at,false)),&offer).unwrap();assert_eq!(count.get(),0);
  evaluate(&c,at+30*MINUTE,&|_|Ok(report(&z,at+30*MINUTE,true)),&offer).unwrap();assert_eq!(count.get(),1);
  evaluate(&c,at+60*MINUTE,&|_|Ok(report(&z,at+60*MINUTE,true)),&offer).unwrap();assert_eq!(count.get(),1);assert_eq!(c.store.watch_replies(PM).unwrap().len(),1);
  let(_,d)=load(&c).unwrap();assert_eq!(d.state.chain.plans.len(),1);assert!(d.state.chain.plans[0].text.contains("t-fixture"));assert!(d.state.chain.plans[0].text.contains(EX));
  drop(c);let reopened=RouterCore{store:Arc::new(crate::RouterStore::open_at(_dir.path().join("router.db")).unwrap()),session:Arc::new(Mutex::new(Default::default()))};evaluate(&reopened,at+90*MINUTE,&|_|Ok(report(&z,at+90*MINUTE,true)),&|_|panic!("restart must not reoffer")).unwrap();
 }
 #[test]fn persistent_sent_findings_repeat_with_new_identities_and_stop_after_resolution(){
  let(_dir,c,z)=fixture();let at=now();let ids=std::cell::RefCell::new(vec![]);
  let offer=|p:&Plan|{ids.borrow_mut().push(p.id.clone());fake_queue(&c,p,"QUEUED")?;c.store.claim_watch_reply(&p.id)?;c.store.finish_watch_reply(&p.id,"SENT",Some("fictional-native-turn"),None)?;Ok(json!({"status":"SENT"}))};
  for minutes in (0..=180).step_by(30){let t=at+minutes*MINUTE;evaluate(&c,t,&|_|Ok(report(&z,t,true)),&offer).unwrap();}
  assert_eq!(ids.borrow().len(),3);assert_eq!(ids.borrow().iter().collect::<HashSet<_>>().len(),3);
  let t=at+210*MINUTE;evaluate(&c,t,&|_|Ok(report(&z,t,false)),&|_|panic!("resolved finding must stop")).unwrap();assert!(load(&c).unwrap().1.state.chain.rounds.is_empty());
 }
 #[test]fn cancelled_receipt_is_preserved_and_next_check_uses_a_fresh_status_round(){
  let(_dir,c,z)=fixture();let at=now();evaluate(&c,at,&|_|Ok(report(&z,at,true)),&|p|fake_queue(&c,p,"QUEUED")).unwrap();
  let original=load(&c).unwrap().1.state.chain.plans[0].id.clone();c.store.cancel_watch_reply(PM,&original).unwrap();
  let t=at+30*MINUTE;evaluate(&c,t,&|_|Ok(report(&z,t,true)),&|p|{assert_ne!(p.id,original);fake_queue(&c,p,"QUEUED")}).unwrap();
  assert_eq!(c.store.watch_reply(&original).unwrap().unwrap().status,"CANCELLED");assert_eq!(c.store.watch_replies(PM).unwrap().iter().filter(|r|r.status=="QUEUED").count(),1);
 }
 #[test]fn unknown_is_visible_and_never_reoffered(){
  let(_dir,c,z)=fixture();let at=now();let count=std::cell::Cell::new(0);let offer=|p:&Plan|{count.set(count.get()+1);fake_queue(&c,p,"UNKNOWN")};
  evaluate(&c,at,&|_|Ok(report(&z,at,true)),&offer).unwrap();evaluate(&c,at+30*MINUTE,&|_|Ok(report(&z,at+30*MINUTE,true)),&offer).unwrap();assert_eq!(count.get(),1);assert_eq!(c.store.watch_replies(PM).unwrap()[0].status,"UNKNOWN");assert!(!c.store.patrol_history(true).unwrap().is_empty());
 }
 #[test]fn zero_running_hour_escalates_once_and_records_unavailable_delivery_honestly(){
  let(dir,c,z)=fixture();let manager=format!("claude_code:{}",uuid::Uuid::new_v4());
  c.store.change_management_zone_with_desktop(&serde_json::from_value(json!({"action":"CREATE","requestId":uuid::Uuid::new_v4().to_string(),"name":"isolated escalation","managerId":manager})).unwrap(),Some(&dir.path().to_string_lossy())).unwrap();
  let config=crate::production_monitor::Config{enabled:true,root_thread_id:PM.into(),escalation_thread_id:manager.clone(),escalation_zone_id:None,members:vec![],launcher:String::new(),chain_root:String::new(),board_port:1,chain_port:2,members_file:None,zone_ids:None};
  c.store.production_monitor_configure(0,&serde_json::to_value(config).unwrap()).unwrap();
  let at=now();let read=|t|{let mut r=report(&z,t,false);r.read_errors=vec![json!({"itemId":"t-fixture","threadId":EX,"reason":"GOAL_READ_UNAVAILABLE"})];r.focus_work=Some(json!({"complete":true,"items":[{"itemId":"t-fixture","state":"doing","threadId":EX}]}));r};
  for minutes in [0,30]{let t=at+minutes*MINUTE;evaluate_observed(&c,t,&|_|Ok(read(t)),&|p|fake_queue(&c,p,"QUEUED"),&|_|Ok((true,0))).unwrap();}
  assert!(!c.store.patrol_history(true).unwrap().iter().any(|a|a["status"]=="ALL_AREAS_IDLE_OVER_60_MINUTES"));
  for minutes in [60,90]{let t=at+minutes*MINUTE;evaluate_observed(&c,t,&|_|Ok(read(t)),&|_|panic!("pending PM message must not duplicate"),&|_|Ok((true,0))).unwrap();}
  let alerts=c.store.patrol_history(true).unwrap();let alerts:Vec<_>=alerts.iter().filter(|a|a["status"]=="ALL_AREAS_IDLE_OVER_60_MINUTES").collect();assert_eq!(alerts.len(),1);
  // The Claude manager is offline: the hourly digest entry is honestly still
  // pending, and the persisting finding renewed it before its two-minute expiry.
  assert_eq!(alerts[0]["desktopDelivery"],"CLAUDE_DIGEST_PENDING");
  let pending_key=format!("claude-monitor-pending:{manager}");let pending=c.store.production_monitor_event(&pending_key).unwrap().unwrap();let items=pending["items"].as_object().unwrap();assert_eq!(items.len(),1);let (request,item)=items.iter().next().unwrap();assert_eq!(item["at"],at+90*MINUTE);
  // Once a digest claims it, history says so and it is never offered again.
  let mut claimed=c.store.production_monitor_event(request).unwrap().unwrap();claimed["state"]=json!("DIGEST_CLAIMED_NO_REPLAY");c.store.production_monitor_record(request,&claimed).unwrap();c.store.production_monitor_record(&pending_key,&json!({"target":manager,"items":{}})).unwrap();
  let t=at+120*MINUTE;evaluate_observed(&c,t,&|_|Ok(read(t)),&|_|panic!("pending PM message must not duplicate"),&|_|Ok((true,0))).unwrap();
  let alerts=c.store.patrol_history(true).unwrap();let alerts:Vec<_>=alerts.iter().filter(|a|a["status"]=="ALL_AREAS_IDLE_OVER_60_MINUTES").collect();assert_eq!(alerts.len(),1);assert_eq!(alerts[0]["desktopDelivery"],"DIGEST_CLAIMED_NO_REPLAY");
  assert!(c.store.production_monitor_event(&pending_key).unwrap().unwrap()["items"].as_object().unwrap().is_empty());
  // A new eligible work set must earn its own full idle hour, and an incomplete
  // native observation breaks the proof even when the Goal error is unchanged.
  for (minutes,complete) in [(150,true),(180,false),(210,true),(240,true)]{
   let t=at+minutes*MINUTE;evaluate_observed(&c,t,&|_|{let mut r=read(t);r.focus_work.as_mut().unwrap()["items"][0]["itemId"]=json!("new-focus-work");Ok(r)},&|_|panic!("pending PM message must not duplicate"),&|_|Ok((complete,0))).unwrap();
  }
  assert_eq!(c.store.patrol_history(true).unwrap().iter().filter(|a|a["status"]=="ALL_AREAS_IDLE_OVER_60_MINUTES").count(),1);
  let t=at+270*MINUTE;evaluate_observed(&c,t,&|_|{let mut r=read(t);r.focus_work.as_mut().unwrap()["items"][0]["itemId"]=json!("new-focus-work");Ok(r)},&|_|panic!("pending PM message must not duplicate"),&|_|Ok((true,0))).unwrap();
  assert_eq!(c.store.patrol_history(true).unwrap().iter().filter(|a|a["status"]=="ALL_AREAS_IDLE_OVER_60_MINUTES").count(),2);
 }
 #[test]fn resume_new_established_finding_escalates_on_first_fresh_zero_without_claiming_an_idle_hour(){
  let(_dir,c,z)=fixture();let at=now();
  let read=|t|{let mut r=report(&z,t,true);r.focus_work=Some(json!({"complete":true,"items":[{"itemId":"t-fixture","state":"doing","threadId":EX}]}));r};
  evaluate_observed(&c,at,&|_|Ok(read(at)),&|p|fake_queue(&c,p,"QUEUED"),&|_|Ok((true,1))).unwrap();
  assert!(load(&c).unwrap().1.state.chain.idle_since.is_none());
  let t=at+60*MINUTE;evaluate_observed(&c,t,&|_|Ok(read(t)),&|_|panic!("queued status must not repeat"),&|_|Ok((true,0))).unwrap();
  let history=c.store.patrol_history(true).unwrap();
  assert_eq!(history.iter().filter(|a|a["status"]=="ALL_AREAS_IDLE_OVER_60_MINUTES").count(),1);
  assert_eq!(load(&c).unwrap().1.state.chain.idle_since,Some(t));
 }
 #[test]fn resume_1222_unrelated_running_manager_does_not_mask_stopped_focus_executor(){
  let(_dir,c,z)=fixture();let(_,d)=load(&c).unwrap();let cfg=d.config.unwrap();let at=now();
  let mut zones=json!({"zones":[{"id":z,"manager":{"available":true,"state":"RUNNING","checkedAt":at},"members":[{"threadId":EX,"conversation":{"available":true,"state":"IDLE","checkedAt":at}}]}]});
  let work=json!({"complete":true,"items":[{"itemId":"t-fixture","state":"doing","threadId":EX}]});
  assert_eq!(running_from_zones(&zones,&cfg,at),(true,1));assert_eq!(running_from_focus(&zones,&cfg,&work,at),(true,0));
  zones["zones"][0]["members"][0]["conversation"]["checkedAt"]=json!(at-120001);assert_eq!(running_from_focus(&zones,&cfg,&work,at),(false,0));
 }
 #[test]fn root_without_selected_seat_cannot_silently_point_at_a_retired_manager(){
  let(_dir,c,_z)=fixture();let(_,d)=load(&c).unwrap();let mut config=d.config.unwrap();config.root_thread_id=EX.into();config.root_zone_id=None;config.wake_zone_ids.clear();assert_eq!(resolve(&c,&config,&[]).err().unwrap(),"PATROL_ROOT_MANAGER_RETIRED_SELECT_CURRENT_SEAT");
 }
 #[test]fn unavailable_unknown_stale_or_missing_seats_are_never_zero_running_proof(){
  let(_dir,c,z)=fixture();let(_,d)=load(&c).unwrap();let cfg=d.config.unwrap();let at=now();let mut zones=json!({"zones":[{"id":z,"manager":{"available":true,"state":"IDLE","checkedAt":at},"members":[{"conversation":{"available":true,"state":"RESULT_READY","checkedAt":at}}]}]});
  assert_eq!(running_from_zones(&zones,&cfg,at),(true,0));
  zones["zones"][0]["members"][0]["conversation"]["state"]=json!("RUNNING");assert_eq!(running_from_zones(&zones,&cfg,at),(true,1));
  zones["zones"][0]["members"][0]["conversation"]["state"]=json!("UNKNOWN");assert_eq!(running_from_zones(&zones,&cfg,at),(false,0));
  zones["zones"][0]["members"][0]["conversation"]["state"]=json!("IDLE");zones["zones"][0]["manager"]["checkedAt"]=json!(at-120_001);assert_eq!(running_from_zones(&zones,&cfg,at),(false,0));
  assert_eq!(running_from_zones(&json!({"zones":[]}),&cfg,at),(false,0));
 }
 #[test]fn failed_reads_are_not_clean_checks_and_route_changes_cannot_send(){
  let(_dir,c,z)=fixture();let at=now();evaluate(&c,at,&|_|Err("fixture read failure".into()),&|_|panic!("must not offer")).unwrap();assert!(!load(&c).unwrap().1.state.chain.read_errors.is_empty());
  let mut invalid=report(&z,at+30*MINUTE,true);invalid.findings[0]["managerId"]=json!(EX);evaluate(&c,at+30*MINUTE,&|_|Ok(report(&z,at+30*MINUTE,false)),&|_|panic!("must not offer")).unwrap();assert!(validate(&invalid,&c.store.management_zones().unwrap(),load(&c).unwrap().1.config.as_ref().unwrap(),at+30*MINUTE).is_err());
 }
 #[test]fn only_never_admitted_intents_retry_twice_with_same_identity(){
  let(_dir,c,z)=fixture();let at=now();let seen=std::cell::RefCell::new(Vec::new());let offer=|p:&Plan|{seen.borrow_mut().push(p.id.clone());Err("fixture never admitted".into())};
  for n in 0..3{let t=at+n*30*MINUTE;evaluate(&c,t,&|_|Ok(report(&z,t,true)),&offer).unwrap();}assert_eq!(seen.borrow().len(),2);assert_eq!(seen.borrow()[0],seen.borrow()[1]);assert!(c.store.watch_replies(PM).unwrap().is_empty());assert!(!c.store.patrol_history(true).unwrap().is_empty());
 }
 #[test]fn physical_offer_rechecks_opt_in_payload_and_refuses_steer(){
  let(_dir,c,z)=fixture();let at=now();evaluate(&c,at,&|_|Ok(report(&z,at,true)),&|p|fake_queue(&c,p,"QUEUED")).unwrap();let p=load(&c).unwrap().1.state.chain.plans[0].clone();let mut r=c.store.watch_reply(&p.id).unwrap().unwrap();assert!(guard(&c,&r).is_ok());r.mode="STEER".into();assert!(guard(&c,&r).is_err());r.mode="QUEUE".into();r.text.push('x');assert!(guard(&c,&r).is_err());r.text=p.text;configure(&c,None,false).unwrap();assert!(guard(&c,&r).is_err());
 }
 #[test]fn failed_observation_does_not_resolve_or_rearm_a_notified_finding(){
  let(_dir,c,z)=fixture();let at=now();let count=std::cell::Cell::new(0);let offer=|p:&Plan|{count.set(count.get()+1);fake_queue(&c,p,"QUEUED")};evaluate(&c,at,&|_|Ok(report(&z,at,true)),&offer).unwrap();
  let mut unavailable=report(&z,at+30*MINUTE,false);unavailable.read_errors=vec![json!({"itemId":"t-fixture","threadId":EX,"reason":"GOAL_READ_UNAVAILABLE"})];evaluate(&c,at+30*MINUTE,&|_|Ok(Report{schema_version:1,checked_at:unavailable.checked_at,findings:vec![],read_errors:unavailable.read_errors.clone(),truncated:false,focus_work:None}),&offer).unwrap();
  evaluate(&c,at+60*MINUTE,&|_|Ok(report(&z,at+60*MINUTE,true)),&offer).unwrap();assert_eq!(count.get(),1);
 }
 #[test]fn focused_nodes_share_once_only_receipts_with_existing_node_reminders(){
  for patrol_first in [true,false]{
   let(_dir,c,z)=fixture();let at=now();let node=router_core::progress_nodes::DueNode{id:"t-fixture".into(),name:"fixture".into(),seq:1,at:"2026-12-15 12:00".into(),expect:"proof".into(),pm:PM.into(),executor:Some(EX.into()),state:"doing".into(),budget:None};
   let read=|_:&Config|{let mut r=report(&z,at,true);r.findings[0]["kind"]=json!("NODE_DUE");r.findings[0]["seq"]=json!(1);r.findings[0]["at"]=json!(node.at);Ok(r)};
   let count=std::cell::Cell::new(0);
   if !patrol_first{router_core::progress_nodes::remind(&c.store,&[node.clone()],at,&|n,id,text|{count.set(count.get()+1);let p=Plan{id:id.into(),target:n.pm.clone(),zone_id:z.clone(),generation:1,config_hash:String::new(),text:text.into(),keys:vec![],source_threads:vec![],attempts:0,created_at:at};fake_queue(&c,&p,"QUEUED").unwrap();router_core::progress_nodes::Attempt::Queued},&|_,_|panic!("no escalation")).unwrap();}
   evaluate(&c,at,&read,&|p|{assert_eq!(p.id,node.request_id());assert!(p.text.starts_with("【节点到点】"));count.set(count.get()+1);fake_queue(&c,p,"QUEUED")}).unwrap();
   router_core::progress_nodes::remind(&c.store,&[node],at,&|_,_,_|panic!("node already recorded"),&|_,_|panic!("no escalation")).unwrap();assert_eq!(count.get(),1);assert_eq!(c.store.watch_replies(PM).unwrap().len(),1);
  }
 }
 #[test]fn chain_policy_allows_owner_handover_without_touching_legacy_unknown(){
  let(_dir,c,_z)=fixture();let(rev,mut d)=load(&c).unwrap();d.state.wake=Some(Wake{id:uuid::Uuid::new_v4().to_string(),at:1,status:"UNKNOWN".into(),shape:"old".into(),source_turn:None,native_turn:None,thread_id:Some("antigravity:00000000-0000-4000-8000-000000000099".into()),followup_checked:true,blockers:vec![]});save(&c,rev,&d,None).unwrap();let mut cfg=d.config.unwrap();cfg.interval_minutes=60;configure(&c,Some(cfg),true).unwrap();let(_,after)=load(&c).unwrap();assert_eq!(after.state.wake.unwrap().status,"UNKNOWN");assert!(status(&c).unwrap()["pauseReason"].is_null());
 }
}
