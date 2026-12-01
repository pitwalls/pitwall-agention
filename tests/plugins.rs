mod fake;
use pitwall_extension_test::{Approval, Harness, ProgramOutput};
use std::time::Duration;
fn connected()->Harness {
 Harness::build(env!("CARGO_MANIFEST_DIR")).grant("net").secret("apiKey","test-operator-key").setting("server","https://operator.example").serve(|req,reply|fake::Operator::default().handle(req,reply))
}
fn plugin(program:&str,stdout:&str)->Harness {
 connected().grant("programs").grant("agents.env").program(program,ProgramOutput{exit:0,stdout:stdout.into(),stderr:String::new()})
}
#[test]
fn finds_only_the_exact_installed_plugin_and_reports_version_and_disabled_state() {
    for (provider, json) in [
        ("claude", r#"[{"id":"agention@agention","version":"0.9.0","enabled":true}]"#),
        ("codex", r#"{"installed":[{"pluginId":"agention@agention","version":"0.9.0","installed":true,"enabled":true}]}"#),
    ] {
        let mut tile = plugin(provider,json).setup();
    tile.click_key("setup-agents"); tile.click_key(&format!("plugin-{provider}-check"));
        tile.wait_for_text("Agention 0.9.0 is installed",Duration::from_secs(3));
        assert_eq!(tile.programs_run()[0].args,["plugin","list","--json"]);
        assert_eq!(tile.program_approvals().len(),1);
    }
    let mut tile=plugin("claude",r#"[{"id":"agention@agention","version":"0.7.0","enabled":false}]"#).setup();
    tile.click_key("setup-agents");
    tile.click_key("plugin-claude-check");tile.wait_for_text("but disabled",Duration::from_secs(3));
    assert!(tile.text_snapshot().contains("pinned release"));
    let mut tile=plugin("codex",r#"{"installed":[{"pluginId":"other-agention@agention","version":"0.9.0","installed":true,"enabled":true}]}"#).setup();
    tile.click_key("setup-agents");
    tile.click_key("plugin-codex-check");tile.wait_for_text("Agention is not installed",Duration::from_secs(3));
}
#[test]
fn fresh_install_is_pinned_and_each_line_is_approved_without_a_shell() {
    for provider in ["claude","codex"] {
        let mut tile=plugin(provider,"[]").setup();
    tile.click_key("setup-agents");tile.click_key(&format!("plugin-{provider}-install"));
        tile.wait_for_text("Agention 0.9.0 installed",Duration::from_secs(3));
        let lines:Vec<_>=tile.programs_run().iter().map(|p|p.args.clone()).collect();
        let expected=if provider=="claude" {vec![vec!["plugin","marketplace","add","WayfarerLabs/agention#v0.9.0"],vec!["plugin","install","agention@agention"]]}
        else {vec![vec!["plugin","marketplace","add","WayfarerLabs/agention","--ref","v0.9.0"],vec!["plugin","add","agention@agention"]]};
        assert_eq!(lines,expected);assert_eq!(tile.program_approvals().len(),2);
    }
}
#[test]
fn replace_removes_the_marketplace_before_adding_the_pin_and_remove_uses_plugin_cli() {
    for provider in ["claude","codex"] {
        let mut tile=plugin(provider,"[]").setup();
    tile.click_key("setup-agents");tile.click_key(&format!("plugin-{provider}-replace"));
        tile.wait_for_text("Agention 0.9.0 installed",Duration::from_secs(3));
        assert_eq!(tile.programs_run().len(),3);assert_eq!(tile.program_approvals().len(),3);
        assert_eq!(tile.programs_run()[0].args,["plugin","marketplace","remove","agention"]);
        tile.click_key(&format!("plugin-{provider}-remove"));tile.wait_for_text("Agention removed",Duration::from_secs(3));
        assert_eq!(tile.programs_run()[3].args,["plugin",if provider=="claude" {"uninstall"}else{"remove"},"agention@agention"]);
    }
}
#[test]
fn denial_and_failed_lines_stop_before_later_install_commands() {
    let mut tile=plugin("claude","[]").setup();
    tile.click_key("setup-agents");tile.approve_programs(Approval::Deny).click_key("plugin-claude-replace");
    tile.wait_for_text("Command did not run",Duration::from_secs(3));
    assert!(tile.programs_run().is_empty());assert_eq!(tile.program_approvals().len(),1);
    let mut tile=connected().grant("programs")
        .program("codex",ProgramOutput{exit:1,stdout:String::new(),stderr:"neutral command failure".into()}).setup();
    tile.click_key("setup-agents");
    tile.click_key("plugin-codex-replace");tile.wait_for_text("No later command was run",Duration::from_secs(3));
    assert_eq!(tile.programs_run().len(),1);
}
#[test]
fn missing_cli_and_invalid_plugin_json_have_actionable_states() {
    let mut tile=connected().grant("programs").setup();
    tile.click_key("setup-agents");
    tile.click_key("plugin-claude-check");tile.wait_for_text("Check the CLI is installed",Duration::from_secs(3));
    let mut tile=plugin("codex","not-json").setup();
    tile.click_key("setup-agents");tile.click_key("plugin-codex-check");
    tile.wait_for_text("unsupported plugin list",Duration::from_secs(3));
}
#[test]
fn agent_environment_uses_identity_templates_and_never_the_operator_key() {
    let tile=plugin("claude","[]").secret("apiKey","fake-operator-key").setup();
    assert_eq!(tile.agent_env().unwrap(),vec![("AGENTION_URL".into(),"{setting:server}".into()),("AGENTION_AGENT".into(),"pitwall".into()),("AGENTION_SESSION".into(),"{agent_id}".into())]);
    let mut refused=connected().setup();
    refused.click_key("setup-agents");
    assert!(refused.agent_env().is_none());assert!(refused.text_snapshot().contains("Allow agent environment"));
}

#[test]
fn guided_connect_checks_then_installs_missing_plugin_with_one_action(){
 let mut tile=plugin("claude","[]").setup();tile.click_key("setup-agents").click_key("plugin-claude-connect");
 tile.wait_for_text("Agention 0.9.0 installed",Duration::from_secs(3));
 assert_eq!(tile.programs_run().len(),3);assert_eq!(tile.program_approvals().len(),3);
 assert_eq!(tile.programs_run()[0].args,["plugin","list","--json"]);
 assert_eq!(tile.programs_run()[2].args,["plugin","install","agention@agention"]);
}
