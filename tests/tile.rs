mod fake;
use fake::Operator;
use pitwall_extension_test::{agent, ConnState, Harness, Session, ToolbarBadge, Row};
use std::{sync::Arc,time::Duration};

fn harness(fake:Arc<Operator>) -> Harness {
    Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server","https://operator.example")
        .secret("apiKey","test-operator-key").grant("net").grant("agents.read")
        .agent(agent("agent-one","Builder")).serve(move |req,reply| fake.handle(req,reply))
}
fn start() -> (Arc<Operator>,Session) {
    let fake=Arc::new(Operator::default());
    let tile=harness(fake.clone()).open("main");
    (fake,tile)
}
#[test]
fn lists_threads_groups_sessions_and_exposes_questions() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    assert!(tile.find_text("Builder ·").is_some(),"{}",tile.text_snapshot());
    assert!(tile.find_text("Prepare release").is_some());
    assert_eq!(tile.asks().len(),1);
    assert_eq!(tile.asks()[0].from.as_deref(),Some("agent-one"));
    assert!(matches!(tile.badges().as_slice(), [b] if b.row == Row::Agent("agent-one".into()) && b.count == Some(1)));
    assert!(matches!(tile.toolbar().badge, Some((ToolbarBadge::Count(1), _))));
    assert!(matches!(tile.status(), Some((ConnState::Ready, _))));
    assert_eq!(fake.state.lock().unwrap().waits.len(),1);
}
#[test]
fn narrow_thread_navigation_preserves_drafts_and_can_answer_then_resize() {
    let (fake, mut tile) = start();
    tile.wait_for_text("Publish this release?", Duration::from_secs(3));
    tile.resize("main", 320., 640.);
    assert!(matches!(tile.find_key("inbox-thread-list").unwrap_or_else(|| panic!("{}", tile.text_snapshot())).node.element, pitwall_extension_test::Element::Disclosure(d) if !d.open));
    tile.type_into("answer-2", "After review");
    tile.toggle("inbox-thread-list").click_key("builder:agent-one:7");
    assert!(matches!(tile.find_key("inbox-thread-list").unwrap_or_else(|| panic!("{}", tile.text_snapshot())).node.element, pitwall_extension_test::Element::Disclosure(d) if !d.open));
    assert!(tile.text_snapshot().contains("After review"));
    tile.click_key("send-answer").advance(Duration::from_secs(6));
    assert_eq!(fake.state.lock().unwrap().writes[0]["answers"][0]["text"], "After review");
    tile.resize("main", 1000., 720.);
    assert!(tile.find_key("inbox-panes").is_some());
    assert!(tile.find_key("inbox-thread-list").is_none());
}

