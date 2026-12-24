//! Owner-only local dismissal metadata. Never a native answer or receipt.
use super::*;
fn saved(c:&Connection)->Result<Option<String>,String>{c.query_row("SELECT json FROM owner_question_closures WHERE singleton=1",[],|r|r.get(0)).optional().map_err(db_error)}
impl RouterStore{
 pub fn closed_async_questions(&self)->Result<Vec<serde_json::Value>,String>{self.with_connection(|c|{let raw=saved(c)?;raw.map(|s|serde_json::from_str(&s).map_err(|_|"QUESTION_CLOSURE_INVALID".into())).unwrap_or_else(||Ok(vec![]))})}
 pub fn close_async_question(&self,thread:&str,generation:i64,request:&str,revision:i64)->Result<(),String>{self.with_connection(|c|{
  let mut rows:Vec<serde_json::Value>=saved(c)?.map(|s|serde_json::from_str(&s)).transpose().map_err(|_|"QUESTION_CLOSURE_INVALID")?.unwrap_or_default();
  let marker=serde_json::json!({"threadId":thread,"generation":generation,"requestId":request,"revision":revision});
  if !rows.contains(&marker){if rows.len()>=128{rows.remove(0);}rows.push(marker);c.execute("INSERT INTO owner_question_closures(singleton,json,updated_at) VALUES(1,?1,?2) ON CONFLICT(singleton) DO UPDATE SET json=excluded.json,updated_at=excluded.updated_at",params![serde_json::to_string(&rows).map_err(|_|"QUESTION_CLOSURE_INVALID")?,now()]).map_err(db_error)?;}Ok(())
 })}
}
#[cfg(test)]mod tests{use super::*;#[test]fn closure_is_persistent_exact_and_bounded(){let d=tempfile::tempdir().unwrap();let p=d.path().join("db");let s=RouterStore::open_at(p.clone()).unwrap();for i in 0..140{s.close_async_question("t",1,&format!("q{i}"),1).unwrap();}assert_eq!(s.closed_async_questions().unwrap().len(),128);s.close_async_question("t",1,"q139",1).unwrap();assert_eq!(s.closed_async_questions().unwrap().len(),128);drop(s);let s=RouterStore::open_at(p).unwrap();let v=s.closed_async_questions().unwrap();assert_eq!(v[127]["requestId"],"q139");}}
