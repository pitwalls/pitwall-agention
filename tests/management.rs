mod fake;
use fake::Operator;
use pitwall_extension_test::{ConnState,Element,Harness,Session,UiRequest};
use serde_json::json;
use std::{sync::Arc,time::Duration};
fn start(fake:Arc<Operator>)->Session{Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server","https://operator.example").secret("apiKey","test-operator-key").grant("net").grant("show.browser").serve(move|r,p|fake.handle(r,p)).open("main")}
fn groups(fake:&Operator){fake.state.lock().unwrap().groups=vec![json!({"id":1,"name":"Development","color":"blue","sessions":1}),json!({"id":2,"name":"Review","color":"green","sessions":0})];}
fn manage(tile:&mut Session){tile.click_key("advanced-tools").click_key("manage-connections");}
#[test]
fn group_crud_color_and_order_use_complete_group_identifiers(){
 let fake=Arc::new(Operator::default());groups(&fake);let mut tile=start(fake.clone());manage(&mut tile);tile.click_key("management-groups");
 tile.type_into("group-name","Release").click_key("create-group");assert_eq!(fake.state.lock().unwrap().groups.len(),3);
 tile.type_into("rename-group-1","Engineering").click_key("save-group-1").select_option("group-color-1","Purple").click_key("down-group-1");
 {let s=fake.state.lock().unwrap();assert_eq!(s.groups[0]["id"],2);assert_eq!(s.groups[1]["name"],"Engineering");assert_eq!(s.groups[1]["color"],"purple");}
 tile.click_key("remove-group-3");assert_eq!(fake.state.lock().unwrap().groups.len(),2);
}
#[test]
fn tag_truncation_keeps_whole_group_order_available_and_scope_failure_keeps_connection(){
 let fake=Arc::new(Operator::default());groups(&fake);fake.state.lock().unwrap().truncated_tags=true;let mut tile=start(fake.clone());manage(&mut tile);tile.click_key("management-groups");
 assert!(matches!(&tile.find_key("down-group-1").unwrap().node.element,Element::Button(b)if !b.disabled));
 tile.click_key("down-group-1");assert_eq!(fake.state.lock().unwrap().groups[0]["id"],2);
 fake.state.lock().unwrap().extra_status=Some(404);tile.type_into("rename-group-1","Denied").click_key("save-group-1");
 assert!(tile.text_snapshot().contains("sessions:write"));assert!(!tile.text_snapshot().contains("test-operator-key"));assert!(matches!(tile.status(),Some((ConnState::Ready,_))));
 assert_eq!(fake.state.lock().unwrap().groups.iter().find(|g|g["id"]==1).unwrap()["name"],"Development");
}
#[test]
fn group_assignment_and_paginated_session_log_preserve_read_boundary(){
 let fake=Arc::new(Operator::default());groups(&fake);{let mut s=fake.state.lock().unwrap();s.session_log=(1..=60).rev().map(|n|json!({"seq":n,"state":"working","note":format!("Update {n}"),"inferred":false,"created_at":"2026-12-01T00:00:00Z"})).collect();}
 let mut tile=start(fake.clone());manage(&mut tile);tile.select_option("session-group-builder-agent-one","Review").click_key("log-builder-agent-one");
 assert_eq!(fake.state.lock().unwrap().session_group,Some(2));assert!(tile.find_key("older-updates").is_some());
 tile.click_key("older-updates");fake.state.lock().unwrap().session_log.insert(0,json!({"seq":61,"state":"working","inferred":false,"note":"New update after loading"}));tile.click_key("read-updates");assert_eq!(fake.state.lock().unwrap().log_read,60);assert!(tile.text_snapshot().contains("#1 · working · Update 1"));
}
#[test]
fn attention_opens_native_registration_actions_and_scoped_web_fallback(){
 let fake=Arc::new(Operator::default());fake.state.lock().unwrap().pending_registrations=1;let mut tile=start(fake.clone());tile.click_key("agent-attention");
 assert!(tile.find_key("approve-9").is_some());assert!(tile.text_snapshot().contains("ABCDE-FGHJK"));assert!(!tile.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{..})));
 tile.toggle("confirm-history");fake.state.lock().unwrap().extra_status=Some(404);tile.click_key("approve-9");
 assert!(tile.text_snapshot().contains("sessions:approve"));tile.click_key("web-sessions");assert!(tile.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{url}if url.as_str()=="https://operator.example/sessions")));
 assert!(fake.state.lock().unwrap().registration_decision.is_none());
}
#[test]
fn bulk_actions_have_undo_snapshot_scope_and_no_stale_retry(){
 let fake=Arc::new(Operator::default());let mut tile=start(fake.clone());tile.click_key("advanced-tools").select_option("bulk-action","Decline open questions, read and archive").click_key("apply-bulk");
 assert!(fake.state.lock().unwrap().bulk_action.is_none());tile.click_key("take-back-1");tile.advance(Duration::from_secs(6));assert!(fake.state.lock().unwrap().bulk_action.is_none());
 tile.click_key("apply-bulk").advance(Duration::from_secs(6));let s=fake.state.lock().unwrap();let action=s.bulk_action.as_ref().unwrap();assert_eq!(action["expected"],1);assert_eq!(action["filters"],json!({"include_archived":true}));assert!(s.answered&&s.archived);
 drop(s);
 let fake=Arc::new(Operator::default());fake.state.lock().unwrap().bulk_status=Some(409);let mut tile=start(fake.clone());tile.click_key("advanced-tools").click_key("apply-bulk").advance(Duration::from_secs(6));assert!(tile.text_snapshot().contains("Nothing was applied"));
 tile.advance(Duration::from_secs(6));assert_eq!(fake.state.lock().unwrap().requests.iter().filter(|(_,u,_)|u.ends_with("/threads/actions/matching")).count(),1);
}

