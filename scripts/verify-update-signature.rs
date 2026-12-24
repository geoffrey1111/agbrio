use base64ct::{Base64,Encoding};
fn main(){
 let a:Vec<_>=std::env::args().collect();assert_eq!(a.len(),4);let root=std::path::Path::new(&a[1]);let config:serde_json::Value=serde_json::from_slice(&std::fs::read(&a[2]).unwrap()).unwrap();
 let manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(root.join("latest.json")).unwrap()).unwrap();let version=a[3].as_str();assert_eq!(manifest["version"],version);
 let name=format!("Starling_{version}_x64-setup.exe");let encoded=std::fs::read_to_string(root.join(format!("{name}.sig"))).unwrap();assert_eq!(manifest["platforms"]["windows-x86_64"]["signature"].as_str(),Some(encoded.trim()));assert_eq!(manifest["platforms"]["windows-x86_64"]["url"],format!("https://github.com/geoffrey1111/starling-agents/releases/download/v{version}/{name}"));
 let public=String::from_utf8(Base64::decode_vec(config["plugins"]["updater"]["pubkey"].as_str().unwrap()).unwrap()).unwrap();let signature=String::from_utf8(Base64::decode_vec(encoded.trim()).unwrap()).unwrap();
 let key=minisign_verify::PublicKey::decode(&public).unwrap();let sig=minisign_verify::Signature::decode(&signature).unwrap();let mut bytes=std::fs::read(root.join(name)).unwrap();assert!(bytes.len()>1024*1024);key.verify(&bytes,&sig,true).unwrap();let i=bytes.len()-1;bytes[i]^=1;assert!(key.verify(&bytes,&sig,true).is_err());println!("MANIFEST_MATCH=true\nSIGNATURE_VALID=true\nTAMPERED_BYTES_REJECTED=true");
}
