//! Host-epoch receipts backed by a SQLite temporary file, not a lifetime RAM set.
//! SQLite removes the private temporary database when this connection closes.
use super::{Request, Value};
use rusqlite::{params, Connection, OptionalExtension};

pub(super) struct ReplayStore(Connection);

impl ReplayStore {
    pub(super) fn read_receipt(&self,id:&str)->Result<Value,String>{
        let row:Option<(String,Option<String>)>=self.0.query_row("SELECT request,reply FROM receipts WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(storage_error)?;
        match row{
            None=>Ok(serde_json::json!({"requestId":id,"state":"NOT_FOUND","safeToRetry":false,"scope":"CURRENT_HOST_EPOCH"})),
            Some((_,None))=>Ok(serde_json::json!({"requestId":id,"state":"UNCONFIRMED","safeToRetry":false})),
            Some((request,Some(raw)))=>{
                let request:Value=serde_json::from_str(&request).map_err(storage_error)?;
                let reply:Value=serde_json::from_str(&raw).map_err(storage_error)?;
                // A recorded error need not prove absence of effects. Only these
                // configuration refusals are known to precede its transaction.
                let claude_precheck=request["command"]=="CONVERSATION_COMMAND"
                    && request["conversationCommand"]["action"]=="SEND"
                    && request["conversationCommand"]["threadId"].as_str().is_some_and(|id|id.starts_with("claude_code:"))
                    && matches!(request["conversationCommand"]["mode"].as_str(),Some("SEND"|"STEER"))
                    && reply["errorCode"]=="CLAUDE_QUEUE_REQUIRED";
                let capacity_precheck=request["command"]=="CREATE_CONVERSATION"&&reply["errorCode"]=="CONVERSATION_CREATION_WATCH_LIMIT_REACHED_NOT_STARTED";
                let state=if reply.get("errorCode").is_none(){"RECORDED"}
                else if claude_precheck||capacity_precheck{"REJECTED"}
                else if request["command"]=="PRODUCTION_MONITOR_CONFIGURE" && matches!(reply["errorCode"].as_str(),Some("PRODUCTION_MONITOR_CONFIG_INVALID"|"PRODUCTION_MONITOR_CHANGED_REFRESH"|"PRODUCTION_MONITOR_MANAGER_NOT_APPOINTED"|"PRODUCTION_MONITOR_ZONE_NOT_FOUND")){"REJECTED"}
                else{"UNCONFIRMED"};
                let mut value=serde_json::json!({"requestId":id,"command":request["command"],"state":state,"response":reply,"automaticRetry":false,"safeToRetry":false});
                if claude_precheck{value["nativeWritePerformed"]=serde_json::json!(false);value["phase"]=serde_json::json!("LOCAL_MODE_PRECHECK");}
                if capacity_precheck{value["nativeWritePerformed"]=serde_json::json!(false);value["phase"]=serde_json::json!("LOCAL_CAPACITY_PRECHECK");}
                Ok(value)
            }
        }
    }
    #[cfg(test)]
    pub(super) fn cache_kib(&self) -> i64 {
        -self.0.query_row("PRAGMA cache_size", [], |row| row.get::<_, i64>(0)).unwrap()
    }
    pub(super) fn new() -> Result<Self, String> {
        // An empty filename creates a private, automatically deleted disk DB.
        // No request-count cap, mmap or cache proportional to Host uptime.
        let db = Connection::open("").map_err(storage_error)?;
        db.execute_batch(
            "PRAGMA cache_size=-256; PRAGMA mmap_size=0;
             PRAGMA temp_store=FILE;
             CREATE TABLE receipts(id TEXT PRIMARY KEY, request TEXT NOT NULL, reply TEXT);",
        ).map_err(storage_error)?;
        Ok(Self(db))
    }

    pub(super) fn lookup(&self, request: &Request) -> Result<Option<Value>, String> {
        let row: Option<(String, Option<String>)> = self.0.query_row(
            "SELECT request, reply FROM receipts WHERE id=?1",
            [&request.request_id], |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional().map_err(storage_error)?;
        let Some((prior, reply)) = row else { return Ok(None) };
        let prior: Request = serde_json::from_str(&prior).map_err(storage_error)?;
        if &prior != request { return Err("APP_CONTROL_REPLAY_CONFLICT".into()) }
        // A reserved request whose effect/result is uncertain must never run again.
        let reply = reply.ok_or("APP_CONTROL_REQUEST_UNCONFIRMED")?;
        serde_json::from_str(&reply).map(Some).map_err(storage_error)
    }

    pub(super) fn reserve(&self, request: &Request) -> Result<(), String> {
        let bytes = serde_json::to_string(request).map_err(storage_error)?;
        self.0.execute("INSERT INTO receipts(id,request) VALUES(?1,?2)",
            params![request.request_id, bytes]).map_err(storage_error)?;
        Ok(())
    }

    pub(super) fn complete(&self, id: &str, reply: &Value) -> Result<(), String> {
        self.0.execute("UPDATE receipts SET reply=?2 WHERE id=?1",
            params![id, serde_json::to_string(reply).map_err(storage_error)?])
            .map_err(storage_error)?;
        Ok(())
    }
}

fn storage_error(_: impl std::fmt::Debug) -> String {
    "APP_CONTROL_REPLAY_STORAGE_UNAVAILABLE".into()
}

#[cfg(test)]mod receipt_tests{
 use super::*;
 #[test]fn capacity_precheck_is_known_rejected_only_on_native_creation(){
  let store=ReplayStore::new().unwrap();let id=uuid::Uuid::new_v4().to_string();store.0.execute("INSERT INTO receipts(id,request) VALUES(?1,'{\"command\":\"CREATE_CONVERSATION\"}')",[&id]).unwrap();store.complete(&id,&serde_json::json!({"errorCode":"CONVERSATION_CREATION_WATCH_LIMIT_REACHED_NOT_STARTED"})).unwrap();let r=store.read_receipt(&id).unwrap();assert_eq!(r["state"],"REJECTED");assert_eq!(r["nativeWritePerformed"],false);assert_eq!(r["safeToRetry"],false);
  store.0.execute("UPDATE receipts SET request='{\"command\":\"OTHER_WRITE\"}' WHERE id=?1",[&id]).unwrap();assert_eq!(store.read_receipt(&id).unwrap()["state"],"UNCONFIRMED");
 }
 #[test]fn claude_queue_precheck_is_rejected_only_for_the_exact_original_send_shape(){
  let store=ReplayStore::new().unwrap();let id=uuid::Uuid::new_v4().to_string();
  let request=serde_json::json!({"command":"CONVERSATION_COMMAND","conversationCommand":{"action":"SEND","threadId":"claude_code:exact","mode":"SEND"}});
  store.0.execute("INSERT INTO receipts(id,request) VALUES(?1,?2)",params![id,request.to_string()]).unwrap();
  let raw=serde_json::json!({"apiVersion":1,"errorCode":"CLAUDE_QUEUE_REQUIRED"});store.complete(&id,&raw).unwrap();
  let r=store.read_receipt(&id).unwrap();assert_eq!(r["state"],"REJECTED");assert_eq!(r["nativeWritePerformed"],false);assert_eq!(r["safeToRetry"],false);assert_eq!(r["response"],raw);
  for change in [serde_json::json!({"command":"OTHER_WRITE"}),serde_json::json!({"command":"CONVERSATION_COMMAND","conversationCommand":{"action":"SEND","threadId":"codex-exact","mode":"SEND"}}),serde_json::json!({"command":"CONVERSATION_COMMAND","conversationCommand":{"action":"SEND","threadId":"claude_code:exact","mode":"QUEUE"}})]{
   store.0.execute("UPDATE receipts SET request=?2 WHERE id=?1",params![id,change.to_string()]).unwrap();
   let r=store.read_receipt(&id).unwrap();assert_eq!(r["state"],"UNCONFIRMED");assert!(r.get("nativeWritePerformed").is_none());
  }
 }
 #[test]fn read_only_receipt_distinguishes_missing_reserved_rejected_and_applied(){
  let store=ReplayStore::new().unwrap();let id=uuid::Uuid::new_v4().to_string();
  assert_eq!(store.read_receipt(&id).unwrap()["state"],"NOT_FOUND");
  store.0.execute("INSERT INTO receipts(id,request) VALUES(?1,'{\"command\":\"PRODUCTION_MONITOR_CONFIGURE\"}')",[&id]).unwrap();
  assert_eq!(store.read_receipt(&id).unwrap()["state"],"UNCONFIRMED");
  store.complete(&id,&serde_json::json!({"errorCode":"PRODUCTION_MONITOR_CONFIG_INVALID"})).unwrap();
  let r=store.read_receipt(&id).unwrap();assert_eq!(r["state"],"REJECTED");assert_eq!(r["response"]["errorCode"],"PRODUCTION_MONITOR_CONFIG_INVALID");
  store.complete(&id,&serde_json::json!({"errorCode":"APP_CONTROL_REQUEST_UNCONFIRMED"})).unwrap();
  let r=store.read_receipt(&id).unwrap();assert_eq!(r["state"],"UNCONFIRMED");assert_eq!(r["safeToRetry"],false);
  store.0.execute("UPDATE receipts SET request='{\"command\":\"OTHER_WRITE\"}' WHERE id=?1",[&id]).unwrap();
  store.complete(&id,&serde_json::json!({"errorCode":"PRODUCTION_MONITOR_CONFIG_INVALID"})).unwrap();
  assert_eq!(store.read_receipt(&id).unwrap()["state"],"UNCONFIRMED","an error on another operation does not prove no effects");
  store.complete(&id,&serde_json::json!({"data":{"revision":9}})).unwrap();assert_eq!(store.read_receipt(&id).unwrap()["state"],"RECORDED");
  assert_eq!(store.0.query_row("SELECT count(*) FROM receipts",[],|r|r.get::<_,i64>(0)).unwrap(),1);
 }
}
