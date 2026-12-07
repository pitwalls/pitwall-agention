//! Isolated public-SDK fake Programs: no native runtime, browser or credentials.
mod fake;
use std::{sync::Arc,time::Duration};
use pitwall_extension_test::{Approval,Harness,ProgramOutput,Session,UiRequest};
const ENTRY:&str="{data}/files/server/agention-0.9.1/dist/agention.js";
const ORIGIN:&str="https://localhost:8443";
const TOKEN:&str="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
fn output(exit:i32,stdout:&str,stderr:&str)->ProgramOutput{ProgramOutput{exit,stdout:stdout.into(),stderr:stderr.into()}}
fn first_args()->[&'static str;8]{[ENTRY,"passkey-link","--data","{data}","--origin","{setting:server}","--operator-name","operator"]}
fn unprepared_harness()->Harness{
 configured_programs().respond(&format!("{ORIGIN}/api/web/session"),200,br#"{"operator_exists":false}"#.to_vec())
}
fn configured_programs()->Harness{
 Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server",ORIGIN).setting("listen","127.0.0.1:8443")
 .grant("net").grant("programs").grant("show.browser")
 .program(node(), output(0,"",""))
 .program_command(node(),first_args(),output(0,&format!("{ORIGIN}/link#token={TOKEN}\n"),""))
}
fn node()-> &'static str { if cfg!(target_os="windows") { "{data}/bin/node-v24.23.0.exe" } else { "{data}/bin/node-v24.23.0" } }
fn harness()->Harness {
 with_runtime(unprepared_harness())
}
fn with_runtime(harness:Harness)->Harness {
 let receipt:serde_json::Value=serde_json::from_str(include_str!("../vendor/node-runtime.json")).unwrap();
 let target=format!("{}-{}",std::env::consts::OS,std::env::consts::ARCH);
 let asset=receipt["runtimes"].as_array().unwrap().iter().find(|a|a["target"]==target).unwrap();
 harness.verified_program_download(&format!("https://github.com/pitwalls/pitwall-agention/releases/download/node-runtime-v24.23.0/{}",asset["asset"].as_str().unwrap()),asset["sha256"].as_str().unwrap(),asset["binarySha256"].as_str().unwrap(),node().strip_prefix("{data}/").unwrap())
}
fn local(t:&mut Session){t.click_key("setup-back").click_key("prepare-local-https");}
fn start(t:&mut Session){local(t);t.wait_for_text("Continue to sign-in",Duration::from_secs(12));}
fn runs(t:&Session,word:&str)->usize{t.programs_run().iter().filter(|p|p.args.iter().any(|a|a==word)).count()}
#[test]
fn a_ready_local_server_recovers_the_inbox_after_supervised_restart() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let ready = Arc::new(AtomicBool::new(true));
    let observed = ready.clone();
    let fake = Arc::new(fake::Operator::default());
    let operator = fake.clone();
    let mut tile = with_runtime(configured_programs())
        .serve(move |request, reply| {
            if request.url.path() == "/api/web/session" {
                observed.store(true, Ordering::SeqCst);
                reply(Ok(pitwall_extension_test::NetResponse { status: 200, headers: vec![], body: br#"{"operator_exists":true}"#.to_vec(), url: request.url.to_string() }));
            } else if !observed.load(Ordering::SeqCst) {
                reply(Err(pitwall_extension_test::NetError::Failed("connection refused during startup".into())));
            } else { fake.handle(request, reply); }
        }).setup();
    start(&mut tile);
    tile.click_key("setup-server-next").click_key("setup-key-next");
    tile.enter_secret("api-key-field", Some("test-operator-key"));
    tile.wait_for_text("Your inbox is connected to this server.", Duration::from_secs(3));
    ready.store(false, Ordering::SeqCst);
    for reply in std::mem::take(&mut operator.state.lock().unwrap().waits) {
        reply(Err(pitwall_extension_test::NetError::Failed("server restarting".into())));
    }
    tile.settle();
    // Let one network retry fail: its next retry is now two seconds
    // away, while the supervisor's recovery will finish in one second.
    tile.advance(Duration::from_secs(1));
    tile.crash_program("agention-server");
    tile.hide();
    tile.advance(Duration::from_secs(1));
    tile.show();
    assert!(ready.load(Ordering::SeqCst), "the included server's public probe completed");
    assert!(matches!(tile.status(), Some((pitwall_extension_test::ConnState::Ready, _))), "a successful server probe retries the inbox without waiting for the backoff timer: {:?}", tile.status());
    tile.wait_for_text("Your inbox is connected to this server.", Duration::from_secs(3));
    assert!(tile.text_snapshot().contains("Your inbox is connected to this server."), "{}", tile.text_snapshot());
    assert!(tile.find_key("connection-retry").is_none());
    assert_eq!(runs(&tile, "serve"), 2, "only the original launch and one supervised restart run");
}
#[test]fn start_prepares_included_distribution_without_npm_and_stop_persists(){
 let mut t=harness().setup();start(&mut t);
 assert_eq!(runs(&t,"serve"),1);assert_eq!(runs(&t,"version"),0);
 assert!(!t.programs_run().iter().any(|p|p.program.file_stem().is_some_and(|v|v=="npm")));
 assert_eq!(t.stored_json::<bool>("local-server-enabled"),Some(true));
 t.click_key("stop-local");assert!(t.text_snapshot().contains("Local server stopped"));
 let before=t.programs_run().len();t.reload();assert_eq!(t.programs_run().len(),before);
}
#[test]fn runtime_failure_and_denied_commands_never_start_server(){
 let mut missing=unprepared_harness().setup();local(&mut missing);missing.advance(Duration::from_secs(12));
 assert!(missing.text_snapshot().contains("Could not prepare the private server runtime"));assert_eq!(runs(&missing,"serve"),0);
 let mut denied=harness().setup();denied.approve_programs(Approval::Deny);local(&mut denied);denied.advance(Duration::from_secs(12));
 assert_eq!(runs(&denied,"serve"),0);assert!(denied.text_snapshot().contains("not allowed"));
}
#[test]fn first_signin_link_is_private_one_use_and_never_retained(){
 let mut t=harness().setup();start(&mut t);t.click_key("setup-server-next").click_key("first-local-sign-in");
 let expected=format!("{ORIGIN}/link#token={TOKEN}");
 assert!(t.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{url}if url.as_str()==expected)));
 assert!(t.text_snapshot().contains("First sign-in opened in your browser"));
 for value in [t.text_snapshot(),t.log_text(),format!("{:?}",t.ui_requests()),format!("{:?}",t.programs_run()),String::from_utf8_lossy(&t.save_state()).into_owned()]{assert!(!value.contains(TOKEN));}
 assert!(t.programs_run().iter().find(|p|p.args.iter().any(|a|a=="passkey-link")).unwrap().private_output);
}
#[test]fn wrong_origin_link_never_opens(){
 let mut t=harness().program_command(node(),first_args(),output(0,&format!("https://other.example/link#token={TOKEN}"),"")).setup();
 start(&mut t);t.click_key("setup-server-next").click_key("first-local-sign-in");
 assert!(t.text_snapshot().contains("Nothing was opened or kept"));assert!(!t.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{..})));
}
#[test]fn elsewhere_server_cannot_mint_local_credentials(){
 let mut t=harness().program_elsewhere("127.0.0.1:8443").setup();local(&mut t);t.advance(Duration::from_secs(12));assert!(t.text_snapshot().contains("Running elsewhere"));
 assert!(t.find_key("setup-server-next").is_none());assert!(t.find_key("first-local-sign-in").is_none());assert_eq!(runs(&t,"passkey-link"),0);
}
#[test]fn persisted_start_recovers_and_permission_revocation_stops(){
 let mut t=harness().setup();start(&mut t);let before=runs(&t,"serve");t.reload();
 t.wait_for_text("Continue to sign-in",Duration::from_secs(12));assert_eq!(runs(&t,"serve"),before+1);
 t.revoke("programs");assert!(t.text_snapshot().contains("Programs permission needed"));
}
#[test]fn local_setup_has_no_manual_certificate_or_server_address_chore(){
 let mut t=harness().setup();t.click_key("setup-back");
 assert!(t.find_key("server-field").is_none());assert!(t.find_key("prepare-local-https").is_some());assert!(t.programs_run().is_empty());
 t.approve_local_https(Approval::Deny).click_key("prepare-local-https");
 assert!(t.text_snapshot().contains("Local setup was declined"));assert!(t.programs_run().is_empty());assert!(t.find_key("start-local").is_none());
}
#[test]fn unsupported_browser_trust_keeps_step_unfinished_with_existing_server_alternative(){
 let mut t=harness().setup();t.local_https_supported(false);local(&mut t);
 assert!(t.text_snapshot().contains("Browser trust unavailable"));assert!(t.find_key("start-local").is_none());assert!(t.programs_run().is_empty());
 t.click_key("local-use-existing");assert!(t.find_key("server-field").is_some());
}
#[test]fn guided_first_install_can_reach_connected_without_project_file_grants(){
 let fake=Arc::new(fake::Operator::default());let f=fake.clone();
 let mut t=harness().serve(move|req,reply|{if req.url.path()=="/api/web/session"{reply(Ok(pitwall_extension_test::NetResponse{status:200,headers:vec![],body:br#"{"operator_exists":false}"#.to_vec(),url:req.url.to_string()}));}else{f.handle(req,reply);}}).setup();
 start(&mut t);t.click_key("setup-server-next").click_key("first-local-sign-in").click_key("setup-key-next");
 assert!(t.find_key("server-field").is_none());assert!(t.find_key("start-local").is_none());
 t.enter_secret("api-key-field",Some("test-operator-key"));t.wait_for_text("Your inbox is connected to this server.",Duration::from_secs(12));
 assert!(t.find_key("open-inbox").is_some());assert!(t.find_key("api-key-field").is_none());
}
#[test]fn existing_operator_guard_cannot_replace_credentials(){
 let mut t=harness().program_command(node(),first_args(),output(2,"","operator already exists")).setup();
 start(&mut t);t.click_key("setup-server-next").click_key("first-local-sign-in");
 assert!(t.text_snapshot().contains("first sign-in cannot replace it"));
 assert!(!t.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{..})));
}
#[test]fn cancelling_materialization_never_requests_a_server_process(){
 let mut t=harness().setup();local(&mut t);
 assert!(t.find_key("stop-local").is_some());t.click_key("stop-local").advance(Duration::from_secs(20));
 assert_eq!(runs(&t,"serve"),0);assert_eq!(runs(&t,"version"),0);
 assert_eq!(t.stored_json::<bool>("local-server-enabled"),None);
}
#[test]fn supervised_server_recovers_after_crash_without_rematerializing(){
 let mut t=harness().setup();start(&mut t);let checks=runs(&t,"version");
 t.crash_program("agention-server");t.advance(Duration::from_secs(1));
 t.wait_for_text("Continue to sign-in",Duration::from_secs(3));assert_eq!(runs(&t,"version"),checks);
}

