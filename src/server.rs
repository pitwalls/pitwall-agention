//! Optional local server, using the pinned upstream 0.9.1 CLI contract.
//! All native work goes through Programs; no OS-specific code or global install.
use super::*;
use pitwall_extension::programs::{self, Command, State};

pub const VERSION: &str = bundled_server::VERSION;
pub const ENTRY: &str = bundled_server::ENTRY;
pub const NAME: &str = "agention-server";
const ENABLED: &str = "local-server-enabled";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Intent { #[default] Check, Start }
#[derive(Clone, Copy)]
enum Step { FirstLink, RecoverLink }
#[derive(Clone, Copy, Default)]
enum Phase { #[default] Stopped, Preparing, PreparingRuntime, Installed, Starting, Running, Elsewhere, Unreachable, Permission, Error }

pub struct LocalServer {
    phase: Phase,
    intent: Intent,
    pending: Option<(u32, Step)>,
    preparation: Option<bundled_server::Preparation>,
    preparing: Option<Timer>,
    enabled: bool,
    auto_start: bool,
    awaiting_net: bool,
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
    fn default() -> Self { Self { phase: Phase::Stopped, intent: Intent::Check, pending: None, preparation: None, preparing: None, enabled: false, auto_start: true, awaiting_net: false, programs_granted: false, installed: false, native: State::Stopped, pid: None, operator: None, notice: None, probe: None, retry: None, probes: 0, epoch: 0 } }
}
impl LocalServer {
    pub(super) fn needs_attention(&self) -> bool { self.enabled && matches!(self.phase, Phase::Error | Phase::Permission | Phase::Unreachable) }
    fn running(&self) -> bool { self.native == State::Running }
    fn active(&self) -> bool { matches!(self.native, State::Asking | State::Starting | State::Running) }
    fn label(&self) -> &'static str {
        match self.phase { Phase::Stopped => "Local server stopped", Phase::Preparing => "Preparing included server", Phase::PreparingRuntime => "Preparing server runtime", Phase::Installed => "Included server ready", Phase::Starting => "Starting local server", Phase::Running => "Local server running", Phase::Elsewhere => "Running elsewhere", Phase::Unreachable => "Secure address not ready", Phase::Permission => "Programs permission needed", Phase::Error => "Local server needs attention" }
    }
}

fn start_command() -> Command { runtime::command().args([ENTRY, "serve", "--data", "{data}", "--origin", "{setting:server}", "--listen", "{setting:listen}","--tls-cert","{data}/server-tls/cert.pem","--tls-key","{data}/server-tls/key.pem"]) }
fn first_link_command() -> Command {
    // Upstream refuses --operator-name when an operator already exists,
    // before minting a link. This cannot reset existing passkeys/API keys.
    runtime::command().args([ENTRY, "passkey-link", "--data", "{data}", "--origin", "{setting:server}", "--operator-name", "operator"]).private_output()
}
fn recovery_link_command()->Command{runtime::command().args([ENTRY,"passkey-link","--data","{data}","--origin","{setting:server}"]).private_output()}
/// Match upstream canonicalOrigin: HTTPS, domain, no credentials, path,
/// query, fragment, backslash, whitespace or explicit default port.
pub(super) fn origin(value: &str) -> Result<String, &'static str> {
    const WHY: &str = "Use an HTTPS server address, without a path or port 443. HTTPS is required for passkeys; https://localhost:8443 is supported with a trusted certificate.";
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
        if settings::text("server").and_then(|s| origin(&s).ok()).as_deref() == Some("https://localhost:8443") && settings::text("listen").as_deref() == Some("127.0.0.1:8443") {
            self.setup_flow = setup::Flow::LocalRuntime;
        }
        self.local_server.enabled = storage::get_json::<bool>(ENABLED).ok().flatten().unwrap_or(false);
        self.local_server.programs_granted = cx.is_granted("programs");
        self.local_server.auto_start = storage::get_json::<bool>("local-server-auto-start").ok().flatten().unwrap_or(true);
        if self.local_server.auto_start && self.local_server.enabled && self.local_server.programs_granted {
            self.local_https.info = programs::local_https_status(NAME).ok();
            {
                let status = programs::status(NAME);
                if matches!(status.state, State::Running | State::Starting | State::Asking) {
                    self.local_server.native = status.state;
                    self.local_server.pid = status.pid;
                    self.local_server.phase = if status.state == State::Running { Phase::Running } else { Phase::Starting };
                    self.setup_flow = setup::Flow::LocalRuntime;
                    self.probe_local(cx);
                    return;
                }
            }
            self.local_https.resume_server=true; self.prepare_local_https(cx);
        }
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
        self.feedback(message, Tone::Bad);
        if self.local_server.intent == Intent::Start && !self.local_server.active() {
            self.local_server.enabled = false; let _ = storage::delete(ENABLED);
        }
    }
    fn run_local_step(&mut self, step: Step, command: Command, cx: &mut Cx<Self>) {
        if !cx.is_granted("programs") { self.local_server.phase = Phase::Permission; return; }
        let timeout = Duration::from_secs(30);
        match programs::run(&command, timeout) {
            Ok(task) => self.local_server.pending = Some((task, step)),
            Err(HostError::Denied) => self.local_server.phase = Phase::Permission,
            Err(_) => self.local_problem("Could not start that command. Let other pending program requests finish, then try again."),
        }
        cx.notify();
    }
    pub(super) fn check_local(&mut self, intent: Intent, cx: &mut Cx<Self>) {
        if self.runtime.task.is_some() || self.local_server.pending.is_some() || self.local_server.preparation.is_some() || self.local_server.active() { return; }
        if intent == Intent::Start && !cx.is_granted("net") {
            self.local_server.awaiting_net = true;
            self.local_server.phase = Phase::Permission;
            self.local_server.notice = Some("Allow inbox connection before starting the included server.".into());
            self.setup_flow = setup::Flow::LocalRuntime; cx.notify(); return;
        }
        if intent==Intent::Start && (!self.local_https_ready()||!std::mem::take(&mut self.local_https.start_validated)){self.local_https.resume_server=true;self.prepare_local_https(cx);return;}
        self.local_server.notice = None;
        self.local_server.intent = intent;
        if intent == Intent::Start {
            if let Err(why) = origin(&settings::text("server").unwrap_or_default()) { self.local_problem(why); cx.notify(); return; }
            if let Err(why) = listen() { self.local_problem(why); cx.notify(); return; }
        }
        self.local_server.phase = Phase::PreparingRuntime;
        self.prepare_runtime(cx);
    }
    fn prepare_local_tick(&mut self,cx:&mut Cx<Self>){
        self.local_server.preparing=None;
        let Some(preparation)=self.local_server.preparation.as_mut() else{return};
        match preparation.step(){
            Ok(true)=>{self.local_server.preparation=None;self.local_server.installed=true;self.local_server.phase=Phase::Installed;if self.local_server.intent == Intent::Start {self.local_start(cx);}},
            Ok(false)=>self.local_server.preparing=cx.after(Duration::from_millis(1),|t:&mut Inbox,cx|t.prepare_local_tick(cx)),
            Err(why)=>{self.local_server.preparation=None;self.local_problem(&why);},
        }
        cx.notify();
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
        ui::toast("Starting the included server. Review its command approval in Pitwall.", Tone::Info);
        self.local_server.operator = None;
        self.local_server.probes = 0;
        if let Err(e) = programs::start(NAME, &start_command(), Some(&address)) {
            self.local_server.native = State::Stopped;
            self.local_problem(if matches!(e, HostError::Denied) { "Allow Programs in Permissions below before starting the local server." } else { "Could not request the local server. Check its listener and try again." });
        }
        cx.notify();
    }
    pub(super) fn stop_local(&mut self, cx: &mut Cx<Self>) {
        self.local_server.enabled = false;
        self.local_server.awaiting_net = false;
        self.local_server.preparation=None;
        if let Some(task)=self.runtime.task.take(){programs::stop(&format!("task/{task}"));}
        if let Some(timer)=self.local_server.preparing.take(){cx.cancel(timer);}
        self.cancel_local_probe(cx);
        let pending = self.local_server.pending.take();
        if cx.is_granted("programs") {
            if let Some((task, _)) = pending { programs::stop(&format!("task/{task}")); }
            programs::stop(NAME);
        }
        self.local_server.native = State::Stopped;
        self.local_server.phase = Phase::Stopped;
        self.local_server.notice = storage::delete(ENABLED).err().map(|_| "Stopped, but the choice could not be saved. Check storage before restarting Pitwall.".into());
        self.feedback("Included server stopped.", Tone::Info);
        cx.notify();
    }
    fn finish_local_step(&mut self, step: Step, done: &programs::Finished, cx: &mut Cx<Self>) {
        {
            // Never copy this completion into component state, Log or UI.
            if done.exit == Some(0) {
                let public = origin(&settings::text("server").unwrap_or_default()).ok();
                self.local_server.notice = Some(match public.as_deref().and_then(|o| private_link(&done.stdout, o)) {
                    Some(link) if show::browser(link).is_ok() => if matches!(step,Step::RecoverLink){"Add-passkey sign-in opened in your browser. Finish it there; existing passkeys and API keys are kept."}else{"First sign-in opened in your browser. Finish it there, then choose Refresh status."},
                    Some(_) => "Could not open the browser. Allow browser links below and try again; the unused link was not kept.",
                    None => "The command did not return the expected sign-in link. Nothing was opened or kept.",
                }.into());
            } else {
                if done.stderr.contains("operator already exists") { self.local_server.operator = Some(true); }
                self.local_server.notice = Some(if done.stderr.contains("operator already exists") { "This server already has an operator. Sign in with an existing passkey in your browser; first sign-in cannot replace it." } else { "First sign-in was not completed. Check the server and its command approval, then try again." }.into());
            }
            cx.notify();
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
            let failure = match &result {
                Err(net::Error::Denied(_)) => "The local process is running, but network access is blocked. Allow network access in Permissions, then refresh status.",
                Err(net::Error::Failed(why)) if ["certificate", "tls", "ssl"].iter().any(|w| why.to_ascii_lowercase().contains(w)) => "The local process is running, but its HTTPS certificate could not be verified. Stop the server, return to Secure access, and prepare it again.",
                Err(net::Error::TimedOut) => "The local server did not respond in time. Wait for startup, then refresh status. If it keeps failing, check its Log in Programs.",
                _ => "The process is running, but its HTTPS address did not answer. Check the trusted certificate and secure address, then refresh its status.",
            };
            let operator = result.ok().filter(|r| r.ok()).and_then(|r| r.json::<Session>().ok()).map(|s| s.operator_exists);
            if let Some(exists) = operator {
                let newly_ready = t.local_server.operator.is_none();
                if newly_ready { t.feedback("Included server is running.", Tone::Good); }
                t.local_server.operator = Some(exists);
                t.local_server.notice = None;
                t.local_server.phase = if t.local_server.pid.is_some() { Phase::Running } else { Phase::Elsewhere };
                // A first inbox request may have beaten server startup. The
                // successful local probe is a better retry signal than a timer
                // (which may be paused while the inbox tile is hidden).
                if newly_ready && !t.signed_out && t.connection_issue == Some(connection::Issue::Network)
                    && origin(&t.server).ok().as_deref() == Some(public.as_str()) && settings::secret_set("apiKey") {
                    t.restart(cx);
                }
            } else {
                t.local_server.probes += 1;
                t.local_server.phase = Phase::Unreachable;
                if t.local_server.notice.as_deref() != Some(failure) { ui::toast(failure, Tone::Warn); }
                t.local_server.notice = Some(failure.into());
                if t.local_server.probes < 8 {
                    let delay = u64::from(t.local_server.probes).min(5);
                    t.local_server.retry = cx.after(Duration::from_secs(delay), |t: &mut Inbox, cx| { t.local_server.retry = None; t.probe_local(cx); });
                }
            }
            cx.notify();
        });
        match answer { Ok(id) => self.local_server.probe = Some(id), Err(_) => self.local_problem("Allow network access to the secure server address, then check it again.") }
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
                    State::Running => { self.local_server.phase = if change.status.pid.is_some() { Phase::Running } else { Phase::Elsewhere }; if change.status.pid.is_some(){self.probe_local(cx);}else{self.cancel_local_probe(cx);self.local_server.notice=Some("Another process uses this local address. Stop monitoring, then free the port or choose an existing HTTPS server. No sign-in commands run for that process.".into());} }
                    State::Asking | State::Starting => { self.local_server.phase = Phase::Starting; self.cancel_local_probe(cx); }
                    State::Denied => { self.local_server.phase = Phase::Error; self.local_server.notice = Some("The server command was not allowed. Nothing was started.".into()); self.local_server.enabled = false; let _ = storage::delete(ENABLED); }
                    State::Failed => { self.local_server.phase = Phase::Error; self.local_server.notice = Some("The server stopped after its retries. Check its Log in Programs below, then try Start again.".into()); self.cancel_local_probe(cx); }
                    State::Stopped | State::Exited => { self.local_server.phase = if self.local_server.programs_granted { Phase::Stopped } else { Phase::Permission }; self.cancel_local_probe(cx); }
                }
                cx.notify(); true
            }
            Event::SettingsChanged(key) if key.as_deref().is_none_or(|key| key == "server" || key == "listen") => {
                if self.local_https_busy(){return key.as_deref()==Some("listen");}
                let resume = self.local_server.enabled && settings::text("server").and_then(|s| origin(&s).ok()).as_deref() == Some("https://localhost:8443") && settings::text("listen").as_deref() == Some("127.0.0.1:8443");
                if resume || self.local_server.active() || self.runtime.task.is_some() || self.local_server.pending.is_some() || self.local_server.preparation.is_some() {
                    self.stop_local(cx);
                    if resume { self.check_local(Intent::Start, cx); }
                }
                key.as_deref() == Some("listen")
            }
            Event::GrantsChanged(_) => {
                if self.local_server.awaiting_net && cx.is_granted("net") {
                    self.local_server.awaiting_net = false;
                    self.check_local(Intent::Start, cx);
                }
                let old = self.local_server.programs_granted;
                self.local_server.programs_granted = cx.is_granted("programs");
                if !self.local_server.programs_granted {
                    self.runtime.task = None; self.local_server.pending = None; self.local_server.preparation=None; if let Some(timer)=self.local_server.preparing.take(){cx.cancel(timer);} self.local_server.native = State::Stopped; self.local_server.phase = Phase::Permission; self.cancel_local_probe(cx);
                } else if !old && self.local_server.enabled && self.local_server.auto_start { self.local_https.resume_server=true;self.prepare_local_https(cx); }
                else if self.local_server.running() { self.probe_local(cx); }
                false
            }
            _ => false,
        }
    }
    pub(super) fn runtime_prepared(&mut self, cx: &mut Cx<Self>) {
        self.feedback("Runtime ready. Preparing the included server…", Tone::Info);
        self.local_server.phase = Phase::Preparing;
        self.local_server.preparation = Some(bundled_server::Preparation::default());
        self.prepare_local_tick(cx);
    }
    pub(super) fn local_runtime_failed(&mut self, message: &str, cx: &mut Cx<Self>) {
        self.local_problem(message); cx.notify();
    }
    pub(super) fn local_setup_busy(&self) -> bool {
        self.local_https_busy() || self.runtime.task.is_some() || self.local_server.pending.is_some() || self.local_server.preparation.is_some()
    }
    pub(super) fn local_server_auto_start(&self) -> bool { self.local_server.auto_start }
    pub(super) fn local_ready(&self) -> bool { self.local_server.running() && self.local_server.operator.is_some() }
    pub(super) fn local_operator(&self) -> Option<bool> { self.local_server.operator }
    pub(super) fn local_notice(&self)->Option<String>{self.local_server.notice.clone()}
    pub(super) fn render_first_sign_in(&self,cx:&mut Cx<Self>)->AnyElement {
        let ready=self.local_server.running() && self.local_server.pid.is_some() && self.local_server.operator==Some(false) && cx.is_granted("show.browser") && self.local_server.pending.is_none();
        v_flex().w_full().min_w(px(0.)).gap_2()
            .children(self.local_server.pending.is_some().then(|| banner(Tone::Info,"Preparing the private sign-in link. Review any pending command approval in Pitwall.")))
            .children((!cx.is_granted("show.browser")).then(|| v_flex().gap_2()
                .child(text("Allow external browser links to open the private one-use passkey sign-in. Your link is not stored in a web tile.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
                .child(button("Allow secure sign-in").id("allow-first-sign-in").primary().w_full().on_click(cx.listener(|t:&mut Inbox,_,cx| {
                    t.setup_notice=settings::open_permission("show.browser").err().map(|_|"Allow external browser links in Manage → Permissions, then retry.".into());cx.notify();
                })))))
            .child(button("Set up first sign-in").id("first-local-sign-in").primary().w_full().disabled(!ready).on_click(cx.listener(|t:&mut Inbox,_,cx|t.run_local_step(Step::FirstLink,first_link_command(),cx))))
            .children(self.local_server.notice.clone().map(|s|banner(Tone::Warn,s))).into_any()
    }
    pub(super) fn render_local_signin_help(&self,cx:&mut Cx<Self>)->AnyElement{
        let ready=self.local_server.running()&&self.local_server.pid.is_some()&&self.local_server.operator==Some(true)&&cx.is_granted("show.browser")&&self.local_server.pending.is_none();
        self.section("local-signin-help","Sign-in help",false,cx)
            .child(text("Passkeys belong to a server address. If this preserved database used another address, approve the official local recovery command to add a passkey here. Existing credentials are kept.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
            .child(button("Add a passkey here").id("recover-local-sign-in").w_full().disabled(!ready).on_click(cx.listener(|t:&mut Inbox,_,cx|t.run_local_step(Step::RecoverLink,recovery_link_command(),cx)))).into_any()
    }
    pub(super) fn render_local_server(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let busy = self.runtime.task.is_some() || self.local_server.pending.is_some() || self.local_server.preparation.is_some();
        let active = self.local_server.active();
        let grant = cx.is_granted("programs");
        let mut panel = v_flex().id("local-server").w_full().min_w(px(0.)).gap_3()
            .child(badge(self.local_server.label()).tone(if self.local_server.needs_attention() { Tone::Warn } else if self.local_ready() { Tone::Good } else { Tone::Info }))
            .children(self.local_server.notice.clone().filter(|notice| self.action_feedback.as_ref().is_none_or(|(_, message)| message != notice)).map(|s| banner(Tone::Warn, s)));
        if busy {
            let stage = if self.runtime.task.is_some() { "Downloading and verifying the private runtime…" }
                else if self.local_server.preparation.is_some() { "Preparing included server files…" }
                else { "Waiting for the native command to finish…" };
            panel = panel.child(v_flex().id("local-preparation-progress").w_full().min_w(px(0.)).gap_2()
                .child(text(stage).id("local-preparation-stage").text_sm().min_w(px(0.)).w_full())
                .child(progress(None).id("local-preparation-bar").label(stage))
                .child(text("Preparation continues when you switch tiles. Keep Agention enabled and Pitwall open.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full()));
        }
        if !cx.is_granted("net") {
            return panel.child(text("Allow network access so Pitwall can check this server and connect your inbox.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
                .child(button("Allow inbox connection").id("allow-local-net").primary().w_full().on_click(cx.listener(|t: &mut Inbox, _, cx| {
                    t.setup_notice = settings::open_permission("net").err().map(|_| "Allow network access in Manage → Permissions, then retry.".into()); cx.notify();
                }))).into_any();
        }
        if !grant {
            return panel.child(text("Allow Programs to start the included server. Pitwall asks before each exact command.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
                .child(button("Allow local server setup").id("allow-local-programs").primary().w_full().on_click(cx.listener(|t: &mut Inbox, _, cx| {
                    t.setup_notice = settings::open_permission("programs").err().map(|_| "Allow Programs in Manage → Permissions, then retry.".into()); cx.notify();
                }))).into_any();
        }
        if !active {
            if busy {
                panel = panel.child(button("Cancel preparation").id("stop-local").small().w_full().on_click(cx.listener(|t: &mut Inbox, _, cx| t.stop_local(cx))));
            } else {
                panel = panel.child(text("The Agention server is included. Pitwall prepares everything it needs.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
                    .child(button("Start included server").id("start-local").primary().w_full().on_click(cx.listener(|t: &mut Inbox, _, cx| t.check_local(Intent::Start, cx))));
            }
        } else if !self.local_ready() {
            if self.local_server.running() {
                panel = panel.child(text("The process is running. Check its HTTPS address before continuing to sign-in.").id("local-address-status").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
                    .child(button(if self.local_server.probe.is_some() { "Checking HTTPS address…" } else { "Refresh status" }).id("check-local-address").primary().w_full().disabled(self.local_server.probe.is_some()).on_click(cx.listener(|t: &mut Inbox, _, cx| { t.local_server.probes = 0; t.probe_local(cx); })));
            } else {
                panel = panel.child(progress(None).id("local-start-progress").label("Starting the local process"))
                    .child(text("Starting the server. Review its command approval in Pitwall if requested.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full());
            }
        } else {
            panel = panel.child(text("The HTTPS address is reachable. Continue to sign-in, then connect your inbox with an API key.").id("local-address-status").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full());
        }
        let mut options = self.section("local-server-options", "Server options", false, cx)
            .child(checkbox("Start automatically with Agention").id("local-auto-start").checked(self.local_server.auto_start).on_change(cx.listener(|t: &mut Inbox, value: &bool, cx| {
                if storage::set_json("local-server-auto-start", value).is_ok() { t.local_server.auto_start = *value; }
                else { t.setup_notice = Some("Could not save the automatic start preference. Try again.".into()); }
                cx.notify();
            })))
            .child(text(format!("Agention {VERSION} is included. No Node.js or npm installation is needed.")).text_sm().text_color(Token::Text2).min_w(px(0.)).w_full());
        if active {
            if self.local_ready() {
                options = options.child(button("Refresh status").id("check-local-address").small().w_full().disabled(self.local_server.probe.is_some()).on_click(cx.listener(|t: &mut Inbox, _, cx| { t.local_server.probes = 0; t.probe_local(cx); })));
            }
            options = options.child(button(if self.local_server.pid.is_none() { "Stop monitoring" } else { "Stop server" }).id("stop-local").small().w_full().on_click(cx.listener(|t: &mut Inbox, _, cx| t.stop_local(cx))));
        }
        panel.child(options).into_any()
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pinned_node_and_origin_contracts() {
        assert_eq!(origin("https://EXAMPLE.com/").unwrap(), "https://example.com");
        assert_eq!(origin("https://localhost:8443").unwrap(),"https://localhost:8443");
        for bad in ["http://127.0.0.1:8080", "https://127.0.0.1", "https://[::1]", "https://example.com:443", "https://u:p@example.com", "https://example.com/path", "https://example.com/./", "https://example.com/a/../", "https://example.com?key=x", "https://example.com/#x", " https://example.com", "https://example.com\\x"] { assert!(origin(bad).is_err(), "{bad}"); }
    }
    #[test] fn every_server_state_fits_the_sdk_badge_byte_limit(){
        for phase in [Phase::Stopped,Phase::Preparing,Phase::PreparingRuntime,Phase::Installed,Phase::Starting,Phase::Running,Phase::Elsewhere,Phase::Unreachable,Phase::Permission,Phase::Error]{let server=LocalServer{phase,..Default::default()};assert!(server.label().len()<=32,"a server state would stop rendering under the SDK badge limit");}
    }
    #[test] fn private_links_stay_on_the_configured_origin() {
        let token = "a".repeat(43); let link = format!("https://example.com/link#token={token}");
        assert_eq!(private_link(&format!("{link}\n"), "https://example.com"), Some(link.as_str()));
        for bad in [format!("https://other.example/link#token={token}"), format!("{link}\nextra"), format!("{link}&redirect=elsewhere"), "https://example.com/link#token=short".into()] { assert!(private_link(&bad, "https://example.com").is_none()); }
    }
}
