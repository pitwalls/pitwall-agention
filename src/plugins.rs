//! Provider plugins use their documented CLIs, with host approval per line.
use super::*;

const PIN: &str = "0.9.1";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Provider { Claude, Codex }
impl Provider {
    fn key(self) -> &'static str { match self { Self::Claude => "claude", Self::Codex => "codex" } }
    fn label(self) -> &'static str { match self { Self::Claude => "Claude Code", Self::Codex => "Codex" } }
}
#[derive(Default)]
struct Row { busy: bool, installed: bool, message: Option<String> }
#[derive(Clone, Copy)]
enum Step { Check, GuidedCheck, Reset, Marketplace, Install, Remove }
#[derive(Default)]
pub(super) struct Plugins {
    claude: Row,
    codex: Row,
    tasks: BTreeMap<u32, (Provider, Step)>,
    env: Option<String>,
}
impl Plugins {
    fn row(&mut self, provider: Provider) -> &mut Row { match provider { Provider::Claude => &mut self.claude, Provider::Codex => &mut self.codex } }
    fn command(provider: Provider, step: Step) -> programs::Command {
        let args = match step {
            Step::Check | Step::GuidedCheck => vec!["plugin", "list", "--json"],
            Step::Reset => vec!["plugin", "marketplace", "remove", "agention"],
            Step::Marketplace if provider == Provider::Claude => vec!["plugin", "marketplace", "add", "WayfarerLabs/agention#v0.9.1"],
            Step::Marketplace => vec!["plugin", "marketplace", "add", "WayfarerLabs/agention", "--ref", "v0.9.1"],
            Step::Install if provider == Provider::Claude => vec!["plugin", "install", "agention@agention"],
            Step::Install => vec!["plugin", "add", "agention@agention"],
            Step::Remove if provider == Provider::Claude => vec!["plugin", "uninstall", "agention@agention"],
            Step::Remove => vec!["plugin", "remove", "agention@agention"],
        };
        programs::Command::new(provider.key()).args(args)
    }
    fn run(&mut self, provider: Provider, step: Step) {
        if self.row(provider).busy { return; }
        match programs::run(&Self::command(provider, step), Duration::from_secs(120)) {
            Ok(task) => {
                self.tasks.insert(task, (provider, step));
                let row = self.row(provider); row.busy = true;
                row.message = Some("Waiting for approval or command completion…".into());
            }
            Err(HostError::Denied) => self.row(provider).message = Some("Allow Programs in Permissions below, then try again.".into()),
            Err(_) => self.row(provider).message = Some("Could not start the command. Check that this agent CLI is installed and try again.".into()),
        }
    }
    pub(super) fn event(&mut self, event: &Event) {
        let Event::ProgramFinished(done) = event else { return; };
        let Some((provider, step)) = self.tasks.remove(&done.task) else { return; };
        self.row(provider).busy = false;
        if done.exit != Some(0) {
            self.row(provider).message = Some(if done.exit.is_none() {
                "Command did not run. Check the CLI is installed, allow Programs, and approve the exact line to continue.".into()
            } else if matches!(step, Step::Marketplace) {
                "Could not add the pinned marketplace. If it is already configured at another release, choose Replace marketplace and install. Otherwise check the CLI’s error in Log and try again.".into()
            } else { "Command failed. Check its error in Log, then try again. No later command was run.".into() });
            return;
        }
        match step {
            Step::Check | Step::GuidedCheck => match installed(provider, &done.stdout) {
                Ok(Some((version, enabled))) => {
                    let row = self.row(provider); row.installed = true;
                    row.message = Some(format!("Agention {version} is installed{}{}.", if enabled { "" } else { " but disabled" }, if version == PIN { "" } else { "; install the pinned release to update it" }));
                }
                Ok(None) => { let row = self.row(provider); row.installed = false; row.message = Some("Agent CLI found; Agention is not installed.".into()); if matches!(step,Step::GuidedCheck){self.run(provider,Step::Marketplace);} }
                Err(_) => self.row(provider).message = Some("The CLI returned an unsupported plugin list. Update the agent CLI and check again.".into()),
            },
            Step::Reset => { self.row(provider).installed = false; self.run(provider, Step::Marketplace); }
            Step::Marketplace => self.run(provider, Step::Install),
            Step::Install => { let row = self.row(provider); row.installed = true; row.message = Some(format!("Agention {PIN} installed. Restart existing agent sessions to load it.")); }
            Step::Remove => { let row = self.row(provider); row.installed = false; row.message = Some("Agention removed. Existing sessions keep their loaded plugin until restarted.".into()); }
        }
    }
    pub(super) fn environment(&mut self) {
        self.env = match agents::set_env(&[("AGENTION_URL", "{setting:server}"), ("AGENTION_AGENT", "pitwall"), ("AGENTION_SESSION", "{agent_id}")]) {
            Ok(()) => None,
            Err(HostError::Denied) => Some("Allow agent environment variables in Permissions below so newly started agents can find this server.".into()),
            Err(_) => Some("Could not set the agent environment. Check Permissions and try again.".into()),
        };
    }
}
impl Inbox {
    pub(super) fn render_plugins(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let mut section = v_flex().id("plugins").gap_2().child(divider()).child(text("Agent plugins").font_semibold())
            .child(text("These controls manage the default Claude Code and Codex profiles. Named Pitwall profiles need their own plugin setup.").text_sm().text_color(Token::Text2))
            .child(text("Choose the agent you use. Pitwall checks its connection plugin and offers each required command for approval.").text_sm().text_color(Token::Text2));
        if self.local_https_ready(){section=section.child(text("This local server connects agents running on this computer. Remote agents need an existing HTTPS server.").text_sm().text_color(Token::Text2));}
        for provider in [Provider::Claude, Provider::Codex] {
            let row = self.plugins.row(provider);
            let busy = row.busy; let present = row.installed;
            let message = row.message.clone().unwrap_or_else(|| "Not checked. Check to find this CLI and its installed plugin.".into());
            section = section.child(v_flex().id(format!("plugin-{}", provider.key())).gap_1()
                .child(text(provider.label()).font_semibold())
                .child(text(message).text_sm().text_color(Token::Text2))
                .child(button(format!("Connect {}",provider.label())).id(format!("plugin-{}-connect",provider.key())).primary().disabled(busy).on_click(cx.listener(move|t:&mut Inbox,_,cx|{t.plugins.run(provider,Step::GuidedCheck);cx.notify();})))
                .child(self.section(&format!("plugin-{}-manage",provider.key()),"Manage plugin",false,cx).child(h_flex().gap_2().child(button("Check").id(format!("plugin-{}-check", provider.key())).small().disabled(busy)
                    .on_click(cx.listener(move |t: &mut Inbox, _, cx| { t.plugins.run(provider, Step::Check); cx.notify(); })))
                    .child(button(format!("Install {PIN}")).id(format!("plugin-{}-install", provider.key())).small().disabled(busy)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| { t.plugins.run(provider, if present { Step::Reset } else { Step::Marketplace }); cx.notify(); })))
                    .child(button("Remove").id(format!("plugin-{}-remove", provider.key())).small().disabled(busy || !present)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| { t.plugins.run(provider, Step::Remove); cx.notify(); }))))
                .child(button("Replace marketplace and install").id(format!("plugin-{}-replace", provider.key())).small().disabled(busy)
                    .on_click(cx.listener(move |t: &mut Inbox, _, cx| { t.plugins.run(provider, Step::Reset); cx.notify(); })))));
        }
        section.child(text("New agents use this server, the stable pitwall namespace and their own session ID. Existing agents keep their original environment; restart them after changing servers. Allow the extension for each project in Permissions.").text_sm().text_color(Token::Text2))
            .children(self.plugins.env.clone().into_iter().map(|message| banner(Tone::Warn, message))).into_any()
    }
}

fn installed(provider: Provider, output: &str) -> Result<Option<(String, bool)>, serde_json::Error> {
    // Claude documents an array; Codex documents {installed:[…],available:[…]}.
    // Only exact marketplace-qualified identities count, never substring matches.
    #[derive(serde::Deserialize)]
    struct Claude { id: String, version: String, enabled: bool }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Codex { plugin_id: String, version: Option<String>, installed: bool, enabled: bool }
    #[derive(serde::Deserialize)]
    struct CodexList { installed: Vec<Codex> }
    Ok(match provider {
        Provider::Claude => serde_json::from_str::<Vec<Claude>>(output)?.into_iter().find(|p| p.id == "agention@agention").map(|p| (p.version, p.enabled)),
        Provider::Codex => serde_json::from_str::<CodexList>(output)?.installed.into_iter().find(|p| p.plugin_id == "agention@agention" && p.installed).map(|p| (p.version.unwrap_or_else(|| "unknown version".into()), p.enabled)),
    })
}