#[test]
fn a_narrow_search_exposes_results_and_can_clear_an_empty_filter() {
    let (_, mut tile) = start();
    tile.wait_for_text("Publish this release?", Duration::from_secs(3));
    tile.resize("main", 320., 640.).type_into("search", "no matching thread");
    assert!(matches!(tile.find_key("inbox-thread-list").unwrap_or_else(|| panic!("{}", tile.text_snapshot())).node.element, pitwall_extension_test::Element::Disclosure(d) if d.open));
    assert!(tile.text_snapshot().contains("No matching threads"));
    tile.click_key("thread-list-empty");
    assert!(tile.find_key("builder:agent-one:7").is_some());
    assert!(!tile.text_snapshot().contains("No matching threads"));
}
#[test]
fn answers_a_suggestion_immediately_without_advancing_the_clock() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    tile.click_key("pick-0").click_key("send-answer");
    assert_eq!(fake.state.lock().unwrap().writes.len(),1);
    let s=fake.state.lock().unwrap();
    assert_eq!(s.writes.len(),1);
    assert_eq!(s.writes[0]["answers"][0]["picks"],serde_json::json!([0]));
}
#[test]
fn an_answer_in_flight_shows_progress_and_does_not_send_again() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    fake.state.lock().unwrap().hold_writes=true;
    tile.resize("main",320.,640.).click_key("pick-0").click_key("send-answer");
    assert_eq!(fake.state.lock().unwrap().writes.len(),1);
    assert!(tile.text_snapshot().contains("Sending your answer"));
    assert!(matches!(tile.find_key("send-answer").unwrap().node.element,pitwall_extension_test::Element::Button(ref button) if button.disabled));
    tile.advance(Duration::from_secs(8));assert_eq!(fake.state.lock().unwrap().writes.len(),1);
    fake.release_writes();tile.settle();assert!(tile.asks().is_empty());
}
#[test]
fn own_words_decline_and_reply_use_operator_messages() {
    for decline in [false,true] {
        let (fake,mut tile)=start();
        tile.wait_for_text("Publish this release?",Duration::from_secs(3));
        if decline { tile.click_key("decline"); }
        else { tile.type_into("answer-2","After review").click_key("send-answer"); }
        tile.advance(Duration::from_secs(6));
        let s=fake.state.lock().unwrap();
        assert_eq!(s.writes.len(),1,"{}",tile.text_snapshot());
        if decline { assert_eq!(s.writes[0]["answers"][0]["declined"],true); }
        else { assert_eq!(s.writes[0]["answers"][0]["text"],"After review"); }
    }
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    tile.type_into("reply","The review is underway.").click_key("send-reply");
    tile.advance(Duration::from_secs(6));
    assert_eq!(fake.state.lock().unwrap().writes[0]["text"],"The review is underway.");
}
#[test]
fn mark_read_and_archive_only_through_loaded_messages() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    tile.click_key("mark-read");
    assert!(fake.state.lock().unwrap().read);
    if tile.find_key("back-to-inbox").is_some(){tile.click_key("back-to-inbox");}
    tile.click_key("decline").advance(Duration::from_secs(6));
    tile.click_key("archive");
    tile.wait_for_text("Archived",Duration::from_secs(3));
    assert!(tile.text_snapshot().contains("Your inbox is clear"));
    assert!(fake.state.lock().unwrap().archived);
    assert!(tile.asks().is_empty());
}
#[test]
fn invalid_key_is_signed_out_without_retrying_or_showing_stale_questions() {
    let fake=Arc::new(Operator::default()); fake.state.lock().unwrap().reject=true;
    let mut tile=harness(fake.clone()).open("main");
    assert!(tile.text_snapshot().contains("Your API key is missing, expired or revoked."));
    assert!(matches!(tile.status(), Some((ConnState::SignedOut, _))));
    let n=fake.state.lock().unwrap().requests.len();
    tile.advance(Duration::from_secs(30));
    assert_eq!(fake.state.lock().unwrap().requests.len(),n);
    assert!(tile.asks().is_empty());
}
#[test]
fn wait_reuses_cursor_and_never_overlaps() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    fake.wake(); tile.settle().advance(Duration::from_secs(1));
    let s=fake.state.lock().unwrap();
    assert_eq!(s.waits.len(),1);
    assert!(s.requests.iter().any(|(_,url,_)| url.contains("since=position-next")));
}
#[test]
fn floating_control_answers_send_immediately() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    let id=tile.asks()[0].id.clone();
    tile.answer(&id,&[1]);
    assert_eq!(fake.state.lock().unwrap().writes[0]["answers"][0]["picks"],serde_json::json!([1]));
}
#[test]
fn unconfirmed_write_retries_with_the_same_id_and_body() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    fake.state.lock().unwrap().fail_write=true;
    if tile.find_key("back-to-inbox").is_some(){tile.click_key("back-to-inbox");}
    tile.click_key("decline").advance(Duration::from_secs(6));
    tile.click_key("failed-sends");
    let s=fake.state.lock().unwrap();
    let posts:Vec<_>=s.requests.iter().filter(|(method,_,_)|method=="POST").collect();
    assert_eq!(posts.len(),2);
    assert_eq!(posts[0].2,posts[1].2);
    assert_eq!(s.writes.len(),1);
}
#[test]
fn absent_key_never_starts_an_authenticated_request() {
    let fake=Arc::new(Operator::default()); let f=fake.clone();
    let mut tile=Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server","https://operator.example").grant("net")
        .serve(move |req,reply|f.handle(req,reply)).open("main");
    assert!(tile.text_snapshot().contains("Add an API key"),"{}",tile.text_snapshot());
    tile.advance(Duration::from_secs(30));
    assert!(fake.state.lock().unwrap().requests.iter().all(|(_,url,_)| url.ends_with("/api/attention")));
}
#[test]
fn rate_limits_wait_for_retry_after_before_requesting_again() {
    let fake=Arc::new(Operator::default()); fake.state.lock().unwrap().limit_wait=true;
    let mut tile=harness(fake.clone()).open("main");
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    tile.settle();
    let n=fake.state.lock().unwrap().requests.len();
    tile.advance(Duration::from_secs(5));
    assert_eq!(fake.state.lock().unwrap().requests.len(),n);
    tile.advance(Duration::from_secs(1));
    assert_eq!(fake.state.lock().unwrap().waits.len(),1);
}
#[test]
fn changing_settings_ignores_an_old_send_confirmation() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    fake.state.lock().unwrap().hold_writes=true;
    tile.click_key("decline");assert_eq!(fake.state.lock().unwrap().writes.len(),1);
    tile.set_setting("server",Some(""));fake.release_writes();tile.settle();
    assert!(tile.asks().is_empty());assert!(matches!(tile.status(),Some((ConnState::SignedOut,_))));
}
#[test]
fn a_reply_sends_immediately_and_its_confirmation_keeps_the_next_draft() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    fake.state.lock().unwrap().hold_writes=true;
    tile.type_into("reply","First reply").click_key("send-reply");
    assert_eq!(fake.state.lock().unwrap().writes.len(),1);
    assert!(matches!(tile.find_key("send-reply").unwrap().node.element,pitwall_extension_test::Element::Button(ref button) if button.disabled));
    tile.type_into("reply","Next thought");fake.release_writes();tile.settle();
    assert!(tile.text_snapshot().contains("Next thought"));
    assert_eq!(fake.state.lock().unwrap().writes[0]["text"],"First reply");
}
#[test]
fn global_thread_ids_and_version_header_are_used_for_every_operation() {
    let fake = Arc::new(Operator::default()); fake.state.lock().unwrap().thread_id=Some(1287);
    let mut tile=harness(fake.clone()).open("main");
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    tile.click_key("mark-read").click_key("mark-unread");
    tile.click_key("pick-0").click_key("send-answer").advance(Duration::from_secs(6));
    let s=fake.state.lock().unwrap();
    assert_eq!(s.writes.len(),1);
    assert!(!s.read);
    assert!(s.requests.iter().any(|(_,url,_)|url.ends_with("/api/t/1287/messages")));
    assert!(!s.requests.iter().any(|(_,url,_)|url.contains("/t/7")));
}
#[test]
fn history_participants_bridge_and_registration_attention_are_visible() {
    let fake=Arc::new(Operator::default());
    {let mut s=fake.state.lock().unwrap();s.pending_registrations=2;s.bridge_version=Some("too_old".into());s.attachments=true;}
    let mut tile=harness(fake.clone()).grant("show").open("main");
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    let snapshot=tile.text_snapshot();
    assert!(snapshot.contains("Operator · audience · read through #0"),"{snapshot}");
    assert!(snapshot.contains("signed_request"));
    assert!(snapshot.contains("result.png"));
    assert!(snapshot.contains("Update this agent’s Agention plugin"));
    assert!(snapshot.contains("2 agent connections need approval"));
    assert!(matches!(tile.toolbar().badge,Some((ToolbarBadge::Count(3),_))));
    tile.click_key("agent-attention");
    assert!(tile.find_key("approve-9").is_some());
    assert!(!tile.ui_requests().iter().any(|r|matches!(r,pitwall_extension_test::UiRequest::OpenWeb{..})));
    tile.click_key("web-sessions");
    assert!(tile.ui_requests().iter().any(|r|matches!(r,pitwall_extension_test::UiRequest::OpenWeb{url} if url.as_str().ends_with("/sessions"))));
    if tile.find_key("back-to-inbox").is_some(){tile.click_key("back-to-inbox");}
    tile.click_key("decline").advance(Duration::from_secs(6));
    assert!(tile.text_snapshot().contains("Publish this release? — Declined"));
}
#[test]
fn resolved_questions_allow_a_settling_reply() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    if tile.find_key("back-to-inbox").is_some(){tile.click_key("back-to-inbox");}
    tile.click_key("decline").advance(Duration::from_secs(6));
    tile.toggle("settle-reply").type_into("reply","Review complete.").click_key("send-reply");
    tile.advance(Duration::from_secs(6));
    let s=fake.state.lock().unwrap();
    assert_eq!(s.writes[1]["settles"],true);
    assert!(s.settled);
    assert!(tile.text_snapshot().contains("Settled"));
}

