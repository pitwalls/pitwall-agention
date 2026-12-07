mod fake;
use fake::Operator;
use pitwall_extension_test::{Harness, NetError, NetResponse, UiRequest};
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::Duration};

#[test]
fn startup_transport_failure_retries_until_the_saved_server_is_ready() {
    let available = Arc::new(AtomicBool::new(false));
    let state = available.clone();
    let fake = Arc::new(Operator::default());
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", "https://localhost:8443").secret("apiKey", "test-operator-key").grant("net")
        .serve(move |req, reply| if state.load(Ordering::SeqCst) { fake.handle(req, reply) } else { reply(Err(NetError::Failed("connection refused".into()))) }).setup();
    assert!(tile.text_snapshot().contains("API key has not been checked"));
    available.store(true, Ordering::SeqCst);
    tile.advance(Duration::from_secs(2));
    tile.wait_for_text("Your inbox is connected to this server.", Duration::from_secs(3));
    assert!(tile.find_key("connection-retry").is_none());
    assert!(!tile.text_snapshot().contains("test-operator-key"));
    assert!(tile.programs_run().is_empty(), "connection retries never start a process themselves");
}

#[test]
fn unavailable_or_malformed_saved_keys_do_not_blame_the_server_address() {
    for (reason, expected) in [
        ("secret “apiKey” is not set", "could not read the saved API key"),
        ("secret “apiKey” is not a valid header value", "without line breaks"),
    ] {
        let tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
            .setting("server", "https://localhost:8443").secret("apiKey", "test-operator-key").grant("net")
            .respond_error("https://localhost:8443/api/attention", NetError::Invalid(reason.into())).setup();
        assert!(tile.text_snapshot().contains(expected), "{}", tile.text_snapshot());
        assert!(!tile.text_snapshot().contains("server address could not be used"));
        assert!(!tile.text_snapshot().contains("test-operator-key"));
        assert!(tile.find_key("connection-manage-local").is_none());
        assert!(tile.programs_run().is_empty());
    }
}

#[test]
fn tailscale_transport_failure_has_a_hint_and_retry_without_replacing_the_key() {
    let available = Arc::new(AtomicBool::new(false));
    let state = available.clone();
    let operator = Arc::new(Operator::default());
    let fake = operator.clone();
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", "https://inbox.tail123.ts.net").secret("apiKey", "test-operator-key").grant("net")
        .serve(move |req, reply| if state.load(Ordering::SeqCst) { fake.handle(req, reply) } else { reply(Err(NetError::Failed("network unavailable".into()))) }).setup();
    assert!(tile.find_key("tailscale-hint").is_some());
    assert!(tile.text_snapshot().contains("Open Tailscale"));
    assert!(tile.text_snapshot().contains("API key has not been checked"));
    assert!(!tile.text_snapshot().contains("test-operator-key"));
    assert!(tile.programs_run().is_empty());
    available.store(true, Ordering::SeqCst);
    tile.click_key("connection-retry");
    tile.wait_for_text("Your inbox is connected to this server.", Duration::from_secs(3));
    assert!(tile.find_key("tailscale-hint").is_none());
    assert!(tile.programs_run().is_empty());
}

#[test]
fn local_server_failure_opens_management_without_starting_it() {
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", "https://localhost:8443").secret("apiKey", "test-operator-key").grant("net")
        .respond_error("https://localhost:8443/api/attention", NetError::Failed("connection refused".into())).setup();
    assert!(tile.text_snapshot().contains("local Agention server is not responding"));
    assert!(tile.find_key("tailscale-hint").is_none());
    tile.click_key("connection-manage-local");
    assert!(tile.find_key("local-setup-progress").is_some());
    assert!(tile.find_key("allow-local-programs").is_some());
    assert!(tile.find_key("start-local").is_none());
    assert!(tile.programs_run().is_empty());
}

