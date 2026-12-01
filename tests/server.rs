//! Local setup runs only the harness's fake command table. No npm,
//! native server, real browser, user data or credentials are touched.
use std::time::Duration;
use pitwall_extension_test::{Approval, Element, Harness, ProgramOutput, Session, UiRequest};

const ENTRY: &str = "{data}/server/node_modules/@wayfarerlabs/agention/dist/agention.js";
const NAME: &str = "agention-server";
const ORIGIN: &str = "https://operator.example";
const TOKEN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
fn output(exit: i32, stdout: &str, stderr: &str) -> ProgramOutput { ProgramOutput { exit, stdout: stdout.into(), stderr: stderr.into() } }
fn install_args() -> [&'static str; 6] { ["install", "--prefix", "{data}/server", "--no-audit", "--no-fund", "@wayfarerlabs/agention@0.9.0"] }
fn first_args() -> [&'static str; 8] { [ENTRY, "passkey-link", "--data", "{data}", "--origin", "{setting:server}", "--operator-name", "operator"] }
fn harness() -> Harness {
    Harness::build(env!("CARGO_MANIFEST_DIR"))
        .setting("server", ORIGIN).setting("listen", "127.0.0.1:8080")
        .grant("net").grant("programs").grant("show.browser")
        .respond(&format!("{ORIGIN}/api/operator"), 200, br#"{"versions":[1]}"#.to_vec())
        .respond(&format!("{ORIGIN}/api/web/session"), 200, br#"{"signed_in":false,"operator_exists":false}"#.to_vec())
        .program_command("node", ["--version"], output(0, "v24.22.1\n", ""))
        .program_command("node", [ENTRY, "version"], output(0, "agention 0.9.0\n", ""))
        .program_command("npm", install_args(), output(0, "installed", ""))
        .program_command("node", first_args(), output(0, &format!("{ORIGIN}/link#token={TOKEN}\n"), "One use only"))
}
fn start(t: &mut Session) {
    t.click_key("check-local");
    assert!(t.text_snapshot().contains("Agention 0.9.0 installed"), "{}", t.text_snapshot());
    t.click_key("start-local");
    t.wait_for_text("Create the first passkey below", Duration::from_secs(3));
}
fn runs(t: &Session, word: &str) -> usize { t.programs_run().iter().filter(|p| p.args.iter().any(|a| a == word)).count() }
#[test]
fn checks_node_24_installs_only_the_pinned_private_package_and_starts() {
    let mut t = harness().program_sequence("node", [ENTRY, "version"], [output(1, "", "not installed"), output(0, "agention 0.9.0", "")]).setup();
    t.click_key("setup-local");
    t.click_key("check-local");
    assert!(t.text_snapshot().contains("Server not installed"));
    t.click_key("install-local");
    assert!(t.text_snapshot().contains("Agention 0.9.0 installed"));
    let install = t.programs_run().iter().find(|p| p.args.iter().any(|a| a == "install")).unwrap();
    assert_eq!(install.args.last().unwrap(), "@wayfarerlabs/agention@0.9.0");
    assert!(install.args[2].replace('\\', "/").ends_with("/extension-data/agention/server"));
    assert!(!install.args.iter().any(|a| a == "-g" || a == "--global"));
    assert_eq!(runs(&t, "serve"), 0, "install never starts the server");
    t.click_key("start-local");
    t.wait_for_text("Create the first passkey below", Duration::from_secs(3));
    assert_eq!(runs(&t, "serve"), 1);
    assert_eq!(t.stored_json::<bool>("local-server-enabled"), Some(true));
}
#[test]
fn old_node_and_a_denied_install_do_not_continue() {
    let mut old = harness().program_command("node", ["--version"], output(0, "v22.9.0", "")).setup();
    old.click_key("setup-local");
    old.click_key("install-local");
    assert!(old.text_snapshot().contains("Node.js 24 or later is required"));
    assert_eq!(old.programs_run().len(), 1);
    let mut denied = harness().program_command("node", [ENTRY, "version"], output(1, "", "not installed")).setup();
    denied.click_key("setup-local");
    denied.approve_programs(Approval::Always).click_key("check-local");
    let before = denied.programs_run().len();
    denied.approve_programs(Approval::Deny).click_key("install-local");
    assert_eq!(denied.programs_run().len(), before + 1, "only the already-allowed Node check runs; npm is denied");
    assert_eq!(runs(&denied, "install"), 0);
    assert!(denied.text_snapshot().contains("install was not completed"));
}
#[test]
fn first_sign_in_opens_one_private_link_without_retaining_it() {
    let mut t = harness().setup();
    t.click_key("setup-local"); start(&mut t);
    t.click_key("first-local-sign-in");
    let expected = format!("{ORIGIN}/link#token={TOKEN}");
    assert!(t.ui_requests().iter().any(|r| matches!(r, UiRequest::OpenBrowser { url } if url.as_str() == expected)));
    assert!(t.text_snapshot().contains("First sign-in opened in your browser"));
    assert!(!t.text_snapshot().contains(TOKEN));
    assert!(!t.log_text().contains(TOKEN));
    assert!(!format!("{:?}", t.ui_requests()).contains(TOKEN));
    assert!(!format!("{:?}", t.programs_run()).contains(TOKEN));
    assert!(!String::from_utf8_lossy(&t.save_state()).contains(TOKEN));
    let command = t.programs_run().iter().find(|p| p.args.iter().any(|a| a == "passkey-link")).unwrap();
    assert!(command.private_output);
    assert_eq!(&command.args[command.args.len()-2..], ["--operator-name", "operator"]);
}
#[test]
fn an_existing_operator_or_a_wrong_origin_link_is_never_replaced_or_opened() {
    let mut existing = harness().program_command("node", first_args(), output(2, "", "the operator already exists as operator; --operator-name applies only to the first link")).setup();
    existing.click_key("setup-local");
    start(&mut existing); existing.click_key("first-local-sign-in");
    assert!(existing.text_snapshot().contains("first sign-in cannot replace it"));
    assert!(!existing.ui_requests().iter().any(|r| matches!(r, UiRequest::OpenBrowser { .. })));
    let mut wrong = harness().program_command("node", first_args(), output(0, &format!("https://other.example/link#token={TOKEN}"), "")).setup();
    wrong.click_key("setup-local");
    start(&mut wrong); wrong.click_key("first-local-sign-in");
    assert!(wrong.text_snapshot().contains("Nothing was opened or kept"));
    assert!(!wrong.ui_requests().iter().any(|r| matches!(r, UiRequest::OpenBrowser { .. })));
}
#[test]
fn a_running_elsewhere_server_is_monitored_without_issuing_local_credentials() {
    let mut t = harness().program_elsewhere("127.0.0.1:8080").setup();
    t.click_key("setup-local");
    t.click_key("check-local").click_key("start-local");
    assert!(t.text_snapshot().contains("Running elsewhere"), "{}", t.text_snapshot());
    assert!(t.text_snapshot().contains("Running elsewhere"));
    assert!(matches!(&t.find_key("first-local-sign-in").unwrap().node.element, Element::Button(b) if b.disabled));
    assert_eq!(runs(&t, "passkey-link"), 0);
    t.click_key("stop-local");
    assert!(t.text_snapshot().contains("Local server stopped"));
    assert_eq!(t.stored_json::<bool>("local-server-enabled"), None);
}
#[test]
fn crashes_restart_on_virtual_time_and_stop_is_preserved_after_reload() {
    let mut t = harness().setup();
    t.click_key("setup-local"); start(&mut t);
    t.crash_program(NAME);
    assert!(t.text_snapshot().contains("Starting local server"));
    t.advance(Duration::from_secs(1));
    t.wait_for_text("Create the first passkey below", Duration::from_secs(3));
    t.click_key("stop-local");
    let n = t.programs_run().len();
    t.reload();
    assert_eq!(t.programs_run().len(), n, "stopped means no auto-start on reload");
}
#[test]
fn a_saved_start_resumes_and_revoke_stops_the_managed_server() {
    let mut t = harness().setup();
    t.click_key("setup-local"); start(&mut t);
    let before = runs(&t, "serve");
    t.reload();
    t.click_key("setup-local");
    t.wait_for_text("Create the first passkey below", Duration::from_secs(3));
    assert_eq!(runs(&t, "serve"), before + 1);
    t.revoke("programs");
    assert!(t.text_snapshot().contains("Programs permission needed"), "{}", t.text_snapshot());
    assert!(t.stored_json::<bool>("local-server-enabled").unwrap());
}
#[test]
fn a_local_ip_is_not_mistaken_for_a_public_passkey_origin() {
    let mut t = harness().setup();
    t.click_key("setup-local"); t.click_key("check-local");
    t.enter_setting("server-field", "http://127.0.0.1:8080").unwrap();
    let before = t.programs_run().len(); t.click_key("start-local");
    assert!(t.text_snapshot().contains("Use an HTTPS domain"));
    assert_eq!(t.programs_run().len(), before);
}
