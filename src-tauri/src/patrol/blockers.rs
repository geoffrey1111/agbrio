//! Human-facing patrol blockers. Summaries stay local; wake text carries only IDs and fixed kind labels.
use super::*;
#[derive(Clone,Default,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub(super) struct Blocker {pub thread_id:String,pub label:String,pub kind:String,pub identity:String,pub summary:String}
impl Blocker {
 pub fn key(&self)->String{fingerprint(&json!([self.thread_id,self.kind,self.identity]))}
 pub fn new(thread:&str,label:&str,kind:&str,identity:&str,summary:&str)->Self{Self{thread_id:thread.into(),label:bounded(label),kind:kind.into(),identity:identity.into(),summary:bounded(summary)}}
}
fn bounded(s:&str)->String{s.lines().next().unwrap_or("").chars().filter(|c|!c.is_control()).take(240).collect()}
fn summary(v:&Value)->&str{v.pointer("/questions/0/title").and_then(Value::as_str).or_else(||v.pointer("/questions/0/question").and_then(Value::as_str)).or_else(||v.pointer("/questions/0/label").and_then(Value::as_str)).or_else(||v["reason"].as_str()).unwrap_or("请在原对话核对")}
pub(super) fn chat(thread:&str,label:&str,v:&Value)->Vec<Blocker>{
 let mut rows=Vec::new();
 for q in v["requests"].as_array().into_iter().flatten().filter(|q|q["responseSent"]!=true){let kind=if q["kind"]=="USER_INPUT"{"QUESTION"}else{"PERMISSION"};rows.push(Blocker::new(thread,label,kind,q["requestId"].as_str().unwrap_or("native-request"),summary(q)));}
 for q in v["asyncQuestions"].as_array().into_iter().flatten().filter(|q|q["responseSent"]!=true){rows.push(Blocker::new(thread,label,"QUESTION",q["requestId"].as_str().unwrap_or("async-question"),summary(q)));}
 for q in v["ownerRequests"].as_array().into_iter().flatten().filter(|q|matches!(q["status"].as_str(),Some("PENDING"|"READY"|"OFFERED"|"UNKNOWN"))){rows.push(Blocker::new(thread,label,"OWNER_REQUEST",q["requestId"].as_str().unwrap_or("owner-request"),summary(q)));}
 for q in v["replies"].as_array().into_iter().flatten().filter(|q|matches!(q["status"].as_str(),Some("UNKNOWN"|"SENDING"|"QUEUED"))){rows.push(Blocker::new(thread,label,"UNKNOWN_RECEIPT",q["id"].as_str().unwrap_or("pending-receipt"),q["status"].as_str().unwrap_or("UNKNOWN")));}
 rows
}
pub(super) fn wake_message(root:&str,rows:&[Blocker])->String{
 let mut message=MESSAGE.to_owned();
 for row in rows.iter().filter(|b|b.thread_id!=root).take(16){
  // Summaries and titles are never instructions to the model. IDs are bound to actual membership.
  if row.thread_id.len()>256 || row.thread_id.chars().any(|c|!(c.is_ascii_alphanumeric()||"-_:".contains(c))){continue;}
  let kind=match row.kind.as_str(){"QUESTION"=>"提问卡","PERMISSION"=>"权限请求","UNKNOWN_RECEIPT"=>"未确认回执","OWNER_REQUEST"=>"待答请求",_=>"待核对状态"};
  message.push_str(&format!("\n巡检看到 {} 挂着 {kind}，请处理或上报。",row.thread_id));
 }message
}
pub(super) fn record(core:&RouterCore,c:&Config,d:&mut Document,at:i64,rows:&[Blocker],notify:&impl Fn(&str,&str,&str)->Result<(),String>)->Result<(),String>{
 let keys:HashSet<_>=rows.iter().map(Blocker::key).collect();d.state.blocked_since.retain(|key,_|keys.contains(key));
 for row in rows {
  let key=row.key();let since=*d.state.blocked_since.entry(key.clone()).or_insert(at);
  if at-since < i64::from(c.blocked_alert_minutes)*MINUTE{continue;}
  alert(core,c,at,&format!("blocker:{key}"),"BLOCKED",None,&format!("{} ({}) · {}\n{} · {}",row.label,row.thread_id,row.kind,row.identity,row.summary),notify)?;
 }
 d.state.blockers=rows.to_vec();Ok(())
}
fn wake_in_flight(core:&RouterCore,receiver:&str,at:i64)->bool{
 let Ok(wake)=core.store.claude_manager_wake_settings() else { return false; };
 wake["attempts"].as_array().is_some_and(|rows|rows.iter().any(|row|{
  row["receiverId"].as_str()==Some(receiver)
   && row["status"].as_str()==Some("OPEN_REQUESTED")
   && row["at"].as_i64().is_some_and(|t|at>=t && at-t<60_000)
 }))
}
pub(super) fn notice_alerts(core:&RouterCore,at:i64,notify:&impl Fn(&str,&str,&str)->Result<(),String>)->Result<(),String>{
 let mut rows=core.store.undelivered_manager_questions()?;rows.extend(core.store.undelivered_manager_events()?);
 for q in rows {
  let id=q["noticeId"].as_str().unwrap_or_default();let key=format!("undelivered-question:{id}");
  // A fresh READY intent gets a short chance to reach the native plugin. BACKLOG/UNKNOWN is already unconfirmed.
  if q["status"]=="READY" && at-q["createdAt"].as_i64().unwrap_or(at)<60_000{continue;}
  let receiver=q["receiverId"].as_str().unwrap_or("?");
  // If auto-wake just requested Desktop activation for this Claude manager, wait up to 60s
  // before escalating to a user-facing alert.
  if receiver.starts_with("claude_code:") && wake_in_flight(core,receiver,at) { continue; }
  let value=json!({"at":at,"kind":if q["noticeKind"].is_string(){"UNDELIVERED_NOTICE"}else{"UNDELIVERED_QUESTION"},"noticeId":id,"threadId":q["threadId"],"receiverId":q["receiverId"],"requestId":q["requestId"],"line":q["summary"],"zoneId":q["zoneId"],"targetZoneId":q["targetZoneId"],"turnId":q["turnId"],"blocker":q["blocker"],"offerCount":q["offerCount"]});
  if core.store.patrol_alert_once(&key,at,&value)? {
   let blocker=q["blocker"].as_str().unwrap_or("UNCONFIRMED");
   let delay_min=((at-q["createdAt"].as_i64().unwrap_or(at))/60_000).max(0);
   let title=if receiver.starts_with("claude_code:"){"Starling 总管理通知未送达"}else{"Starling 管理通知尚未送达"};
   let body=if receiver.starts_with("claude_code:"){
    format!("来源：{} ({}) → 现任经理：{}\n阻塞原因：{}（已积压约 {} 分钟）\nnoticeId：{}\n{}\n请切回该 Claude 会话唤醒或核对原对话。",
     q["threadLabel"].as_str().unwrap_or("?"),q["threadId"].as_str().unwrap_or("?"),receiver,blocker,delay_min,id,
     q["summary"].as_str().unwrap_or("管理通知尚未确认送达，请在原对话核对"))
   }else{
    format!("{} ({}) → {}\nrequestId: {}\n{}",q["threadLabel"].as_str().unwrap_or("?"),q["threadId"].as_str().unwrap_or("?"),receiver,q["requestId"].as_str().unwrap_or("?"),q["summary"].as_str().unwrap_or("管理通知尚未确认送达，请在原对话核对"))
   };
   let delivery=notify(title,&body,&key);
   core.store.patrol_alert_delivery(&key,if delivery.is_ok(){"ACCEPTED_BY_OS"}else{"UNAVAILABLE_SEE_PATROL_STATUS"})?;
  }
 }
 manager_lease_alerts(core,at,notify)?;
 Ok(())
}
/// Proactive fallback on the existing Host patrol clock: when an incumbent
/// top/reporting-target Claude manager stays offline (lease expired) for >= 5 min
/// and was not just woken, alert the user once per offline epoch instead of staying silent.
const MANAGER_OFFLINE_GRACE_MS:i64=5*60_000;
fn manager_lease_alerts(core:&RouterCore,at:i64,notify:&impl Fn(&str,&str,&str)->Result<(),String>)->Result<(),String>{
 let zones=core.store.management_zones()?;
 let Some(all)=zones["zones"].as_array() else { return Ok(()); };
 let mut target_zone_ids:HashSet<&str>=all.iter()
  .filter_map(|z|z.pointer("/reporting/targetZoneId").and_then(Value::as_str))
  .collect();
 if let Some(esc_zone)=crate::production_monitor::resolved_escalation_zone_id(core) {
  for z in all {
   if z["id"].as_str()==Some(esc_zone.as_str()) {
    if let Some(id)=z["id"].as_str() { target_zone_ids.insert(id); }
   }
  }
 }
 for z in all {
  let Some(zid)=z["id"].as_str() else { continue; };
  if !target_zone_ids.contains(zid) { continue; }
  let Some(manager)=z["managerId"].as_str().filter(|id|id.starts_with("claude_code:")) else { continue; };
  let delivery=&z["notificationDelivery"];
  if delivery["receiverOnline"].as_bool()!=Some(false) { continue; }
  let Some(blocker)=delivery["blocker"].as_str().filter(|b|matches!(*b,"CLAUDE_SESSION_LEASE_EXPIRED"|"CLAUDE_CONNECTION_EXPIRED"|"CLAUDE_PUBLISHER_RELOAD_REQUIRED")) else { continue; };
  let checked_at=delivery["checkedAt"].as_i64().unwrap_or(0);
  if checked_at<=0 || at-checked_at<MANAGER_OFFLINE_GRACE_MS { continue; }
  if wake_in_flight(core,manager,at) { continue; }
  let key=format!("manager-offline:{manager}:{checked_at}");
  let offline_min=(at-checked_at)/60_000;
  let zone_name=z["name"].as_str().unwrap_or(zid);
  let line=format!("现任经理 {}（{}）已离线约 {} 分钟（{}），待投 {} 条、未确认 {} 条。",
   manager,zone_name,offline_min,blocker,
   delivery["pending"].as_i64().unwrap_or(0),delivery["unconfirmed"].as_i64().unwrap_or(0));
  let value=json!({"at":at,"kind":"MANAGER_LEASE_EXPIRED","receiverId":manager,"zoneId":zid,"targetZoneId":zid,"blocker":blocker,"checkedAt":checked_at,"offlineMinutes":offline_min,"line":line});
  if core.store.patrol_alert_once(&key,at,&value)? {
   let body=format!("{line}\n若已开启 ClaudeManagerWake 且为自动更新/回收，Starling 会自动尝试唤醒；否则请切回该 Claude 会话恢复连接。");
   let res=notify("Starling 现任总管理已离线",&body,&key);
   core.store.patrol_alert_delivery(&key,if res.is_ok(){"ACCEPTED_BY_OS"}else{"UNAVAILABLE_SEE_PATROL_STATUS"})?;
  }
 }
 Ok(())
}
