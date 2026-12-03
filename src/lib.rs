//! Agention general API v10 inbox, generated from the public list template.
mod model;
mod setup;
mod connection;
mod plugins;
mod server;
mod runtime;
mod local_https;
mod bundled_server;
mod advanced;
mod attachments;
mod compose;
mod management;
mod bulk;
use compose::Compose;
use setup::ServerState;
use model::*;
use model::Answer;
use pitwall_extension::prelude::*;
use std::{collections::BTreeMap, time::Duration};

#[derive(Default)]
struct Inbox {
    plugins: plugins::Plugins,
    advanced: advanced::Advanced,
    uploads: BTreeMap<ThreadKey,Vec<Upload>>,
    compose: Compose,
    management: management::Management,
    bulk: bulk::Bulk,
    server: String,
    local_server: server::LocalServer,
    runtime: runtime::Runtime,
    local_https: local_https::LocalHttps,
    server_state: ServerState,
    setup_notice: Option<String>,
    action_feedback: Option<(Tone, String)>,
    setup_flow: setup::Flow,
    setup_plugins: bool,
    setup_connection: bool,
    disclosures:BTreeMap<String,bool>,
    attention: Attention,
    widths: BTreeMap<String, f32>,
    generation: u64,
    threads: Vec<Thread>,
    search: String,
    filter: String,
    settle_reply: BTreeMap<ThreadKey, bool>,
    details: BTreeMap<ThreadKey, Detail>,
    sessions: BTreeMap<(String, String), Session>,
    selected: Option<ThreadKey>,
    drafts: BTreeMap<String, String>,
    picks: BTreeMap<String, Vec<u32>>,
    sending: TakeBack<Pending>,
    failed: Vec<Pending>,
    posting: BTreeMap<String, Pending>,
    since: Option<String>,
    poll: Option<net::RequestId>,
    refreshing: bool,
    refresh_again: bool,
    retry: Option<Timer>,
    backoff: u64,
    error: Option<String>,
    connection_issue: Option<connection::Issue>,
    signed_out: bool,
}
fn sending(t: &mut Inbox) -> &mut TakeBack<Pending> { &mut t.sending }
impl Tile for Inbox {
    fn new(cx: &mut Cx<Self>) -> Self {
        let mut t = Inbox::default();
        t.plugins.environment();
        t.restart(cx);
        if !t.server.is_empty() { t.setup_flow = setup::Flow::ExistingKey; }
        t.local_server_init(cx);
        t
    }
    fn on_event(&mut self, event: &Event, cx: &mut Cx<Self>) {
        self.plugins.event(event);
        if matches!(event, Event::ProgramFinished(_)) { cx.notify(); }
        if matches!(event, Event::SettingsChanged(_) | Event::GrantsChanged(_)) { self.plugins.environment(); }
        if self.runtime_event(event, cx) { return; }
        if self.local_https_event(event,cx) { return; }
        if self.local_server_event(event, cx) { return; }
        match event {
            Event::SettingsChanged(_) | Event::SecretChanged { .. } | Event::GrantsChanged(_) => { self.restart(cx); cx.notify(); },
            Event::Resize { view, width, .. } => { self.widths.insert(view.clone(), *width); cx.notify(); }
            Event::AgentsChanged => self.publish(),
            Event::AskAnswered(a) => {
                let found = self.details.iter().find_map(|(k, d)| d.messages.iter().filter(|m| m.live).flat_map(|m| &m.asks).find(|q| q.open && k.ask_id(q.number) == a.id).map(|q| (k.clone(), q.number)));
                if let Some((key, ask)) = found {
                    self.hold_answer(key, Answer { ask, declined: a.declined, picks: if a.declined { vec![] } else { a.picks.clone() }, text: if a.declined { None } else { a.text.clone().filter(|s| !s.trim().is_empty()) } }, cx);
                    asks::reply(&a.id, None);
                } else { asks::reply(&a.id, Some("This question changed. Open the inbox to refresh it.")); }
            }
            Event::ToolbarClicked { .. } => ui::open_view("main"),
            _ => {}
        }
    }
    fn render(&mut self, view: &str, cx: &mut Cx<Self>) -> impl IntoElement {
        if view == SETUP_VIEW { return self.render_setup(cx); }
        if self.server.is_empty() || self.signed_out || matches!(self.server_state, ServerState::Unsupported) {
            return v_flex().size_full().p_3().gap_3()
                .child(empty_state("Connect your inbox").text("Bring your agents’ questions and replies into Pitwall.").action("Set up Agention", cx.listener(|_, _, _| settings::open())))
                .children(self.error.clone().into_iter().map(|error| banner(Tone::Warn, error))).into_any();
        }
        if self.management.open { return self.render_management(cx); }
        let narrow = self.widths.get(view).is_some_and(|w| *w < 700.);
        let local = agents::list().unwrap_or_default();
        let mut left = v_flex().id("threads").gap_1().p_2().overflow_y_scroll().when(narrow, |d| d.w_full().h(px(160.))).when(!narrow, |d| d.h_full().w(px(250.)));
        let mut group = None;
        for thread in self.threads.iter().filter(|thread|self.thread_visible(thread)) {
            let key = thread.key.clone();
            let pair = (key.agent.clone(), key.session.clone());
            if group.as_ref() != Some(&pair) {
                let session = self.sessions.get(&pair);
                let state = session.and_then(|s| s.status.as_ref()).map(|s| s.title.as_deref().unwrap_or(&s.state)).unwrap_or("");
                let label = local.iter().find(|a| a.id == pair.1).map(|a| format!("{} · {}", a.name, a.project.rsplit(['/', '\\']).next().unwrap_or(&a.project))).unwrap_or_else(|| format!("{} / {}", pair.0, pair.1));
                left = left.child(text(label).font_semibold().pt_2())
                    .child(text(state.to_string()).text_sm().text_color(Token::Text3));
                if let Some(version) = session.and_then(|s| s.bridge_version.as_deref()).filter(|v| *v != "current") {
                    left = left.child(text(if version == "too_new" { "Update the server to match this agent’s plugin." } else { "Update this agent’s Agention plugin to 0.9.0 and restart its session." }).text_sm().text_color(Token::Warn));
                }
                group = Some(pair);
            }
            let selected = self.selected.as_ref() == Some(&key);
            let pick_key=key.clone();let through=thread.last_seq;
            let entry=button(format!("{}  · {} {} · {} unread", thread.title, thread.open_asks.count, if thread.open_asks.count == 1 { "ask" } else { "asks" }, thread.unread)).id(key.id())
                .when(selected, |b| b.primary()).on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                    t.selected = Some(key.clone());
                    t.load_detail(key.clone(), false, cx);
                    cx.notify();
                }));
            if self.bulk.selecting{left=left.child(h_flex().gap_2().child(checkbox("Select").id(format!("select-thread-{}",thread.key.number)).checked(self.bulk.selected.contains_key(&pick_key)).on_change(cx.listener(move|t:&mut Inbox,on:&bool,cx|{if *on{t.bulk.selected.insert(pick_key.clone(),through);}else{t.bulk.selected.remove(&pick_key);}cx.notify();}))).child(entry.flex_1()));}else{left=left.child(entry);}

        }
        if self.threads.iter().all(|thread| thread.archived) { left = left.child(text("Your inbox is clear").text_color(Token::Text3).p_3()); }
        let mut right = v_flex().id("thread").w_full().flex_shrink_0().gap_3().p_3();
        if let Some(key) = self.selected.clone() {
            if let Some(detail) = self.details.get(&key).cloned() {
                let read = key.clone(); let unread = key.clone(); let archive = key.clone();
                right = right.child(h_flex().flex_wrap().gap_2().child(text(detail.thread.title.clone()).font_semibold().flex_1())
                    .child(button("Mark read").small().id("mark-read").on_click(cx.listener(move |t: &mut Inbox, _, cx| t.mark(read.clone(), false, cx))))
                    .child(button("Mark unread").small().id("mark-unread").on_click(cx.listener(move |t: &mut Inbox, _, cx| t.mark_unread(unread.clone(), cx))))
                    .child(button(if detail.thread.archived { "Archived" } else { "Archive" }).small().id("archive").disabled(detail.thread.archived || detail.thread.open_asks.count > 0).tooltip("Answer or decline open questions before archiving.").on_click(cx.listener(move |t: &mut Inbox, _, cx| t.mark(archive.clone(), true, cx)))));
                if detail.thread.settled_by.is_some() { right = right.child(badge("Settled").tone(Tone::Good)); }
                for participant in &detail.participants { right = right.child(text(format!("{} · {} · read through #{}", participant.actor.label(), participant.role, participant.read_through)).text_sm().text_color(Token::Text3)); }
                for message in detail.messages.into_iter().filter(|m| m.live) {
                    right = right.child(text(format!("{}{}", message.author.label(), message.method.as_ref().map(|m| format!(" · {m}")).unwrap_or_default())).text_sm().text_color(Token::Text3));
                    if message.author.kind=="person" {
                        let edit_key=key.clone();let edit_message=message.clone();
                        right=right.child(button("Edit").id(format!("edit-message-{}",message.seq)).small().tooltip("Only a message's author can save a replacement; the server verifies your key.").on_click(cx.listener(move|t:&mut Inbox,_,cx|t.edit_message(edit_key.clone(),edit_message.clone(),cx))));
                    }
                    if message.settles { right = right.child(badge("Settled this thread").tone(Tone::Good)); }
                    for answer in &message.answers {
                        let body = if answer.declined { "Declined".into() } else { [answer.labels.join(", "), answer.text.clone().unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ") };
                        right = right.child(text(format!("{}: {body}", answer.question)).text_sm().text_color(Token::Text2));
                    }
                    for attachment in &message.attachments {
                        let label = format!("{} · {} bytes · {}{}", attachment.name, attachment.size, attachment.mime, if attachment.missing { " · unavailable" } else { "" });
                        let url = format!("{}/t/{}", self.server, key.number);
                        let preview_key=key.clone();let save_key=key.clone();let preview_name=attachment.name.clone();let save_name=attachment.name.clone();let preview_view=view.to_string();let save_view=view.to_string();let seq=message.seq;
                        right = right.child(h_flex().flex_wrap().gap_2().child(button(label).small().disabled(attachment.missing).on_click(cx.listener(move |t: &mut Inbox, _, cx| { t.open_web(url.clone()); cx.notify(); })))
                            .child(button("Preview").id(format!("preview-file-{seq}-{}",attachment.name)).small().disabled(attachment.missing).on_click(cx.listener(move|t:&mut Inbox,_,cx|t.fetch_attachment(preview_view.clone(),preview_key.clone(),seq,preview_name.clone(),false,cx))))
                            .child(button("Save to project").id(format!("save-file-{seq}-{}",attachment.name)).small().disabled(attachment.missing).on_click(cx.listener(move|t:&mut Inbox,_,cx|t.fetch_attachment(save_view.clone(),save_key.clone(),seq,save_name.clone(),true,cx)))));
                    }
                    if !message.text.is_empty() { right = right.child(markdown(message.text)); }
                    if !message.detail.is_empty() { right = right.child(self.section(&format!("message-detail-{}-{}",key.number,message.seq),"Details",false,cx).child(markdown(message.detail))); }
                    for ask in message.asks {
                        if !ask.open {
                            let result = ask.answer.map(|a| if a.declined { "Declined".into() } else { [a.labels.join(", "), a.text.unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ") }).or_else(|| ask.withdrawal.map(|w| format!("Withdrawn: {}", w.reason))).unwrap_or_else(|| "Closed".into());
                            right = right.child(text(format!("{} — {result}", ask.question)).text_sm().text_color(Token::Text2));
                            continue;
                        }
                        let id = key.ask_id(ask.number);
                        let held = self.pending_ask(&id);
                        let mut card = v_flex().id(format!("ask-{}", ask.number)).gap_2().p_3().bg(Token::Surface2).rounded_md()
                            .child(text(ask.question).font_semibold());
                        for (i, suggestion) in ask.suggestions.iter().enumerate() {
                            let id = id.clone(); let multiple = ask.multiple;
                            let on = self.picks.get(&id).is_some_and(|p| p.contains(&(i as u32)));
                            card = card.child(button(suggestion.label.clone()).id(format!("pick-{i}")).tooltip(suggestion.description.clone()).disabled(held)
                                .when(on, |b| b.primary()).on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                    let picks = t.picks.entry(id.clone()).or_default();
                                    if picks.contains(&(i as u32)) { picks.retain(|v| *v != i as u32); }
                                    else { if !multiple { picks.clear(); } picks.push(i as u32); }
                                    cx.notify();
                                })));
                        }
                        let draft_id = id.clone(); let send_key = key.clone(); let decline_key = key.clone(); let number = ask.number;
                        let can_send = self.picks.get(&id).is_some_and(|p| !p.is_empty()) || self.drafts.get(&id).is_some_and(|s| !s.trim().is_empty());
                        card = card.child(input(format!("answer-{}", ask.number)).disabled(held).placeholder("Your own words").value(self.drafts.get(&id).cloned().unwrap_or_default())
                            .on_change(cx.listener(move |t: &mut Inbox, v: &str, cx| { t.drafts.insert(draft_id.clone(), v.to_string()); cx.notify(); })))
                            .child(h_flex().gap_2()
                                .child(button("Send answer").id("send-answer").primary().disabled(held || !can_send).on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                    let id = send_key.ask_id(number);
                                    t.hold_answer(send_key.clone(), Answer { ask: number, declined: false, picks: t.picks.get(&id).cloned().unwrap_or_default(), text: t.drafts.get(&id).filter(|s| !s.trim().is_empty()).cloned() }, cx);
                                })))
                                .child(button("Decline").id("decline").disabled(held).on_click(cx.listener(move |t: &mut Inbox, _, cx| t.hold_answer(decline_key.clone(), Answer { ask: number, declined: true, picks: vec![], text: None }, cx)))));
                        right = right.child(card);
                    }
                }
                let id = format!("{}:reply", key.id()); let draft_id = id.clone(); let reply_key = key.clone();
                let settle_key = key.clone();
                let web_thread=format!("{}/t/{}",self.server,key.number);
                right=right.child(button("Web drafts and dictation").id("web-thread-tools").small().on_click(cx.listener(move|t:&mut Inbox,_,cx|{t.open_web(web_thread.clone());cx.notify();})));
                right = right.child(self.section("thread-files","Attachments",false,cx).child(self.render_files(view, &key, cx)));
                right = right.child(checkbox("Settle with this reply").id("settle-reply").checked(self.settle_reply.get(&key).copied().unwrap_or(false)).disabled(detail.thread.open_asks.count > 0)
                    .on_change(cx.listener(move |t: &mut Inbox, on: &bool, cx| { t.settle_reply.insert(settle_key.clone(), *on); cx.notify(); })))
                    .child(input("reply").multiline().rows(3).placeholder("Reply to this thread").value(self.drafts.get(&id).cloned().unwrap_or_default())
                    .on_change(cx.listener(move |t: &mut Inbox, v: &str, cx| { t.drafts.insert(draft_id.clone(), v.to_string()); cx.notify(); })))
                    .child(button("Send reply").id("send-reply").disabled(self.drafts.get(&id).is_none_or(|s| s.trim().is_empty())).on_click(cx.listener(move |t: &mut Inbox, _, cx| t.hold_reply(reply_key.clone(), cx))));
            } else { right = right.child(spinner()); }
        } else { right = right.child(empty_state("Choose a thread").text("Questions and replies from your agents appear here.")); }
        let right=v_flex().when(!narrow,|d|d.h_full()).min_w(px(0.)).min_h(px(0.)).flex_1().overflow_y_scroll().child(right);
        let mut body = v_flex().size_full().child(h_flex().flex_wrap().gap_2().p_2().border_b_1().border_color(Token::Line)
            .child(text(format!("Agention · {} unread", self.attention.unread_threads)).font_semibold().flex_1())
            .child(button("New thread").id("new-thread").small().on_click(cx.listener(|t:&mut Inbox,_,cx|{t.compose=Compose::default();t.compose.open=true;t.compose.target=t.selected.as_ref().map(|k|(k.agent.clone(),k.session.clone())).or_else(||t.sessions.keys().next().cloned());cx.notify();})))
            .child(button("Open Agention").id("open-full-inbox").small().on_click(cx.listener(|t: &mut Inbox, _, cx| { t.open_web(t.server.clone()); cx.notify(); })))
            .child(button("Set up").small().on_click(cx.listener(|_: &mut Inbox, _, _| settings::open()))))
            .child(self.pending_sends(cx));
        if self.attention.pending_registrations > 0 || self.attention.refused_bridges > 0 {
            body = body.child(button(format!("{} agent connections need approval · {} plugins need updating", self.attention.pending_registrations, self.attention.refused_bridges)).id("agent-attention").small().on_click(cx.listener(|t: &mut Inbox, _, cx| { t.open_management("registrations", cx); })));
        }
        if let Some(notice) = &self.setup_notice { body = body.child(banner(Tone::Warn, notice.clone())); }
        if let Some(error) = &self.error {
            body = body.child(banner(if self.signed_out { Tone::Warn } else { Tone::Bad }, error.clone()));
        }
        body = body.child(self.render_connection_help(cx));
        if !self.failed.is_empty() && !self.signed_out {
            body = body.child(banner(Tone::Warn, "Your message was not confirmed. Retry keeps its original request ID.").id("failed-sends")
                .action("Retry", cx.listener(|t: &mut Inbox, _, cx| { let failed = std::mem::take(&mut t.failed); for p in failed { t.post(p, cx); } })));
        }
        body = body.child(h_flex().gap_2().px_2().pb_2()
            .child(search_field("search").placeholder("Filter titles or agents").value(self.search.clone()).flex_1().min_w(px(0.)).on_change(cx.listener(|t: &mut Inbox, value: &str, cx| { t.search = value.to_string(); cx.notify(); })))
            .child(select("inbox-filter", [choice("inbox", "Inbox"), choice("asks", "Needs answer"), choice("unread", "Unread"), choice("settled", "Settled"), choice("archived", "Archived")]).selected(if self.filter.is_empty() { "inbox" } else { &self.filter }).w(px(145.)).on_select(cx.listener(|t: &mut Inbox, value: &str, cx| { t.filter = value.to_string(); cx.notify(); }))));
        body = body.child(self.render_compose(cx)).child(self.render_advanced(cx));
        if narrow { body.child(v_flex().flex_1().min_h(px(0.)).child(left).child(divider()).child(right)).into_any() }
        else { body.child(h_flex().items_start().flex_1().min_h(px(0.)).child(left).child(vertical_divider()).child(right)).into_any() }
    }
}

