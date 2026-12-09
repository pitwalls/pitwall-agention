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
struct Row {
    busy: bool, installed: bool, message: Option<String>,
    version: Option<String>, enabled: bool, failed: bool, checked: bool,
    retry: Option<Step>, stage: Option<Step>,
}
#[derive(Clone, Copy)]
enum Step { Check, GuidedCheck, Reset, Marketplace, Install, Verify, Remove }
impl Step {
    fn label(self) -> &'static str {
        match self {
            Self::Check | Self::GuidedCheck => "Checking installed plugin…",
            Self::Reset => "Replacing Agention marketplace…",
            Self::Marketplace => "Adding Agention marketplace…",
            Self::Install => "Installing Agention 0.9.1…",
            Self::Verify => "Verifying installed plugin…",
            Self::Remove => "Removing Agention plugin…",
        }
    }
}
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
            Step::Check | Step::GuidedCheck | Step::Verify if provider == Provider::Codex => vec!["plugin", "list", "--marketplace", "agention", "--json"],
            Step::Check | Step::GuidedCheck | Step::Verify => vec!["plugin", "list", "--json"],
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
    fn fail(&mut self, provider: Provider, step: Step, message: &str) {
        let row = self.row(provider);
        row.busy = false; row.stage = None; row.failed = true;
        row.retry = Some(step); row.message = Some(message.into());
        ui::toast(format!("{}: {message}", provider.label()), Tone::Bad);
    }
    fn run(&mut self, provider: Provider, step: Step) {
        if self.row(provider).busy { return; }
        let timeout = if matches!(step, Step::Check | Step::GuidedCheck | Step::Verify) { 20 } else { 120 };
        match programs::run(&Self::command(provider, step), Duration::from_secs(timeout)) {
            Ok(task) => {
                self.tasks.insert(task, (provider, step));
                let row = self.row(provider); row.busy = true; row.failed = false;
                row.retry = None; row.stage = Some(step);
                row.message = Some(format!("{} Review the command approval in Pitwall. Run allows once; Always remembers this exact command. Once approved, this step has a {timeout}-second limit.", step.label()));
            }
            Err(HostError::Denied) => self.fail(provider, step, "Allow Programs in Permissions below, then try again."),
            Err(_) => self.fail(provider, step, "Could not start the command. Check that this agent CLI is installed and try again."),
        }
    }
    pub(super) fn event(&mut self, event: &Event) {
        let Event::ProgramFinished(done) = event else { return; };
        let Some((provider, step)) = self.tasks.remove(&done.task) else { return; };
        self.row(provider).busy = false;
        self.row(provider).stage = None;
        if done.exit != Some(0) {
            self.fail(provider, step, if done.exit.is_none() {
                "Command did not run or timed out. Check the CLI is installed, allow Programs, and approve the exact line to continue. Retry this step when ready."
            } else if matches!(step, Step::Marketplace) {
                "Could not add the pinned marketplace. If it is already configured at another release, choose Replace marketplace and install. Otherwise check the CLI’s error in Log and try again."
            } else { "Command failed. Check its error in Log, then try again. No later command was run." });
            return;
        }
        match step {
            Step::Check | Step::GuidedCheck | Step::Verify => match installed(provider, &done.stdout) {
                Ok(Some((version, enabled))) => {
                    let current = version == PIN;
                    let row = self.row(provider); row.installed = true;
                    row.version = Some(version.clone()); row.enabled = enabled; row.checked = true;
                    if matches!(step, Step::GuidedCheck) && !current {
                        self.run(provider, Step::Reset);
                    } else if matches!(step, Step::Verify) && (!current || !enabled) {
                        self.fail(provider, Step::Verify, "The install command finished, but the enabled 0.9.1 plugin was not verified. Check this CLI’s plugin settings, then retry verification.");
                    } else {
                        row.message = Some(format!("Agention {version} is installed{}{}. {}", if enabled { "" } else { " but disabled" }, if current { "" } else { "; install the pinned release to update it" }, if current && enabled { "Restart and resume existing agent sessions to load it. Approve any new connection request in the inbox. Installing a plugin does not confirm a live agent connection." } else { "Update or enable the plugin before restarting your agent." }));
                        ui::toast(if current && enabled { "Agention plugin verified. Restart and resume your agent session to load it." } else { "Plugin checked. Update or enable Agention to connect this agent." }, if current && enabled { Tone::Good } else { Tone::Warn });
                    }
                }
                Ok(None) => {
                    let row = self.row(provider); row.installed = false; row.version = None; row.enabled = false; row.checked = true;
                    row.message = Some("Agent CLI found; Agention is not installed.".into());
                    if matches!(step, Step::GuidedCheck) { self.run(provider, Step::Marketplace); }
                    else if matches!(step, Step::Verify) { self.fail(provider, Step::Verify, "The install command finished, but Agention is not installed in this CLI. Check the CLI’s plugin settings, then retry verification."); }
                }
                Err(_) => self.fail(provider, step, "The CLI returned an unsupported plugin list. Update the agent CLI and check again."),
            },
            Step::Reset => { self.row(provider).installed = false; self.row(provider).version = None; self.run(provider, Step::Marketplace); }
            Step::Marketplace => self.run(provider, Step::Install),
            Step::Install => self.run(provider, Step::Verify),
            Step::Remove => {
                let row = self.row(provider); row.installed = false; row.version = None; row.enabled = false; row.checked = true;
                row.message = Some("Agention removed. Existing sessions keep their loaded plugin until restarted.".into());
                ui::toast("Agention plugin removed.", Tone::Good);
            }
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
        let mut section = v_flex().id("plugins").w_full().min_w(px(0.)).gap_2().child(divider()).child(text("Agent plugins").font_semibold())
            .child(text("Install the plugin, restart your agent, then approve its connection in the inbox.").text_sm().text_color(Token::Text2).w_full().min_w(px(0.)))
            .child(text("Each setup command asks separately. Run allows it once; Always remembers that exact command for this extension. The plugin check may appear before and after installation. You can leave this page while approved commands run.").text_sm().text_color(Token::Text2).w_full().min_w(px(0.)));
        if self.local_https_ready(){section=section.child(text("This local server connects agents running on this computer. Remote agents need an existing HTTPS server.").text_sm().text_color(Token::Text2).w_full().min_w(px(0.)));}
        for provider in [Provider::Claude, Provider::Codex] {
            let row = self.plugins.row(provider);
            let busy = row.busy; let present = row.installed;
            let current = row.version.as_deref() == Some(PIN) && row.enabled;
            let retry = row.retry;
            let state = if busy { "In progress" } else if row.failed { "Needs attention" } else if current { "Plugin ready" } else if present { "Update or enable" } else if row.checked { "Not installed" } else { "Not checked" };
            let tone = if row.failed { Tone::Bad } else if current { Tone::Good } else { Tone::Info };
            let message = row.message.clone().unwrap_or_else(|| "Check this agent’s plugin, then install it if needed.".into());
            let primary = if let Some(stage) = row.stage { stage.label().to_string() } else if retry.is_some() { "Retry failed step".into() } else if current { "Check plugin again".into() } else if present && row.version.as_deref() == Some(PIN) && !row.enabled { "Check after enabling plugin".into() } else if present { format!("Update {} plugin", provider.label()) } else { format!("Set up {}", provider.label()) };
            section = section.child(v_flex().id(format!("plugin-{}", provider.key())).w_full().min_w(px(0.)).gap_2().p_2().border_1().border_color(Token::Line).rounded_md()
                .child(h_flex().items_center().gap_2().child(identity::logo(provider.key())).child(text(provider.label()).font_semibold()))
                .child(badge(state).tone(tone))
                .children(busy.then(|| progress(None).id(format!("plugin-{}-progress", provider.key()))))
                .child(text(message).id(format!("plugin-{}-status", provider.key())).text_sm().text_color(Token::Text2).w_full().min_w(px(0.)))
                .child(button(primary).id(format!("plugin-{}-connect",provider.key())).primary().w_full().disabled(busy).on_click(cx.listener(move|t:&mut Inbox,_,cx|{t.plugins.run(provider,retry.unwrap_or(Step::GuidedCheck));cx.notify();})))
                .child(self.section(&format!("plugin-{}-manage",provider.key()),"Manage plugin",false,cx).child(v_flex().w_full().min_w(px(0.)).gap_2()
                    .child(button("Check installed version").id(format!("plugin-{}-check", provider.key())).small().w_full().disabled(busy)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| { t.plugins.run(provider, Step::Check); cx.notify(); })))
                    .child(button(format!("Install {PIN}")).id(format!("plugin-{}-install", provider.key())).small().w_full().disabled(busy)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| { t.plugins.run(provider, if present { Step::Reset } else { Step::Marketplace }); cx.notify(); })))
                    .child(button("Remove plugin").id(format!("plugin-{}-remove", provider.key())).small().w_full().disabled(busy || !present)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| { t.plugins.run(provider, Step::Remove); cx.notify(); })))
                    .child(button("Replace marketplace and install").id(format!("plugin-{}-replace", provider.key())).small().w_full().disabled(busy)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| { t.plugins.run(provider, Step::Reset); cx.notify(); }))))));
        }
        section.child(text("Applies to default CLI profiles; named profiles need separate setup. Allow Agention for each project in Permissions. Restart existing agents after changing servers.").text_sm().text_color(Token::Text2).w_full().min_w(px(0.)))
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
