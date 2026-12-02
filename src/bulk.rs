//! Snapshot-bound bulk actions with the same five-second Undo as messages.
use super::*;
use serde_json::{json, Value};
const MAX_THREADS: u64 = 500;
#[derive(Clone)]
pub(super) struct Snapshot {
    pub as_of: String,
    pub total: u64,
    pub filters: Value,
}
#[derive(Default)]
pub(super) struct Bulk {
    pub snapshot: Option<Snapshot>,
    pub action: String,
    pub selecting: bool,
    pub busy: bool,
    pub needs_refresh: bool,
    pub selected: BTreeMap<ThreadKey, u64>,
    pub sending: TakeBack<Value>,
    pub notice: Option<String>,
}
fn sending(t: &mut Inbox) -> &mut TakeBack<Value> {
    &mut t.bulk.sending
}
impl Inbox {
    pub(super) fn render_bulk(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let mut p = v_flex().gap_2().child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(
                    button(if self.bulk.selecting {
                        "Cancel selection"
                    } else {
                        "Choose threads"
                    })
                    .id("choose-threads")
                    .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                        t.bulk.selecting = !t.bulk.selecting;
                        if !t.bulk.selecting {
                            t.bulk.selected.clear();
                        }
                        cx.notify();
                    })),
                )
                .child(
                    button("Select listed threads (up to 500)")
                        .id("select-listed")
                        .disabled(!self.bulk.selecting)
                        .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                            let keys = t
                                .threads
                                .iter()
                                .filter(|thread| t.thread_visible(thread))
                                .take(MAX_THREADS as usize)
                                .map(|thread| (thread.key.clone(), thread.last_seq))
                                .collect::<Vec<_>>();
                            t.bulk.selected.extend(keys);
                            cx.notify();
                        })),
                ),
        );
        let selected = self.bulk.selecting;
        let count = if selected {
            self.bulk.selected.len() as u64
        } else {
            self.bulk.snapshot.as_ref().map_or(0, |s| s.total)
        };
        p = p.child(
            text(if selected {
                format!("{count} selected threads, through the messages listed when selected")
            } else {
                format!("{count} matching threads across all server-search pages")
            })
            .font_semibold(),
        );
        if !selected {
            p=p.child(text("The quick title filter and Inbox dropdown do not narrow the server-search action.").text_sm());
        }
        if count > MAX_THREADS {
            p=p.child(banner(Tone::Warn,"Bulk actions support up to 500 threads. Narrow the server search or select fewer threads."));
        }
        p = p
            .child(
                select(
                    "bulk-action",
                    [
                        choice("read", "Mark read"),
                        choice("unread", "Mark unread"),
                        choice("read_and_archive", "Read and archive; keep open questions"),
                        choice(
                            "decline_read_and_archive",
                            "Decline open questions, read and archive",
                        ),
                    ],
                )
                .selected(if self.bulk.action.is_empty() {
                    "read"
                } else {
                    &self.bulk.action
                })
                .on_select(cx.listener(|t: &mut Inbox, v: &str, cx| {
                    t.bulk.action = v.into();
                    cx.notify();
                })),
            )
            .child(
                button(format!(
                    "Apply to {count} {} threads",
                    if selected { "selected" } else { "matching" }
                ))
                .id("apply-bulk")
                .disabled(
                    count == 0
                        || count > MAX_THREADS
                        || self.refreshing
                        || self.bulk.busy
                        || self.bulk.needs_refresh
                        || !self.bulk.sending.held().is_empty(),
                )
                .on_click(cx.listener(|t: &mut Inbox, _, cx| t.hold_bulk(cx))),
            )
            .child(
                button("Refresh search results")
                    .id("refresh-bulk")
                    .disabled(self.refreshing)
                    .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                        t.refresh(cx);
                        cx.notify();
                    })),
            )
            .children(
                self.bulk
                    .notice
                    .clone()
                    .into_iter()
                    .map(|n| banner(Tone::Info, n)),
            );
        p.into_any()
    }
    fn hold_bulk(&mut self, cx: &mut Cx<Self>) {
        if self.bulk.busy || self.bulk.needs_refresh || !self.bulk.sending.held().is_empty() {
            return;
        }
        let action = if self.bulk.action.is_empty() {
            "read"
        } else {
            &self.bulk.action
        };
        if !matches!(
            action,
            "read" | "unread" | "read_and_archive" | "decline_read_and_archive"
        ) {
            return;
        }
        let value = if self.bulk.selecting {
            if self.bulk.selected.is_empty() || self.bulk.selected.len() > MAX_THREADS as usize {
                return;
            }
            json!({"action":action,"threads":self.bulk.selected.iter().map(|(key,through)|json!({"thread_id":key.number,"through":through})).collect::<Vec<_>>()})
        } else {
            let Some(snapshot) = &self.bulk.snapshot else {
                return;
            };
            if snapshot.total == 0 || snapshot.total > MAX_THREADS {
                return;
            }
            json!({"action":action,"filters":snapshot.filters,"as_of":snapshot.as_of,"expected":snapshot.total})
        };
        self.bulk
            .sending
            .hold(value, "Your bulk action", cx, sending, Inbox::post_bulk);
        cx.notify();
    }
    pub(super) fn thread_visible(&self, thread: &Thread) -> bool {
        let matches = format!(
            "{} {} {}",
            thread.title, thread.key.agent, thread.key.session
        )
        .to_lowercase()
        .contains(&self.search.to_lowercase());
        matches
            && match self.filter.as_str() {
                "asks" => !thread.archived && thread.open_asks.count > 0,
                "unread" => !thread.archived && thread.unread > 0,
                "settled" => !thread.archived && thread.settled_by.is_some(),
                "archived" => thread.archived,
                _ => !thread.archived,
            }
    }
    fn post_bulk(&mut self, value: Value, cx: &mut Cx<Self>) {
        let generation = self.generation;
        self.bulk.busy = true;
        cx.notify();
        let path = if value.get("threads").is_some() {
            "/api/threads/actions"
        } else {
            "/api/threads/actions/matching"
        };
        let req = net::Request::post(format!("{}{path}", self.server))
            .bearer("apiKey")
            .header("Agention-API", "10")
            .json(&value);
        let result=cx.fetch(req,move|t,r,cx|{
            if generation!=t.generation{return;}
            t.bulk.busy=false;
            match r{
                Ok(r)if r.ok()=>{t.bulk.selected.clear();if let Ok(v)=r.json::<Value>(){t.bulk.notice=Some(format!("Updated {} threads; kept {} with open or newer questions.",v["acted"].as_array().map_or(0,Vec::len),v["kept"].as_array().map_or(0,Vec::len)));}t.refresh(cx);t.load_attention(cx);}
                Ok(r)if r.status==401=>{let _=t.response(Ok(r),cx);}
                Ok(r)if r.status==409=>{t.bulk.needs_refresh=true;t.bulk.snapshot=None;t.bulk.notice=Some("Search results changed. Nothing was applied; refresh and review the matching count again.".into());}
                _=>{t.bulk.needs_refresh=true;t.bulk.snapshot=None;t.bulk.notice=Some("The bulk action was not confirmed. Check your key's threads:write scope and network, then refresh before deciding again. It was not retried.".into());}
            }cx.notify();
        });
        if result.is_err() {
            self.bulk.busy = false;
            self.bulk.needs_refresh = true;
            self.bulk.notice = Some("Allow network access before applying a bulk action.".into());
            cx.notify();
        }
    }
    pub(super) fn pending_sends(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        v_flex()
            .gap_2()
            .child(v_flex().id("message-undo").child(self.sending.view(
                cx,
                super::sending,
                |t, pending, cx| {
                    t.restore_draft(&pending);
                    t.publish();
                    cx.notify();
                },
            )))
            .child(v_flex().id("bulk-undo").child(self.bulk.sending.view(
                cx,
                sending,
                |_, _, cx| cx.notify(),
            )))
            .into_any()
    }
    pub(super) fn cancel_bulk(&mut self, cx: &mut Cx<Self>) {
        let ids = self
            .bulk
            .sending
            .held()
            .iter()
            .map(|v| v.id)
            .collect::<Vec<_>>();
        for id in ids {
            self.bulk.sending.undo(id, cx);
        }
        self.bulk = Bulk::default();
    }
}
