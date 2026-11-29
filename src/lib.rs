//! Fresh operator-v1 inbox, generated from the public list template.
mod model;
mod setup;
mod plugins;
mod server;
use setup::ServerState;
use model::*;
use model::Answer;
use pitwall_extension::prelude::*;
use std::{collections::BTreeMap, time::Duration};

#[derive(Default)]
struct Inbox {
    plugins: plugins::Plugins,
    server: String,
    local_server: server::LocalServer,
    server_state: ServerState,
    setup_notice: Option<String>,
    generation: u64,
    threads: Vec<Thread>,
    details: BTreeMap<ThreadKey, Detail>,
    sessions: BTreeMap<(String, String), SessionStatus>,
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
    signed_out: bool,
}
fn sending(t: &mut Inbox) -> &mut TakeBack<Pending> { &mut t.sending }
impl Tile for Inbox {
    fn new(cx: &mut Cx<Self>) -> Self {
        let mut t = Inbox::default();
        t.plugins.environment();
        t.restart(cx);
        t.local_server_init(cx);
        t
    }
    fn on_event(&mut self, event: &Event, cx: &mut Cx<Self>) {
        self.plugins.event(event);
        if matches!(event, Event::ProgramFinished(_)) { cx.notify(); }
        if matches!(event, Event::SettingsChanged(_) | Event::GrantsChanged(_)) { self.plugins.environment(); }
        if self.local_server_event(event, cx) { return; }
        match event {
            Event::SettingsChanged(_) | Event::SecretChanged { .. } | Event::GrantsChanged(_) => self.restart(cx),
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
        let mut left = v_flex().id("threads").h_full().gap_1().p_2().overflow_y_scroll().w(px(250.0));
        let mut group = None;
        for thread in &self.threads {
            let key = thread.key.clone();
            let pair = (key.agent.clone(), key.session.clone());
            if group.as_ref() != Some(&pair) {
                let state = self.sessions.get(&pair).map(|s| s.title.as_deref().unwrap_or(&s.state)).unwrap_or("");
                left = left.child(text(format!("{} / {}", pair.0, pair.1)).font_semibold().pt_2())
                    .child(text(state.to_string()).text_sm().text_color(Token::Text3));
                group = Some(pair);
            }
            let selected = self.selected.as_ref() == Some(&key);
            left = left.child(button(format!("{}  · {} {} · {} unread", thread.title, thread.open_asks.count, if thread.open_asks.count == 1 { "ask" } else { "asks" }, thread.unread)).id(key.id())
                .when(selected, |b| b.primary()).on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                    t.selected = Some(key.clone());
                    t.load_detail(key.clone(), false, cx);
                    cx.notify();
                })));
        }
        if self.threads.is_empty() { left = left.child(text("Your inbox is clear").text_color(Token::Text3).p_3()); }
        let mut right = v_flex().id("thread").h_full().flex_1().gap_3().p_3().overflow_y_scroll();
        if let Some(key) = self.selected.clone() {
            if let Some(detail) = self.details.get(&key).cloned() {
                let read = key.clone(); let archive = key.clone();
                right = right.child(h_flex().gap_2().child(text(detail.thread.title.clone()).font_semibold().flex_1())
                    .child(button("Mark read").small().id("mark-read").on_click(cx.listener(move |t: &mut Inbox, _, cx| t.mark(read.clone(), false, cx))))
                    .child(button("Archive").small().id("archive").on_click(cx.listener(move |t: &mut Inbox, _, cx| t.mark(archive.clone(), true, cx)))));
                for message in detail.messages.into_iter().filter(|m| m.live) {
                    if !message.text.is_empty() { right = right.child(markdown(message.text)); }
                    if !message.detail.is_empty() { right = right.child(disclosure("Details", false).child(markdown(message.detail))); }
                    for ask in message.asks.into_iter().filter(|q| q.open) {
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
                right = right.child(input("reply").multiline().rows(3).placeholder("Reply to this thread").value(self.drafts.get(&id).cloned().unwrap_or_default())
                    .on_change(cx.listener(move |t: &mut Inbox, v: &str, cx| { t.drafts.insert(draft_id.clone(), v.to_string()); cx.notify(); })))
                    .child(button("Send reply").id("send-reply").disabled(self.drafts.get(&id).is_none_or(|s| s.trim().is_empty())).on_click(cx.listener(move |t: &mut Inbox, _, cx| t.hold_reply(reply_key.clone(), cx))));
            } else { right = right.child(spinner()); }
        } else { right = right.child(empty_state("Choose a thread").text("Questions and replies from your agents appear here.")); }
        let mut body = v_flex().size_full().child(h_flex().gap_2().p_2().border_b_1().border_color(Token::Line)
            .child(text("Agention").font_semibold().flex_1())
            .child(button("Set up").small().on_click(cx.listener(|_: &mut Inbox, _, _| settings::open()))))
            .child(self.sending.view(cx, sending, |t, pending, cx| { t.restore_draft(&pending); t.publish(); cx.notify(); }));
        if let Some(error) = &self.error {
            body = body.child(banner(if self.signed_out { Tone::Warn } else { Tone::Bad }, error.clone()));
        }
        if !self.failed.is_empty() && !self.signed_out {
            body = body.child(banner(Tone::Warn, "Your message was not confirmed. Retry keeps its original request ID.").id("failed-sends")
                .action("Retry", cx.listener(|t: &mut Inbox, _, cx| { let failed = std::mem::take(&mut t.failed); for p in failed { t.post(p, cx); } })));
        }
        body.child(h_flex().items_start().flex_1().child(left).child(vertical_divider()).child(right)).into_any()
    }
}

