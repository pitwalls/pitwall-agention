mod fake;
use pitwall_extension_test::{Approval, Harness, ProgramOutput};
use std::time::Duration;
fn connected()->Harness {
 Harness::build(env!("CARGO_MANIFEST_DIR")).grant("net").secret("apiKey","test-operator-key").setting("server","https://operator.example").serve(|req,reply|fake::Operator::default().handle(req,reply))
}
fn installed_json(provider: &str) -> &'static str {
 if provider == "claude" { r#"[{"id":"agention@agention","version":"0.9.1","enabled":true}]"# }
 else { r#"{"installed":[{"pluginId":"agention@agention","version":"0.9.1","installed":true,"enabled":true}]}"# }
}
fn list_args(provider: &str) -> Vec<&str> {
 if provider == "codex" { vec!["plugin","list","--marketplace","agention","--json"] } else { vec!["plugin","list","--json"] }
}
fn plugin(program:&str,stdout:&str)->Harness {
 connected().grant("programs").grant("agents.env").program(program,ProgramOutput{exit:0,stdout:stdout.into(),stderr:String::new()})
}
#[test]
fn finds_only_the_exact_installed_plugin_and_reports_version_and_disabled_state() {
    for (provider, json) in [
        ("claude", r#"[{"id":"agention@agention","version":"0.9.1","enabled":true}]"#),
        ("codex", r#"{"installed":[{"pluginId":"agention@agention","version":"0.9.1","installed":true,"enabled":true}]}"#),
    ] {
        let mut tile = plugin(provider,json).setup();
    tile.click_key("setup-agents"); tile.click_key(&format!("plugin-{provider}-check"));
        tile.wait_for_text("Agention 0.9.1 is installed",Duration::from_secs(3));
        assert_eq!(tile.programs_run()[0].args,list_args(provider));
        assert_eq!(tile.program_approvals().len(),1);
    }
    let mut tile=plugin("claude",r#"[{"id":"agention@agention","version":"0.7.0","enabled":false}]"#).setup();
    tile.click_key("setup-agents");
    tile.click_key("plugin-claude-check");tile.wait_for_text("but disabled",Duration::from_secs(3));
    assert!(tile.text_snapshot().contains("pinned release"));
    let mut tile=plugin("codex",r#"{"installed":[{"pluginId":"other-agention@agention","version":"0.9.1","installed":true,"enabled":true}]}"#).setup();
    tile.click_key("setup-agents");
    tile.click_key("plugin-codex-check");tile.wait_for_text("Agention is not installed",Duration::from_secs(3));
}
#[test]
fn fresh_install_is_pinned_and_each_line_is_approved_without_a_shell() {
    for provider in ["claude","codex"] {
        let mut tile=plugin(provider,installed_json(provider)).setup();
    tile.click_key("setup-agents");tile.click_key(&format!("plugin-{provider}-install"));
        tile.wait_for_text("Agention 0.9.1 is installed",Duration::from_secs(3));
        let lines:Vec<_>=tile.programs_run().iter().map(|p|p.args.clone()).collect();
        let expected=if provider=="claude" {vec![vec!["plugin","marketplace","add","WayfarerLabs/agention#v0.9.1"],vec!["plugin","install","agention@agention"]]}
        else {vec![vec!["plugin","marketplace","add","WayfarerLabs/agention","--ref","v0.9.1"],vec!["plugin","add","agention@agention"]]};
        let mut expected=expected; expected.push(list_args(provider));
        assert_eq!(lines,expected);assert_eq!(tile.program_approvals().len(),3);
    }
}
#[test]
fn replace_removes_the_marketplace_before_adding_the_pin_and_remove_uses_plugin_cli() {
    for provider in ["claude","codex"] {
        let mut tile=plugin(provider,installed_json(provider)).setup();
    tile.click_key("setup-agents");tile.click_key(&format!("plugin-{provider}-replace"));
        tile.wait_for_text("Agention 0.9.1 is installed",Duration::from_secs(3));
        assert_eq!(tile.programs_run().len(),4);assert_eq!(tile.program_approvals().len(),4);
        assert_eq!(tile.programs_run()[0].args,["plugin","marketplace","remove","agention"]);
        tile.click_key(&format!("plugin-{provider}-remove"));tile.wait_for_text("Agention removed",Duration::from_secs(3));
        assert_eq!(tile.programs_run()[4].args,["plugin",if provider=="claude" {"uninstall"}else{"remove"},"agention@agention"]);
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
 let mut tile=plugin("claude","[]").program_sequence("claude",list_args("claude"),[
 ProgramOutput{exit:0,stdout:"[]".into(),stderr:String::new()},
 ProgramOutput{exit:0,stdout:installed_json("claude").into(),stderr:String::new()},
 ]).setup();tile.click_key("setup-agents").click_key("plugin-claude-connect");
 tile.wait_for_text("Agention 0.9.1 is installed",Duration::from_secs(3));
 assert_eq!(tile.programs_run().len(),4);assert_eq!(tile.program_approvals().len(),4);
 assert_eq!(tile.programs_run()[0].args,list_args("claude"));
 assert_eq!(tile.programs_run()[2].args,["plugin","install","agention@agention"]);
}

#[test]
fn guided_codex_update_verifies_the_actual_version_and_does_not_claim_connected() {
    let old = r#"{"installed":[{"pluginId":"agention@agention","version":"0.6.0","installed":true,"enabled":true}]}"#;
    let mut tile = plugin("codex", "")
        .program_sequence("codex", list_args("codex"), [
            ProgramOutput { exit: 0, stdout: old.into(), stderr: String::new() },
            ProgramOutput { exit: 0, stdout: installed_json("codex").into(), stderr: String::new() },
        ]).setup();
    tile.click_key("setup-agents").click_key("plugin-codex-connect");
    tile.wait_for_text("Agention 0.9.1 is installed", Duration::from_secs(3));
    let lines: Vec<_> = tile.programs_run().iter().map(|p| p.args.clone()).collect();
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[0], list_args("codex"));
    assert_eq!(lines[1], ["plugin", "marketplace", "remove", "agention"]);
    assert_eq!(lines[4], list_args("codex"));
    assert!(tile.text_snapshot().contains("Restart and resume"));
    assert!(tile.text_snapshot().contains("does not confirm a live agent connection"));
    assert!(tile.toasts().iter().any(|(text, _)| text.contains("plugin verified")));
    tile.resize("setup", 320., 640.);
    assert!(tile.find_key("plugin-codex-connect").is_some());
}

#[test]
fn successful_install_command_cannot_mask_an_old_missing_or_disabled_plugin() {
    for json in [
        r#"{"installed":[{"pluginId":"agention@agention","version":"0.6.0","installed":true,"enabled":true}]}"#,
        r#"{"installed":[{"pluginId":"agention@agention","version":"0.9.1","installed":true,"enabled":false}]}"#,
        r#"{"installed":[]}"#,
    ] {
        let mut tile = plugin("codex", json).setup();
        tile.click_key("setup-agents").click_key("plugin-codex-install");
        tile.wait_for_text("The install command finished", Duration::from_secs(3));
        assert!(!tile.text_snapshot().contains("Plugin ready"));
        assert!(tile.text_snapshot().contains("Retry failed step"));
        assert!(tile.toasts().iter().any(|(text, _)| text.contains("install command finished")));
        assert!(!tile.toasts().iter().any(|(text, _)| text.contains("plugin verified")));
    }
}

#[test]
fn denied_step_shows_an_error_toast_and_retry_only_repeats_that_step() {
    let mut tile = plugin("codex", installed_json("codex")).setup();
    tile.click_key("setup-agents");
    tile.approve_programs(Approval::Deny).click_key("plugin-codex-install");
    tile.wait_for_text("Retry failed step", Duration::from_secs(3));
    assert!(tile.toasts().iter().any(|(text, _)| text.contains("Command did not run")));
    assert!(tile.programs_run().is_empty());
    tile.approve_programs(Approval::Once).click_key("plugin-codex-connect");
    tile.wait_for_text("Agention 0.9.1 is installed", Duration::from_secs(3));
    assert_eq!(tile.programs_run().len(), 3);
    assert_eq!(tile.programs_run()[0].args, ["plugin", "marketplace", "add", "WayfarerLabs/agention", "--ref", "v0.9.1"]);
    assert!(!tile.text_snapshot().contains("Command did not run"));
}

#[test]
fn opening_or_rerendering_setup_does_not_repeat_program_checks() {
    let mut tile = plugin("claude", installed_json("claude")).setup();
    tile.click_key("setup-agents");
    assert!(tile.programs_run().is_empty());
    assert!(tile.text_snapshot().contains("assets/agents/claude.svg"));
    assert!(tile.text_snapshot().contains("assets/agents/codex.svg"));
    assert!(tile.text_snapshot().contains("Always remembers that exact command"));
    tile.click_key("plugin-claude-check");
    tile.wait_for_text("Agention 0.9.1 is installed", Duration::from_secs(3));
    tile.click_key("setup-agents").click_key("setup-agents");
    tile.resize("setup",320.,640.).advance(Duration::from_secs(30));
    assert_eq!(tile.program_approvals().len(),1);
    assert_eq!(tile.programs_run().len(),1);
}