impl Inbox {
    fn request(&self, path: &str) -> net::Request {
        net::Request::get(format!("{}{path}", self.server)).bearer("apiKey").header("Accept", "application/json").header("Agention-API", "10")
    }
    fn restart(&mut self, cx: &mut Cx<Self>) {
        self.generation += 1;
        self.connection_issue = None;
        self.cancel_bulk(cx);
        self.cancel_queued(cx);
        let failed = std::mem::take(&mut self.failed);
        for p in failed { self.restore_draft(&p); }
        self.posting.clear();
        if let Some(p) = self.poll.take() { cx.cancel_fetch(p); }
        if let Some(t) = self.retry.take() { cx.cancel(t); }
        self.server = settings::text("server").unwrap_or_default().trim_end_matches('/').to_string();
        self.threads.clear(); self.details.clear(); self.sessions.clear(); self.since = None; self.attention = Attention::default();
        self.clear_preview();
        self.advanced = advanced::Advanced::default(); self.uploads.clear(); self.compose=Compose::default(); self.management=management::Management::default();
        self.setup_notice = None;
        self.refreshing = false; self.refresh_again = false; self.signed_out = false; self.error = None; self.backoff = 1;
        if self.server.is_empty() { self.server_state = ServerState::Unset; self.error = Some("Set your server address in Setup.".into()); status::set(status::State::SignedOut, "Set up Agention"); self.publish(); return; }
        self.server_state = ServerState::Checking;
        status::set(status::State::Connecting, "Checking your server");
        if settings::secret_set("apiKey") { self.discover(cx); }
        else { self.server_state = ServerState::Available; self.problem("Add an API key to connect.", true); }
    }
    fn load_attention(&mut self, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let _ = cx.fetch(self.request("/api/attention"), move |t, r, cx| {
            if generation != t.generation { return; }
            if let Some(response) = t.response(r, cx) { if let Ok(attention) = response.json::<Attention>() { t.attention = attention; t.publish(); } }
            cx.notify();
        });
    }
    fn load_sessions(&mut self, cursor: Option<String>, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let path = format!("/api/sessions{}", cursor.map(|c| format!("?cursor={}", encode(&c))).unwrap_or_default());
        let _ = cx.fetch(self.request(&path), move |t, r, cx| {
            if generation != t.generation { return; }
            let Some(response) = t.response(r, cx) else { cx.notify(); return; };
            if let Ok(page) = response.json::<Sessions>() {
                for a in page.agents { for s in a.sessions { t.sessions.insert((a.agent.clone(), s.session.clone()), s); } }
                if let Some(next) = page.next { t.load_sessions(Some(next), cx); }
                cx.notify();
            }
        });
    }
    fn refresh(&mut self, cx: &mut Cx<Self>) {
        if self.signed_out { return; }
        if self.refreshing { self.refresh_again = true; return; }
        self.refreshing = true;
        self.bulk.snapshot=None;
        self.load_sessions(None, cx);
        self.list_page(None, Vec::new(), cx);
    }
    fn list_page(&mut self, cursor: Option<String>, mut all: Vec<Thread>, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let first=cursor.is_none();
        let path = format!("/api/threads?limit=100{}{}", self.advanced_query(), cursor.map(|c| format!("&cursor={}", encode(&c))).unwrap_or_default());
        let mut filters=self.current_view();
        if let Some(f)=filters.as_object_mut(){f.remove("sort");f.remove("reverse");f.remove("group");f.entry("include_archived").or_insert(serde_json::json!(true));}
        let result = cx.fetch(self.request(&path), move |t, r, cx| {
            if generation != t.generation { return; }
            if r.as_ref().is_ok_and(|r|r.status==400&&serde_json::from_slice::<serde_json::Value>(&r.body).ok().is_some_and(|v|v["error"]["code"]=="invalid_input")) && !t.advanced.query.is_empty() {
                t.refreshing=false;t.advanced.notice=Some("These filters were refused. Check their values, apply a saved view, or clear filters. Your previous list is kept.".into());cx.notify();return;
            }
            let Some(r) = t.response(r, cx) else { t.refreshing = false; cx.notify(); return; };
            match r.json::<ThreadPage>() {
                Ok(page) => {
                    if first {if let (Some(total),Some(as_of))=(page.total,page.as_of.clone()){t.bulk.snapshot=Some(bulk::Snapshot{total,as_of,filters:filters.clone()});t.bulk.needs_refresh=false;}}
                    all.extend(page.threads);
                    if let Some(next) = page.next { t.list_page(Some(next), all, cx); return; }
                    t.threads = all;
                    t.details.retain(|k, _| t.threads.iter().any(|th| &th.key == k));
                    if t.selected.as_ref().is_none_or(|k| !t.threads.iter().any(|th| &th.key == k)) { t.selected = t.threads.first().map(|th| th.key.clone()); }
                    let mut keys: Vec<ThreadKey> = t.threads.iter().filter(|th| (!th.archived && th.open_asks.count > 0) || t.selected.as_ref() == Some(&th.key)).map(|th| th.key.clone()).collect();
                    keys.reverse(); t.load_next(keys, cx); t.publish(); cx.notify();
                }
                Err(_) => { t.refreshing = false; t.problem("The server returned an unreadable thread list.", false); t.schedule(cx, None); }
            }
        });
        if result.is_err() { self.refreshing = false; self.problem("Could not start the inbox request. Check its network permission.", false); self.schedule(cx, None); }
    }
    fn load_next(&mut self, mut keys: Vec<ThreadKey>, cx: &mut Cx<Self>) {
        if self.signed_out { self.refreshing = false; return; }
        let Some(key) = keys.pop() else {
            self.refreshing = false; self.publish();
            if std::mem::take(&mut self.refresh_again) { self.refresh(cx); } else { self.start_poll(cx); }
            return;
        };
        self.detail_page(key, 0, Vec::new(), Some(keys), cx);
    }
    fn load_detail(&mut self, key: ThreadKey, _refresh: bool, cx: &mut Cx<Self>) { self.detail_page(key, 0, Vec::new(), None, cx); }
    fn detail_page(&mut self, key: ThreadKey, after: u64, mut messages: Vec<Message>, rest: Option<Vec<ThreadKey>>, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let path = format!("{}?after={after}&limit=100", key.path());
        let result = cx.fetch(self.request(&path), move |t, r, cx| {
            if generation != t.generation { return; }
            if let Some(r) = t.response(r, cx) {
                if let Ok(mut d) = r.json::<Detail>() {
                    let through = d.messages.iter().map(|m| m.seq).max().unwrap_or(after);
                    messages.append(&mut d.messages);
                    if through < d.thread.last_seq && through > after { t.detail_page(key, through, messages, rest, cx); return; }
                    d.messages = messages; t.details.insert(key, d);
                    if rest.is_none() { t.publish(); }
                    cx.notify();
                } else { t.problem("The server returned an unreadable thread.", false); }
            }
            if let Some(rest) = rest { t.load_next(rest, cx); }
        });
        if result.is_err() {
            self.refreshing = false;
            self.problem("Could not load the thread. Retrying shortly.", false);
            self.schedule(cx, None);
        }
    }
    fn start_poll(&mut self, cx: &mut Cx<Self>) {
        if self.poll.is_some() || self.retry.is_some() || self.signed_out { return; }
        let generation = self.generation;
        let path = format!("/api/wait?wait=25&limit=100{}", self.since.as_ref().map(|s| format!("&since={}", encode(s))).unwrap_or_default());
        match cx.fetch(self.request(&path).timeout(Duration::from_secs(30)), move |t, r, cx| {
            if generation != t.generation { return; }
            t.poll = None;
            let Some(r) = t.response(r, cx) else { cx.notify(); return; };
            match r.json::<WaitPage>() {
                Ok(page) => {
                    t.since = Some(page.since); t.backoff = 1;
                    t.load_attention(cx);
                    if !page.threads.is_empty() { t.refresh(cx); }
                    // A minimum delay also prevents a broken server returning instantly from spinning.
                    t.schedule(cx, Some(1));
                }
                Err(_) => { t.problem("The server returned unreadable updates.", false); t.schedule(cx, None); }
            }
        }) { Ok(id) => self.poll = Some(id), Err(_) => { self.problem("Could not wait for updates. Check the network permission.", false); self.schedule(cx, None); } }
    }
    fn schedule(&mut self, cx: &mut Cx<Self>, delay: Option<u64>) {
        if self.retry.is_some() || self.signed_out { return; }
        let seconds = delay.unwrap_or(self.backoff).max(1);
        self.backoff = (self.backoff * 2).clamp(1, 60);
        self.retry = cx.after(Duration::from_secs(seconds), |t, cx| {
            t.retry = None;
            if t.error.is_some() { t.refresh(cx); } else { t.start_poll(cx); }
        });
    }
    fn response(&mut self, r: Result<net::Response, net::Error>, cx: &mut Cx<Self>) -> Option<net::Response> {
        if self.signed_out { return None; }
        match r {
            Ok(r) if r.status >= 500 => { self.server_unavailable(r.status, cx); None }
            Ok(r) if r.header("Agention-API").and_then(|v| v.parse::<u64>().ok()).is_none_or(|v| v < 10) || (r.status == 400 && serde_json::from_slice::<serde_json::Value>(&r.body).ok().is_some_and(|v| v["error"]["code"] == "unsupported_version")) => {
                self.server_state = ServerState::Unsupported;
                self.cancel_queued(cx);
                self.cancel_bulk(cx);
                if let Some(p) = self.poll.take() { cx.cancel_fetch(p); }
                if let Some(timer) = self.retry.take() { cx.cancel(timer); }
                self.problem("This server and extension need matching API versions. Use Agention 0.9.0 with general API 10, and update the agent plugins too.", true); None
            }
            Ok(r) if r.ok() => { self.server_state = ServerState::Available; self.error = None; self.connection_issue = None; status::set(status::State::Ready, "Connected"); Some(r) }
            Ok(r) if r.status == 401 || r.status == 404 => {
                self.cancel_queued(cx);
                self.cancel_bulk(cx);
                if let Some(p) = self.poll.take() { cx.cancel_fetch(p); }
                if let Some(timer) = self.retry.take() { cx.cancel(timer); }
                self.problem(if r.status == 401 { "Your API key is missing, expired or revoked. Replace it in Setup." } else { "The API key needs threads:read, threads:write and sessions:read, and this server must support Agention general API 10." }, true); None
            }
            Ok(r) => { let delay = r.header("Retry-After").and_then(|s| s.parse().ok()); self.problem(if r.status == 429 { "The server is busy. Updates will resume after its rate limit." } else { "The server could not complete the request. Retrying shortly." }, false); self.schedule(cx, delay); None }
            Err(error) => { self.connection_failed(&error); self.schedule(cx, None); None }
        }
    }
    fn problem(&mut self, message: &str, signed_out: bool) {
        if signed_out { self.connection_issue = None; }
        self.error = Some(message.into()); self.signed_out = signed_out;
        status::set(if signed_out { status::State::SignedOut } else { status::State::Error }, message);
        if signed_out { self.clear_preview(); self.attention = Attention::default(); self.threads.clear(); self.details.clear(); self.publish(); }
    }
    fn seen(&self, key: &ThreadKey) -> u64 { self.details.get(key).and_then(|d| d.messages.iter().map(|m| m.seq).max()).unwrap_or(0) }
    fn pending_ask(&self, id: &str) -> bool {
        self.sending.held().iter().any(|h| h.item.ask_id.as_deref() == Some(id))
            || self.failed.iter().chain(self.posting.values()).any(|p| p.ask_id.as_deref() == Some(id))
    }
    fn hold_answer(&mut self, key: ThreadKey, answer: Answer, cx: &mut Cx<Self>) {
        if answer.text.as_ref().is_some_and(|s| s.chars().count() > 4000) {
            ui::toast("Keep your answer within 4,000 characters.", Tone::Warn); return;
        }
        let id = key.ask_id(answer.ask);
        if self.pending_ask(&id) { return; }
        let pending = Pending { write: Write { request_id: uuid::Uuid::new_v4().to_string(), extra: BTreeMap::new(), attachments: vec![], seen_through: self.seen(&key), answers: vec![answer], text: None, settles: false }, key, ask_id: Some(id), start:false };
        self.sending.hold(pending, "Your answer", cx, sending, Inbox::post); self.publish();
    }
    fn hold_reply(&mut self, key: ThreadKey, cx: &mut Cx<Self>) {
        let id = format!("{}:reply", key.id());
        let Some(text) = self.drafts.get(&id).filter(|s| !s.trim().is_empty()).cloned() else { return; };
        if text.chars().count() > 1000 { ui::toast("Keep your reply within 1,000 characters.", Tone::Warn); return; }
        self.drafts.remove(&id);
        let pending = Pending { write: Write { request_id: uuid::Uuid::new_v4().to_string(), extra: BTreeMap::new(), attachments: self.uploads.remove(&key).unwrap_or_default().into_iter().map(|u|UploadRef{upload:u.upload}).collect(), seen_through: self.seen(&key), answers: vec![], text: Some(text), settles: self.settle_reply.remove(&key).unwrap_or(false) }, key, ask_id: None, start:false };
        self.sending.hold(pending, "Your reply", cx, sending, Inbox::post);
    }
    fn cancel_queued(&mut self, cx: &mut Cx<Self>) {
        let held: Vec<u64> = self.sending.held().iter().map(|h| h.id).collect();
        for id in held {
            if let Some(p) = self.sending.undo(id, cx) { self.restore_draft(&p); }
        }
    }
    fn restore_draft(&mut self, p: &Pending) {
        if self.restore_compose(p){return;}
        for u in &p.write.attachments { self.uploads.entry(p.key.clone()).or_default().push(Upload{upload:u.upload.clone(),name:"Restored attachment".into()}); }
        if p.write.settles { self.settle_reply.insert(p.key.clone(), true); }
        if let Some(text) = &p.write.text {
            let draft = self.drafts.entry(format!("{}:reply", p.key.id())).or_default();
            if draft.is_empty() { *draft = text.clone(); }
            else { *draft = format!("{text}\n\n{draft}"); }
        }
    }
    fn post(&mut self, pending: Pending, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let mut body=serde_json::to_value(&pending.write).unwrap_or_default();
        let path=if pending.start{if let Some(fields)=body.as_object_mut(){fields.remove("seen_through");}format!("/api/s/{}/{}/threads",pending.key.agent,pending.key.session)}else{format!("{}/messages",pending.key.path())};
        let req = net::Request::post(format!("{}{path}", self.server)).bearer("apiKey").header("Agention-API", "10").json(&body);
        let backup = pending.clone();
        self.posting.insert(pending.write.request_id.clone(), pending.clone());
        if cx.fetch(req, move |t, r, cx| {
            if generation != t.generation { return; }
            t.posting.remove(&pending.write.request_id);
            if pending.write.extra.contains_key("replaces")&&r.as_ref().is_ok_and(|r|matches!(r.status,403|404)) {
                t.restore_draft(&pending);t.setup_notice=Some("The server refused this replacement. Only the message's author can edit it, and your key needs threads:write. The draft is kept.".into());cx.notify();return;
            }
            if r.as_ref().is_ok_and(|r| matches!(r.status, 400 | 409) && !serde_json::from_slice::<serde_json::Value>(&r.body).ok().is_some_and(|v| v["error"]["code"] == "unsupported_version")) {
                t.restore_draft(&pending); t.refresh(cx);
                ui::toast("The thread changed or the message was refused. Review it before sending again.", Tone::Warn);
                t.publish(); cx.notify(); return;
            }
            if let Some(response)=t.response(r, cx) {
                if pending.start {if let Some(id)=response.json::<serde_json::Value>().ok().and_then(|v|v["thread_id"].as_u64()){t.selected=Some(ThreadKey{agent:pending.key.agent.clone(),session:pending.key.session.clone(),number:id});}}
                if let Some(id) = &pending.ask_id { t.drafts.remove(id); t.picks.remove(id); }
                t.refresh(cx);
            } else { t.failed.push(pending); }
            t.publish(); cx.notify();
        }).is_err() { self.posting.remove(&backup.write.request_id); self.failed.push(backup); self.problem("Your message could not be sent. Check the network permission and retry.", false); }
    }
    fn mark(&mut self, key: ThreadKey, archive: bool, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let path = format!("{}{}/{}", self.server, key.path(), if archive { "archive" } else { "read" });
        let _ = cx.fetch(net::Request::post(path).bearer("apiKey").header("Agention-API", "10").json(&serde_json::json!({"through":self.seen(&key)})), move |t, r, cx| {
            if generation != t.generation { return; }
            if t.response(r, cx).is_some() { t.refresh(cx); }
            cx.notify();
        });
    }
    fn mark_unread(&mut self, key: ThreadKey, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let from = self.details.get(&key).and_then(|d| d.messages.iter().filter(|m| m.live).map(|m| m.seq).min()).unwrap_or(1).max(1);
        let request = net::Request::post(format!("{}{}/unread", self.server, key.path())).bearer("apiKey").header("Agention-API", "10").json(&serde_json::json!({"from":from}));
        let _ = cx.fetch(request, move |t, r, cx| { if generation != t.generation { return; }
            if t.response(r, cx).is_some() { t.refresh(cx); } cx.notify(); });
    }
    fn publish(&self) {
        let local = agents::list().unwrap_or_default();
        let mut open = Vec::new(); let mut counts: BTreeMap<String,u32> = BTreeMap::new();
        for (key, d) in &self.details {
            if d.thread.archived { continue; }
            // Sessions are stable Pitwall agent IDs; display names need not be unique.
            let agent = local.iter().find(|a| a.id == key.session).map(|a| a.id.clone());
            for q in d.messages.iter().filter(|m| m.live).flat_map(|m| &m.asks).filter(|q| q.open) {
                let id = key.ask_id(q.number);
                if self.pending_ask(&id) { continue; }
                let mut a = asks::Ask::new(id, &q.question).title(&d.thread.title);
                if let Some(agent) = &agent { a = a.from_agent(agent); *counts.entry(agent.clone()).or_default() += 1; }
                for s in q.suggestions.iter().take(8) { a = a.suggest_with(&s.label, &s.description); }
                if q.multiple { a = a.multiple(); }
                if q.impact == "blocking" { a = a.blocking(); }
                open.push(a);
            }
        }
        let _ = asks::set(&open.into_iter().take(50).collect::<Vec<_>>());
        let _ = badges::set(&counts.into_iter().map(|(id,n)| badges::Badge::count(badges::Row::Agent(id),n).tone(Tone::Warn).open("main")).collect::<Vec<_>>());
        let count: u32 = self.threads.iter().filter(|t| !t.archived).map(|t| t.open_asks.count).sum();
        let count = count.saturating_add(self.attention.pending_registrations).saturating_add(self.attention.refused_bridges);
        toolbar::set_badge(toolbar::Badge::Count(count), toolbar::Tone::Attention);
    }
}
pitwall_extension::export!(Inbox);
