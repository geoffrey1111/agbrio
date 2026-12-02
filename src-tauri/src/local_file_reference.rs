fn drive(s:&str)->bool{let b=s.as_bytes();b.len()>2&&b[0].is_ascii_alphabetic()&&b[1]==b':'&&matches!(b[2],b'/'|b'\\')}
pub(super) fn local_reference(decoded:&str)->&str{
 let mut raw=decoded.strip_prefix("file:///").unwrap_or(decoded);
 for prefix in ["http://tauri.localhost/","https://tauri.localhost/","tauri://localhost/"] {
  if let Some(rest)=raw.strip_prefix(prefix){if drive(rest)||rest.strip_prefix('/').is_some_and(drive){raw=rest;break;}}
 }
 if let Some(rest)=raw.strip_prefix('/'){if drive(rest){raw=rest;}}
 fn strip(v:&str)->Option<&str>{v.rsplit_once(':').filter(|(_,n)|!n.is_empty()&&n.chars().all(|c|c.is_ascii_digit())).map(|(p,_)|p)}
 // Strip at most two numeric suffixes, never the drive separator.
 let first=strip(raw).unwrap_or(raw);strip(first).unwrap_or(first)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn handles_rooted_drive_and_known_tauri_origin(){
  for s in ["D:/资料/a.md","/D:/资料/a.md","file:///D:/资料/a.md","http://tauri.localhost/D:/资料/a.md"]{assert_eq!(local_reference(s),"D:/资料/a.md");}
  assert_eq!(local_reference("/D:/work/a.ts:12:3"),"D:/work/a.ts");
 }
 #[test]fn does_not_reinterpret_other_origins_or_unix_roots(){
  for s in ["https://example.com/D:/a.md","/tmp/a.md","//server/share/a.md"]{assert_eq!(local_reference(s),s);}
 }
}
