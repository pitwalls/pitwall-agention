//! Optional local server, using the pinned upstream 0.9.0 CLI contract.
//! All native work goes through Programs; no OS-specific code or global install.
use super::*;
use pitwall_extension::programs::{self, Command, State};

pub const VERSION: &str = "0.9.0";
pub const ENTRY: &str = "{data}/server/node_modules/@wayfarerlabs/agention/dist/agention.js";
pub const NAME: &str = "agention-server";
const ENABLED: &str = "local-server-enabled";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Intent { #[default] Check, Install, Start }
#[derive(Clone, Copy)]
enum Step { Node, Version, Install, FirstLink }
#[derive(Clone, Copy, Default)]
enum Phase { #[default] Stopped, CheckingNode, CheckingVersion, Missing, Installed, Installing, Starting, Running, Elsewhere, Unreachable, Permission, Error }

pub struct LocalServer {
    phase: Phase,
    intent: Intent,
    pending: Option<(u32, Step)>,
    enabled: bool,
    programs_granted: bool,
    installed: bool,
    native: State,
    pid: Option<u32>,
    operator: Option<bool>,
    notice: Option<String>,
    probe: Option<net::RequestId>,
    retry: Option<Timer>,
    probes: u32,
    epoch: u64,
}
impl Default for LocalServer {
    fn default() -> Self { Self { phase: Phase::Stopped, intent: Intent::Check, pending: None, enabled: false, programs_granted: false, installed: false, native: State::Stopped, pid: None, operator: None, notice: None, probe: None, retry: None, probes: 0, epoch: 0 } }
}
impl LocalServer {
    pub(super) fn needs_attention(&self) -> bool { self.enabled && matches!(self.phase, Phase::Error | Phase::Missing | Phase::Permission | Phase::Unreachable) }
    fn running(&self) -> bool { self.native == State::Running }
    fn active(&self) -> bool { matches!(self.native, State::Asking | State::Starting | State::Running) }
    fn label(&self) -> &'static str {
        match self.phase { Phase::Stopped => "Local server stopped", Phase::CheckingNode => "Checking Node.js", Phase::CheckingVersion => "Checking server version", Phase::Missing => "Server not installed", Phase::Installed => "Agention 0.9.0 installed", Phase::Installing => "Installing Agention 0.9.0", Phase::Starting => "Starting local server", Phase::Running => "Local server running", Phase::Elsewhere => "Running elsewhere", Phase::Unreachable => "Public address not ready", Phase::Permission => "Programs permission needed", Phase::Error => "Local server needs attention" }
    }
}

fn version_command() -> Command { Command::new("node").args([ENTRY, "version"]) }
fn install_command() -> Command { Command::new("npm").args(["install", "--prefix", "{data}/server", "--no-audit", "--no-fund", "@wayfarerlabs/agention@0.9.0"]) }
fn start_command() -> Command { Command::new("node").args([ENTRY, "serve", "--data", "{data}", "--origin", "{setting:server}", "--listen", "{setting:listen}"]) }
fn first_link_command() -> Command {
    // Upstream refuses --operator-name when an operator already exists,
    // before minting a link. This cannot reset existing passkeys/API keys.
    Command::new("node").args([ENTRY, "passkey-link", "--data", "{data}", "--origin", "{setting:server}", "--operator-name", "operator"]).private_output()
}
fn node_version(output: &str) -> Option<u32> {
    let text = output.trim().strip_prefix('v')?;
    let parts: Vec<&str> = text.split('.').collect();
    (parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))).then_some(())?;
    parts[0].parse().ok()
}

