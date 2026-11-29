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
            ServerState::Checking => ("Checking server", Tone::Info, "Checking which operator API versions the server supports.".to_string()),
            ServerState::Unsupported => ("Server needs an update", Tone::Warn, "This server does not offer operator API v1.".to_string()),
            ServerState::Failed(reason) => ("Could not connect", Tone::Bad, reason.clone()),
            ServerState::Available if self.signed_out => ("API key needed", Tone::Warn, self.error.clone().unwrap_or_else(|| "Add an operator API key below.".into())),
            ServerState::Available if self.error.is_some() => ("Could not connect", Tone::Bad, self.error.clone().unwrap_or_default()),
            ServerState::Available if self.refreshing => ("Connecting", Tone::Info, "Checking the API key and loading your inbox.".to_string()),
            ServerState::Available => ("Connected", Tone::Good, "Your inbox is connected to this server.".to_string()),
        };
        v_flex().id("setup").gap_2().p_3()
            .child(text("Connect your inbox").font_semibold())
            .child(text("Use the address of an Agention server you run or have access to.").text_sm().text_color(Token::Text2))
            .child(setting_field("server").id("server-field").placeholder("https://inbox.example.com"))
            .child(text("If network access is off, allow this server in Permissions below. Editing the address keeps that choice.").text_sm().text_color(Token::Text3))
            .child(divider())
            .child(text("Operator API key").font_semibold())
            .child(text("Sign in to your server, open Settings → API keys, and create a key for Pitwall.").text_sm().text_color(Token::Text2))
            .child(button("Open server").id("open-server").small().disabled(self.server.is_empty())
                .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                    t.setup_notice = match show::browser(&t.server) {
                        Ok(()) => None,
                        Err(HostError::Denied) => Some("Allow opening browser links in Permissions below, then try again.".into()),
                        Err(_) => Some("Could not open your server in the browser. Check the address and try again.".into()),
                    };
                    cx.notify();
                })))
            .children(self.setup_notice.clone().into_iter().map(|message| banner(Tone::Warn, message)))
            .child(text("Give it threads:read, threads:write and sessions:read. Choose an expiry that suits how you use the inbox.").text_sm().text_color(Token::Text2))
            .child(secret_field("apiKey").id("api-key-field").placeholder("Paste the operator API key"))
            .child(text("Pitwall adds the saved key to requests to this server. The extension never receives its value.").text_sm().text_color(Token::Text3))
            .child(divider())
            .child(h_flex().gap_2().items_center().child(badge(label).tone(tone))
                .child(button("Check connection").id("check-connection").small().disabled(matches!(self.server_state, ServerState::Checking))
                    .on_click(cx.listener(|t: &mut Inbox, _, cx| { t.restart(cx); cx.notify(); }))))
            .child(text(detail).id("connection-detail").text_sm().text_color(Token::Text2))
            .child(self.render_local_server(cx))
            .child(self.render_plugins(cx))
            .into_any()
    }

    pub(super) fn discover(&mut self, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let request = net::Request::get(format!("{}/api/operator", self.server)).header("Accept", "application/json");
        let result = cx.fetch(request, move |t, response, cx| {
            if generation != t.generation { return; }
            match response {
                Ok(response) if response.ok() => {
                    #[derive(serde::Deserialize)]
                    struct Versions { versions: Vec<u64> }
                    match response.json::<Versions>() {
                        Ok(versions) if versions.versions.contains(&1) => {
                            t.server_state = ServerState::Available;
                            if settings::secret_set("apiKey") { t.refresh(cx); }
                            else { t.problem("Add an operator API key with threads:read, threads:write and sessions:read.", true); }
                        }
                        Ok(_) => {
                            t.server_state = ServerState::Unsupported;
                            t.problem("This server does not offer operator API v1. Update the server and try again.", false);
                        }
                        Err(_) => t.discovery_failed("This address did not return the operator API. Check the server address."),
                    }
                }
                Ok(_) => t.discovery_failed("The server did not offer its operator API. Check the address and try again."),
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
