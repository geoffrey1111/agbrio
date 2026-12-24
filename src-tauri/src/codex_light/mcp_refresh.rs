//! Catalog verification only: never call a business tool while checking metadata.
use serde_json::Value;
pub(super) fn fallback_description_present(v:&Value)->bool{
 fn description(v:&Value)->bool{v.get("description").and_then(Value::as_str).is_some_and(|s|s.contains("SendConversationFallback")&&s.contains("DeliveryHelp"))}
 match v{
  Value::Object(m)=>{if m.get("name").and_then(Value::as_str).is_some_and(|n|n.ends_with("starling_read_chat"))&&description(v){return true;}m.iter().any(|(name,value)|name.ends_with("starling_read_chat")&&description(value)||fallback_description_present(value))},
  Value::Array(a)=>a.iter().any(fallback_description_present),_=>false
 }
}
#[cfg(test)]mod tests{use super::*;use serde_json::json;#[test]fn rc222_only_the_real_read_chat_description_proves_freshness(){assert!(fallback_description_present(&json!({"tools":{"agbrio_cloud_starling_read_chat":{"description":"DeliveryHelp then SendConversationFallback"}}})));assert!(!fallback_description_present(&json!({"description":"DeliveryHelp SendConversationFallback","name":"unrelated"})));assert!(!fallback_description_present(&json!({"name":"starling_read_chat","description":"old description"})));}}
