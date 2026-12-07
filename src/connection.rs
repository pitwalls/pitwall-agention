//! Connection guidance never needs or displays the saved API key.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Issue { Network, Https, Gateway, Permission, Request }

fn host(server: &str) -> Option<String> {
    url::Url::parse(server).ok()?.host_str().map(str::to_owned)
}
fn tailscale(server: &str) -> bool {
    host(server).is_some_and(|h| h.ends_with(".ts.net"))
}
fn local(server: &str) -> bool {
    host(server).is_some_and(|h| matches!(h.as_str(), "localhost" | "127.0.0.1" | "[::1]" | "::1"))
}

impl Inbox {
    pub(super) fn begin_connection(&mut self, cx: &mut Cx<Self>) {
        self.connection_toast_error = None;
        self.action_feedback = None;
        self.restart(cx);
        self.checking_connection = true;
    }
    pub(super) fn verified_connection_part(&mut self, part: u8) {
        self.connection_verified |= part;
        if self.checking_connection && self.connection_verified == 7 {
            self.checking_connection = false;
            ui::toast("Inbox connected. Your API key can read threads and agent sessions.", Tone::Good);
        }
    }
    pub(super) fn render_tailscale_setup(&self, cx: &mut Cx<Self>) -> AnyElement {
        v_flex().w_full().min_w(px(0.)).gap_2()
            .child(text("Connect Tailscale on this computer, then enter your Agention server's HTTPS .ts.net address below. The server must already be available on that tailnet.").text_sm().min_w(px(0.)).w_full())
            .child(button("Open Tailscale").id("open-tailscale").on_click(cx.listener(|t: &mut Inbox, _, cx| {
                t.open_tailscale(cx);
            })))
            .child(text("For a server running only on this computer, use Set up on this computer instead; Tailscale is optional.").text_sm().min_w(px(0.)).w_full().text_color(Token::Text2))
            .into_any()
    }
}

impl Inbox {
    pub(super) fn connection_onboarding_hint(&self) -> AnyElement {
        if tailscale(&self.server) {
            text("Before connecting, open Tailscale and connect to the same tailnet as your server. Keep Tailscale running while using this address.").id("tailscale-onboarding").text_sm().text_color(Token::Text2).min_w(px(0.)).into_any()
        } else if local(&self.server) {
            text(if self.local_ready() { "Local server reachable." } else { "Connect to Agention on this computer." }).id("localhost-onboarding").text_sm().text_color(Token::Text2).min_w(px(0.)).into_any()
        } else {
            div().into_any()
        }
    }

    pub(super) fn connection_failed(&mut self, error: &net::Error) {
        let (issue, message) = match error {
            net::Error::Denied(reason) if reason.contains("supervised HTTPS process") => (Issue::Network, "The included server is stopped. Start it in Manage local server, then retry. Your saved API key has not been checked."),
            net::Error::Denied(_) => (Issue::Permission, "Network access is not allowed. Allow this connection in Manage → Permissions, then retry."),
            net::Error::Failed(reason) if ["certificate", "tls", "ssl"].iter().any(|word| reason.to_ascii_lowercase().contains(word)) => (Issue::Https, "The secure connection could not be verified. Check the server's HTTPS setup. For the included server, complete Secure this local server in Setup. Your saved API key has not been checked."),
            net::Error::Failed(reason) if ["resolve", "dns", "name or service not known"].iter().any(|word| reason.to_ascii_lowercase().contains(word)) => (Issue::Network, "The server address could not be resolved. Check its spelling and your network's DNS. Your saved API key has not been checked."),
            net::Error::Invalid(reason) if reason.contains("secret “apiKey” is not a valid header value") => (Issue::Request, "The saved API key contains characters that cannot be sent in a request. Paste the API key again in Setup without line breaks, then retry."),
            net::Error::Invalid(reason) if reason.contains("secret “apiKey” is not set") => (Issue::Request, "Pitwall could not read the saved API key from your system's secure store. Unlock the system keychain, then choose Try again on Agention's extension card, or save the API key again in Setup. Your server address has not been changed."),
            net::Error::Invalid(_) => (Issue::Request, "The server address could not be used. Check its HTTPS address in Setup, then retry."),
            net::Error::TooLarge => (Issue::Request, "The connection check reached a request limit. Wait a moment, then retry."),
            _ if local(&self.server) && self.local_ready() => (Issue::Network, "The local server is running, but the inbox request failed. Retry the connection or check the server log. Your saved API key has not been checked."),
            _ if local(&self.server) => (Issue::Network, "The local Agention server is not responding. Start it in Manage local server, then retry. Your saved API key has not been checked."),
            net::Error::TimedOut => (Issue::Network, "The server did not respond in time. Check that it is running and your network is connected. Your saved API key has not been checked."),
            _ => (Issue::Network, "Could not reach the server. Check its address and that it is running. Your saved API key has not been checked."),
        };
        self.connection_issue = Some(issue);
        self.server_state = ServerState::Failed(message.into());
        self.problem(message, false);
    }

    pub(super) fn server_unavailable(&mut self, status: u16, cx: &mut Cx<Self>) {
        self.connection_issue = Some(Issue::Gateway);
        self.problem(if matches!(status, 502..=504) {
            "The server's gateway is reachable, but Agention is not responding behind it. Check the server process, then retry. Your saved API key has not been checked."
        } else {
            "Agention returned a server error. Retry shortly or check the server's status. Your saved API key has not been checked."
        }, false);
        self.schedule(cx, None);
    }

    pub(super) fn render_connection_help(&self, cx: &mut Cx<Self>) -> AnyElement {
        let Some(issue) = self.connection_issue else { return div().into_any() };
        let mut help = v_flex().id("connection-help").gap_2();
        if issue == Issue::Network && tailscale(&self.server) {
            help = help.child(text("This address uses Tailscale. Open Tailscale and check that it is connected to the same tailnet as your server, then retry.").id("tailscale-hint").text_sm().text_color(Token::Text2));
        }
        if local(&self.server) && (issue == Issue::Https || (issue == Issue::Network && !self.local_ready())) {
            help = help.child(button("Manage local server").id("connection-manage-local").small().on_click(cx.listener(|t: &mut Inbox, _, cx| {
                t.setup_connection = true;
                t.setup_flow = if t.connection_issue == Some(Issue::Https) { setup::Flow::LocalSecurity } else { setup::Flow::LocalRuntime };
                settings::open();
                cx.notify();
            })));
        }
        help.child(button(if self.checking_connection { "Checking connection…" } else { "Retry connection" }).id("connection-retry").small().disabled(self.checking_connection).on_click(cx.listener(|t: &mut Inbox, _, cx| {
            t.begin_connection(cx);
            cx.notify();
        }))).into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tailscale_hint_requires_a_real_tailnet_hostname() {
        assert!(tailscale("https://inbox.tail123.ts.net"));
        assert!(!tailscale("https://inbox.ts.net.example.com"));
        assert!(!tailscale("https://example.com/path.ts.net"));
        assert!(!tailscale("https://localhost:8443"));
    }
}
