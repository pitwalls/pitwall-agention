//! The extension's Setup view. Values are entered and saved by the host.
use super::*;

#[derive(Default)]
pub enum ServerState {
    #[default]
    Checking,
    Available,
    Unset,
    Unsupported,
    Failed(String),
}

impl Inbox {
    pub(super) fn render_setup(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let (label, tone, detail) = match &self.server_state {
            ServerState::Unset => ("Server address needed", Tone::Warn, "Enter the address of your server.".to_string()),
            ServerState::Checking => ("Checking server", Tone::Info, "Checking this server’s Agention API and your saved key.".to_string()),
            ServerState::Unsupported => ("API version mismatch", Tone::Warn, "Use Agention 0.9.0 or later with general API 10.".to_string()),
            ServerState::Failed(reason) => ("Could not connect", Tone::Bad, reason.clone()),
            ServerState::Available if self.signed_out => ("API key needed", Tone::Warn, self.error.clone().unwrap_or_else(|| "Add an operator API key below.".into())),
            ServerState::Available if self.error.is_some() => ("Could not connect", Tone::Bad, self.error.clone().unwrap_or_default()),
            ServerState::Available if self.refreshing => ("Connecting", Tone::Info, "Checking the API key and loading your inbox.".to_string()),
            ServerState::Available => ("Connected", Tone::Good, "Your inbox is connected to this server.".to_string()),
        };
        let connected = matches!(self.server_state, ServerState::Available) && !self.signed_out && self.error.is_none() && !self.refreshing;
        let mut setup = v_flex().id("setup").gap_3().p_3()
            .child(text(if connected { "Your inbox is ready" } else { "Connect Agention" }).font_semibold())
            .child(h_flex().gap_2().items_center().child(badge(label).tone(tone)))
            .child(text(detail).id("connection-detail").text_sm().text_color(Token::Text2));
        if connected {
            setup = setup.child(button("Open inbox").id("open-inbox").primary().on_click(cx.listener(|_, _, _| ui::open_view("main"))))
                .child(button("Connection settings").id("edit-connection").small().on_click(cx.listener(|t: &mut Inbox, _, cx| { t.setup_connection = !t.setup_connection; cx.notify(); })));
        }
        if !connected || self.setup_connection {
            setup = setup.child(form_row("Server address").child(setting_field("server").id("server-field").placeholder("https://inbox.example.com")))
                .child(text("Use an Agention server you already have. Allow network access to that server in Permissions below.").text_sm().text_color(Token::Text2));
            if !self.server.is_empty() {
                setup = setup.child(form_row("Operator API key").child(secret_field("apiKey").id("api-key-field").placeholder("Paste your operator API key")))
                    .child(text("Sign in, open Settings → API keys, and create a key with threads:read, threads:write and sessions:read. Pitwall keeps it in its secure store.").text_sm().text_color(Token::Text2))
                    .child(h_flex().gap_2().child(button("Connect").id("check-connection").primary().disabled(matches!(self.server_state, ServerState::Checking) || self.refreshing)
                        .on_click(cx.listener(|t: &mut Inbox, _, cx| { t.restart(cx); cx.notify(); })))
                        .child(button("Open server").id("open-server").small().on_click(cx.listener(|t: &mut Inbox, _, cx| { t.open_browser(t.server.clone()); cx.notify(); }))));
            }
        }
        setup = setup.children(self.setup_notice.clone().into_iter().map(|message| banner(Tone::Warn, message)))
            .child(divider())
            .child(button(if self.setup_plugins { "Hide agent setup" } else { "Connect your agents (optional)" }).id("setup-agents").small()
                .on_click(cx.listener(|t: &mut Inbox, _, cx| { t.setup_plugins = !t.setup_plugins; cx.notify(); })));
        if self.setup_plugins { setup = setup.child(self.render_plugins(cx)); }
        setup = setup.child(button(if self.setup_local { "Hide local server" } else { "Need a server? Run one locally" }).id("setup-local").small()
            .on_click(cx.listener(|t: &mut Inbox, _, cx| { t.setup_local = !t.setup_local; cx.notify(); })));
        if self.setup_local || self.local_server.needs_attention() { setup = setup.child(self.render_local_server(cx)); }
        setup.into_any()
    }
    pub(super) fn open_browser(&mut self, url: String) {
        self.setup_notice = match show::browser(&url) {
            Ok(()) => None,
            Err(HostError::Denied) => Some("Allow opening browser links in Permissions below, then try again.".into()),
            Err(_) => Some("Could not open Agention in the browser. Check the address and try again.".into()),
        };
    }

    pub(super) fn discover(&mut self, cx: &mut Cx<Self>) {
        let generation = self.generation;
        // Version negotiation is authenticated in the general API. No request is
        // sent without a stored key; the old public operator discovery is retired.
        let request = self.request("/api/attention");
        let result = cx.fetch(request, move |t, response, cx| {
            if generation != t.generation { return; }
            match response {
                Ok(response) if response.header("Agention-API").is_none() => {
                    t.server_state = ServerState::Unsupported;
                    t.problem("Use Agention 0.9.0 or later. Its general API must return the Agention-API header; check your server version and reverse proxy.", true);
                }
                Ok(response) if response.status == 400 && serde_json::from_slice::<serde_json::Value>(&response.body).ok().is_some_and(|v| v["error"]["code"] == "unsupported_version") => {
                    t.server_state = ServerState::Unsupported;
                    t.problem("This extension needs Agention general API 10 (server 0.9.0). Upgrade an older server, or use an extension matching the server's supported API.", true);
                }
                Ok(response) if response.ok() => {
                    t.server_state = ServerState::Available;
                    match response.json::<Attention>() {
                        Ok(attention) => { t.attention = attention; if t.response(Ok(response), cx).is_some() { t.refresh(cx); } }
                        Err(_) => t.discovery_failed("This address did not return Agention's attention API. Check the server address and reverse proxy."),
                    }
                }
                Ok(response) => { t.server_state = ServerState::Available; t.response(Ok(response), cx); }
                Err(net::Error::Denied(_)) => t.discovery_failed("Allow network access to this server in Permissions below, then check the connection."),
                Err(_) => t.discovery_failed("The server could not be reached. Check that it is running and the address is correct."),
            }
            cx.notify();
        });
        if let Err(error) = result {
            self.discovery_failed(match error {
                net::Error::Denied(_) => "Allow network access to this server in Permissions below, then check the connection.",
                _ => "Could not start the server check. Check its network permission and try again.",
            });
        }
    }
    fn discovery_failed(&mut self, reason: &str) {
        self.server_state = ServerState::Failed(reason.into());
        self.problem(reason, false);
    }
}
