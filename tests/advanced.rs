mod fake;
use fake::Operator;
use pitwall_extension_test::{Harness, Session};
use std::{sync::Arc, time::Duration};
fn start(fake: Arc<Operator>) -> Session {
    Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server", "https://operator.example")
        .secret("apiKey", "test-operator-key").grant("net").project_file("logs/build.log", "build passed")
        .serve(move |r,p|fake.handle(r,p)).open("main")
}
#[test]
fn search_explodes_array_filters_and_saved_views_keep_their_semantics() {
    let fake=Arc::new(Operator::default()); let mut tile=start(fake.clone());
    tile.click_key("advanced-tools").type_into("query-search","release notes").type_into("query-tag","release, urgent").click_key("apply-search");
    assert!(fake.state.lock().unwrap().requests.iter().any(|(_,url,_)|url.contains("search=release%20notes")&&url.contains("tag=release&tag=urgent")));
    tile.type_into("view-name","Releases").click_key("save-view").click_key("load-views");
    assert!(tile.find_key("view-4").is_some());
    assert_eq!(fake.state.lock().unwrap().saved_views[0]["view"]["tag"],serde_json::json!(["release","urgent"]));
    tile.click_key("clear-search").click_key("view-4"); assert!(tile.find_text("Releases").is_some());
}
#[test]
fn approving_existing_session_requires_history_acknowledgement_and_exact_mapping() {
    let fake=Arc::new(Operator::default());let mut tile=start(fake.clone());
    tile.click_key("advanced-tools").click_key("load-registrations");
    assert!(tile.text_snapshot().contains("Approve existing session\" disabled"));
    assert!(fake.state.lock().unwrap().registration_decision.is_none());
    tile.toggle("confirm-history").click_key("approve-9");
    assert_eq!(fake.state.lock().unwrap().registration_decision,Some(serde_json::json!({"agent":{"name":"builder","existing":true},"session":{"name":"agent-one","existing":true}})));
}
#[test]
fn optional_scope_error_preserves_connected_inbox_and_redacts_response_body() {
    let fake=Arc::new(Operator::default());fake.state.lock().unwrap().extra_status=Some(404);
    let mut tile=start(fake);tile.click_key("advanced-tools").click_key("load-registrations");
    let snapshot=tile.text_snapshot();assert!(snapshot.contains("sessions:approve"));assert!(!snapshot.contains("test-operator-key"));assert!(tile.find_key("back-to-inbox").is_some());tile.click_key("back-to-inbox");assert!(tile.text_snapshot().contains("Publish this release?"));
}
#[test]
fn file_access_is_optional_and_upload_is_not_sent_until_reply_undo_expires() {
    let fake=Arc::new(Operator::default());let mut tile=start(fake.clone());
    tile.type_into("upload-path","logs/build.log").click_key("upload-file");
    assert!(tile.text_snapshot().contains("Allow project file reading"));assert!(fake.state.lock().unwrap().uploads.is_empty());
    fake.wake();tile.grant("files.read");tile.type_into("upload-path","logs/build.log").click_key("upload-file");
    assert_eq!(fake.state.lock().unwrap().uploads,[b"build passed".to_vec()]);
    tile.type_into("reply","Build output attached.").click_key("send-reply");assert!(fake.state.lock().unwrap().writes.is_empty());
    tile.advance(Duration::from_secs(6));assert_eq!(fake.state.lock().unwrap().writes[0]["attachments"],serde_json::json!([{"upload":"abcdefghijklmnopqrstuv"}]));
}
#[test]
fn attachment_preview_uses_authenticated_api_and_save_needs_separate_permission() {
    let fake=Arc::new(Operator::default());fake.state.lock().unwrap().attachments=true;
    let mut tile=start(fake.clone());tile.click_key("preview-file-3-result.png");assert!(tile.text_snapshot().contains("build passed"));
    tile.click_key("save-file-3-result.png");assert!(tile.text_snapshot().contains("Allow project file writing"));
    fake.wake();tile.grant("files.write");tile.click_key("save-file-3-result.png");
    assert!(tile.text_snapshot().contains("Saved agention-downloads/7-3-result.png"),"{}",tile.text_snapshot());
}
#[test]
fn new_thread_has_undo_and_uses_session_route_without_seen_cursor() {
    let fake=Arc::new(Operator::default());let mut tile=start(fake.clone());
    tile.click_key("new-thread").type_into("new-title","Review plan").type_into("compose-text","Please review the plan.").click_key("send-compose");
    assert!(fake.state.lock().unwrap().starts.is_empty());tile.click_key("take-back-1");assert!(tile.text_snapshot().contains("Review plan"));
    tile.click_key("send-compose").advance(Duration::from_secs(6));let s=fake.state.lock().unwrap();assert_eq!(s.starts.len(),1);assert_eq!(s.starts[0]["title"],"Review plan");assert!(s.starts[0].get("seen_through").is_none());
}
#[test]
fn replacing_a_person_message_keeps_files_and_live_answers_and_server_rejects_foreign_edits() {
    for foreign in [false,true] {
        let fake=Arc::new(Operator::default());{let mut s=fake.state.lock().unwrap();s.operator_message=true;s.attachments=true;s.answered=true;s.foreign_edit=foreign;}
        let mut tile=start(fake.clone());tile.click_key("edit-message-3").type_into("compose-text","Updated summary.").click_key("send-compose").advance(Duration::from_secs(6));
        let s=fake.state.lock().unwrap();
        if foreign {assert!(s.writes.is_empty());assert!(tile.text_snapshot().contains("Only the message's author can edit it"));assert!(tile.find_key("send-compose").is_some());}
        else {assert_eq!(s.writes[0]["replaces"],3);assert_eq!(s.writes[0]["attachments"],serde_json::json!([{"keep":"result.png"}]));assert_eq!(s.writes[0]["answers"],serde_json::json!([{"ask":2,"declined":true}]));}
    }
}

#[test]
fn replacing_text_keeps_metadata_even_when_attachment_bytes_are_missing(){
    let fake=Arc::new(Operator::default());{let mut s=fake.state.lock().unwrap();s.operator_message=true;s.attachments=true;s.missing_attachment=true;}
    let mut tile=start(fake.clone());
    assert!(tile.text_snapshot().contains("unavailable"));
    tile.click_key("edit-message-3").type_into("compose-text","Keep the original file record.").click_key("send-compose").advance(Duration::from_secs(6));
    assert_eq!(fake.state.lock().unwrap().writes[0]["attachments"],serde_json::json!([{"keep":"result.png"}]));
}
