//! Print neutral UI key paths for isolated native app fixtures; no real server.
#[path="../tests/fake/mod.rs"] mod fake;
use std::sync::Arc;
use pitwall_extension_test::Harness;
fn main(){
 let api=Arc::new(fake::Operator::default());{let mut s=api.state.lock().unwrap();s.pending_registrations=1;s.groups=vec![serde_json::json!({"id":1,"name":"Development","color":"blue","sessions":1})];}
 let fake=api.clone();
 let mut tile=Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server","https://operator.example").secret("apiKey","test-operator-key").grant("net").serve(move|r,p|fake.handle(r,p)).open("main");
 for key in ["advanced-tools","agent-attention","new-thread","web-thread-tools"]{println!("{key}: {}",tile.find_key(key).unwrap().key_path);}
 tile.click_key("advanced-tools");for key in ["manage-connections","load-registrations","apply-bulk"]{println!("{key}: {}",tile.find_key(key).unwrap().key_path);}
 tile.click_key("manage-connections");for key in ["management-groups","management-registrations","log-builder-agent-one"]{println!("{key}: {}",tile.find_key(key).unwrap().key_path);}
 tile.click_key("management-groups");for key in ["create-group","down-group-1"]{println!("{key}: {}",tile.find_key(key).unwrap().key_path);}
}
