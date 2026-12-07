//! Inbox layout: thread navigation, conversation and replies.
use super::*;

impl Inbox {
    pub(super) fn render_inbox(&mut self, view: &str, cx: &mut Cx<Self>) -> AnyElement {
        if self.server.is_empty()
            || self.signed_out
            || matches!(self.server_state, ServerState::Unsupported)
        {
            return v_flex()
                .size_full()
                .min_w(px(0.))
                .p_3()
                .gap_3()
                .overflow_y_scroll()
                .child(
                    empty_state("Connect your inbox")
                        .text("Bring your agents’ questions and replies into Pitwall.")
                        .action("Set up Agention", cx.listener(|_, _, _| settings::open())),
                )
                .children(
                    self.error
                        .clone()
                        .into_iter()
                        .map(|error| banner(Tone::Warn, error)),
                )
                .into_any();
        }
        if self.management.open {
            return self.render_management(cx);
        }
        let narrow = self.widths.get(view).is_some_and(|w| *w < 700.);
        let local = agents::list().unwrap_or_default();
        let visible = self
            .threads
            .iter()
            .filter(|thread| self.thread_visible(thread))
            .count();
        let mut left = v_flex()
            .id("threads")
            .w_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .gap_2()
            .p_2()
            .overflow_y_scroll()
            .when(narrow, |d| d.h(px(220.)))
            .when(!narrow, |d| d.h_full());
        let mut group = None;
        for thread in self
            .threads
            .iter()
            .filter(|thread| self.thread_visible(thread))
        {
            let key = thread.key.clone();
            let pair = (key.agent.clone(), key.session.clone());
            if group.as_ref() != Some(&pair) {
                let session = self.sessions.get(&pair);
                let state = session
                    .and_then(|s| s.status.as_ref())
                    .map(|s| s.title.as_deref().unwrap_or(&s.state))
                    .unwrap_or("");
                let label = local
                    .iter()
                    .find(|a| a.id == pair.1)
                    .map(|a| {
                        format!(
                            "{} · {}",
                            a.name,
                            a.project.rsplit(['/', '\\']).next().unwrap_or(&a.project)
                        )
                    })
                    .unwrap_or_else(|| format!("{} / {}", pair.0, pair.1));
                left = left.child(
                    v_flex()
                        .w_full()
                        .min_w(px(0.))
                        .gap_1()
                        .pt_2()
                        .child(text(label).font_semibold().min_w(px(0.)).w_full())
                        .children((!state.is_empty()).then(|| {
                            text(state.to_string())
                                .text_sm()
                                .text_color(Token::Text3)
                                .w_full()
                        })),
                );
                if let Some(version) = session
                    .and_then(|s| s.bridge_version.as_deref())
                    .filter(|v| *v != "current")
                {
                    left = left.child(
                        text(if version == "too_new" {
                            "Update the server to match this agent’s plugin."
                        } else {
                            "Update this agent’s Agention plugin to 0.9.0 and restart its session."
                        })
                        .text_sm()
                        .text_color(Token::Warn),
                    );
                }
                group = Some(pair);
            }
            let selected = self.selected.as_ref() == Some(&key);
            let pick_key = key.clone();
            let through = thread.last_seq;
            let entry = card()
                .id(key.id())
                .w_full()
                .min_w(px(0.))
                .when(selected, |c| {
                    c.bg(Token::Surface3).border_color(Token::Focus)
                })
                .child(
                    text(thread.title.clone())
                        .font_semibold()
                        .min_w(px(0.))
                        .w_full(),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .children((thread.open_asks.count > 0).then(|| {
                            badge(format!(
                                "{} {}",
                                thread.open_asks.count,
                                if thread.open_asks.count == 1 {
                                    "question"
                                } else {
                                    "questions"
                                }
                            ))
                            .tone(Tone::Warn)
                        }))
                        .child(
                            text(if thread.unread > 0 {
                                format!("{} unread", thread.unread)
                            } else {
                                "Up to date".into()
                            })
                            .text_sm()
                            .text_color(Token::Text3),
                        ),
                )
                .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                    t.selected = Some(key.clone());
                    t.disclosures.insert("inbox-thread-list".into(), false);
                    t.load_detail(key.clone(), false, cx);
                    cx.notify();
                }));
            if self.bulk.selecting {
                left = left.child(
                    h_flex()
                        .gap_2()
                        .child(
                            checkbox("Select")
                                .id(format!("select-thread-{}", thread.key.number))
                                .checked(self.bulk.selected.contains_key(&pick_key))
                                .on_change(cx.listener(move |t: &mut Inbox, on: &bool, cx| {
                                    if *on {
                                        t.bulk.selected.insert(pick_key.clone(), through);
                                    } else {
                                        t.bulk.selected.remove(&pick_key);
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(entry.flex_1()),
                );
            } else {
                left = left.child(entry);
            }
        }
        if visible == 0 {
            let filtered = !self.search.is_empty() || !matches!(self.filter.as_str(), "" | "inbox");
            if self.refreshing {
                left = left
                    .child(spinner())
                    .child(text("Loading threads…").text_sm().text_color(Token::Text3));
            } else if self.error.is_some() {
                left = left.child(
                    empty_state("Waiting for your inbox")
                        .text("Threads will appear when the connection is ready."),
                );
            } else if filtered {
                left = left.child(
                    empty_state("No matching threads")
                        .id("thread-list-empty")
                        .text("Try another search or inbox filter.")
                        .action(
                            "Clear filters",
                            cx.listener(|t: &mut Inbox, _, cx| {
                                t.search.clear();
                                t.filter.clear();
                                cx.notify();
                            }),
                        ),
                );
            } else {
                left = left.child(
                    empty_state("Your inbox is clear")
                        .id("thread-list-empty")
                        .text("New questions and replies will appear here."),
                );
            }
        }
        let mut right = v_flex()
            .id("thread")
            .w_full()
            .min_w(px(0.))
            .flex_shrink_0()
            .gap_4()
            .p_3();
        if let Some(key) = self.selected.clone() {
            if let Some(detail) = self.details.get(&key).cloned() {
                let read = key.clone();
                let unread = key.clone();
                let archive = key.clone();
                right = right.child(
                    v_flex()
                        .w_full()
                        .min_w(px(0.))
                        .gap_2()
                        .child(
                            text(detail.thread.title.clone())
                                .font_semibold()
                                .w_full()
                                .min_w(px(0.)),
                        )
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_2()
                                .child(button("Mark read").small().id("mark-read").on_click(
                                    cx.listener(move |t: &mut Inbox, _, cx| {
                                        t.mark(read.clone(), false, cx)
                                    }),
                                ))
                                .child(button("Mark unread").small().id("mark-unread").on_click(
                                    cx.listener(move |t: &mut Inbox, _, cx| {
                                        t.mark_unread(unread.clone(), cx)
                                    }),
                                ))
                                .child(
                                    button(if detail.thread.archived {
                                        "Archived"
                                    } else {
                                        "Archive"
                                    })
                                    .small()
                                    .id("archive")
                                    .disabled(
                                        detail.thread.archived || detail.thread.open_asks.count > 0,
                                    )
                                    .tooltip("Answer or decline open questions before archiving.")
                                    .on_click(cx.listener(
                                        move |t: &mut Inbox, _, cx| {
                                            t.mark(archive.clone(), true, cx)
                                        },
                                    )),
                                ),
                        ),
                );
                if detail.thread.settled_by.is_some() {
                    right = right.child(badge("Settled").tone(Tone::Good));
                }
                if !detail.participants.is_empty() {
                    right = right.child(
                        self.section("thread-participants", "Participants", false, cx)
                            .w_full()
                            .min_w(px(0.))
                            .children(detail.participants.iter().map(|participant| {
                                text(format!(
                                    "{} · {} · read through #{}",
                                    participant.actor.label(),
                                    participant.role,
                                    participant.read_through
                                ))
                                .text_sm()
                                .text_color(Token::Text3)
                                .w_full()
                            })),
                    );
                }
                for message in detail.messages.into_iter().filter(|m| m.live) {
                    let mut message_view = v_flex().w_full().min_w(px(0.)).gap_2();
                    let mut heading =
                        h_flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                text(message.author.label())
                                    .font_semibold()
                                    .flex_1()
                                    .min_w(px(0.)),
                            )
                            .children(message.method.as_ref().map(|method| {
                                text(method.clone()).text_sm().text_color(Token::Text3)
                            }));
                    if message.author.kind == "person" {
                        let edit_key = key.clone();
                        let edit_message = message.clone();
                        heading=heading.child(button("Edit").id(format!("edit-message-{}",message.seq)).small().tooltip("Only a message's author can save a replacement; the server verifies your key.").on_click(cx.listener(move|t:&mut Inbox,_,cx|t.edit_message(edit_key.clone(),edit_message.clone(),cx))));
                    }
                    message_view = message_view.child(heading);
                    if message.settles {
                        message_view =
                            message_view.child(badge("Settled this thread").tone(Tone::Good));
                    }
                    for answer in &message.answers {
                        let body = if answer.declined {
                            "Declined".into()
                        } else {
                            [
                                answer.labels.join(", "),
                                answer.text.clone().unwrap_or_default(),
                            ]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · ")
                        };
                        message_view = message_view.child(
                            text(format!("{}: {body}", answer.question))
                                .text_sm()
                                .text_color(Token::Text2),
                        );
                    }
                    for attachment in &message.attachments {
                        let label = format!(
                            "{} · {} bytes{}",
                            attachment.mime,
                            attachment.size,
                            if attachment.missing {
                                " · unavailable"
                            } else {
                                ""
                            }
                        );
                        let url = format!("{}/t/{}", self.server, key.number);
                        let preview_key = key.clone();
                        let save_key = key.clone();
                        let preview_name = attachment.name.clone();
                        let save_name = attachment.name.clone();
                        let preview_view = view.to_string();
                        let save_view = view.to_string();
                        let seq = message.seq;
                        message_view = message_view.child(
                            v_flex()
                                .w_full()
                                .min_w(px(0.))
                                .gap_1()
                                .child(
                                    text(attachment.name.clone())
                                        .font_semibold()
                                        .w_full()
                                        .min_w(px(0.)),
                                )
                                .child(
                                    text(label)
                                        .text_sm()
                                        .text_color(Token::Text3)
                                        .w_full()
                                        .min_w(px(0.)),
                                )
                                .child(
                                    h_flex()
                                        .flex_wrap()
                                        .gap_2()
                                        .child(
                                            button("Open web")
                                                .small()
                                                .disabled(attachment.missing)
                                                .on_click(cx.listener(
                                                    move |t: &mut Inbox, _, cx| {
                                                        t.open_web(url.clone());
                                                        cx.notify();
                                                    },
                                                )),
                                        )
                                        .child(
                                            button("Preview")
                                                .id(format!(
                                                    "preview-file-{seq}-{}",
                                                    attachment.name
                                                ))
                                                .small()
                                                .disabled(attachment.missing)
                                                .on_click(cx.listener(
                                                    move |t: &mut Inbox, _, cx| {
                                                        t.fetch_attachment(
                                                            preview_view.clone(),
                                                            preview_key.clone(),
                                                            seq,
                                                            preview_name.clone(),
                                                            false,
                                                            cx,
                                                        )
                                                    },
                                                )),
                                        )
                                        .child(
                                            button("Save to project")
                                                .id(format!("save-file-{seq}-{}", attachment.name))
                                                .small()
                                                .disabled(attachment.missing)
                                                .on_click(cx.listener(
                                                    move |t: &mut Inbox, _, cx| {
                                                        t.fetch_attachment(
                                                            save_view.clone(),
                                                            save_key.clone(),
                                                            seq,
                                                            save_name.clone(),
                                                            true,
                                                            cx,
                                                        )
                                                    },
                                                )),
                                        ),
                                ),
                        );
                    }
                    if !message.text.is_empty() {
                        message_view = message_view.child(markdown(message.text));
                    }
                    if !message.detail.is_empty() {
                        message_view = message_view.child(
                            self.section(
                                &format!("message-detail-{}-{}", key.number, message.seq),
                                "Details",
                                false,
                                cx,
                            )
                            .child(markdown(message.detail)),
                        );
                    }
                    for ask in message.asks {
                        if !ask.open {
                            let result = ask
                                .answer
                                .map(|a| {
                                    if a.declined {
                                        "Declined".into()
                                    } else {
                                        [a.labels.join(", "), a.text.unwrap_or_default()]
                                            .into_iter()
                                            .filter(|s| !s.is_empty())
                                            .collect::<Vec<_>>()
                                            .join(" · ")
                                    }
                                })
                                .or_else(|| {
                                    ask.withdrawal.map(|w| format!("Withdrawn: {}", w.reason))
                                })
                                .unwrap_or_else(|| "Closed".into());
                            message_view = message_view.child(
                                text(format!("{} — {result}", ask.question))
                                    .text_sm()
                                    .text_color(Token::Text2),
                            );
                            continue;
                        }
                        let id = key.ask_id(ask.number);
                        let held = self.pending_ask(&id);
                        let queued = self.sending.held().iter().find(|h| h.item.ask_id.as_deref() == Some(&id)).map(|h| (h.id, h.left));
                        let posting = self.posting.values().any(|p| p.ask_id.as_deref() == Some(&id));
                        let mut card = v_flex()
                            .id(format!("ask-{}", ask.number))
                            .w_full()
                            .min_w(px(0.))
                            .gap_3()
                            .p_3()
                            .bg(Token::Surface3)
                            .rounded_md()
                            .child(badge("Needs your answer").tone(Tone::Warn))
                            .child(text(ask.question).font_semibold().w_full().min_w(px(0.)));
                        for (i, suggestion) in ask.suggestions.iter().enumerate() {
                            let id = id.clone();
                            let multiple = ask.multiple;
                            let on = self.picks.get(&id).is_some_and(|p| p.contains(&(i as u32)));
                            card = card.child(
                                v_flex()
                                    .w_full()
                                    .min_w(px(0.))
                                    .gap_1()
                                    .child(
                                        button(suggestion.label.clone())
                                            .id(format!("pick-{i}"))
                                            .w_full()
                                            .min_w(px(0.))
                                            .tooltip(suggestion.description.clone())
                                            .disabled(held)
                                            .when(on, |b| b.primary())
                                            .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                                let picks = t.picks.entry(id.clone()).or_default();
                                                if picks.contains(&(i as u32)) {
                                                    picks.retain(|v| *v != i as u32);
                                                } else {
                                                    if !multiple {
                                                        picks.clear();
                                                    }
                                                    picks.push(i as u32);
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .children((!suggestion.description.is_empty()).then(|| {
                                        text(suggestion.description.clone())
                                            .text_sm()
                                            .text_color(Token::Text2)
                                            .w_full()
                                            .min_w(px(0.))
                                    })),
                            );
                        }
                        let draft_id = id.clone();
                        let send_key = key.clone();
                        let decline_key = key.clone();
                        let number = ask.number;
                        let can_send = self.picks.get(&id).is_some_and(|p| !p.is_empty())
                            || self.drafts.get(&id).is_some_and(|s| !s.trim().is_empty());
                        card = card
                            .child(
                                input(format!("answer-{}", ask.number))
                                    .disabled(held)
                                    .placeholder("Your own words")
                                    .value(self.drafts.get(&id).cloned().unwrap_or_default())
                                    .on_change(cx.listener(move |t: &mut Inbox, v: &str, cx| {
                                        t.drafts.insert(draft_id.clone(), v.to_string());
                                        cx.notify();
                                    })),
                            )
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        button(if queued.is_some() { "Waiting to send…" } else if posting { "Sending…" } else if held { "Not sent" } else { "Send answer" })
                                            .id("send-answer")
                                            .primary()
                                            .disabled(held || !can_send)
                                            .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                                let id = send_key.ask_id(number);
                                                t.hold_answer(
                                                    send_key.clone(),
                                                    Answer {
                                                        ask: number,
                                                        declined: false,
                                                        picks: t
                                                            .picks
                                                            .get(&id)
                                                            .cloned()
                                                            .unwrap_or_default(),
                                                        text: t
                                                            .drafts
                                                            .get(&id)
                                                            .filter(|s| !s.trim().is_empty())
                                                            .cloned(),
                                                    },
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        button("Decline").id("decline").disabled(held).on_click(
                                            cx.listener(move |t: &mut Inbox, _, cx| {
                                                t.hold_answer(
                                                    decline_key.clone(),
                                                    Answer {
                                                        ask: number,
                                                        declined: true,
                                                        picks: vec![],
                                                        text: None,
                                                    },
                                                    cx,
                                                )
                                            }),
                                        ),
                                    ),
                            );
                        if let Some((send_id, seconds)) = queued {
                            card = card.child(v_flex().id("answer-send-status").w_full().min_w(px(0.)).gap_2()
                                .child(text(format!("Sending in {seconds} s. You can undo or send now.")).text_sm().text_color(Token::Text2).w_full().min_w(px(0.)))
                                .child(h_flex().flex_wrap().gap_2()
                                    .child(button("Send now").id("send-answer-now").primary().on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                        if let Some(pending) = t.sending.send_now(send_id, cx) { t.post(pending, cx); t.publish(); }
                                        cx.notify();
                                    })))
                                    .child(button("Undo").id("undo-answer").on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                        if let Some(pending) = t.sending.undo(send_id, cx) { t.restore_draft(&pending); t.publish(); }
                                        cx.notify();
                                    })))));
                        } else if posting {
                            card = card.child(h_flex().id("answer-send-status").gap_2().child(spinner()).child(text("Sending your answer…").text_sm()));
                        }
                        message_view = message_view.child(card);
                    }
                    right = right.child(
                        card()
                            .id(format!("message-{}", message.seq))
                            .w_full()
                            .min_w(px(0.))
                            .child(message_view),
                    );
                }
                let id = format!("{}:reply", key.id());
                let draft_id = id.clone();
                let reply_key = key.clone();
                let settle_key = key.clone();
                let web_thread = format!("{}/t/{}", self.server, key.number);
                right = right.child(
                    card()
                        .id("reply-composer")
                        .w_full()
                        .min_w(px(0.))
                        .title("Reply")
                        .child(
                            v_flex()
                                .w_full()
                                .min_w(px(0.))
                                .gap_3()
                                .child(
                                    input("reply")
                                        .multiline()
                                        .rows(3)
                                        .placeholder("Reply to this thread")
                                        .value(self.drafts.get(&id).cloned().unwrap_or_default())
                                        .on_change(cx.listener(
                                            move |t: &mut Inbox, v: &str, cx| {
                                                t.drafts.insert(draft_id.clone(), v.to_string());
                                                cx.notify();
                                            },
                                        )),
                                )
                                .child(
                                    h_flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            checkbox("Settle with this reply")
                                                .id("settle-reply")
                                                .checked(
                                                    self.settle_reply
                                                        .get(&key)
                                                        .copied()
                                                        .unwrap_or(false),
                                                )
                                                .disabled(detail.thread.open_asks.count > 0)
                                                .on_change(cx.listener(
                                                    move |t: &mut Inbox, on: &bool, cx| {
                                                        t.settle_reply
                                                            .insert(settle_key.clone(), *on);
                                                        cx.notify();
                                                    },
                                                )),
                                        )
                                        .child(
                                            button("Send reply")
                                                .id("send-reply")
                                                .primary()
                                                .disabled(
                                                    self.drafts
                                                        .get(&id)
                                                        .is_none_or(|s| s.trim().is_empty()),
                                                )
                                                .on_click(cx.listener(
                                                    move |t: &mut Inbox, _, cx| {
                                                        t.hold_reply(reply_key.clone(), cx)
                                                    },
                                                )),
                                        ),
                                )
                                .child(
                                    self.section("thread-files", "Attachments", false, cx)
                                        .child(self.render_files(view, &key, cx)),
                                )
                                .child(
                                    button("Web drafts and dictation")
                                        .id("web-thread-tools")
                                        .small()
                                        .link()
                                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                            t.open_web(web_thread.clone());
                                            cx.notify();
                                        })),
                                ),
                        ),
                );
            } else {
                right = right.child(spinner());
            }
        } else {
            right = right.child(
                empty_state("Choose a thread")
                    .text("Questions and replies from your agents appear here."),
            );
        }
        let right = v_flex()
            .when(!narrow, |d| d.h_full())
            .min_w(px(0.))
            .min_h(px(0.))
            .flex_1()
            .overflow_y_scroll()
            .child(right);
        let mut body = v_flex()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .child(
                h_flex()
                    .id("inbox-toolbar")
                    .w_full()
                    .min_w(px(0.))
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .p_2()
                    .border_b_1()
                    .border_color(Token::Line)
                    .child(
                        button("New thread")
                            .id("new-thread")
                            .small()
                            .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                                t.compose = Compose::default();
                                t.compose.open = true;
                                t.compose.target = t
                                    .selected
                                    .as_ref()
                                    .map(|k| (k.agent.clone(), k.session.clone()))
                                    .or_else(|| t.sessions.keys().next().cloned());
                                cx.notify();
                            })),
                    )
                    .child(div().flex_1())
                    .children((self.attention.unread_threads > 0).then(|| {
                        badge(format!("{} unread", self.attention.unread_threads)).tone(Tone::Warn)
                    }))
                    .child(
                        icon_button(Icon::Browser, "Open Agention web")
                            .id("open-full-inbox")
                            .small()
                            .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                                t.open_web(t.server.clone());
                                cx.notify();
                            })),
                    )
                    .child(
                        icon_button(Icon::Gear, "Agention settings")
                            .id("inbox-settings")
                            .small()
                            .on_click(cx.listener(|_: &mut Inbox, _, _| settings::open())),
                    ),
            )
            .child(self.pending_sends(cx));
        if self.attention.pending_registrations > 0 || self.attention.refused_bridges > 0 {
            body = body.child(
                button(format!(
                    "{} agent connections need approval · {} plugins need updating",
                    self.attention.pending_registrations, self.attention.refused_bridges
                ))
                .id("agent-attention")
                .small()
                .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                    t.open_management("registrations", cx);
                })),
            );
        }
        if let Some(notice) = &self.setup_notice {
            body = body.child(banner(Tone::Warn, notice.clone()));
        }
        if let Some(error) = &self.error {
            body = body.child(banner(
                if self.signed_out {
                    Tone::Warn
                } else {
                    Tone::Bad
                },
                error.clone(),
            ));
        }
        body = body.child(self.render_connection_help(cx));
        if !self.failed.is_empty() && !self.signed_out {
            body = body.child(
                banner(
                    Tone::Warn,
                    "Your message was not confirmed. Retry keeps its original request ID.",
                )
                .id("failed-sends")
                .action(
                    "Retry",
                    cx.listener(|t: &mut Inbox, _, cx| {
                        let failed = std::mem::take(&mut t.failed);
                        for p in failed {
                            t.post(p, cx);
                        }
                    }),
                ),
            );
        }
        body = body.child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .p_2()
                .w_full()
                .min_w(px(0.))
                .child(
                    search_field("search")
                        .placeholder("Search threads or agents")
                        .value(self.search.clone())
                        .min_w(px(0.))
                        .when(narrow, |field| field.w_full())
                        .when(!narrow, |field| field.flex_1())
                        .on_change(cx.listener(|t: &mut Inbox, value: &str, cx| {
                            t.search = value.to_string();
                            t.disclosures.insert("inbox-thread-list".into(), true);
                            cx.notify();
                        })),
                )
                .child(
                    select(
                        "inbox-filter",
                        [
                            choice("inbox", "Inbox"),
                            choice("asks", "Needs answer"),
                            choice("unread", "Unread"),
                            choice("settled", "Settled"),
                            choice("archived", "Archived"),
                        ],
                    )
                    .selected(if self.filter.is_empty() {
                        "inbox"
                    } else {
                        &self.filter
                    })
                    .when(narrow, |field| field.w_full())
                    .when(!narrow, |field| field.w(px(145.)))
                    .on_select(cx.listener(
                        |t: &mut Inbox, value: &str, cx| {
                            t.filter = value.to_string();
                            t.disclosures.insert("inbox-thread-list".into(), true);
                            cx.notify();
                        },
                    )),
                ),
        );
        body = body
            .child(self.render_compose(cx))
            .child(self.render_advanced(cx));
        if narrow {
            body.child(
                v_flex()
                    .flex_1()
                    .w_full()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .child(
                        self.section("inbox-thread-list", "Threads", self.selected.is_none(), cx)
                            .detail(format!("{visible}"))
                            .w_full()
                            .min_w(px(0.))
                            .child(left),
                    )
                    .child(right),
            )
            .into_any()
        } else {
            body.child(
                h_split()
                    .id("inbox-panes")
                    .initial(0.32)
                    .min_sizes(190., 320.)
                    .flex_1()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .first(left)
                    .second(right),
            )
            .into_any()
        }
    }
}
