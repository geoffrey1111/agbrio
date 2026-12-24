use super::*;
use std::{fs,sync::{Arc,Mutex}};
const THREAD:&str="00000000-0000-4000-8000-000000000021";
fn fixture(status:&str,mode:&str)->(tempfile::TempDir,RouterCore){
 let d=tempfile::tempdir().unwrap();let store=Arc::new(crate::RouterStore::open_at(d.path().join("router.db")).unwrap());
 store.enable_codex_watch(THREAD,"isolated goal replacement",d.path().to_str().unwrap(),&router_core::store::codex_watch::WatchSnapshot{state:"IDLE".into(),turn_id:None,item_id:None,text:String::new()}).unwrap();
 let script=r#"const fs=require('node:fs'),root=process.argv[1],status=process.argv[2],mode=process.argv[3];let goal=status==='NONE'?null:{threadId:process.argv[4],objective:'t-old approved work',status,tokenBudget:null,tokensUsed:43,timeUsedSeconds:21,createdAt:1,updatedAt:2};
 require('node:readline').createInterface({input:process.stdin}).on('line',line=>{const q=JSON.parse(line);if(q.id===undefined)return;fs.appendFileSync(root+'/rpc.jsonl',JSON.stringify(q)+'\n');let v={};
 if(q.method==='thread/read'||q.method==='thread/resume')v={thread:{id:q.params.threadId,cwd:root,status:{type:mode==='BUSY'?'active':'idle'}}};
 else if(q.method==='thread/goal/get')v={goal};
 else if(q.method==='thread/goal/clear'){if(q.params.origin!=='user')throw Error('clear provenance missing');goal=null;v=mode==='CLEAR_BAD_REPLY'?{cleared:'wrong'}:{cleared:true};if(mode==='FOREIGN_AFTER_CLEAR')goal={threadId:q.params.threadId,objective:'foreign new goal',status:'paused',createdAt:9,updatedAt:9,tokenBudget:null,tokensUsed:0,timeUsedSeconds:0};}
 else if(q.method==='thread/goal/set'){if(q.params.origin!=='user')throw Error('set provenance missing');if(q.params.objective){if(goal)throw Error('must clear old goal before creating');if(q.params.status!=='paused'||q.params.tokenBudget!==null)throw Error('new goal must be paused and unlimited');goal={threadId:q.params.threadId,objective:q.params.objective,status:'paused',tokenBudget:null,tokensUsed:0,timeUsedSeconds:0,createdAt:4,updatedAt:4};}else{if(q.params.status!=='paused')throw Error('old goal must never be marked complete');goal={...goal,status:'paused',updatedAt:3};}v={goal:mode==='CREATE_BAD_REPLY'&&q.params.objective?{...goal,objective:'wrong response'}:goal};}
 else if(q.method!=='initialize')throw Error('unexpected native method '+q.method);process.stdout.write(JSON.stringify({id:q.id,result:v})+'\n');});"#;
 let mut command=std::process::Command::new("node");command.args(["-e",script]).arg(d.path()).arg(status).arg(mode).arg(THREAD);
 let mut a=crate::codex::adapter::CodexAdapter::start_shared_validation(command,Arc::new(|_|{})).unwrap();a.initialize().unwrap();
 (d,RouterCore{store,session:Arc::new(Mutex::new(Session{adapter:Some(a),..Default::default()}))})
}
fn request(c:&RouterCore)->Value{let v=read_owner(c,THREAD).unwrap();json!({"action":"REPLACE_GOAL","threadId":THREAD,"input":{"target":target(c,THREAD).unwrap(),"expectedGoalFingerprint":v["goal"]["fingerprint"],"objective":"t-new approved work"}})}
fn calls(d:&tempfile::TempDir)->Vec<Value>{fs::read_to_string(d.path().join("rpc.jsonl")).unwrap().lines().map(|s|serde_json::from_str(s).unwrap()).collect()}
fn writes(d:&tempfile::TempDir)->Vec<Value>{calls(d).into_iter().filter(|v|matches!(v["method"].as_str(),Some("thread/goal/set"|"thread/goal/clear"))).collect()}
#[test]fn replacement_archives_old_goal_creates_paused_unlimited_goal_and_replays_only_receipt(){
 for status in ["blocked","paused","active","complete","NONE"]{
  let(d,c)=fixture(status,"OK");let req=request(&c);let id=uuid::Uuid::new_v4().to_string();let r=crate::conversation_control::command(&c,&id,req.clone()).unwrap();assert_eq!(r["receipt"]["status"],"APPLIED");let result=&r["receipt"]["result"];
  assert_eq!(result["phase"],"REPLACED");assert_eq!(result["goal"]["objective"],"t-new approved work");assert_eq!(result["goal"]["status"],"paused");assert!(result["goal"]["tokenBudget"].is_null());assert_eq!(result["goal"]["tokensUsed"],0);
  if status!="NONE"{assert_eq!(result["beforeGoal"]["objective"],"t-old approved work");assert_eq!(result["beforeGoal"]["tokensUsed"],43);assert_eq!(result["oldDisposition"],"SUPERSEDED");}
  let count=writes(&d).len();assert_eq!(count,if status=="active"{3}else if status=="NONE"{1}else{2});assert_eq!(crate::conversation_control::command(&c,&id,req).unwrap(),r);assert_eq!(writes(&d).len(),count);assert!(!calls(&d).iter().any(|v|v["method"]=="turn/start"||v["method"]=="thread/start"));
  assert_eq!(crate::conversation_control::command(&c,"read",json!({"action":"GOAL_RECEIPT","threadId":THREAD,"goalRequestId":id})).unwrap(),r);
 }
}
#[test]fn rejected_stale_busy_and_unchanged_contracts_never_mutate_a_goal(){
 for mode in ["STALE","BUSY","SAME"]{
  let(d,c)=fixture("paused",if mode=="BUSY"{"BUSY"}else{"OK"});let mut req=request(&c);if mode=="STALE"{req["input"]["expectedGoalFingerprint"]=json!("a".repeat(64));}if mode=="SAME"{req["input"]["objective"]=json!("t-old approved work");}
  let r=crate::conversation_control::command(&c,&uuid::Uuid::new_v4().to_string(),req);assert!(r.is_err()||r.unwrap()["receipt"]["status"]=="REJECTED");assert!(writes(&d).is_empty());
 }
}
#[test]fn uncertain_clear_or_create_keeps_the_original_archive_and_never_retries(){
 for mode in ["CLEAR_BAD_REPLY","CREATE_BAD_REPLY"]{
  let(d,c)=fixture("blocked",mode);let req=request(&c);let id=uuid::Uuid::new_v4().to_string();let _=crate::conversation_control::command(&c,&id,req.clone());let r=c.store.goal_control_receipt(THREAD,&id).unwrap().unwrap();assert_eq!(r.status,"UNKNOWN");assert_eq!(r.result.as_ref().unwrap()["beforeGoal"]["objective"],"t-old approved work");let count=writes(&d).len();assert_eq!(count,if mode=="CLEAR_BAD_REPLY"{1}else{2});
  let repeat=crate::conversation_control::command(&c,&id,req.clone()).unwrap();assert_eq!(repeat["receipt"]["status"],"UNKNOWN");let _=crate::conversation_control::command(&c,&uuid::Uuid::new_v4().to_string(),req);assert_eq!(writes(&d).len(),count);
  let reopened=crate::RouterStore::open_at(d.path().join("router.db")).unwrap();assert_eq!(reopened.goal_control_receipt(THREAD,&id).unwrap().unwrap().result,r.result);
 }
}
#[test]fn another_goal_after_clear_and_request_id_reuse_never_overwrite_new_work(){
 let(d,c)=fixture("blocked","FOREIGN_AFTER_CLEAR");let id=uuid::Uuid::new_v4().to_string();let req=request(&c);let _=crate::conversation_control::command(&c,&id,req.clone());let r=c.store.goal_control_receipt(THREAD,&id).unwrap().unwrap();assert_eq!(r.status,"REJECTED");assert_eq!(r.result.unwrap()["phase"],"OLD_CLEARED");assert_eq!(writes(&d).len(),1);
 let(d,c)=fixture("blocked","OK");let id=uuid::Uuid::new_v4().to_string();let req=request(&c);crate::conversation_control::command(&c,&id,req.clone()).unwrap();let mut changed=req;changed["input"]["objective"]=json!("t-another task");assert!(crate::conversation_control::command(&c,&id,changed).is_err());assert_eq!(writes(&d).len(),2);
}