#[test]
fn tls_permission_and_gateway_errors_are_not_api_key_or_version_errors() {
    for (error, expected) in [
        (NetError::Failed("TLS certificate failed with a private diagnostic".into()), "secure connection could not be verified"),
        (NetError::TimedOut, "did not respond in time"),
    ] {
        let tile = Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server", "https://inbox.tail123.ts.net")
            .secret("apiKey", "test-operator-key").grant("net")
            .respond_error("https://inbox.tail123.ts.net/api/attention", error).setup();
        let text = tile.text_snapshot();
        assert!(text.contains(expected), "{text}");
        assert!(!text.contains("private diagnostic"));
        assert!(!text.contains("missing, expired or revoked"));
    }
    let tile = Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server", "https://inbox.tail123.ts.net")
        .secret("apiKey", "test-operator-key").grant("net")
        .serve(|req, reply| reply(Ok(NetResponse { status: 502, headers: vec![], body: b"Bad gateway".to_vec(), url: req.url.to_string() }))).setup();
    assert!(tile.text_snapshot().contains("gateway is reachable"));
    assert!(!tile.text_snapshot().contains("API version mismatch"));
    assert!(tile.find_key("tailscale-hint").is_none());
    let tile = Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server", "https://inbox.tail123.ts.net")
        .secret("apiKey", "test-operator-key").setup();
    assert!(tile.text_snapshot().contains("Network access is not allowed"));
    assert!(tile.find_key("tailscale-hint").is_none());
}

#[test]
fn ordinary_pages_stay_inside_pitwall_and_external_browser_is_an_explicit_fallback() {
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server", "https://operator.example")
        .grant("show.browser").setup();
    tile.click_key("open-server");
    assert!(tile.text_snapshot().contains("Allow opening pages in Pitwall"));
    assert!(!tile.ui_requests().iter().any(|r| matches!(r, UiRequest::OpenBrowser { .. } | UiRequest::OpenWeb { .. })), "no automatic external fallback");
    tile.grant("show").click_key("open-server");
    assert!(tile.ui_requests().iter().any(|r| matches!(r, UiRequest::OpenWeb { url } if url == "https://operator.example/settings/api-keys")));
    assert!(!tile.ui_requests().iter().any(|r| matches!(r, UiRequest::OpenBrowser { .. })));
    tile.click_key("open-server-external");
    assert!(tile.ui_requests().iter().any(|r| matches!(r, UiRequest::OpenBrowser { .. })));
}

#[test]
fn denied_api_key_has_no_tailscale_or_server_start_advice() {
    let fake=Arc::new(Operator::default());
    fake.state.lock().unwrap().reject=true;
    let mut tile=Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server","https://inbox.tail123.ts.net")
        .secret("apiKey","test-operator-key").grant("net").serve(move |req,reply|fake.handle(req,reply)).setup();
    assert!(tile.text_snapshot().contains("missing, expired or revoked"));
    assert!(tile.find_key("tailscale-hint").is_none());
    assert!(tile.find_key("connection-manage-local").is_none());
    let before=tile.requests().len();
    tile.advance(Duration::from_secs(120));
    assert_eq!(tile.requests().len(),before,"an invalid key must not retry indefinitely");
}

#[test]
fn temporary_failure_returns_to_connected_after_automatic_recovery() {
    let operator=Arc::new(Operator::default());let fake=operator.clone();
    let mut tile=Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server","https://operator.example")
        .secret("apiKey","test-operator-key").grant("net").serve(move |req,reply|fake.handle(req,reply)).setup();
    tile.wait_for_text("Your inbox is connected to this server.",Duration::from_secs(3));
    let waits=std::mem::take(&mut operator.state.lock().unwrap().waits);
    assert!(!waits.is_empty());
    for reply in waits {reply(Err(NetError::Failed("connection lost".into())));}
    tile.settle();
    assert!(tile.find_key("connection-retry").is_some());
    tile.advance(Duration::from_secs(2));
    tile.wait_for_text("Your inbox is connected to this server.",Duration::from_secs(3));
    assert!(tile.find_key("connection-retry").is_none());
}

#[test]
fn tailscale_onboarding_is_visible_before_a_key_or_network_failure() {
    let tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", "https://inbox.tail123.ts.net").setup();
    assert!(tile.find_key("tailscale-onboarding").is_some());
    assert!(tile.text_snapshot().contains("Before connecting, open Tailscale"));
    assert!(tile.programs_run().is_empty());
}

#[test]
fn page_actions_keep_feedback_visible_even_when_toasts_are_rate_limited() {
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", "https://operator.example").setup();
    tile.click_key("open-server");
    assert!(tile.text_snapshot().contains("Page not opened"));
    tile.grant("show");
    for _ in 0..5 { tile.click_key("open-server"); }
    assert!(tile.text_snapshot().contains("Opening the page in Pitwall"));
}