#[test]
fn bulk_limit_is_500_and_larger_result_sets_require_narrowing(){
 for(total,disabled)in[(500,false),(501,true)]{let fake=Arc::new(Operator::default());fake.state.lock().unwrap().list_total=Some(total);let mut tile=start(fake.clone());tile.click_key("advanced-tools");assert!(matches!(&tile.find_key("apply-bulk").unwrap().node.element,Element::Button(b)if b.disabled==disabled));if disabled{assert!(tile.text_snapshot().contains("Narrow the server search"));}assert!(fake.state.lock().unwrap().bulk_action.is_none());}
}
#[test]
fn registration_can_choose_new_identity_group_and_tags_without_claiming_existing_history(){
 let fake=Arc::new(Operator::default());groups(&fake);fake.state.lock().unwrap().pending_registrations=1;let mut tile=start(fake.clone());tile.click_key("agent-attention");
 tile.type_into("registration-agent-9","reviewer").type_into("registration-session-9","new-session").select_option("registration-group-9","Review").type_into("registration-tags-9","release, urgent").click_key("approve-9");
 assert_eq!(fake.state.lock().unwrap().registration_decision,Some(json!({"agent":{"name":"reviewer","existing":false},"session":{"name":"new-session","existing":false,"group":2,"tags":["release","urgent"]}})));
 assert!(tile.find_key("approve-9").is_none());assert!(tile.find_key("revoke-9").is_some());
}
#[test]
fn changing_registration_identity_resets_history_acknowledgement_and_invalid_names_disable_approval(){
 let fake=Arc::new(Operator::default());fake.state.lock().unwrap().pending_registrations=1;let mut tile=start(fake.clone());tile.click_key("agent-attention").toggle("confirm-history");
 tile.type_into("registration-agent-9","other").type_into("registration-agent-9","builder");
 assert!(matches!(&tile.find_key("approve-9").unwrap().node.element,Element::Button(b)if b.disabled));
 tile.type_into("registration-agent-9","Bad Name");assert!(tile.text_snapshot().contains("Names must start"));assert!(fake.state.lock().unwrap().registration_decision.is_none());
}
#[test]
fn log_page_ending_at_zero_has_no_invalid_before_zero_request(){
 let fake=Arc::new(Operator::default());{let mut s=fake.state.lock().unwrap();s.session_log=(0..50).rev().map(|n|json!({"seq":n,"state":"idle","inferred":false})).collect();}
 let mut tile=start(fake.clone());manage(&mut tile);tile.click_key("log-builder-agent-one");assert!(tile.find_key("older-updates").is_none());
}
#[test]
fn selected_bulk_uses_global_ids_and_the_listed_message_boundary(){
 let fake=Arc::new(Operator::default());let mut tile=start(fake.clone());tile.click_key("advanced-tools").click_key("choose-threads").toggle("select-thread-7").click_key("apply-bulk").advance(Duration::from_secs(6));
 assert_eq!(fake.state.lock().unwrap().bulk_action,Some(json!({"action":"read","threads":[{"thread_id":7,"through":3}]})));
 assert!(fake.state.lock().unwrap().requests.iter().any(|(_,url,_)|url.ends_with("/api/threads/actions")));
}
#[test]
fn changing_server_cancels_a_queued_bulk_action(){
 let fake=Arc::new(Operator::default());let mut tile=start(fake.clone());tile.click_key("advanced-tools").click_key("apply-bulk");fake.wake();tile.set_setting("server",Some("https://second.example"));tile.advance(Duration::from_secs(6));assert!(fake.state.lock().unwrap().bulk_action.is_none());
}
#[test]
fn many_sessions_are_paged_and_searchable_without_overflowing_native_frames(){
 let fake=Arc::new(Operator::default());fake.state.lock().unwrap().extra_sessions=44;let mut tile=start(fake);manage(&mut tile);
 assert!(tile.text_snapshot().contains("45 sessions · page 1 of 3"));assert!(tile.find_key("log-builder-session-020").is_none());tile.click_key("next-sessions");assert!(tile.find_key("log-builder-session-020").is_some());
 tile.type_into("session-search","session-043");assert!(tile.text_snapshot().contains("1 sessions · page 1 of 1"));assert!(tile.find_key("log-builder-session-043").is_some());
}
#[test]
fn a_pending_log_request_prevents_switching_to_another_sessions_log(){
 let fake=Arc::new(Operator::default());{let mut s=fake.state.lock().unwrap();s.extra_sessions=1;s.hold_log=true;}let mut tile=start(fake);manage(&mut tile);tile.click_key("log-builder-agent-one");
 assert!(matches!(&tile.find_key("log-builder-session-000").unwrap().node.element,Element::Button(b)if b.disabled));assert!(tile.find_key("read-updates").is_none());
}
#[test]
fn browser_only_tools_use_contextual_routes_without_forbidden_api_requests(){
 let fake=Arc::new(Operator::default());let mut tile=start(fake.clone());tile.click_key("web-thread-tools");tile.click_key("new-thread").click_key("web-compose-tools");
 assert!(tile.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{url}if url.as_str()=="https://operator.example/t/7")));
 assert!(tile.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{url}if url.as_str()=="https://operator.example/sessions/builder/agent-one")));
 assert!(!fake.state.lock().unwrap().requests.iter().any(|(_,url,_)|url.contains("/api/web/")||url.contains("/api/settings")||url.contains("/api/drafts")));
}