/// Match upstream canonicalOrigin: HTTPS, domain, no credentials, path,
/// query, fragment, backslash, whitespace or explicit default port.
fn origin(value: &str) -> Result<String, &'static str> {
    const WHY: &str = "Use an HTTPS domain for the server address above, without a path or port 443. Passkeys need that public origin; a reverse proxy or Tailscale Serve can publish the local listener.";
    if value.contains('\\') || value.chars().any(|c| c.is_whitespace() || c.is_control()) { return Err(WHY); }
    let url = url::Url::parse(value).map_err(|_| WHY)?;
    let rest = value.split_once("://").map(|(_, rest)| rest).ok_or(WHY)?;
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.contains('/') { return Err(WHY); }
    if url.scheme() != "https" || authority.contains('@') || url.path() != "/" || url.query().is_some() || url.fragment().is_some() || (authority.contains(':') && url.port().is_none()) { return Err(WHY); }
    let domain = url.domain().ok_or(WHY)?;
    if domain.len() > 253 || !domain.split('.').all(|p| !p.is_empty() && p.len() <= 63 && p.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')) { return Err(WHY); }
    Ok(url.origin().ascii_serialization())
}
fn listen() -> Result<String, &'static str> {
    let value = settings::text("listen").unwrap_or_default();
    let address = value.parse::<std::net::SocketAddr>().map_err(|_| "The local listener needs a loopback IP and port, such as 127.0.0.1:8080 or [::1]:8080.")?;
    if !address.ip().is_loopback() || address.port() == 0 { return Err("The local listener must be loopback with a non-zero port."); }
    Ok(value)
}
fn private_link<'a>(output: &'a str, origin: &str) -> Option<&'a str> {
    let link = output.trim();
    let token = link.strip_prefix(&format!("{origin}/link#token="))?;
    (token.len() == 43 && token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then_some(link)
}

