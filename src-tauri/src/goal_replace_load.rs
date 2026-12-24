//! One replacement-only metadata load; never a turn or an automatic retry.
use std::time::Duration;
pub(crate) fn load<T>(request:impl FnOnce(Duration)->Result<T,String>)->Result<T,String>{
 // The light layer allows 60 seconds for the same single native request.
 // Keep the owner wait outside that bound, within the existing 120s CLI exchange.
 request(Duration::from_secs(90)).map_err(|error|format!("GOAL_REPLACE_LOAD_NOT_READY: {error}"))
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn waits_for_the_light_native_load_without_retrying_or_starting_a_turn(){
  let mut calls=0;
  let result=load(|timeout|{calls+=1;if timeout>Duration::from_secs(60){Ok("same native thread")}else{Err("Timed out waiting for Codex thread/resume".into())}});
  assert_eq!(result,Ok("same native thread"));assert_eq!(calls,1);
 }
 #[test]fn a_load_failure_is_a_specific_refusal_and_is_not_retried(){
  let mut calls=0;let result:Result<(),String>=load(|_|{calls+=1;Err("native timeout".into())});
  assert_eq!(calls,1);assert_eq!(result.unwrap_err(),"GOAL_REPLACE_LOAD_NOT_READY: native timeout");
 }
}
