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
pub(super) fn notice_alerts(core:&RouterCore,at:i64,notify:&impl Fn(&str,&str,&str)->Result<(),String>)->Result<(),String>{
 let mut rows=core.store.undelivered_manager_questions()?;rows.extend(core.store.undelivered_manager_events()?);
 for q in rows {
  let id=q["noticeId"].as_str().unwrap_or_default();let key=format!("undelivered-question:{id}");
  // A fresh READY intent gets a short chance to reach the native plugin. BACKLOG/UNKNOWN is already unconfirmed.
  if q["status"]=="READY" && at-q["createdAt"].as_i64().unwrap_or(at)<60_000{continue;}
  let value=json!({"at":at,"kind":if q["noticeKind"].is_string(){"UNDELIVERED_NOTICE"}else{"UNDELIVERED_QUESTION"},"noticeId":id,"threadId":q["threadId"],"receiverId":q["receiverId"],"requestId":q["requestId"],"line":q["summary"],"zoneId":q["zoneId"]});
  if core.store.patrol_alert_once(&key,at,&value)? {
   if q["receiverId"].as_str().is_some_and(|id|id.starts_with("claude_code:")){
    core.store.patrol_alert_delivery(&key,"STATUS_ONLY")?;
    continue;
   }
   let body=format!("{} ({}) → {}\nrequestId: {}\n{}",q["threadLabel"].as_str().unwrap_or("?"),q["threadId"].as_str().unwrap_or("?"),q["receiverId"].as_str().unwrap_or("?"),q["requestId"].as_str().unwrap_or("?"),q["summary"].as_str().unwrap_or("管理通知尚未确认送达，请在原对话核对"));
   let delivery=notify("Agbrio 管理通知尚未送达",&body,&key);
   core.store.patrol_alert_delivery(&key,if delivery.is_ok(){"ACCEPTED_BY_OS"}else{"UNAVAILABLE_SEE_PATROL_STATUS"})?;
  }
 }Ok(())
}
