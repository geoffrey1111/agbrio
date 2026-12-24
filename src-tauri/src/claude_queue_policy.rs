//! State eligibility only, not permission, control-lease or delivery readiness.
pub(crate) fn blocker(state:Option<&str>)->Option<&'static str>{
 match state{
  Some("RUNNING"|"SESSION_START"|"COMPLETE"|"EMPTY")=>None,
  Some("WAITING_DECISION")=>Some("CLAUDE_NATIVE_APPROVAL_PENDING"),
  None=>Some("CLAUDE_SESSION_UNAVAILABLE"),
  _=>Some("CLAUDE_QUEUE_STATE_NOT_READY"),
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn resume_new_state_diagnosis_preserves_the_exact_existing_queue_allowlist(){
  for state in ["RUNNING","SESSION_START","COMPLETE","EMPTY"]{assert_eq!(blocker(Some(state)),None);}
  for state in ["FAILED","INTERRUPTED","LIMITED","UNKNOWN"]{assert_eq!(blocker(Some(state)),Some("CLAUDE_QUEUE_STATE_NOT_READY"));}
  assert_eq!(blocker(Some("WAITING_DECISION")),Some("CLAUDE_NATIVE_APPROVAL_PENDING"));assert_eq!(blocker(None),Some("CLAUDE_SESSION_UNAVAILABLE"));
 }
}