#[test]
fn unread_total_refreshes_after_read_without_waiting_for_another_message() {
    let (_, mut tile) = start();
    tile.wait_for_text("Publish this release?", Duration::from_secs(3));
    assert!(tile.text_snapshot().contains("badge \"1 unread\""));
    tile.click_key("mark-read");
    assert!(!tile.text_snapshot().contains("badge \"1 unread\""), "{}",tile.text_snapshot());
    tile.click_key("mark-unread");
    assert!(tile.text_snapshot().contains("badge \"1 unread\""));
}

#[test]
fn an_old_attention_response_cannot_restore_a_read_unread_badge() {
    let (fake, mut tile) = start();
    tile.wait_for_text("Publish this release?", Duration::from_secs(3));
    fake.state.lock().unwrap().hold_attention = true;
    fake.wake();tile.settle().advance(Duration::from_secs(1));
    assert_eq!(fake.state.lock().unwrap().attention_replies.len(),1);
    fake.state.lock().unwrap().hold_attention = false;
    tile.click_key("mark-read");
    assert!(!tile.text_snapshot().contains("badge \"1 unread\""));
    fake.release_attention();tile.settle();
    assert!(!tile.text_snapshot().contains("badge \"1 unread\""));
}

#[test]
fn read_updates_the_total_even_while_the_thread_list_refresh_is_waiting() {
    let (fake, mut tile) = start();
    tile.wait_for_text("Publish this release?", Duration::from_secs(3));
    fake.state.lock().unwrap().hold_threads = true;
    tile.click_key("mark-unread");
    assert!(!fake.state.lock().unwrap().thread_replies.is_empty());
    tile.click_key("mark-read");
    assert!(!tile.text_snapshot().contains("badge \"1 unread\""));
    fake.state.lock().unwrap().hold_threads=false;fake.release_threads();tile.settle();
}

