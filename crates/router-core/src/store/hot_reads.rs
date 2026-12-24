//! Indexes for reads that repeat every few seconds while a conversation is open.
//! Without them each read walks the whole receipt history, which grows with use.
//! Partial indexes serve only queries that repeat their WHERE term word for word.
use super::*;
const INDEXES:&[&str]=&[
 "CREATE INDEX IF NOT EXISTS assistant_actions_status ON assistant_actions(status)",
 "CREATE INDEX IF NOT EXISTS assistant_actions_thread ON assistant_actions(json_extract(input_json,'$.threadId'))",
 "CREATE INDEX IF NOT EXISTS watch_replies_unsettled ON watch_replies(status) WHERE status IN ('SENDING','UNKNOWN')",
 "CREATE INDEX IF NOT EXISTS watch_replies_owner_sends ON watch_replies(thread_id,id) WHERE source_sequence IS NULL AND generation>0",
 "CREATE INDEX IF NOT EXISTS watch_deliveries_status ON watch_deliveries(status)",
 "CREATE INDEX IF NOT EXISTS claude_codex_notices_unknown ON claude_codex_notices(id) WHERE status='UNKNOWN'",
 "CREATE INDEX IF NOT EXISTS claude_codex_notices_batched ON claude_codex_notices(id) WHERE status='BATCHED'",
 "CREATE INDEX IF NOT EXISTS pi_commands_request ON pi_commands(request_id)",
];
/// Speed only: a failed index leaves reads slower but never keeps the app from opening its data.
pub(super) fn migrate(c:&Connection)->Result<(),String>{
 for sql in INDEXES{if let Err(e)=c.execute_batch(sql){eprintln!("read index skipped: {e}");}}Ok(())
}
/// Stored form, for the migration test that compares every index in an upgraded database.
#[cfg(test)]pub(super) fn stored()->Vec<(String,String)>{INDEXES.iter().map(|s|{let s=s.replace(" IF NOT EXISTS","");(s.split(' ').nth(2).unwrap().to_string(),s)}).collect()}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn every_index_is_created_once_and_a_blocked_one_does_not_stop_opening(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("router.db");let names=|s:&RouterStore|s.with_connection(|c|{let mut q=c.prepare("SELECT name FROM sqlite_master WHERE type='index'").map_err(db_error)?;let r=q.query_map([],|r|r.get::<_,String>(0)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;Ok(r)}).unwrap();
  let s=RouterStore::open_at(&path).unwrap();for(name,_)in stored(){assert!(names(&s).contains(&name),"{name}");}
  s.with_connection(|c|c.execute_batch("DROP INDEX assistant_actions_status;CREATE TABLE assistant_actions_status(x)").map_err(db_error)).unwrap();drop(s);
  let s=RouterStore::open_at(&path).unwrap();assert!(names(&s).contains(&"watch_replies_unsettled".to_string()));
 }
 /// STARLING_REHEARSE_DB names a disposable copy, never the live database.
 #[test]#[ignore="explicit upgrade rehearsal on a copy"]fn rehearse_upgrade_on_a_copy(){
  let path=std::path::PathBuf::from(std::env::var("STARLING_REHEARSE_DB").unwrap());assert!(!path.to_string_lossy().contains("AgbrioData"));
  for pass in ["first open","second open"]{let t=std::time::Instant::now();let s=RouterStore::open_at(&path).unwrap();println!("{pass} {:?}",t.elapsed());let t=std::time::Instant::now();s.codex_watches().unwrap();println!("conversation list {:?}",t.elapsed());}
  // The start-up steps of versions without these indexes, on the upgraded file.
  let mut c=Connection::open(&path).unwrap();c.execute_batch("PRAGMA foreign_keys=ON").unwrap();migration::preflight(&c,13).unwrap();run_migrations(&mut c).unwrap();run_normal_feature_migrations(&mut c).unwrap();
  role_bridge::migrate(&mut c,&path).unwrap();endpoint_claims::migrate(&mut c,&path).unwrap();super::super::claude_code::migrate(&mut c,&path).unwrap();claude_manual::migrate(&mut c).unwrap();assistant_actions::migrate(&mut c).unwrap();conversation_creation::migrate(&mut c).unwrap();
  managed_conversations::migrate(&mut c).unwrap();patrol::migrate(&c).unwrap();bridge_notifications::migrate(&mut c).unwrap();goal_control::migrate(&c).unwrap();assistant_processed::migrate(&c).unwrap();
  assert_eq!(c.query_row("PRAGMA quick_check",[],|r|r.get::<_,String>(0)).unwrap(),"ok");println!("earlier start-up steps accept the upgraded file");
 }
 /// Reads that run on a timer or per open conversation, as the callers write them.
 #[test]fn repeated_reads_never_walk_the_receipt_history(){
  let d=tempfile::tempdir().unwrap();let s=RouterStore::open_at(d.path().join("router.db")).unwrap();
  s.with_connection(|c|{for (table,sql) in [
   ("a","SELECT 1 FROM assistant_actions a WHERE COALESCE(json_extract(a.input_json,'$.threadId'),json_extract(a.input_json,'$.target.threadId'))='t' AND a.status='READY' AND a.question IS NOT NULL AND a.answer IS NULL"),
   ("assistant_actions","SELECT 1 FROM assistant_actions WHERE json_extract(input_json,'$.threadId')='t' AND status='UNKNOWN'"),
   ("a","SELECT 1 FROM assistant_actions a WHERE json_extract(a.input_json,'$.threadId')='t' AND a.operation='SEND_CHAT'"),
   ("watch_replies","SELECT id,thread_id,status FROM watch_replies WHERE status IN ('SENDING','UNKNOWN') ORDER BY rowid"),
   ("watch_replies","SELECT id,thread_id FROM watch_replies WHERE status IN ('SENDING','UNKNOWN') AND status='SENDING' AND thread_id LIKE 'x%' AND updated_at<=1 ORDER BY rowid LIMIT 64"),
   ("r","SELECT COUNT(*) FROM watch_replies r WHERE r.thread_id='t' AND r.source_sequence IS NULL AND r.generation>0"),
   ("d","SELECT DISTINCT e.sequence,e.thread_id FROM codex_watch_events e JOIN watch_deliveries d ON d.event_sequence=e.sequence WHERE d.status IN ('PENDING','FAILED')"),
   ("claude_codex_notices","SELECT * FROM claude_codex_notices WHERE status='UNKNOWN' ORDER BY id LIMIT 16"),
   ("pi_commands","SELECT 1 FROM pi_commands WHERE request_id='r' AND status='READY'"),
  ]{
   let mut q=c.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).map_err(db_error)?;
   let plan=q.query_map([],|r|r.get::<_,String>(3)).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;
   // Reading a partial index end to end is fine: it holds only the few unfinished rows.
   let small=|p:&str|stored().iter().any(|(name,sql)|sql.contains(" WHERE ")&&p.ends_with(name.as_str()));
   assert!(!plan.iter().any(|p|p.starts_with(&format!("SCAN {table}"))&&!small(p)),"{sql}\n{plan:?}");
  }Ok(())}).unwrap();
 }
}