impl Inbox {
    fn request(&self, path: &str) -> net::Request {
        net::Request::get(format!("{}{path}", self.server)).bearer("apiKey").header("Accept", "application/json")
    }
    fn restart(&mut self, cx: &mut Cx<Self>) {
        self.generation += 1;
        self.cancel_queued(cx);
        let failed = std::mem::take(&mut self.failed);
        for p in failed { self.restore_draft(&p); }
        self.posting.clear();
        if let Some(p) = self.poll.take() { cx.cancel_fetch(p); }
        if let Some(t) = self.retry.take() { cx.cancel(t); }
        self.server = settings::text("server").unwrap_or_default().trim_end_matches('/').to_string();
        self.threads.clear(); self.details.clear(); self.sessions.clear(); self.since = None;
        self.setup_notice = None;
        self.refreshing = false; self.refresh_again = false; self.signed_out = false; self.error = None; self.backoff = 1;
        if self.server.is_empty() { self.server_state = ServerState::Unset; self.error = Some("Set your server address in Setup.".into()); status::set(status::State::Error, self.error.as_deref().unwrap_or_default()); self.publish(); return; }
        self.server_state = ServerState::Checking;
        status::set(status::State::Connecting, "Checking your server");
        self.discover(cx);
    }
    fn load_sessions(&mut self, cursor: Option<String>, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let path = format!("/api/operator/v1/sessions{}", cursor.map(|c| format!("?cursor={}", encode(&c))).unwrap_or_default());
        let _ = cx.fetch(self.request(&path), move |t, r, cx| {
            if generation != t.generation { return; }
            let Some(response) = t.response(r, cx) else { cx.notify(); return; };
            if let Ok(page) = response.json::<Sessions>() {
                for a in page.agents { for s in a.sessions { if let Some(status) = s.status { t.sessions.insert((a.agent.clone(), s.session), status); } } }
                if let Some(next) = page.next { t.load_sessions(Some(next), cx); }
                cx.notify();
            }
        });
    }
    fn refresh(&mut self, cx: &mut Cx<Self>) {
        if self.signed_out { return; }
        if self.refreshing { self.refresh_again = true; return; }
        self.refreshing = true;
        self.load_sessions(None, cx);
        self.list_page(None, Vec::new(), cx);
    }
    fn list_page(&mut self, cursor: Option<String>, mut all: Vec<Thread>, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let path = format!("/api/operator/v1/threads?group=agent&limit=100{}", cursor.map(|c| format!("&cursor={}", encode(&c))).unwrap_or_default());
        let result = cx.fetch(self.request(&path), move |t, r, cx| {
            if generation != t.generation { return; }
            let Some(r) = t.response(r, cx) else { t.refreshing = false; cx.notify(); return; };
            match r.json::<ThreadPage>() {
                Ok(page) => {
                    all.extend(page.threads);
                    if let Some(next) = page.next { t.list_page(Some(next), all, cx); return; }
                    all.sort_by(|a,b| a.key.cmp(&b.key));
                    t.threads = all;
                    t.details.retain(|k, _| t.threads.iter().any(|th| &th.key == k));
                    if t.selected.as_ref().is_none_or(|k| !t.threads.iter().any(|th| &th.key == k)) { t.selected = t.threads.first().map(|th| th.key.clone()); }
                    let mut keys: Vec<ThreadKey> = t.threads.iter().filter(|th| th.open_asks.count > 0 || t.selected.as_ref() == Some(&th.key)).map(|th| th.key.clone()).collect();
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
        let path = format!("/api/operator/v1/wait?wait=25&limit=100{}", self.since.as_ref().map(|s| format!("&since={}", encode(s))).unwrap_or_default());
        match cx.fetch(self.request(&path).timeout(Duration::from_secs(30)), move |t, r, cx| {
            if generation != t.generation { return; }
            t.poll = None;
            let Some(r) = t.response(r, cx) else { cx.notify(); return; };
            match r.json::<WaitPage>() {
                Ok(page) => {
                    t.since = Some(page.since); t.backoff = 1;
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
            Ok(r) if r.ok() => { self.error = None; status::set(status::State::Ready, "Connected"); Some(r) }
            Ok(r) if r.status == 401 || r.status == 404 => {
                self.cancel_queued(cx);
                if let Some(p) = self.poll.take() { cx.cancel_fetch(p); }
                if let Some(timer) = self.retry.take() { cx.cancel(timer); }
                self.problem(if r.status == 401 { "Your API key is missing, expired or revoked. Replace it in Setup." } else { "The API key needs threads:read, threads:write and sessions:read, or the server does not support operator v1." }, true); None
            }
            Ok(r) => { let delay = r.header("Retry-After").and_then(|s| s.parse().ok()); self.problem(if r.status == 429 { "The server is busy. Updates will resume after its rate limit." } else { "The server could not complete the request. Retrying shortly." }, false); self.schedule(cx, delay); None }
            Err(_) => { self.problem("Could not connect. Check your server, API key and network permission.", false); self.schedule(cx, None); None }
        }
    }
    fn problem(&mut self, message: &str, signed_out: bool) {
        self.error = Some(message.into()); self.signed_out = signed_out;
        status::set(if signed_out { status::State::SignedOut } else { status::State::Error }, message);
        if signed_out { self.threads.clear(); self.details.clear(); self.publish(); }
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
        let pending = Pending { write: Write { request_id: uuid::Uuid::new_v4().to_string(), seen_through: self.seen(&key), answers: vec![answer], text: None }, key, ask_id: Some(id) };
        self.sending.hold(pending, "Your answer", cx, sending, Inbox::post); self.publish();
    }
    fn hold_reply(&mut self, key: ThreadKey, cx: &mut Cx<Self>) {
        let id = format!("{}:reply", key.id());
        let Some(text) = self.drafts.get(&id).filter(|s| !s.trim().is_empty()).cloned() else { return; };
        if text.chars().count() > 1000 { ui::toast("Keep your reply within 1,000 characters.", Tone::Warn); return; }
        self.drafts.remove(&id);
        let pending = Pending { write: Write { request_id: uuid::Uuid::new_v4().to_string(), seen_through: self.seen(&key), answers: vec![], text: Some(text) }, key, ask_id: None };
        self.sending.hold(pending, "Your reply", cx, sending, Inbox::post);
    }
    fn cancel_queued(&mut self, cx: &mut Cx<Self>) {
        let held: Vec<u64> = self.sending.held().iter().map(|h| h.id).collect();
        for id in held {
            if let Some(p) = self.sending.undo(id, cx) { self.restore_draft(&p); }
        }
    }
    fn restore_draft(&mut self, p: &Pending) {
        if let Some(text) = &p.write.text {
            let draft = self.drafts.entry(format!("{}:reply", p.key.id())).or_default();
            if draft.is_empty() { *draft = text.clone(); }
            else { *draft = format!("{text}\n\n{draft}"); }
        }
    }
    fn post(&mut self, pending: Pending, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let req = net::Request::post(format!("{}{}/messages", self.server, pending.key.path())).bearer("apiKey").json(&pending.write);
        let backup = pending.clone();
        self.posting.insert(pending.write.request_id.clone(), pending.clone());
        if cx.fetch(req, move |t, r, cx| {
            if generation != t.generation { return; }
            t.posting.remove(&pending.write.request_id);
            if r.as_ref().is_ok_and(|r| matches!(r.status, 400 | 409)) {
                t.restore_draft(&pending); t.refresh(cx);
                ui::toast("The thread changed or the message was refused. Review it before sending again.", Tone::Warn);
                t.publish(); cx.notify(); return;
            }
            if t.response(r, cx).is_some() {
                if let Some(id) = &pending.ask_id { t.drafts.remove(id); t.picks.remove(id); }
                t.refresh(cx);
            } else { t.failed.push(pending); }
            t.publish(); cx.notify();
        }).is_err() { self.posting.remove(&backup.write.request_id); self.failed.push(backup); self.problem("Your message could not be sent. Check the network permission and retry.", false); }
    }
    fn mark(&mut self, key: ThreadKey, archive: bool, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let path = format!("{}{}/{}", self.server, key.path(), if archive { "archive" } else { "read" });
        let _ = cx.fetch(net::Request::post(path).bearer("apiKey").json(&serde_json::json!({"through":self.seen(&key)})), move |t, r, cx| {
            if generation != t.generation { return; }
            if t.response(r, cx).is_some() { t.refresh(cx); }
            cx.notify();
        });
    }
    fn publish(&self) {
        let local = agents::list().unwrap_or_default();
        let mut open = Vec::new(); let mut counts: BTreeMap<String,u32> = BTreeMap::new();
        for (key, d) in &self.details {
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
        let count = self.threads.iter().map(|t| t.open_asks.count).sum();
        toolbar::set_badge(toolbar::Badge::Count(count), toolbar::Tone::Attention);
    }
}
pitwall_extension::export!(Inbox);