#[test]
fn tailscale_is_a_visible_setup_choice_without_a_saved_tailnet_address() {
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR")).grant("programs")
        .program("open", pitwall_extension_test::ProgramOutput { exit: 0, stdout: String::new(), stderr: String::new() }).setup();
    tile.click_key("setup-tailscale");
    assert!(tile.text_snapshot().contains("server must already be available on that tailnet"));
    assert!(tile.find_key("open-tailscale").is_some());
    tile.click_key("open-tailscale");
    if cfg!(target_os = "macos") {
        assert!(tile.text_snapshot().contains("Tailscale opened"));
        assert_eq!(tile.programs_run().len(), 1);
        assert_eq!(tile.programs_run()[0].args, ["-a", "Tailscale"]);
    } else {
        assert!(tile.text_snapshot().contains("system tray"));
        assert!(tile.programs_run().is_empty());
    }
    assert!(tile.requests().is_empty());
}

#[test]
fn tailscale_address_continue_keeps_page_urls_canonical_with_a_trailing_slash() {
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", "https://inbox.tail123.ts.net/")
        .grant("show").grant("show.browser").setup();
    tile.click_key("setup-tailscale");
    tile.click_key("setup-address-next");
    tile.click_key("open-server");
    assert!(tile.ui_requests().iter().any(|r| matches!(r, UiRequest::OpenWeb { url } if url == "https://inbox.tail123.ts.net/settings/api-keys")));
    tile.click_key("open-server-external");
    assert!(tile.ui_requests().iter().any(|r| matches!(r, UiRequest::OpenBrowser { url } if url.as_str() == "https://inbox.tail123.ts.net/settings/api-keys")));
}

#[test]
fn connection_errors_toast_once_during_background_retries_and_manual_success_is_visible() {
    let available = Arc::new(AtomicBool::new(false));
    let state = available.clone();
    let fake = Arc::new(Operator::default());
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", "https://operator.example").secret("apiKey", "test-operator-key").grant("net")
        .serve(move |req, reply| if state.load(Ordering::SeqCst) { fake.handle(req, reply) } else { reply(Err(NetError::Failed("private transport diagnostic".into()))) }).setup();
    let count = |t: &pitwall_extension_test::Session| t.toasts().iter().filter(|(text, _)| text.contains("Could not reach the server")).count();
    assert_eq!(count(&tile), 1);
    tile.advance(Duration::from_secs(15));
    assert_eq!(count(&tile), 1, "background retries must not flood error toasts");
    available.store(true, Ordering::SeqCst);
    tile.click_key("connection-retry");
    tile.wait_for_text("Your inbox is connected to this server.", Duration::from_secs(3));
    assert!(tile.toasts().iter().any(|(text, _)| text.contains("Inbox connected")));
    assert!(!tile.text_snapshot().contains("Could not reach the server"));
    assert!(!format!("{:?}", tile.toasts()).contains("test-operator-key"));
    assert!(!format!("{:?}", tile.toasts()).contains("private transport diagnostic"));
}

#[test]
fn a_connection_success_toast_waits_until_the_inbox_can_actually_be_read() {
    let operator = Arc::new(Operator::default());
    operator.state.lock().unwrap().hold_threads = true;
    let fake = operator.clone();
    let available = Arc::new(AtomicBool::new(false));
    let state = available.clone();
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", "https://operator.example").secret("apiKey", "test-operator-key").grant("net")
        .serve(move |req, reply| if state.load(Ordering::SeqCst) { fake.handle(req, reply) } else { reply(Err(NetError::TimedOut)) }).setup();
    available.store(true, Ordering::SeqCst);
    tile.click_key("connection-retry");
    assert!(tile.find_key("connection-progress").is_some());
    assert!(!tile.toasts().iter().any(|(text, _)| text.contains("Inbox connected")));
    operator.release_threads();
    tile.settle();
    assert_eq!(tile.toasts().iter().filter(|(text, _)| text.contains("Inbox connected")).count(), 1);
    assert!(!format!("{:?}", tile.toasts()).contains("test-operator-key"));
}