#[test]
fn optional_send_delay_can_be_undone_without_posting_and_setting_keeps_drafts() {
    let fake = Arc::new(Operator::default());
    let mut tile = harness(fake.clone()).setting("undoSends", "true").open("main");
    tile.type_into("reply", "A draft to keep");
    // Harness setting changes also emit GrantsChanged; release its held
    // fake long poll before the host cancels and replaces that request.
    fake.wake();
    tile.set_setting("undoSends", Some("false"));
    assert!(tile.text_snapshot().contains("A draft to keep"));
    fake.wake();
    tile.set_setting("undoSends", Some("true"));
    tile.click_key("pick-0").click_key("send-answer");
    assert!(fake.state.lock().unwrap().writes.is_empty());
    assert!(tile.text_snapshot().contains("Queued for Undo"));
    tile.click_key("take-back-1").advance(Duration::from_secs(6));
    assert!(fake.state.lock().unwrap().writes.is_empty());
    tile.click_key("send-answer").advance(Duration::from_secs(6));
    assert_eq!(fake.state.lock().unwrap().writes.len(), 1);
}

#[test]
fn inbox_identity_uses_actual_local_provider_and_updates_when_agents_change() {
    let fake = Arc::new(Operator::default());
    let mut a = agent("agent-one", "Builder");
    a.kind = "codex".into(); a.kind_name = "Codex".into();
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", "https://operator.example").secret("apiKey", "test-operator-key")
        .grant("net").grant("agents.read").agent(a.clone())
        .serve(move |r,p| fake.handle(r,p)).open("main");
    let snapshot = tile.text_snapshot();
    assert_eq!(snapshot.matches("image asset=assets/agents/codex.svg").count(), 3, "{snapshot}");
    assert!(!snapshot.contains("assets/agents/claude.svg"));
    a.kind = "gemini".into();
    tile.set_agents(vec![a]);
    assert!(tile.text_snapshot().contains("assets/agents/gemini.svg"));
}
