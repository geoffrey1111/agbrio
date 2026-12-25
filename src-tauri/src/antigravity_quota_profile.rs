//! Validate only the owned quota CLI profile; never follow reparse points.
use std::{fs,path::Path,time::{Duration,Instant}};
fn checked(path:&Path)->Result<fs::Metadata,&'static str>{
 let meta=fs::symlink_metadata(path).map_err(|_|"QUOTA_PROFILE_UNSAFE")?;
 #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("QUOTA_PROFILE_UNSAFE")}}
 if meta.file_type().is_symlink(){return Err("QUOTA_PROFILE_UNSAFE")}
 Ok(meta)
}
pub(crate) fn validate(profile:&Path)->Result<(),&'static str>{
 validate_with_budget(profile,512,Duration::from_secs(2))
}
fn validate_with_budget(profile:&Path,max_directories:usize,budget:Duration)->Result<(),&'static str>{
 let started=Instant::now();
 if !checked(profile)?.is_dir(){return Err("QUOTA_PROFILE_UNSAFE")}
 let gemini=profile.join(".gemini");
 match fs::symlink_metadata(&gemini){
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(()),
  Err(_)=>return Err("QUOTA_PROFILE_UNSAFE"),Ok(_)=>{}
 }
 if !checked(&gemini)?.is_dir(){return Err("QUOTA_PROFILE_UNSAFE")}
 let mut paths=vec![gemini];let mut directories=1;
 while let Some(path)=paths.pop(){
  if started.elapsed()>=budget{return Err("QUOTA_PROFILE_CHECK_TIMEOUT")}
  for entry in fs::read_dir(&path).map_err(|_|"QUOTA_PROFILE_UNSAFE")?{
   if started.elapsed()>=budget{return Err("QUOTA_PROFILE_CHECK_TIMEOUT")}
   let path=entry.map_err(|_|"QUOTA_PROFILE_UNSAFE")?.path();
   // Validate every entry, but stream regular files. Retained native logs
   // neither exhaust a directory budget nor accumulate in a path queue.
   if checked(&path)?.is_dir(){
    directories+=1;if directories>max_directories{return Err("QUOTA_PROFILE_CHECK_LIMIT")}
    paths.push(path);
   }
  }
 }
 Ok(())
}
#[cfg(test)]mod tests{
 use super::*;
 use std::sync::atomic::{AtomicU64,Ordering};
 fn fixture()->std::path::PathBuf{
  static NEXT:AtomicU64=AtomicU64::new(0);
  let path=std::env::temp_dir().join(format!("agy-quota-profile-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::SeqCst)));
  fs::create_dir_all(&path).unwrap();path
 }
 #[test]fn retained_regular_cli_logs_do_not_make_a_safe_profile_unsafe(){
  let profile=fixture();let logs=profile.join(".gemini/antigravity-cli/log");fs::create_dir_all(&logs).unwrap();
  for n in 0..600{fs::write(logs.join(format!("cli-{n}.log")),b"retained diagnostic").unwrap()}
  assert_eq!(validate(&profile),Ok(()));
 }
 #[test]fn excessive_directory_structure_is_a_bounded_check_limit_not_an_unsafe_link(){
  let profile=fixture();let gemini=profile.join(".gemini");fs::create_dir_all(&gemini).unwrap();
  for n in 0..513{fs::create_dir(gemini.join(format!("dir-{n}"))).unwrap()}
  assert_eq!(validate(&profile),Err("QUOTA_PROFILE_CHECK_LIMIT"));
 }
 #[test]fn a_real_link_to_another_directory_is_still_rejected(){
  let profile=fixture();let gemini=profile.join(".gemini");fs::create_dir_all(&gemini).unwrap();let outside=fixture();let link=gemini.join("outside");
  #[cfg(windows)]{
   use std::os::windows::process::CommandExt;
   let result=std::process::Command::new("cmd.exe").args(["/d","/c","mklink","/J"]).arg(&link).arg(&outside).creation_flags(0x08000000).output().unwrap();assert!(result.status.success());
  }
  #[cfg(unix)]std::os::unix::fs::symlink(&outside,&link).unwrap();
  let result=validate(&profile);
  // Take the link away again: a link left in .build-tmp stops the release script from cleaning it.
  #[cfg(windows)]fs::remove_dir(&link).unwrap();
  #[cfg(unix)]fs::remove_file(&link).unwrap();
  assert_eq!(result,Err("QUOTA_PROFILE_UNSAFE"));
 }
 #[test]fn a_scan_deadline_never_admits_a_profile_without_finishing_its_check(){
  let profile=fixture();fs::create_dir(profile.join(".gemini")).unwrap();
  assert_eq!(validate_with_budget(&profile,512,Duration::ZERO),Err("QUOTA_PROFILE_CHECK_TIMEOUT"));
 }
}
