//! Bounded status reminders; never a retry of an uncertain native attempt.
pub(super) const MAX_ROUNDS:u32=4;
pub(super) fn next_round(first:i64,at:i64,interval:i64,rounds:u32,status:Option<&str>)->bool{
 if rounds>=MAX_ROUNDS||matches!(status,Some("QUEUED"|"SENDING"|"UNKNOWN"|"FAILED"|"ACKNOWLEDGED")){return false}
 if rounds==0{return true}
 if !matches!(status,Some("SENT"|"CANCELLED")){return false}
 let due=if status==Some("CANCELLED"){interval}else{interval.saturating_mul(1i64<<rounds)};
 at.saturating_sub(first)>=due
}
pub(super) fn idle_escalation(age:i64,complete:bool,running:usize,has_focus_work:bool)->bool{
 complete&&running==0&&has_focus_work&&age>=60*60_000
}
pub(super) fn established_work_since(first:Option<i64>,at:i64,current_exact_work:bool)->Option<i64>{
 first.filter(|since|current_exact_work&&*since>=0&&*since<=at&&at-*since>=60*60_000)
}
#[cfg(test)]mod tests{
 use super::*;const M:i64=60_000;
 #[test]fn three_hours_repeat_but_bound_each_episode(){let mut rounds=0;let mut sent=vec![];for m in (0..=360).step_by(30){if next_round(0,m*M,30*M,rounds,Some("SENT")){rounds+=1;sent.push(m)}}assert_eq!(sent,vec![0,60,120,240]);assert_eq!(rounds,4);}
 #[test]fn cancelled_next_check_is_a_new_round_unknown_and_pending_never_repeat(){assert!(next_round(0,30*M,30*M,1,Some("CANCELLED")));for status in ["UNKNOWN","QUEUED","SENDING","FAILED","ACKNOWLEDGED","UNRECOGNIZED"]{assert!(!next_round(0,180*M,30*M,1,Some(status)));}assert!(!next_round(0,180*M,30*M,1,None));assert!(!next_round(0,180*M,30*M,4,Some("CANCELLED")));}
 #[test]fn idle_hour_requires_complete_zero_running_observation_and_work(){assert!(idle_escalation(60*M,true,0,true));assert!(!idle_escalation(59*M,true,0,true));assert!(!idle_escalation(90*M,false,0,true));assert!(!idle_escalation(90*M,true,1,true));assert!(!idle_escalation(90*M,true,0,false));}
 #[test]fn resume_new_existing_work_evidence_is_immediate_only_for_current_identity_and_an_old_enough_stamp(){
  assert_eq!(established_work_since(Some(0),60*M,true),Some(0));
  assert_eq!(established_work_since(Some(0),59*M,true),None);
  assert_eq!(established_work_since(Some(0),180*M,false),None);
  assert_eq!(established_work_since(None,180*M,true),None);
  assert_eq!(established_work_since(Some(181*M),180*M,true),None);
 }
}
