//! Start threads immediately by default; edits and optional delayed sends have Undo.
use super::*;
use serde_json::{json, Value};
#[derive(Default)]
pub(super) struct Compose {
    pub open: bool,
    pub target: Option<(String, String)>,
    pub title: String,
    pub text: String,
    pub detail: String,
    pub editing: Option<(ThreadKey, Message)>,
}
impl Inbox {
    pub(super) fn edit_message(&mut self, key: ThreadKey, message: Message, cx: &mut Cx<Self>) {
        self.compose = Compose {
            open: true,
            target: Some((key.agent.clone(), key.session.clone())),
            title: String::new(),
            text: message.text.clone(),
            detail: message.detail.clone(),
            editing: Some((key, message)),
        };
        cx.notify();
    }
    pub(super) fn render_compose(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let mut p = v_flex().gap_2().px_3();
        if !self.compose.open {
            return p.into_any();
        }
        p = p.max_h(px(340.)).overflow_y_scroll().child(
            text(if self.compose.editing.is_some() {
                "Edit message"
            } else {
                "New thread"
            })
            .font_semibold(),
        );
        if self.compose.editing.is_some() {
            p=p.child(text("The server verifies that this message is yours. Saving creates a replacement and keeps its files, links and live answers; the original stays in the history.").text_sm());
        } else {
            let choices = self
                .sessions
                .keys()
                .map(|(a, s)| choice(format!("{a}/{s}"), format!("{a} / {s}")))
                .collect::<Vec<_>>();
            let current = self
                .compose
                .target
                .as_ref()
                .map(|(a, s)| format!("{a}/{s}"))
                .unwrap_or_default();
            p = p
                .child(
                    select("new-session", choices)
                        .selected(&current)
                        .on_select(cx.listener(|t: &mut Inbox, v: &str, cx| {
                            if let Some((a, s)) = v.split_once('/') {
                                t.compose.target = Some((a.into(), s.into()));
                            }
                            cx.notify();
                        })),
                )
                .child(
                    input("new-title")
                        .placeholder("Thread title")
                        .value(self.compose.title.clone())
                        .on_change(cx.listener(|t: &mut Inbox, v: &str, cx| {
                            t.compose.title = v.into();
                            cx.notify();
                        })),
                );
        }
        p = p
            .child(
                input("compose-text")
                    .multiline()
                    .rows(3)
                    .placeholder("Message")
                    .value(self.compose.text.clone())
                    .on_change(cx.listener(|t: &mut Inbox, v: &str, cx| {
                        t.compose.text = v.into();
                        cx.notify();
                    })),
            )
            .child(
                self.section("compose-details","Details",!self.compose.detail.is_empty(),cx).child(
                    input("compose-detail")
                        .multiline()
                        .rows(3)
                        .placeholder("Optional supporting details")
                        .value(self.compose.detail.clone())
                        .on_change(cx.listener(|t: &mut Inbox, v: &str, cx| {
                            t.compose.detail = v.into();
                            cx.notify();
                        })),
                ),
            );
        if let Some((agent,session))=&self.compose.target {
            let url=self.compose.editing.as_ref().map(|(key,_)|format!("{}/t/{}",self.server,key.number)).unwrap_or_else(||format!("{}/sessions/{}/{}",self.server,encode(agent),encode(session)));
            p=p.child(button("Web drafts and dictation").id("web-compose-tools").small().on_click(cx.listener(move|t:&mut Inbox,_,cx|{t.open_web(url.clone());cx.notify();})));
        }
        p.child(
            h_flex()
                .gap_2()
                .child(
                    button(if self.compose.editing.is_some() {
                        "Save replacement"
                    } else {
                        "Create thread"
                    })
                    .id("send-compose")
                    .primary()
                    .disabled(
                        self.compose.text.trim().is_empty()
                            || self.compose.target.is_none()
                            || (self.compose.editing.is_none()
                                && self.compose.title.trim().is_empty()),
                    )
                    .on_click(cx.listener(|t: &mut Inbox, _, cx| t.hold_compose(cx))),
                )
                .child(button("Cancel").id("cancel-compose").on_click(cx.listener(
                    |t: &mut Inbox, _, cx| {
                        t.compose.open = false;
                        cx.notify();
                    },
                ))),
        )
        .into_any()
    }
    fn hold_compose(&mut self, cx: &mut Cx<Self>) {
        if self.compose.text.chars().count() > 1000
            || self.compose.detail.chars().count() > 20000
            || self.compose.title.chars().count() > 200
        {
            self.setup_notice=Some("Use at most 200 characters for the title, 1,000 for the message, and 20,000 for details.".into());
            cx.notify();
            return;
        }
        let Some((agent, session)) = self.compose.target.clone() else {
            return;
        };
        let mut extra = BTreeMap::new();
        let settles = self
            .compose
            .editing
            .as_ref()
            .is_some_and(|(_, m)| m.settles);
        if !self.compose.detail.trim().is_empty() {
            extra.insert("detail".into(), json!(self.compose.detail));
        }
        let (key, start) = if let Some((key, message)) = self.compose.editing.clone() {
            extra.insert("replaces".into(), json!(message.seq));
            if !message.attachments.is_empty() {
                extra.insert(
                    "attachments".into(),
                    json!(message
                        .attachments
                        .iter()
                        .map(|a| json!({"keep":a.name}))
                        .collect::<Vec<_>>()),
                );
            }
            let answers = message
                .answers
                .iter()
                .filter(|a| a.ask_live)
                .map(|a| {
                    let mut answer = json!({"ask":a.ask,"declined":a.declined});
                    if !a.declined {
                        if !a.picks.is_empty() {
                            answer["picks"] = json!(a.picks);
                        }
                        if let Some(text) = &a.text {
                            answer["text"] = json!(text);
                        }
                    }
                    answer
                })
                .collect::<Vec<_>>();
            if !answers.is_empty() {
                extra.insert("answers".into(), json!(answers));
            }
            for (name, value) in [
                ("references", message.references),
                ("pull_requests", message.pull_requests),
                ("branches", message.branches),
                ("withdrawals", message.withdrawals),
            ] {
                if !value.is_empty() {
                    extra.insert(name.into(), json!(value));
                }
            }
            (key, false)
        } else {
            extra.insert("title".into(), json!(self.compose.title));
            (
                ThreadKey {
                    agent,
                    session,
                    number: 0,
                },
                true,
            )
        };
        let pending = Pending {
            write: Write {
                request_id: uuid::Uuid::new_v4().to_string(),
                extra,
                attachments: vec![],
                seen_through: self.seen(&key),
                answers: vec![],
                text: Some(self.compose.text.clone()),
                settles,
            },
            key,
            ask_id: None,
            start,
        };
        self.compose = Compose::default();
        if pending.write.extra.contains_key("replaces") {
            self.sending.hold(pending, "Your edit", cx, sending, Inbox::post);
        } else {
            self.send_or_hold(pending, cx);
        }
        cx.notify();
    }
    pub(super) fn restore_compose(&mut self, p: &Pending) -> bool {
        if !p.start && !p.write.extra.contains_key("replaces") {
            return false;
        }
        self.compose.open = true;
        self.compose.target = Some((p.key.agent.clone(), p.key.session.clone()));
        self.compose.title = p
            .write
            .extra
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .into();
        self.compose.text = p.write.text.clone().unwrap_or_default();
        self.compose.detail = p
            .write
            .extra
            .get("detail")
            .and_then(Value::as_str)
            .unwrap_or("")
            .into();
        if let Some(seq) = p.write.extra.get("replaces").and_then(Value::as_u64) {
            self.compose.editing = self
                .details
                .get(&p.key)
                .and_then(|d| d.messages.iter().find(|m| m.seq == seq))
                .cloned()
                .map(|m| (p.key.clone(), m));
        }
        true
    }
}