#[test]fn preserved_operator_can_explicitly_add_local_passkey_without_reset_or_token_leak(){
 let args=[ENTRY,"passkey-link","--data","{data}","--origin","{setting:server}"];
 let mut t=harness().respond(&format!("{ORIGIN}/api/web/session"),200,br#"{"operator_exists":true}"#.to_vec()).program_command(node(),args,output(0,&format!("{ORIGIN}/link#token={TOKEN}\n"),"")).setup();
 start(&mut t);t.click_key("setup-server-next").toggle("local-signin-help").click_key("recover-local-sign-in");
 let command=t.programs_run().iter().find(|p|p.args.iter().any(|a|a=="passkey-link")).unwrap();
 assert!(command.private_output);assert!(!command.args.iter().any(|a|a=="--operator-name"));assert!(t.text_snapshot().contains("existing passkeys and API keys are kept"));
 for value in [t.text_snapshot(),t.log_text(),format!("{:?}",t.ui_requests()),format!("{:?}",t.programs_run()),String::from_utf8_lossy(&t.save_state()).into_owned()]{assert!(!value.contains(TOKEN));}
}

#[test]fn each_new_start_revalidates_native_trust_instead_of_reusing_stale_ready_state(){
 let mut t=harness().setup();start(&mut t);t.click_key("stop-local");let before=runs(&t,"serve");
 t.approve_local_https(Approval::Deny).click_key("start-local");
 assert!(t.text_snapshot().contains("Local setup was declined"));assert_eq!(runs(&t,"serve"),before);
}
#[test]fn missing_network_access_has_a_focused_native_action_before_start(){
 let mut t=harness().setup();t.revoke("net");local(&mut t);
 assert!(t.find_key("start-local").is_none());assert!(t.find_key("allow-local-net").is_some());assert!(t.programs_run().is_empty());
 t.click_key("allow-local-net");assert!(t.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenPermission(name)if name=="net")));
 assert!(t.find_key("start-local").is_none(),"opening native review never grants access");
 t.grant("net");t.wait_for_text("Continue to sign-in",Duration::from_secs(12));assert_eq!(runs(&t,"serve"),1);
}
#[test]
fn first_signin_explains_its_disabled_browser_permission() {
 let mut t=harness().setup();start(&mut t);t.revoke("show.browser");t.click_key("setup-server-next");
 assert!(t.find_key("allow-first-sign-in").is_some());
 assert!(t.text_snapshot().contains("private one-use passkey sign-in"));
 assert!(!t.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{..})));
 assert_eq!(runs(&t,"passkey-link"),0);
}

