pub const AUTO_FRESH_MS:i64=15*60*1000;
pub const FAILURE_COOLDOWN_SECS:u64=5*60;
pub fn due(available:bool,observed:i64,now:i64,last_elapsed:Option<std::time::Duration>)->bool{
 if available&&observed>0&&observed<=now&&now-observed<AUTO_FRESH_MS{return false}
 last_elapsed.is_none_or(|elapsed|elapsed.as_secs()>=FAILURE_COOLDOWN_SECS)
}
#[cfg(test)]mod tests{
 use super::*;use std::time::Duration;
 #[test]fn fresh_success_avoids_native_launch_for_fifteen_minutes(){assert!(!due(true,1000,900999,None));assert!(due(true,1000,901000,None));}
 #[test]fn failures_cool_down_and_cold_read_launches_once(){assert!(due(false,0,1,None));assert!(!due(false,0,1,Some(Duration::from_secs(299))));assert!(due(false,0,1,Some(Duration::from_secs(300))));}
 #[test]fn future_or_invalid_cache_does_not_suppress_recovery(){assert!(due(true,2000,1000,None));assert!(due(true,0,1000,None));}
}
