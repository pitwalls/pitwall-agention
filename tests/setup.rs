mod fake;
use fake::Operator;
use pitwall_extension_test::{ConnState, Element, Harness};
use std::{sync::Arc, time::Duration};

fn configured(fake: Arc<Operator>) -> Harness {
    Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server", "https://operator.example").grant("net")
        .serve(move |req, reply| fake.handle(req, reply))
}
#[test]
fn unset_key_uses_host_fields_and_explains_where_and_which_scopes() {
    let fake = Arc::new(Operator::default());
    let tile = configured(fake.clone()).setup();
    assert!(matches!(tile.find_key("api-key-field").unwrap().node.element, Element::SecretField(_)));
    assert!(tile.find_key("open-server").is_some());
    assert!(tile.find_text("threads:read, threads:write and sessions:read").is_some());
    assert!(tile.text_snapshot().contains("Add an API key"));
    assert!(matches!(tile.status(), Some((ConnState::SignedOut, _))));
    assert!(fake.state.lock().unwrap().requests.iter().all(|(_, url, _)| url.ends_with("/api/attention")));
}
#[test]
fn saved_key_connects_and_key_removal_clears_inbox_contributions() {
    let fake = Arc::new(Operator::default());
    let mut tile = configured(fake.clone()).secret("apiKey", "test-operator-key").setup();
    tile.wait_for_text("Your inbox is connected to this server.", Duration::from_secs(3));
    assert_eq!(tile.asks().len(), 1);
    tile.click_key("edit-connection").click_key("setup-existing").click_key("setup-address-next");
    tile.enter_secret("api-key-field", None);
    assert!(tile.text_snapshot().contains("Add an API key"));
    assert!(tile.asks().is_empty());
    assert!(tile.badges().is_empty());
    assert!(matches!(tile.status(), Some((ConnState::SignedOut, _))));
}
#[test]
fn invalid_key_discovery_failure_and_unsupported_versions_explain_the_problem() {
    for state in ["unauthenticated", "missing_scope", "offline", "unsupported"] {
        let fake = Arc::new(Operator::default());
        {
            let mut s = fake.state.lock().unwrap();
            match state {
                "unauthenticated" => s.reject = true,
                "missing_scope" => { s.reject = true; s.auth_status = Some(404); }
                "offline" => s.discovery_status = Some(503),
                _ => s.unsupported = true,
            }
        }
        let tile = configured(fake).secret("apiKey", "test-operator-key").setup();
        let snapshot = tile.text_snapshot();
        let expected = match state {
            "unauthenticated" => "missing, expired or revoked",
            "missing_scope" => "needs threads:read",
            "offline" => "gateway is reachable",
            _ => "API version mismatch",
        };
        assert!(snapshot.contains(expected), "state {state}, expected {expected}: {snapshot}");
    }
}
#[test]
fn server_field_does_not_override_an_explicit_network_refusal() {
    let fake = Arc::new(Operator::default()); let f = fake.clone();
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server", "https://operator.example")
        .serve(move |req, reply| f.handle(req, reply)).setup();
    assert!(tile.text_snapshot().contains("Allow network access"), "{}", tile.text_snapshot());
    tile.click_key("setup-back");
    tile.enter_setting("server-field", "https://second.example").unwrap();
    assert!(tile.text_snapshot().contains("Allow network access"), "{}", tile.text_snapshot());
    assert!(fake.state.lock().unwrap().requests.is_empty());
}
#[test]
fn old_authenticated_responses_are_discarded_after_key_removal() {
    let fake = Arc::new(Operator::default()); fake.state.lock().unwrap().hold_threads = true;
    let mut tile = configured(fake.clone()).secret("apiKey", "test-operator-key").setup();
    assert_eq!(fake.state.lock().unwrap().thread_replies.len(), 1);
    tile.enter_secret("api-key-field", None);
    fake.release_threads(); tile.settle();
    assert!(tile.asks().is_empty());
    assert!(matches!(tile.status(), Some((ConnState::SignedOut, _))));
    assert!(!fake.state.lock().unwrap().requests.iter().any(|(_,url,_)|url.contains("/t/7")));
}
#[test]
fn changing_server_ignores_old_responses_and_uses_the_new_host() {
    let fake = Arc::new(Operator::default()); fake.state.lock().unwrap().hold_threads = true;
    let mut tile = configured(fake.clone()).secret("apiKey", "test-operator-key").setup();
    tile.click_key("setup-back");
    tile.enter_setting("server-field", "https://second.example").unwrap();
    fake.state.lock().unwrap().hold_threads = false;
    fake.release_threads(); tile.settle();
    tile.wait_for_text("Your inbox is connected to this server.", Duration::from_secs(3));
    assert_eq!(tile.asks().len(), 1);
    let state = fake.state.lock().unwrap();
    assert!(state.requests.iter().any(|(_,url,_)|url.starts_with("https://second.example/") && url.contains("/t/7")));
    assert!(!state.requests.iter().any(|(_,url,_)|url.starts_with("https://operator.example/") && url.contains("/t/7")));
}
#[test]
fn open_server_uses_the_in_app_page_permission() {
    let fake = Arc::new(Operator::default());
    let mut refused = configured(fake).setup();
    refused.click_key("open-server");
    assert!(refused.text_snapshot().contains("Allow opening pages in Pitwall"));
    assert!(!refused.ui_requests().iter().any(|r| matches!(r, pitwall_extension_test::UiRequest::OpenWeb { .. })));
    let mut allowed = configured(Arc::new(Operator::default())).grant("show").setup();
    allowed.click_key("open-server");
    assert!(allowed.ui_requests().iter().any(|r| matches!(r, pitwall_extension_test::UiRequest::OpenWeb { url } if url.as_str() == "https://operator.example/settings/api-keys")));
}
#[test]
fn first_setup_has_one_local_primary_and_no_forms_or_optional_controls() {
    let tile=Harness::build(env!("CARGO_MANIFEST_DIR")).setup();
    assert!(tile.find_key("setup-local").is_some());
    assert!(tile.find_key("setup-existing").is_some());
    for key in ["api-key-field","server-field","setup-agents","start-local"] {assert!(tile.find_key(key).is_none(),"{key}");}
    assert!(tile.programs_run().is_empty());
    assert!(matches!(tile.status(),Some((ConnState::SignedOut,_))));
}
#[test]
fn legacy_server_is_actionable_and_never_retries_or_exposes_key() {
    let fake = Arc::new(Operator::default());
    fake.state.lock().unwrap().legacy_server = true;
    let mut tile = configured(fake.clone()).secret("apiKey", "test-operator-key").setup();
    assert!(tile.text_snapshot().contains("API version mismatch"));
    assert!(tile.text_snapshot().contains("Agention 0.9.0"));
    assert!(!tile.text_snapshot().contains("test-operator-key"));
    let n = fake.state.lock().unwrap().requests.len();
    tile.advance(Duration::from_secs(120));
    assert_eq!(fake.state.lock().unwrap().requests.len(), n);
}
#[test]
fn initial_setup_keeps_scopes_once_and_connected_web_settings_have_verified_routes(){
 let fake=Arc::new(Operator::default());let tile=configured(fake.clone()).setup();assert_eq!(tile.text_snapshot().matches("threads:read, threads:write and sessions:read").count(),1);
 let mut tile=configured(fake.clone()).grant("show").secret("apiKey","test-operator-key").setup();tile.click_key("web-settings-passkeys").click_key("web-settings-voice").click_key("web-settings-notifications");
 for section in ["passkeys","voice","notifications"]{assert!(tile.ui_requests().iter().any(|r|matches!(r,pitwall_extension_test::UiRequest::OpenWeb{url}if url.as_str()==format!("https://operator.example/settings/{section}"))));}
 assert!(!fake.state.lock().unwrap().requests.iter().any(|(_,url,_)|url.contains("/api/web/")));
}
#[test]
fn optional_setup_panels_open_and_close_without_replacing_the_primary_flow(){
 let fake=Arc::new(Operator::default());let mut tile=configured(fake).secret("apiKey","test-operator-key").setup();
 tile.wait_for_text("Your inbox is connected to this server.",Duration::from_secs(3));
 let open=|tile:&pitwall_extension_test::Session|matches!(tile.find_key("setup-more").unwrap().node.element,Element::Disclosure(ref d) if d.open);
 assert!(!open(&tile));tile.toggle("setup-more");assert!(open(&tile));tile.toggle("setup-more");assert!(!open(&tile));
 assert!(tile.find_key("open-inbox").is_some());
}

#[test]
fn a_small_setup_tile_starts_with_one_local_path_and_optional_connections_closed() {
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR")).setup();
    tile.resize("setup", 280., 480.);
    assert!(tile.find_key("setup-local").is_some());
    assert!(matches!(tile.find_key("connection-options").unwrap().node.element, Element::Disclosure(ref d) if !d.open));
    tile.toggle("connection-options");
    assert!(matches!(tile.find_key("connection-options").unwrap().node.element, Element::Disclosure(ref d) if d.open));
    tile.click_key("setup-existing");
    assert!(tile.find_key("server-field").is_some());
    assert!(tile.programs_run().is_empty());
}

#[test]
fn entering_an_api_key_is_required_before_manual_connection() {
    let tile = configured(Arc::new(Operator::default())).setup();
    assert!(matches!(tile.find_key("check-connection").unwrap().node.element, Element::Button(ref b) if b.disabled));
    assert!(tile.find_key("open-server").is_some());
    assert!(matches!(tile.find_key("key-help").unwrap().node.element, Element::Disclosure(ref d) if !d.open));
}