#[test]
fn returning_to_security_with_a_running_secure_server_continues_without_renewal() {
    let mut t = harness().setup();
    start(&mut t);
    let before = runs(&t, "serve");
    t.click_key("setup-back");
    assert!(t.find_key("local-security-next").is_some(), "{}", t.text_snapshot());
    assert!(t.find_key("prepare-local-https").is_none());
    assert!(!t.text_snapshot().contains("Stop the local server before preparing"));
    t.click_key("local-security-next");
    assert!(t.find_key("setup-server-next").is_some());
    assert_eq!(runs(&t, "serve"), before);
}

#[test]
fn local_approval_starts_without_a_second_start_click_or_global_node_probe() {
    let mut tile = harness().setup();
    start(&mut tile);
    assert_eq!(tile.programs_run().len(), 1, "only the approved private server command runs");
    assert_eq!(tile.program_approvals().len(), 1);
    assert!(tile.programs_run()[0].program.ends_with(node().strip_prefix("{data}/").unwrap()));
    assert!(tile.find_key("local-auto-start").is_some());
}

#[test]
fn automatic_start_can_be_disabled_without_forgetting_the_server() {
    let mut tile = harness().setup();
    start(&mut tile);
    tile.toggle("local-auto-start");
    assert_eq!(tile.stored_json::<bool>("local-server-auto-start"), Some(false));
    let before = runs(&tile, "serve");
    tile.reload().advance(Duration::from_secs(15));
    assert_eq!(runs(&tile, "serve"), before);
    assert!(tile.find_key("start-local").is_some());
    tile.click_key("start-local");
    tile.wait_for_text("Continue to sign-in", Duration::from_secs(12));
    assert_eq!(runs(&tile, "serve"), before + 1);
    assert_eq!(tile.stored_json::<bool>("local-server-auto-start"), Some(false));
    tile.revoke("programs").grant("programs").advance(Duration::from_secs(15));
    assert_eq!(runs(&tile, "serve"), before + 1, "regrant must respect the saved preference");
}

