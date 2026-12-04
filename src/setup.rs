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

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Flow {
    #[default] Choose, LocalSecurity, LocalRuntime, LocalSignIn, LocalKey, ExistingAddress, ExistingKey, Tailscale,
}

impl Inbox {
    pub(super) fn feedback(&mut self, message: &str, tone: Tone) {
        self.action_feedback = Some((tone, message.into()));
        ui::toast(message, tone);
    }

    pub(super) fn section(&self,id:&str,title:&str,initial:bool,cx:&mut Cx<Self>)->pitwall_extension::widgets::Disclosure{
        let key=id.to_string();let open=self.disclosures.get(id).copied().unwrap_or(initial);
        disclosure(title,open).id(id).on_toggle(cx.listener(move|t:&mut Inbox,open:&bool,cx|{
            if t.disclosures.len()>=256 && !t.disclosures.contains_key(&key){if let Some(old)=t.disclosures.keys().next().cloned(){t.disclosures.remove(&old);}}
            t.disclosures.insert(key.clone(),*open);cx.notify();
        }))
    }
    fn setup_key(&self, cx: &mut Cx<Self>) -> AnyElement {
        v_flex().w_full().min_w(px(0.)).gap_3()
            .child(form_row("API key").child(secret_field("apiKey").id("api-key-field").placeholder("Paste your operator API key")))
            .child(text("Key scopes: threads:read, threads:write and sessions:read. Pitwall stores the key securely.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
            .child(text(if settings::secret_set("apiKey") { "API key saved. Connect to verify it with this server." } else { "Create a key on this server, then paste it here." }).id("api-key-status").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
            .child(button(if matches!(self.server_state, ServerState::Checking) || self.refreshing { "Checking connection…" } else if cx.is_granted("net"){ "Connect inbox" }else{"Allow inbox connection"}).id("check-connection").primary().disabled(matches!(self.server_state, ServerState::Checking) || self.refreshing)
                .on_click(cx.listener(|t:&mut Inbox,_,cx|{if !cx.is_granted("net"){t.setup_notice=settings::open_permission("net").err().map(|_|"Allow network access in Manage → Permissions, then retry.".into());}else{t.restart(cx);}cx.notify();})))
            .child(h_flex().flex_wrap().gap_2()
                .child(button("Create API key in Pitwall").id("open-server").small().on_click(cx.listener(|t:&mut Inbox,_,cx|{t.open_web(format!("{}/settings/api-keys",t.server));cx.notify();})))
                .child(button("Open in browser").id("open-server-external").small().on_click(cx.listener(|t:&mut Inbox,_,cx|{
                    t.setup_notice=match show::browser(&format!("{}/settings/api-keys",t.server)) {
                        Ok(()) => { t.feedback("Opening API key settings in your browser.", Tone::Info); None },
                        Err(_) => { t.feedback("Browser not opened. Allow external browser links in Permissions, then retry.", Tone::Warn); Some("Allow external browser links in Manage → Permissions to continue there.".into()) },
                    };cx.notify();
                }))))
            .into_any()
    }
    pub(super) fn render_setup(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let connected=matches!(self.server_state,ServerState::Available) && !self.signed_out && self.error.is_none() && !self.refreshing;
        let mut page=v_flex().id("setup").w_full().min_w(px(0.)).gap_3().p_3().child(text("One inbox for your agents").font_semibold())
            .children(self.action_feedback.clone().map(|(tone, message)| banner(tone, message)))
            .children(self.setup_notice.clone().map(|message| banner(Tone::Warn, message)));
        if (!connected || self.setup_connection) && !matches!(self.setup_flow, Flow::Choose | Flow::Tailscale) {
            page = page.child(button("Connect through Tailscale").id("setup-tailscale").small().disabled(self.local_setup_busy()).on_click(cx.listener(|t: &mut Inbox, _, cx| { t.setup_flow = Flow::Tailscale; cx.notify(); })));
        }
        if connected && !self.setup_connection {
            page=page.child(badge("Connected").tone(Tone::Good)).child(text("Your inbox is connected to this server.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
                .child(button("Open inbox").id("open-inbox").primary().on_click(cx.listener(|_,_,_|ui::open_view("main"))))
                .child(button("Change connection").id("edit-connection").small().on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_connection=true;t.setup_flow=Flow::Choose;cx.notify();})))
                .child(button(if self.setup_plugins { "Hide agent setup" } else { "Connect your agents (optional)" }).id("setup-agents").small().on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_plugins = !t.setup_plugins;cx.notify();})));
            if self.setup_plugins {page=page.child(self.render_plugins(cx));}
            page=page.child(self.section("setup-more","More",false,cx)
                .child(button("Manage local server").id("setup-local").small().on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_connection=true;t.setup_flow=Flow::LocalRuntime;cx.notify();})))
                .children([("Passkeys","passkeys"),("API keys","api-keys"),("Voice and dictation","voice"),("Notifications","notifications"),("Storage","storage")].into_iter().map(|(label,slug)|button(label).id(format!("web-settings-{slug}")).small().on_click(cx.listener(move|t:&mut Inbox,_,cx|{t.open_web(format!("{}/settings/{slug}",t.server));cx.notify();})))));
        } else {
            let (step,title)=match self.setup_flow {Flow::Choose=>("Choose a connection","Set up Agention"),Flow::LocalSecurity=>("Step 1 of 4","Secure this local server"),Flow::LocalRuntime=>("Step 2 of 4","Start your included server"),Flow::LocalSignIn=>("Step 3 of 4","Sign in securely"),Flow::LocalKey=>("Step 4 of 4","Connect your inbox"),Flow::ExistingAddress|Flow::Tailscale=>("Step 1 of 2","Your server address"),Flow::ExistingKey=>("Step 2 of 2","Connect your inbox")};
            if let Some(current)=match self.setup_flow {Flow::LocalSecurity=>Some(0),Flow::LocalRuntime=>Some(1),Flow::LocalSignIn=>Some(2),Flow::LocalKey=>Some(3),_=>None} {
                page=page.child(h_flex().id("local-setup-progress").flex_wrap().gap_2().children(["Secure access","Start server","Sign in","API key"].into_iter().enumerate().map(|(i,label)|text(format!("{} · {label}",i+1)).text_sm().text_color(if i==current{Token::Text}else{Token::Text3}))));
            }
            page=page.child(text(step).text_sm().text_color(Token::Text3)).child(text(title).font_semibold());
            if matches!(self.setup_flow,Flow::ExistingAddress|Flow::ExistingKey|Flow::LocalSignIn|Flow::LocalKey) && !cx.is_granted("net"){page=page.child(banner(Tone::Warn,"Allow network access to this server in Permissions to connect."));}
            match self.setup_flow {
                Flow::Choose=>{
                    page=page.child(text("The server is included. Set it up on this computer without Tailscale, or connect to an existing server. For a .ts.net server, open Tailscale first.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
                        .child(button("Set up on this computer").id("setup-local").primary().on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_flow=Flow::LocalSecurity;cx.notify();})))
                        .child(button("Connect through Tailscale").id("setup-tailscale").on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_flow=Flow::Tailscale;cx.notify();})))
                        .child(button("Use an existing server").id("setup-existing").on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_flow=Flow::ExistingAddress;cx.notify();})));
                }
                Flow::LocalSecurity=>{page=page.child(self.render_local_https(cx));}
                Flow::ExistingAddress|Flow::Tailscale=>{
                    if self.setup_flow == Flow::Tailscale { page = page.child(self.render_tailscale_setup(cx)); }
                    page=page.child(form_row("Server address").child(setting_field("server").id("server-field").placeholder("https://inbox.example.com")))
                        .child(text("Enter the HTTPS address of your Agention server.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full())
                        .child(self.connection_onboarding_hint());
                    page=page.child(button("Continue").id("setup-address-next").primary().on_click(cx.listener(|t:&mut Inbox,_,cx|{
                        t.server=settings::text("server").unwrap_or_default();
                        match server::origin(&t.server){Ok(_) if t.setup_flow == Flow::Tailscale && !url::Url::parse(&t.server).ok().and_then(|u| u.host_str().map(str::to_owned)).is_some_and(|h| h.ends_with(".ts.net")) => { t.setup_notice = Some("Enter your Tailscale server's HTTPS .ts.net address, or choose local setup for this computer.".into()); },Ok(origin)=>{t.server=origin;t.setup_notice=None;t.setup_flow=Flow::ExistingKey;},Err(why)=>t.setup_notice=Some(why.into())};cx.notify();})));
                }
                Flow::LocalRuntime=>{
                    page=page.child(self.render_local_server(cx));
                    if self.local_ready(){page=page.child(button("Continue to sign-in").id("setup-server-next").primary().on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_flow=Flow::LocalSignIn;cx.notify();})));}
                }
                Flow::LocalSignIn=>{
                    if self.local_operator()==Some(false){page=page.child(text("Create your first passkey in the browser. The one-use sign-in link is opened privately.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full()).child(self.render_first_sign_in(cx));}
                    else {page=page.child(text("Sign in with your passkey, then create an operator API key in the browser.").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full()).child(button("Open sign-in and API keys").id("open-server").primary().on_click(cx.listener(|t:&mut Inbox,_,cx|{t.open_web(format!("{}/settings/api-keys",t.server));cx.notify();})));}
                    if self.local_operator()!=Some(false){page=page.children(self.local_notice().map(|s|banner(Tone::Warn,s))).child(self.render_local_signin_help(cx));}
                    page=page.child(button("I have my API key").id("setup-key-next").on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_flow=Flow::LocalKey;cx.notify();})));
                }
                Flow::LocalKey|Flow::ExistingKey=>{
                    page=page.child(self.connection_onboarding_hint()).child(text(format!("Connecting to {}",self.server)).id("connection-address").text_sm().text_color(Token::Text2).min_w(px(0.)).w_full()).child(self.setup_key(cx));
                    if self.error.is_some() {page=page.child(banner(Tone::Warn,self.error.clone().unwrap_or_default()));}
                    if let ServerState::Failed(why)=&self.server_state {if self.error.as_ref()!=Some(why){page=page.child(text(why.clone()).id("connection-detail").text_sm());}}
                    if matches!(self.server_state,ServerState::Unsupported){page=page.child(banner(Tone::Warn,"API version mismatch. Use Agention 0.9.0 or later with general API 10."));}
                }
            }
            if self.setup_flow!=Flow::Choose {page=page.child(button("Back").id("setup-back").small().disabled(self.local_setup_busy()).on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_notice=None;t.setup_flow=match t.setup_flow{Flow::LocalRuntime=>Flow::LocalSecurity,Flow::LocalSignIn=>Flow::LocalRuntime,Flow::LocalKey=>Flow::LocalSignIn,Flow::ExistingKey=>Flow::ExistingAddress,_=>Flow::Choose};cx.notify();})));}
        }
        if connected && self.setup_connection {page=page.child(button("Keep current connection").id("cancel-connection-change").small().on_click(cx.listener(|t:&mut Inbox,_,cx|{t.setup_connection=false;cx.notify();})));}
        page=page.child(self.render_connection_help(cx));
        page.into_any()
    }
    pub(super) fn open_web(&mut self, url: String) {
        self.setup_notice = match show::web(&url) {
            Ok(()) => { self.feedback("Opening the page in Pitwall.", Tone::Info); None },
            Err(HostError::Denied) => {
                let _ = settings::open_permission("show");
                self.feedback("Page not opened. Allow opening pages in Pitwall in Permissions, then retry.", Tone::Warn);
                Some("Allow opening pages in Pitwall in Manage → Permissions, then try again.".into())
            },
            Err(_) => { self.feedback("Could not open the page in Pitwall. Check the address and try again.", Tone::Bad); Some("Could not open the page in Pitwall. Check the address and try again.".into()) },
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
                Ok(response) if response.status >= 500 => {
                    t.server_state = ServerState::Available;
                    t.server_unavailable(response.status, cx);
                }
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
                Err(error) => { t.connection_failed(&error); t.retry_discovery(cx); }
            }
            cx.notify();
        });
        if let Err(error) = result {
            self.connection_failed(&error);
            self.retry_discovery(cx);
        }
    }
    // The included process can become ready after the first request fails.
    // Retry discovery itself so version negotiation and attention loading
    // still happen; authentication failures remain terminal.
    fn retry_discovery(&mut self, cx: &mut Cx<Self>) {
        if self.retry.is_some() || self.signed_out { return; }
        let seconds = self.backoff.max(1);
        self.backoff = (self.backoff * 2).clamp(1, 60);
        self.retry = cx.after(Duration::from_secs(seconds), |t, cx| {
            t.retry = None;
            t.discover(cx);
        });
    }
    fn discovery_failed(&mut self, reason: &str) {
        self.server_state = ServerState::Failed(reason.into());
        self.problem(reason, false);
    }
}
