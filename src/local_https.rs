//! Secure local setup is delegated to Pitwall's reviewed host API. Public
//! progress is all the component receives; certificate keys stay outside files.
use super::*;
use pitwall_extension::programs::{self, LocalHttpsInfo, LocalHttpsPhase as Phase};
const PORT: u16 = 8443;
#[derive(Default)]
pub(super) struct LocalHttps {
    pub info: Option<LocalHttpsInfo>,
    pub resume_server: bool,
    pub start_validated: bool,
    waiting_permission: bool,
    waiting_stop: bool,
}
fn phase_label(phase: Phase) -> &'static str {
    match phase {
        Phase::Preparing => "Preparing secure local access…",
        Phase::Approval => "Approve local HTTPS in Pitwall",
        Phase::Trust => "Confirming local trust…",
        Phase::Ready => "Secure local access ready",
        Phase::Denied => "Local setup was declined",
        Phase::Unsupported => "Browser trust unavailable",
        Phase::Failed => "Local setup needs attention",
        Phase::Unset => "Ready to set up local access",
    }
}
impl Inbox {
    pub(super) fn local_https_ready(&self) -> bool {
        self.local_https.info.as_ref().is_some_and(|i| {
            i.phase == Phase::Ready
                && i.origin.as_deref() == Some("https://localhost:8443")
                && settings::text("server").as_deref() == i.origin.as_deref()
                && settings::text("listen").as_deref() == i.listen.as_deref()
        })
    }
    pub(super) fn local_https_busy(&self) -> bool {
        self.local_https
            .info
            .as_ref()
            .is_some_and(|i| matches!(i.phase, Phase::Preparing | Phase::Approval | Phase::Trust))
    }
    pub(super) fn prepare_local_https(&mut self, cx: &mut Cx<Self>) {
        self.setup_flow = setup::Flow::LocalSecurity;
        if self.local_https_busy() {
            return;
        }
        if !cx.is_granted("programs") {
            self.local_https.waiting_permission = true;
            self.setup_notice = settings::open_permission("programs").err().map(|_| {
                "Open Manage → Permissions and allow Programs to set up the included server.".into()
            });
            cx.notify();
            return;
        }
        self.local_https.waiting_permission = false;
        if matches!(programs::status(server::NAME).state, programs::State::Asking | programs::State::Starting | programs::State::Running) {
            self.setup_notice = Some("Stop the included server before preparing secure access. Use Stop server and prepare below; your data and keys are kept.".into());
            ui::toast("The server must stop before secure access can be prepared.", Tone::Warn);
            cx.notify();
            return;
        }
        self.setup_notice = None;
        ui::toast("Preparing secure local access. Review the approval in Pitwall.", Tone::Info);
        match programs::prepare_local_https(server::NAME, PORT, "server", "listen") {
            Ok(()) => {
                self.local_https.info = Some(LocalHttpsInfo {
                    phase: Phase::Preparing,
                    origin: None,
                    listen: None,
                    ca_fingerprint: None,
                    message: None,
                })
            }
            Err(_) => self.setup_notice = Some(
                "Pitwall could not begin secure local setup. Check Programs access and try again."
                    .into(),
            ),
        }
        cx.notify();
    }
    pub(super) fn local_https_event(&mut self, event: &Event, cx: &mut Cx<Self>) -> bool {
        if matches!(event, Event::GrantsChanged(_))
            && self.local_https.waiting_permission
            && cx.is_granted("programs")
        {
            self.prepare_local_https(cx);
            return false;
        }
        let Event::ProgramChanged(change) = event else {
            return false;
        };
        if change.name == server::NAME && self.local_https.waiting_stop && matches!(change.status.state, programs::State::Stopped | programs::State::Exited) {
            self.local_https.waiting_stop = false;
            self.prepare_local_https(cx);
            return false;
        }
        if !programs::is_local_https_event(change, server::NAME) {
            return false;
        }
        match programs::local_https_status(server::NAME) {
            Ok(info) => {
                let ready = info.phase == Phase::Ready;
                if matches!(info.phase, Phase::Denied | Phase::Failed | Phase::Unsupported) {
                    ui::toast(info.message.as_deref().unwrap_or(phase_label(info.phase)), Tone::Warn);
                } else if ready { ui::toast("Secure local access is ready.", Tone::Good); }
                self.local_https.info = Some(info);
                if ready {
                    self.server = settings::text("server").unwrap_or_default();
                    self.setup_notice = None;
                    if self.setup_flow == setup::Flow::LocalSecurity {
                        self.setup_flow = setup::Flow::LocalRuntime;
                    }
                    if std::mem::take(&mut self.local_https.resume_server) {
                        self.local_https.start_validated = true;
                        self.check_local(server::Intent::Start, cx);
                    }
                }
            }
            Err(_) => {
                self.setup_notice =
                    Some("Could not read local HTTPS status. Try preparing it again.".into())
            }
        }
        cx.notify();
        true
    }
    pub(super) fn render_local_https(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let busy = self.local_https_busy();
        let granted = cx.is_granted("programs");
        let status = programs::status(server::NAME);
        let active = matches!(status.state, programs::State::Asking | programs::State::Starting | programs::State::Running).then_some(status);
        if active.is_some() && self.local_https_ready() {
            return v_flex().w_full().min_w(px(0.)).gap_3()
                .child(badge("Secure local access ready").tone(Tone::Good))
                .child(text("Secure access is ready. Continue to check your server and sign in.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
                .child(button("Continue to server").id("local-security-next").primary().w_full().on_click(cx.listener(|t: &mut Inbox, _, cx| { t.setup_notice = None; t.setup_flow = setup::Flow::LocalRuntime; cx.notify(); })))
                .into_any();
        }
        let mut panel=v_flex().id("local-security").w_full().min_w(px(0.)).gap_3()
            .child(text("Pitwall will ask to trust a certificate for localhost. Your system may ask for a password to trust this certificate.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full());
        if let Some(info) = &self.local_https.info {
            let label = phase_label(info.phase);
            panel = panel.child(badge(label).tone(
                if matches!(
                    info.phase,
                    Phase::Denied | Phase::Unsupported | Phase::Failed
                ) {
                    Tone::Warn
                } else {
                    Tone::Info
                },
            ));
            if let Some(why) = &info.message {
                panel = panel.child(banner(Tone::Warn, why.clone()));
            }
        }
        if busy {
            panel = panel.child(progress(None).id("local-security-progress").label("Preparing secure local access"));
        }
        if let Some(status) = active {
            let elsewhere = status.state == programs::State::Running && status.pid.is_none();
            return panel.child(banner(Tone::Warn, "The server is running. It must stop before its HTTPS identity can be prepared. Your data, passkeys and API keys are kept."))
                .child(button(if self.local_https.waiting_stop { "Stopping server…" } else { "Stop server and prepare" }).id("stop-and-prepare-https").primary().w_full().disabled(busy || self.local_https.waiting_stop || elsewhere)
                    .on_click(cx.listener(|t: &mut Inbox, _, cx| { t.local_https.waiting_stop = true; t.stop_local(cx); ui::toast("Stopping the included server before preparing secure access.", Tone::Info); })))
                .child(button("Use an existing server").id("local-use-existing").small().w_full().on_click(cx.listener(|t: &mut Inbox, _, cx| { t.setup_flow = setup::Flow::ExistingAddress; cx.notify(); })))
                .children(elsewhere.then(|| banner(Tone::Warn, "Another process owns this address. Stop it yourself or use an existing server; Pitwall will not stop that process.")))
                .into_any();
        }
        panel = panel
            .child(
                button(if !granted {
                    "Allow local server setup"
                } else if busy {
                    "Waiting for Pitwall…"
                } else {
                    "Prepare secure local access"
                })
                .id("prepare-local-https")
                .primary().w_full()
                .disabled(busy)
                .on_click(cx.listener(|t: &mut Inbox, _, cx| { t.local_https.resume_server = t.local_server_auto_start(); t.prepare_local_https(cx); })),
            )
            .child(self.section("local-security-details", "About secure local access", false, cx)
                .child(text("Pitwall creates and manages the localhost certificate. Your existing connections, passkeys and API keys are kept.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full()))
            ;
        if self.local_https.info.as_ref().is_some_and(|info| matches!(info.phase, Phase::Denied | Phase::Failed | Phase::Unsupported)) {
            panel = panel.child(button("Use an existing server").id("local-use-existing").small().w_full().disabled(busy)
                .on_click(cx.listener(|t: &mut Inbox, _, cx| { t.setup_flow = setup::Flow::ExistingAddress; cx.notify(); })));
        }
        panel.into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_native_progress_phase_fits_the_sdk_badge_byte_limit() {
        for phase in [
            Phase::Unset,
            Phase::Preparing,
            Phase::Approval,
            Phase::Trust,
            Phase::Ready,
            Phase::Unsupported,
            Phase::Denied,
            Phase::Failed,
        ] {
            assert!(
                phase_label(phase).len() <= 32,
                "{phase:?} would stop rendering under the public SDK badge limit"
            );
        }
    }
}