#[test]
fn choosing_a_tailnet_server_stops_local_hosting_without_resetting_the_address() {
    let mut tile = harness().setup(); start(&mut tile);
    let before = runs(&tile, "serve");
    tile.click_key("setup-tailscale");
    tile.enter_setting("server-field", "https://inbox.tail123.ts.net").unwrap();
    tile.advance(Duration::from_secs(15));
    assert_eq!(runs(&tile, "serve"), before);
    assert_eq!(tile.saved_setting("server").unwrap().trim_end_matches('/'), "https://inbox.tail123.ts.net");
    assert_eq!(tile.stored_json::<bool>("local-server-enabled"), None);
}

#[test]
fn preparation_has_a_progress_indicator_and_finishes_with_its_tile_hidden() {
    let mut tile=harness().setup();
    local(&mut tile);
    assert!(tile.find_key("local-preparation-bar").is_some());
    assert!(tile.text_snapshot().contains("Preparing included server files"));
    assert!(tile.text_snapshot().contains("continues when you switch tiles"));
    tile.hide();
    tile.advance(Duration::from_secs(60));
    assert_eq!(runs(&tile,"serve"),1,"background preparation must reach server startup");
    tile.show();
    assert!(tile.text_snapshot().contains("Continue to sign-in"));
    assert!(tile.find_key("local-preparation-bar").is_none());
}

#[test]
fn a_preparation_failure_is_reported_once_in_setup() {
    let mut tile=unprepared_harness().setup();
    local(&mut tile);
    let text=tile.text_snapshot();
    assert_eq!(text.matches("Could not prepare the private server runtime").count(),1);
    assert!(tile.find_key("local-preparation-bar").is_none());
}

#[test]
fn reachable_local_https_is_distinct_from_an_authenticated_inbox() {
    let mut tile = harness().setup();
    start(&mut tile);
    tile.resize("setup", 280., 480.);
    assert!(tile.text_snapshot().contains("The HTTPS address is reachable"));
    assert!(!tile.text_snapshot().contains("Your inbox is connected to this server."));
    assert!(tile.find_key("setup-server-next").is_some());
    assert!(matches!(tile.find_key("local-server-options").unwrap().node.element, pitwall_extension_test::Element::Disclosure(ref d) if !d.open));
    assert!(tile.find_key("start-local").is_none(), "do not offer to start an already running process");
}