impl Inbox {
    pub(super) fn local_server_init(&mut self, cx: &mut Cx<Self>) {
        self.local_server.enabled = storage::get_json::<bool>(ENABLED).ok().flatten().unwrap_or(false);
        self.local_server.programs_granted = cx.is_granted("programs");
        if self.local_server.enabled && self.local_server.programs_granted { self.check_local(Intent::Start, cx); }
    }
    fn cancel_local_probe(&mut self, cx: &mut Cx<Self>) {
        self.local_server.epoch += 1;
        if let Some(id) = self.local_server.probe.take() { cx.cancel_fetch(id); }
        if let Some(id) = self.local_server.retry.take() { cx.cancel(id); }
        self.local_server.operator = None;
    }
    fn local_problem(&mut self, message: &str) {
        self.local_server.phase = Phase::Error;
        self.local_server.notice = Some(message.into());
        if self.local_server.intent == Intent::Start && !self.local_server.active() {
            self.local_server.enabled = false; let _ = storage::delete(ENABLED);
        }
    }
    fn run_local_step(&mut self, step: Step, command: Command, cx: &mut Cx<Self>) {
        if !cx.is_granted("programs") { self.local_server.phase = Phase::Permission; return; }
        self.local_server.phase = match step { Step::Node => Phase::CheckingNode, Step::Version => Phase::CheckingVersion, Step::Install => Phase::Installing, Step::FirstLink => self.local_server.phase };
        let timeout = if matches!(step, Step::Install) { Duration::from_secs(600) } else { Duration::from_secs(30) };
        match programs::run(&command, timeout) {
            Ok(task) => self.local_server.pending = Some((task, step)),
            Err(HostError::Denied) => self.local_server.phase = Phase::Permission,
            Err(_) => self.local_problem("Could not start that command. Let other pending program requests finish, then try again."),
        }
        cx.notify();
    }
    fn check_local(&mut self, intent: Intent, cx: &mut Cx<Self>) {
        if self.local_server.pending.is_some() || self.local_server.active() { return; }
        self.local_server.notice = None;
        self.local_server.intent = intent;
        if intent == Intent::Start {
            if let Err(why) = origin(&settings::text("server").unwrap_or_default()) { self.local_problem(why); cx.notify(); return; }
            if let Err(why) = listen() { self.local_problem(why); cx.notify(); return; }
        }
        self.run_local_step(Step::Node, Command::new("node").arg("--version"), cx);
    }
    fn local_start(&mut self, cx: &mut Cx<Self>) {
        if let Err(why) = origin(&settings::text("server").unwrap_or_default()) { self.local_problem(why); return; }
        let address = match listen() { Ok(a) => a, Err(why) => { self.local_problem(why); return; } };
        // Persisting through the host also creates the private data folder
        // with its normal permissions before the CLI creates its database.
        if storage::set_json(ENABLED, &true).is_err() { self.local_problem("Could not save the local server choice. Nothing was started."); return; }
        self.local_server.enabled = true;
        self.local_server.native = State::Asking;
        self.local_server.phase = Phase::Starting;
        self.local_server.operator = None;
        self.local_server.probes = 0;
        if let Err(e) = programs::start(NAME, &start_command(), Some(&address)) {
            self.local_server.native = State::Stopped;
            self.local_problem(if matches!(e, HostError::Denied) { "Allow Programs in Permissions below before starting the local server." } else { "Could not request the local server. Check its listener and try again." });
        }
        cx.notify();
    }
    fn stop_local(&mut self, cx: &mut Cx<Self>) {
        self.local_server.enabled = false;
        self.cancel_local_probe(cx);
        let pending = self.local_server.pending.take();
        if cx.is_granted("programs") {
            if let Some((task, _)) = pending { programs::stop(&format!("task/{task}")); }
            programs::stop(NAME);
        }
        self.local_server.native = State::Stopped;
        self.local_server.phase = Phase::Stopped;
        self.local_server.notice = storage::delete(ENABLED).err().map(|_| "Stopped, but the choice could not be saved. Check storage before restarting Pitwall.".into());
        cx.notify();
    }
    fn finish_local_step(&mut self, step: Step, done: &programs::Finished, cx: &mut Cx<Self>) {
        if matches!(step, Step::FirstLink) {
            // Never copy this completion into component state, Log or UI.
            if done.exit == Some(0) {
                let public = origin(&settings::text("server").unwrap_or_default()).ok();
                self.local_server.notice = Some(match public.as_deref().and_then(|o| private_link(&done.stdout, o)) {
                    Some(link) if show::browser(link).is_ok() => "First sign-in opened in your browser. Finish it there, then check the public address.",
                    Some(_) => "Could not open the browser. Allow browser links below and try again; the unused link was not kept.",
                    None => "The command did not return the expected sign-in link. Nothing was opened or kept.",
                }.into());
            } else {
                if done.stderr.contains("operator already exists") { self.local_server.operator = Some(true); }
                self.local_server.notice = Some(if done.stderr.contains("operator already exists") { "This server already has an operator. Sign in with an existing passkey in your browser; first sign-in cannot replace it." } else { "First sign-in was not completed. Check the server and its command approval, then try again." }.into());
            }
            cx.notify(); return;
        }
        if done.exit != Some(0) {
            if matches!(step, Step::Version) { self.local_server.installed = false; self.local_server.phase = Phase::Missing; self.local_server.notice = Some("Install the pinned server below, then start it.".into()); }
            else { self.local_problem(if matches!(step, Step::Node) { "Node.js 24 or later is needed. Install Node.js and npm, then check again. A denied command is never run." } else { "The install was not completed. Check its command approval and Log, then try again." }); }
            return;
        }
        match step {
            Step::Node => {
                if node_version(&done.stdout).is_none_or(|v| v < 24) { self.local_problem("Node.js 24 or later is required. Upgrade Node.js and check again."); return; }
                if self.local_server.intent == Intent::Install { self.run_local_step(Step::Install, install_command(), cx); }
                else { self.run_local_step(Step::Version, version_command(), cx); }
            }
            Step::Install => self.run_local_step(Step::Version, version_command(), cx),
            Step::Version => {
                if done.stdout.trim() != format!("agention {VERSION}") { self.local_server.installed = false; self.local_problem("The local server is not the pinned Agention 0.9.0. Stop it and install the pinned version below."); return; }
                self.local_server.installed = true;
                self.local_server.phase = Phase::Installed;
                if self.local_server.intent == Intent::Start { self.local_start(cx); }
            }
            Step::FirstLink => {}
        }
    }
    fn probe_local(&mut self, cx: &mut Cx<Self>) {
        if !self.local_server.running() || self.local_server.probe.is_some() { return; }
        let public = match origin(&settings::text("server").unwrap_or_default()) { Ok(o) => o, Err(why) => { self.local_problem(why); return; } };
        let epoch = self.local_server.epoch;
        let answer = cx.fetch(net::Request::get(format!("{public}/api/web/session")).timeout(Duration::from_secs(5)), move |t, result, cx| {
            if epoch != t.local_server.epoch || !t.local_server.running() { return; }
            t.local_server.probe = None;
            #[derive(serde::Deserialize)] struct Session { operator_exists: bool }
            let operator = result.ok().filter(|r| r.ok()).and_then(|r| r.json::<Session>().ok()).map(|s| s.operator_exists);
            if let Some(exists) = operator {
                t.local_server.operator = Some(exists);
                t.local_server.notice = None;
                t.local_server.phase = if t.local_server.pid.is_some() { Phase::Running } else { Phase::Elsewhere };
            } else {
                t.local_server.probes += 1;
                t.local_server.phase = Phase::Unreachable;
                t.local_server.notice = Some("The process is running, but its public HTTPS address did not answer. Configure your reverse proxy or Tailscale Serve to forward that origin to this listener, then check again.".into());
                if t.local_server.probes < 8 {
                    let delay = u64::from(t.local_server.probes).min(5);
                    t.local_server.retry = cx.after(Duration::from_secs(delay), |t: &mut Inbox, cx| { t.local_server.retry = None; t.probe_local(cx); });
                }
            }
            cx.notify();
        });
        match answer { Ok(id) => self.local_server.probe = Some(id), Err(_) => self.local_problem("Allow network access to the public server address below, then check it again.") }
    }
    pub(super) fn local_server_event(&mut self, event: &Event, cx: &mut Cx<Self>) -> bool {
        match event {
            Event::ProgramFinished(done) if self.local_server.pending.is_some_and(|(id, _)| id == done.task) => {
                let (_, step) = self.local_server.pending.take().unwrap();
                self.finish_local_step(step, done, cx); cx.notify(); true
            }
            Event::ProgramChanged(change) if change.name == NAME => {
                let was_running = self.local_server.running();
                self.local_server.native = change.status.state;
                if change.status.state == State::Running && !was_running { self.local_server.probes = 0; }
                self.local_server.pid = change.status.pid;
                match change.status.state {
                    State::Running => { self.local_server.phase = if change.status.pid.is_some() { Phase::Running } else { Phase::Elsewhere }; self.probe_local(cx); }
                    State::Asking | State::Starting => { self.local_server.phase = Phase::Starting; self.cancel_local_probe(cx); }
                    State::Denied => { self.local_server.phase = Phase::Error; self.local_server.notice = Some("The server command was not allowed. Nothing was started.".into()); self.local_server.enabled = false; let _ = storage::delete(ENABLED); }
                    State::Failed => { self.local_server.phase = Phase::Error; self.local_server.notice = Some("The server stopped after its retries. Check its Log in Programs below, then try Start again.".into()); self.cancel_local_probe(cx); }
                    State::Stopped | State::Exited => { self.local_server.phase = if self.local_server.programs_granted { Phase::Stopped } else { Phase::Permission }; self.cancel_local_probe(cx); }
                }
                cx.notify(); true
            }
            Event::SettingsChanged(key) if key.as_deref().is_none_or(|key| key == "server" || key == "listen") => {
                let resume = self.local_server.enabled;
                if resume || self.local_server.active() || self.local_server.pending.is_some() {
                    self.stop_local(cx);
                    if resume { self.check_local(Intent::Start, cx); }
                }
                key.as_deref() == Some("listen")
            }
            Event::GrantsChanged(_) => {
                let old = self.local_server.programs_granted;
                self.local_server.programs_granted = cx.is_granted("programs");
                if !self.local_server.programs_granted {
                    self.local_server.pending = None; self.local_server.native = State::Stopped; self.local_server.phase = Phase::Permission; self.cancel_local_probe(cx);
                } else if !old && self.local_server.enabled { self.check_local(Intent::Start, cx); }
                else if self.local_server.running() { self.probe_local(cx); }
                false
            }
            _ => false,
        }
    }
    pub(super) fn render_local_server(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let busy = self.local_server.pending.is_some();
        let running = self.local_server.active();
        let grant = cx.is_granted("programs");
        let can_link = self.local_server.running() && self.local_server.pid.is_some() && self.local_server.operator == Some(false) && cx.is_granted("show.browser");
        v_flex().id("local-server").gap_2().child(divider())
            .child(text("Run a server on this computer").font_semibold())
            .child(text("Optional. Installs Agention 0.9.0 in this extension’s private folder, using Node.js 24 or later and npm. Each exact command asks in Pitwall; nothing is installed globally.").text_sm().text_color(Token::Text2))
            .child(text("Use a public HTTPS domain in Server address above. Passkeys need it; this plain HTTP listener sits behind your reverse proxy or Tailscale Serve.").text_sm().text_color(Token::Text2))
            .child(setting_field("listen").id("listen-field").placeholder("127.0.0.1:8080"))
            .child(badge(self.local_server.label()).tone(if matches!(self.local_server.phase, Phase::Error | Phase::Permission | Phase::Unreachable) { Tone::Warn } else { Tone::Info }))
            .children((!grant).then(|| text("Allow Programs in Permissions below before using these controls.").text_sm().text_color(Token::Text3)))
            .children(self.local_server.notice.clone().map(|s| banner(Tone::Warn, s)))
            .child(h_flex().gap_2().flex_wrap()
                .child(button("Check Node and installation").id("check-local").small().disabled(!grant || busy || running).on_click(cx.listener(|t: &mut Inbox, _, cx| t.check_local(Intent::Check, cx))))
                .child(button("Install server").id("install-local").small().disabled(!grant || busy || running).on_click(cx.listener(|t: &mut Inbox, _, cx| t.check_local(Intent::Install, cx))))
                .child(button("Start server").id("start-local").small().disabled(!grant || busy || running || !self.local_server.installed).on_click(cx.listener(|t: &mut Inbox, _, cx| t.check_local(Intent::Start, cx))))
                .child(button(if self.local_server.pid.is_none() && self.local_server.running() { "Stop monitoring" } else { "Stop server" }).id("stop-local").small().disabled(!grant || (!running && !busy && !self.local_server.enabled)).on_click(cx.listener(|t: &mut Inbox, _, cx| t.stop_local(cx)))))
            .child(button("Check public address").id("check-local-address").small().disabled(!self.local_server.running() || self.local_server.probe.is_some()).on_click(cx.listener(|t: &mut Inbox, _, cx| { t.local_server.probes = 0; t.probe_local(cx); })))
            .children(self.local_server.operator.map(|exists| text(if self.local_server.pid.is_none() { "This server is running elsewhere. Use Open server above to sign in; local first-sign-in commands do not apply to it." } else if exists { "This server already has an operator. Use Open server above to sign in with an existing passkey." } else { "Create the first passkey below, then create an operator API key in the browser and save it above. A sign-in link is opened privately, never displayed or saved." }).text_sm().text_color(Token::Text2)))
            .child(button("Open first sign-in").id("first-local-sign-in").small().disabled(busy || !can_link).on_click(cx.listener(|t: &mut Inbox, _, cx| t.run_local_step(Step::FirstLink, first_link_command(), cx))))
            .child(text("First sign-in applies only to a server started here with no operator. Existing operators and a server running elsewhere are never reset. Allow browser links below to open it.").text_sm().text_color(Token::Text3))
            .into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pinned_node_and_origin_contracts() {
        assert_eq!(node_version("v24.22.1\n"), Some(24));
        assert_eq!(node_version("v22.1.0"), Some(22));
        assert_eq!(node_version("not a version"), None);
        assert_eq!(origin("https://EXAMPLE.com/").unwrap(), "https://example.com");
        for bad in ["http://127.0.0.1:8080", "https://127.0.0.1", "https://[::1]", "https://example.com:443", "https://u:p@example.com", "https://example.com/path", "https://example.com/./", "https://example.com/a/../", "https://example.com?key=x", "https://example.com/#x", " https://example.com", "https://example.com\\x"] { assert!(origin(bad).is_err(), "{bad}"); }
    }
    #[test] fn private_links_stay_on_the_configured_origin() {
        let token = "a".repeat(43); let link = format!("https://example.com/link#token={token}");
        assert_eq!(private_link(&format!("{link}\n"), "https://example.com"), Some(link.as_str()));
        for bad in [format!("https://other.example/link#token={token}"), format!("{link}\nextra"), format!("{link}&redirect=elsewhere"), "https://example.com/link#token=short".into()] { assert!(private_link(&bad, "https://example.com").is_none()); }
    }
}
