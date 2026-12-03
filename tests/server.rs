//! Isolated public-SDK fake Programs: no native runtime, browser or credentials.
mod fake;
use std::{sync::Arc,time::Duration};
use pitwall_extension_test::{Approval,Harness,ProgramOutput,Session,UiRequest};
const ENTRY:&str="{data}/files/server/agention-0.9.1/dist/agention.js";
const ORIGIN:&str="https://localhost:8443";
const TOKEN:&str="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
fn output(exit:i32,stdout:&str,stderr:&str)->ProgramOutput{ProgramOutput{exit,stdout:stdout.into(),stderr:stderr.into()}}
fn first_args()->[&'static str;8]{[ENTRY,"passkey-link","--data","{data}","--origin","{setting:server}","--operator-name","operator"]}
fn harness()->Harness{
 Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server",ORIGIN).setting("listen","127.0.0.1:8443")
 .grant("net").grant("programs").grant("show.browser")
 .respond(&format!("{ORIGIN}/api/web/session"),200,br#"{"operator_exists":false}"#.to_vec())
 .program_command("node",["--version"],output(0,"v24.22.1\n",""))
 .program_command("node",[ENTRY,"version"],output(0,"agention 0.9.1\n",""))
 .program_command("node",first_args(),output(0,&format!("{ORIGIN}/link#token={TOKEN}\n"),""))
}
fn local(t:&mut Session){t.click_key("setup-back").click_key("setup-back").click_key("setup-local").click_key("prepare-local-https");}
fn start(t:&mut Session){local(t);t.click_key("start-local");t.wait_for_text("Continue to sign-in",Duration::from_secs(12));}
fn runs(t:&Session,word:&str)->usize{t.programs_run().iter().filter(|p|p.args.iter().any(|a|a==word)).count()}
#[test]fn start_prepares_included_distribution_without_npm_and_stop_persists(){
 let mut t=harness().setup();start(&mut t);
 assert_eq!(runs(&t,"serve"),1);assert_eq!(runs(&t,"version"),1);
 assert!(!t.programs_run().iter().any(|p|p.program.file_stem().is_some_and(|v|v=="npm")));
 assert_eq!(t.stored_json::<bool>("local-server-enabled"),Some(true));
 t.click_key("stop-local");assert!(t.text_snapshot().contains("Local server stopped"));
 let before=t.programs_run().len();t.reload();assert_eq!(t.programs_run().len(),before);
}
#[test]fn old_node_and_denied_commands_never_start_server(){
 let mut old=harness().program_command("node",["--version"],output(0,"v22.9.0","")).setup();local(&mut old);old.click_key("start-local");
 assert!(old.text_snapshot().contains("Node.js 24 or later is required"));assert_eq!(old.programs_run().len(),1);
 let mut denied=harness().setup();local(&mut denied);denied.approve_programs(Approval::Deny).click_key("start-local");
 assert_eq!(runs(&denied,"serve"),0);assert_eq!(runs(&denied,"version"),0);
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
 let mut t=harness().program_command("node",first_args(),output(0,&format!("https://other.example/link#token={TOKEN}"),"")).setup();
 start(&mut t);t.click_key("setup-server-next").click_key("first-local-sign-in");
 assert!(t.text_snapshot().contains("Nothing was opened or kept"));assert!(!t.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{..})));
}
#[test]fn elsewhere_server_cannot_mint_local_credentials(){
 let mut t=harness().program_elsewhere("127.0.0.1:8443").setup();local(&mut t);t.click_key("start-local");t.advance(Duration::from_secs(12));assert!(t.text_snapshot().contains("Running elsewhere"));
 assert!(t.find_key("setup-server-next").is_none());assert!(t.find_key("first-local-sign-in").is_none());assert_eq!(runs(&t,"passkey-link"),0);
}
#[test]fn persisted_start_recovers_and_permission_revocation_stops(){
 let mut t=harness().setup();start(&mut t);let before=runs(&t,"serve");t.reload();local(&mut t);
 t.wait_for_text("Continue to sign-in",Duration::from_secs(12));assert_eq!(runs(&t,"serve"),before+1);
 t.revoke("programs");assert!(t.text_snapshot().contains("Programs permission needed"));
}
#[test]fn local_setup_has_no_manual_certificate_or_server_address_chore(){
 let mut t=harness().setup();t.click_key("setup-back").click_key("setup-back").click_key("setup-local");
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
 let mut t=harness().program_command("node",first_args(),output(2,"","operator already exists")).setup();
 start(&mut t);t.click_key("setup-server-next").click_key("first-local-sign-in");
 assert!(t.text_snapshot().contains("first sign-in cannot replace it"));
 assert!(!t.ui_requests().iter().any(|r|matches!(r,UiRequest::OpenBrowser{..})));
}
#[test]fn cancelling_materialization_never_requests_a_server_process(){
 let mut t=harness().setup();local(&mut t);t.click_key("start-local");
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
 let mut t=harness().respond(&format!("{ORIGIN}/api/web/session"),200,br#"{"operator_exists":true}"#.to_vec()).program_command("node",args,output(0,&format!("{ORIGIN}/link#token={TOKEN}\n"),"")).setup();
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
 t.grant("net").click_key("start-local");t.wait_for_text("Continue to sign-in",Duration::from_secs(12));assert_eq!(runs(&t,"serve"),1);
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
