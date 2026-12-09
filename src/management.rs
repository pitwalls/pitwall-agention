//! Focused connection management for operator API-key workflows.
use super::*;
use serde_json::{json, Value};
#[derive(Default)]
pub(super) struct Management {
    pub open: bool,
    pub tab: String,
    pub groups: Vec<Value>,
    pub loaded: bool,
    pub busy: bool,
    pub notice: Option<String>,
    pub name: String,
    pub rename: BTreeMap<u64, String>,
    pub target: Option<(String, String)>,
    pub updates: Vec<Value>,
    pub read_through: u64,
    pub before: Option<u64>,
    pub session_page: usize,
    pub session_filter: String,
    pub loaded_through: u64,
}
impl Inbox {
    pub(super) fn open_management(&mut self, tab: &str, cx: &mut Cx<Self>) {
        self.management.open = true;
        self.management.tab = tab.into();
        if tab == "registrations" {
            self.advanced_fetch("/api/registrations?limit=100".into(), None, cx);
            if !self.management.loaded {
                self.management_fetch("/api/groups-and-tags".into(), None, cx);
            }
        } else {
            self.management_fetch("/api/groups-and-tags".into(), None, cx);
        }
        cx.notify();
    }
    fn management_fetch(&mut self, path: String, body: Option<Value>, cx: &mut Cx<Self>) {
        if self.management.busy {
            return;
        }
        self.management.busy = true;
        self.management.notice = None;
        let writing = body.is_some();
        let generation = self.generation;
        let req = if let Some(body) = body {
            net::Request::post(format!("{}{path}", self.server))
                .bearer("apiKey")
                .header("Agention-API", "10")
                .json(&body)
        } else {
            self.request(&path)
        };
        let result=cx.fetch(req,move|t,r,cx|{
            if generation!=t.generation{return;}
            t.management.busy=false;
            match r {
                Ok(r)if r.ok()=>{
                    if let Ok(value)=r.json::<Value>(){
                        if let Some(groups)=value["groups"].as_array(){t.management.groups=groups.clone();t.management.loaded=true;}
                        if let Some(updates)=value["updates"].as_array(){
                            if path.contains("before="){t.management.updates.extend(updates.clone());}else{t.management.updates=updates.clone();}
                            t.management.before=if updates.len()==50{updates.iter().filter_map(|u|u["seq"].as_u64()).min().filter(|n|*n>0)}else{None};
                            t.management.loaded_through=t.management.loaded_through.max(updates.iter().filter_map(|u|u["seq"].as_u64()).max().unwrap_or(0));
                            if t.management.updates.len()>200{let extra=t.management.updates.len()-200;t.management.updates.drain(..extra);}
                            t.management.read_through=value["read_through"].as_u64().unwrap_or(0);
                        }else if let Some(through)=value["read_through"].as_u64(){t.management.read_through=through;}
                    }
                    t.management.notice=Some(if writing{"Saved."}else{"Loaded."}.into());
                    if writing{
                        if path=="/api/groups"{t.management.name.clear();}
                        t.load_sessions(None,cx);
                        if path.starts_with("/api/groups")||path.ends_with("/group"){t.management_fetch("/api/groups-and-tags".into(),None,cx);}
                    }
                }
                Ok(r)if r.status==401=>{let _=t.response(Ok(r),cx);}
                Ok(r)=>{t.management.notice=Some(match r.status{
                    404=>"This operation needs sessions:read to load connections and sessions:write to organize them. Check the key scopes or refresh if the item was removed.",
                    400|409=>"The connection list changed or these values were refused. Refresh and review before trying again; no change was retried.",
                    _=>"The server could not complete this action. Your existing data is kept; retry explicitly."
                }.into());}
                Err(_)=>t.management.notice=Some("Could not reach the server. Check network access and retry.".into()),
            }
            cx.notify();
        });
        if result.is_err() {
            self.management.busy = false;
            self.management.notice = Some("Allow network access to manage connections.".into());
        }
        cx.notify();
    }
    pub(super) fn render_management(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let tab = if self.management.tab.is_empty() {
            "sessions".to_string()
        } else {
            self.management.tab.clone()
        };
        let mut page = v_flex()
            .size_full()
            .gap_3()
            .p_3()
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        button("Back to inbox")
                            .id("back-to-inbox")
                            .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                                t.management.open = false;
                                cx.notify();
                            })),
                    )
                    .child(text("Agent connections").font_semibold().flex_1())
                    .child(
                        button("Open Sessions in Pitwall")
                            .id("web-sessions")
                            .small()
                            .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                                t.open_web(format!("{}/sessions", t.server));
                                cx.notify();
                            })),
                    ),
            )
            .child(h_flex().flex_wrap().gap_2().children([("sessions","Sessions"),("groups","Groups"),("registrations","Registrations")].into_iter().map(|(key,label)|button(label).id(format!("management-{key}")).when(tab==key,|b|b.primary()).disabled(self.management.busy||self.advanced.busy).on_click(cx.listener(move|t:&mut Inbox,_,cx|t.open_management(key,cx))))));
        page = page.child(self.pending_sends(cx)).children(
            self.management
                .notice
                .clone()
                .into_iter()
                .chain(self.setup_notice.clone())
                .map(|n| banner(Tone::Info, n)),
        );
        let content = match tab.as_str() {
            "groups" => self.render_groups(cx),
            "registrations" => self.render_registrations(cx),
            _ => self.render_sessions(cx),
        };
        page.child(
            v_flex().flex_1().min_h(px(0.)).overflow_y_scroll().child(
                v_flex()
                    .w_full()
                    .flex_shrink_0()
                    .gap_3()
                    .child(content)
                    .children(
                        self.advanced
                            .notice
                            .clone()
                            .into_iter()
                            .map(|n| banner(Tone::Info, n)),
                    ),
            ),
        )
        .into_any()
    }
    fn render_groups(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let busy = self.management.busy;
        let mut p=v_flex().gap_3().child(text("Organize sessions into groups. Changes need sessions:write; removing a group leaves its sessions ungrouped.").text_sm())
            .child(h_flex().gap_2().child(input("group-name").placeholder("New group name").value(self.management.name.clone()).flex_1().on_change(cx.listener(|t:&mut Inbox,v:&str,cx|{t.management.name=v.into();cx.notify();})))
                .child(button("Create group").id("create-group").disabled(busy||self.management.name.trim().is_empty()).on_click(cx.listener(|t:&mut Inbox,_,cx|t.management_fetch("/api/groups".into(),Some(json!({"name":t.management.name})),cx)))))
            .child(button("Refresh groups").id("load-groups").disabled(busy).on_click(cx.listener(|t:&mut Inbox,_,cx|t.management_fetch("/api/groups-and-tags".into(),None,cx))));
        let groups = self.management.groups.clone();
        for (index, g) in groups.iter().enumerate() {
            let id = g["id"].as_u64().unwrap_or(0);
            let name = g["name"].as_str().unwrap_or("Group").to_string();
            let mut row = v_flex()
                .gap_2()
                .p_3()
                .bg(Token::Surface2)
                .rounded_md()
                .child(
                    text(format!(
                        "{name} · {} sessions",
                        g["sessions"].as_u64().unwrap_or(0)
                    ))
                    .font_semibold(),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            input(format!("rename-group-{id}"))
                                .placeholder("Group name")
                                .value(self.management.rename.get(&id).cloned().unwrap_or(name))
                                .on_change(cx.listener(move |t: &mut Inbox, v: &str, cx| {
                                    t.management.rename.insert(id, v.into());
                                    cx.notify();
                                })),
                        )
                        .child(
                            button("Rename")
                                .id(format!("save-group-{id}"))
                                .disabled(busy)
                                .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                    let name = t
                                        .management
                                        .rename
                                        .get(&id)
                                        .cloned()
                                        .or_else(|| {
                                            t.management
                                                .groups
                                                .iter()
                                                .find(|g| g["id"] == id)
                                                .and_then(|g| g["name"].as_str())
                                                .map(str::to_string)
                                        })
                                        .unwrap_or_default();
                                    t.management_fetch(
                                        format!("/api/groups/{id}/name"),
                                        Some(json!({"name":name})),
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            select(
                                format!("group-color-{id}"),
                                [
                                    choice("gray", "Gray"),
                                    choice("red", "Red"),
                                    choice("orange", "Orange"),
                                    choice("yellow", "Yellow"),
                                    choice("green", "Green"),
                                    choice("teal", "Teal"),
                                    choice("blue", "Blue"),
                                    choice("purple", "Purple"),
                                ],
                            )
                            .selected(g["color"].as_str().unwrap_or("gray"))
                            .on_select(cx.listener(
                                move |t: &mut Inbox, v: &str, cx| {
                                    t.management_fetch(
                                        format!("/api/groups/{id}/color"),
                                        Some(json!({"color":v})),
                                        cx,
                                    )
                                },
                            )),
                        ),
                );
            let mut actions = h_flex().flex_wrap().gap_2();
            for (up, label) in [(true, "Move up"), (false, "Move down")] {
                let disabled = busy
                    || !self.management.loaded
                    || (up && index == 0)
                    || (!up && index + 1 == groups.len());
                actions = actions.child(
                    button(label)
                        .id(format!("{}-group-{id}", if up { "up" } else { "down" }))
                        .disabled(disabled)
                        .on_click(
                            cx.listener(move |t: &mut Inbox, _, cx| t.move_group(id, up, cx)),
                        ),
                );
            }
            actions = actions.child(
                button("Remove group; ungroup its sessions")
                    .id(format!("remove-group-{id}"))
                    .disabled(busy)
                    .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                        t.management_fetch(format!("/api/groups/{id}/remove"), Some(json!({})), cx)
                    })),
            );
            row = row.child(actions);
            p = p.child(row);
        }
        p.into_any()
    }
    fn move_group(&mut self, id: u64, up: bool, cx: &mut Cx<Self>) {
        if !self.management.loaded {
            return;
        }
        let mut groups = self
            .management
            .groups
            .iter()
            .filter_map(|g| g["id"].as_u64())
            .collect::<Vec<_>>();
        let Some(at) = groups.iter().position(|g| *g == id) else {
            return;
        };
        let other = if up {
            at.checked_sub(1)
        } else {
            at.checked_add(1).filter(|i| *i < groups.len())
        };
        let Some(other) = other else {
            return;
        };
        groups.swap(at, other);
        self.management_fetch(
            "/api/groups/order".into(),
            Some(json!({"groups":groups})),
            cx,
        );
    }
    fn render_sessions(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let mut p =
            v_flex()
                .gap_3()
                .child(
                    button("Refresh sessions")
                        .id("refresh-sessions")
                        .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                            t.load_sessions(None, cx);
                            cx.notify();
                        })),
                );
        let local = agents::list().unwrap_or_default();
        p = p.child(
            search_field("session-search")
                .placeholder("Find a session or agent")
                .value(self.management.session_filter.clone())
                .on_change(cx.listener(|t: &mut Inbox, v: &str, cx| {
                    t.management.session_filter = v.into();
                    t.management.session_page = 0;
                    cx.notify();
                })),
        );
        let needle = self.management.session_filter.to_lowercase();
        let sessions = self
            .sessions
            .iter()
            .filter(|((a, s), item)| {
                format!(
                    "{a} {s} {} {}",
                    item.status
                        .as_ref()
                        .and_then(|v| v.title.as_deref())
                        .unwrap_or(""),
                    local
                        .iter()
                        .find(|agent| agent.id == *s)
                        .map(|a| a.name.as_str())
                        .unwrap_or("")
                )
                .to_lowercase()
                .contains(&needle)
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect::<Vec<_>>();
        let page = self
            .management
            .session_page
            .min(sessions.len().saturating_sub(1) / 20);
        let count = sessions.len();
        p = p.child(
            h_flex()
                .gap_2()
                .child(
                    text(format!(
                        "{} sessions · page {} of {}",
                        count,
                        page + 1,
                        count.div_ceil(20).max(1)
                    ))
                    .flex_1(),
                )
                .child(
                    button("Previous sessions")
                        .id("previous-sessions")
                        .disabled(page == 0)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                            t.management.session_page = page.saturating_sub(1);
                            cx.notify();
                        })),
                )
                .child(
                    button("Next sessions")
                        .id("next-sessions")
                        .disabled((page + 1) * 20 >= count)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                            t.management.session_page = page + 1;
                            cx.notify();
                        })),
                ),
        );
        for ((agent, name), session) in sessions.into_iter().skip(page * 20).take(20) {
            let target = (agent.clone(), name.clone());
            let log_target = target.clone();
            let group = session
                .group
                .as_ref()
                .and_then(|g| g["id"].as_u64())
                .map(|g| g.to_string())
                .unwrap_or_else(|| "none".into());
            let mut groups = vec![choice("none", "No group")];
            groups.extend(self.management.groups.iter().filter_map(|g| {
                Some(choice(
                    g["id"].as_u64()?.to_string(),
                    g["name"].as_str()?.to_string(),
                ))
            }));
            let mut card = v_flex()
                .gap_2()
                .p_3()
                .bg(Token::Surface2)
                .rounded_md()
                .child(h_flex().items_center().gap_2().min_w(px(0.))
                .child(identity::session_logo(&agent, &name, &local))
                .child(
                    text(
                        local
                            .iter()
                            .find(|a| a.id == name)
                            .map(|a| {
                                format!(
                                    "{} · {}",
                                    a.name,
                                    a.project.rsplit(['/', '\\']).next().unwrap_or(&a.project)
                                )
                            })
                            .unwrap_or_else(|| format!("{agent} / {name}")),
                    )
                    .font_semibold().min_w(px(0.)).flex_1(),
                ));
            if let Some(presence) = &session.presence {
                if presence["quiet"] == true {
                    card = card.child(badge("Quiet").tone(Tone::Warn));
                }
            }
            card = card.child(
                text(format!("{agent} / {name}"))
                    .text_sm()
                    .text_color(Token::Text3),
            );
            if let Some(status) = &session.status {
                card = card
                    .child(text(format!(
                        "{}{}",
                        status.title.as_deref().unwrap_or(&status.state),
                        status
                            .percent
                            .filter(|n| (0..=100).contains(n))
                            .map(|n| format!(" · {n}%"))
                            .unwrap_or_default()
                    )))
                    .children(
                        status
                            .goal
                            .clone()
                            .into_iter()
                            .chain(status.note.clone())
                            .map(|s| text(s).text_sm()),
                    );
            }
            card = card
                .child(
                    text(format!(
                        "Tags: {} · {} unread updates",
                        session.tags.join(", "),
                        session.unread_updates
                    ))
                    .text_sm(),
                )
                .child(
                    select(format!("session-group-{agent}-{name}"), groups)
                        .selected(group)
                        .disabled(self.management.busy || !self.management.loaded)
                        .on_select(cx.listener(move |t: &mut Inbox, v: &str, cx| {
                            let group = if v == "none" {
                                Value::Null
                            } else {
                                match v.parse::<u64>() {
                                    Ok(id) => json!(id),
                                    Err(_) => return,
                                }
                            };
                            t.management_fetch(
                                format!("/api/s/{}/{}/group", encode(&target.0), encode(&target.1)),
                                Some(json!({"group":group})),
                                cx,
                            );
                        })),
                )
                .child(
                    button("Read session log")
                        .id(format!("log-{agent}-{name}"))
                        .disabled(self.management.busy)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                            if t.management.busy {
                                return;
                            }
                            t.management.target = Some(log_target.clone());
                            t.management.updates.clear();
                            t.management.loaded_through = 0;
                            t.management_fetch(
                                format!(
                                    "/api/s/{}/{}/updates?limit=50",
                                    encode(&log_target.0),
                                    encode(&log_target.1)
                                ),
                                None,
                                cx,
                            );
                        })),
                );
            p = p.child(card);
        }
        if let Some((agent, session)) = self.management.target.clone() {
            p = p
                .child(divider())
                .child(text(format!("Session log · {agent}/{session}")).font_semibold());
            for u in &self.management.updates {
                let n = u["seq"].as_u64().unwrap_or(0);
                p = p
                    .child(text(format!(
                        "#{} · {} · {}{}",
                        n,
                        u["state"].as_str().unwrap_or(""),
                        u["note"]
                            .as_str()
                            .or_else(|| u["title"].as_str())
                            .unwrap_or(""),
                        if n > self.management.read_through {
                            " · unread"
                        } else {
                            ""
                        }
                    )))
                    .children(u["goal"].as_str().map(|g| text(g.to_string()).text_sm()));
            }
            let through =
                (!self.management.updates.is_empty()).then_some(self.management.loaded_through);
            if let Some(through) = through {
                let a = agent.clone();
                let s = session.clone();
                p = p.child(
                    button("Mark loaded updates read")
                        .id("read-updates")
                        .disabled(self.management.busy)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                            t.management_fetch(
                                format!("/api/s/{}/{}/updates/read", encode(&a), encode(&s)),
                                Some(json!({"through":through})),
                                cx,
                            )
                        })),
                );
            }
            if let Some(before) = self.management.before {
                p = p.child(
                    button("Older updates")
                        .id("older-updates")
                        .disabled(self.management.busy)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                            t.management_fetch(
                                format!(
                                    "/api/s/{}/{}/updates?limit=50&before={before}",
                                    encode(&agent),
                                    encode(&session)
                                ),
                                None,
                                cx,
                            )
                        })),
                );
            }
        }
        p.into_any()
    }
}
