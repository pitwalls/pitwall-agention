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
        self.setup_notice = None;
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
        if !programs::is_local_https_event(change, server::NAME) {
            return false;
        }
        match programs::local_https_status(server::NAME) {
            Ok(info) => {
                let ready = info.phase == Phase::Ready;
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
        let mut panel=v_flex().gap_3()
            .child(text("Pitwall creates a private localhost certificate and asks before trusting it on this computer. Your existing connections and keys are kept.").text_sm().text_color(Token::Text2));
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
                .primary()
                .disabled(busy)
                .on_click(cx.listener(|t: &mut Inbox, _, cx| t.prepare_local_https(cx))),
            )
            .child(
                button("Use an existing server")
                    .id("local-use-existing")
                    .small()
                    .disabled(busy)
                    .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                        t.setup_flow = setup::Flow::ExistingAddress;
                        cx.notify();
                    })),
            );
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
