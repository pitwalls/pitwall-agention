//! Optional API-key workflows; kept outside the initial connection form.
use super::*;
use serde_json::{json, Value};

#[derive(Default)]
pub(super) struct Advanced {
    pub open: bool,
    pub query: BTreeMap<String, String>,
    pub views: Vec<Value>,
    pub registrations: Vec<Value>,
    pub registrations_next: Option<String>,
    pub tags: Vec<Value>,
    pub fields: BTreeMap<String, String>,
    pub confirm_history: bool,
    pub notice: Option<String>,
    pub busy: bool,
    pub preview: Option<String>,
    pub image_preview: Option<String>,
    pub registration_agents:BTreeMap<u64,String>,
    pub registration_sessions:BTreeMap<u64,String>,
    pub registration_groups:BTreeMap<u64,String>,
    pub registration_tags:BTreeMap<u64,String>,
}
impl Inbox {
    pub(super) fn advanced_query(&self) -> String {
        let mut query = self.advanced.query.clone();
        query
            .entry("group".into())
            .or_insert_with(|| "agent".into());
        query
            .entry("include_archived".into())
            .or_insert_with(|| "true".into());
        query
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .flat_map(|(k, v)| {
                let values = if matches!(
                    k.as_str(),
                    "agent"
                        | "session"
                        | "topic"
                        | "session_group"
                        | "tag"
                        | "priority"
                        | "pull_request"
                        | "branch"
                ) {
                    v.split(',').map(str::trim).collect::<Vec<_>>()
                } else {
                    vec![v.as_str()]
                };
                values
                    .into_iter()
                    .filter(|v| !v.is_empty())
                    .map(move |v| format!("&{}={}", encode(k), encode(v)))
            })
            .collect()
    }
    pub(super) fn current_view(&self) -> Value {
        let mut view = serde_json::Map::new();
        for (k, v) in &self.advanced.query {
            if v.is_empty() {
                continue;
            }
            let value = if matches!(
                k.as_str(),
                "tag" | "priority" | "pull_request" | "branch" | "agent" | "session" | "topic"
            ) {
                json!(v.split(',').map(str::trim).collect::<Vec<_>>())
            } else if k == "session_group" {
                Value::Array(
                    v.split(',')
                        .map(str::trim)
                        .map(|s| s.parse::<u64>().map_or_else(|_| json!(s), |n| json!(n)))
                        .collect(),
                )
            } else if matches!(
                k.as_str(),
                "overdue" | "unread" | "include_archived" | "reverse"
            ) {
                json!(v == "true")
            } else {
                json!(v)
            };
            view.insert(k.clone(), value);
        }
        Value::Object(view)
    }
    pub(super) fn advanced_fetch(&mut self, path: String, body: Option<Value>, cx: &mut Cx<Self>) {
        if self.advanced.busy {
            return;
        }
        self.advanced.busy = true;
        self.advanced.notice = None;
        let generation = self.generation;
        let writing = body.is_some();
        let req = if let Some(body) = body {
            net::Request::post(format!("{}{path}", self.server))
                .bearer("apiKey")
                .header("Agention-API", "10")
                .json(&body)
        } else {
            self.request(&path)
        };
        let result=cx.fetch(req,move|t,r,cx|{
            if t.generation!=generation{return;}
            t.advanced.busy=false;
            match r {
                Ok(r) if r.ok()=> {
                    if let Ok(v)=r.json::<Value>() {
                        if let Some(id)=v["registration"]["id"].as_u64(){if let Some(row)=t.advanced.registrations.iter_mut().find(|r|r["id"]==id){*row=v["registration"].clone();}}
                        if let Some(rows)=v["registrations"].as_array(){if path.contains("cursor="){t.advanced.registrations.extend(rows.clone());}else{t.advanced.registrations=rows.clone();}t.advanced.registrations_next=v["next"].as_str().map(str::to_string);}
                        if let Some(rows)=v["views"].as_array(){t.advanced.views=rows.clone();}
                        if let Some(rows)=v["tags"].as_array(){t.advanced.tags=rows.clone();}
                    }
                    t.advanced.notice=Some(if writing {"Saved. Refresh a list to see changes."}else{"Loaded."}.into());
                    t.refresh(cx);t.load_attention(cx);
                    if writing && path.starts_with("/api/saved-views"){t.advanced_fetch("/api/saved-views".into(),None,cx);}
                    else if writing && (path.starts_with("/api/tags")||path.ends_with("/tags")){t.advanced_fetch("/api/groups-and-tags".into(),None,cx);}
                }
                Ok(r)=> {t.advanced.notice=Some(match r.status {401=>"Your key expired or was revoked. Replace it in Setup.",404=>"This action needs additional key scopes: sessions:approve for registration decisions, sessions:write for tags and groups, saved-views:read for listing saved views, or saved-views:write for saved views. Check the key's scopes and that the item still exists.",409=>"This item changed. Refresh the list and review it again.",_=>"The server refused the action. Check names, selected filters, key scopes and server compatibility; no automatic retry was made."}.into());}
                Err(_)=>t.advanced.notice=Some("Could not complete this action. Check network access, then retry explicitly.".into()),
            }
            cx.notify();
        });
        if result.is_err() {
            self.advanced.busy = false;
            self.advanced.notice =
                Some("Allow network access to use these tools, then retry.".into());
            cx.notify();
        }
    }
    pub(super) fn render_advanced(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let mut panel = v_flex().id("inbox-tools").w_full().min_w(px(0.)).gap_2().px_2().child(
            h_flex().id("tools-toggle").flex_wrap().child(button(if self.advanced.open {
                "Hide tools"
            } else {
                "More tools"
            })
            .id("advanced-tools")
            .small()
            .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                t.advanced.open = !t.advanced.open;
                cx.notify();
            }))),
        );
        if !self.advanced.open {
            return panel.into_any();
        }
        panel = panel.max_h(px(320.)).overflow_y_scroll();
        let busy = self.advanced.busy;
        panel = panel.child(text("Search messages and filter on the server").font_semibold());
        panel = panel.child(
            input("query-search")
                .placeholder("Words in messages")
                .value(
                    self.advanced
                        .query
                        .get("search")
                        .cloned()
                        .unwrap_or_default(),
                )
                .on_change(cx.listener(|t: &mut Inbox, v: &str, cx| {
                    t.advanced.query.insert("search".into(), v.into());t.bulk.snapshot=None;
                    cx.notify();
                })),
        );
        let mut inputs = h_flex().flex_wrap().gap_2();
        for (key, label) in [
            ("tag", "Tags, comma separated"),
            ("priority", "Priority, e.g. high"),
            ("effort", "Effort, e.g. quick"),
            ("pull_request", "owner/repo#123"),
            ("branch", "owner/repo:branch"),
            ("status", "Status: open / answered / withdrawn / none"),
            ("impact", "Impact: blocking / assuming"),
            ("overdue", "Overdue: true"),
            ("agent", "Agents, comma separated"),
            ("session", "Sessions: agent/session"),
            ("topic", "Topics: agent/session/topic"),
            ("session_group", "Session group IDs, or none"),
            ("agent_read", "Agent read: unread / stranded"),
            ("draft", "Web draft: only / hide"),
            ("sort", "Sort: priority / due / effort / latest / created"),
            ("reverse", "Reverse: true"),
        ] {
            let field = key.to_string();
            inputs = inputs.child(
                input(format!("query-{key}"))
                    .placeholder(label)
                    .value(self.advanced.query.get(key).cloned().unwrap_or_default())
                    .w(px(190.))
                    .on_change(cx.listener(move |t: &mut Inbox, v: &str, cx| {
                        t.advanced.query.insert(field.clone(), v.into());t.bulk.snapshot=None;
                        cx.notify();
                    })),
            );
        }
        panel = panel
            .child(self.section("search-more-filters","More filters",false,cx).child(inputs))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        button("Apply search")
                            .id("apply-search")
                            .disabled(busy)
                            .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                                t.refresh(cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        button("Clear filters")
                            .id("clear-search")
                            .on_click(cx.listener(|t: &mut Inbox, _, cx| {
                                t.advanced.query.clear();
                                t.refresh(cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(self.section("bulk-tools","Bulk thread actions",false,cx).child(self.render_bulk(cx)))
            .child(self.section("saved-views","Saved views",false,cx).child(self.render_views(cx)))
            .child(button("Manage sessions and groups").id("manage-connections").on_click(cx.listener(|t:&mut Inbox,_,cx|t.open_management("sessions",cx))))
            .child(button("Review registrations").id("load-registrations").on_click(cx.listener(|t:&mut Inbox,_,cx|t.open_management("registrations",cx))))
            .child(self.section("manage-tags","Tags",false,cx).child(self.render_tags(cx)))
            .children(
                self.advanced
                    .notice
                    .clone()
                    .into_iter()
                    .map(|n| banner(Tone::Info, n)),
            );
        panel.into_any()
    }
    fn field(&mut self, key: &str, label: &str, cx: &mut Cx<Self>) -> AnyElement {
        let k = key.to_string();
        input(key.to_string())
            .placeholder(label)
            .value(self.advanced.fields.get(key).cloned().unwrap_or_default())
            .on_change(cx.listener(move |t: &mut Inbox, v: &str, cx| {
                t.advanced.fields.insert(k.clone(), v.into());
                cx.notify();
            }))
            .into_any()
    }
    fn render_views(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let mut p=v_flex().gap_2().child(button("Load saved views").id("load-views").disabled(self.advanced.busy).on_click(cx.listener(|t:&mut Inbox,_,cx|t.advanced_fetch("/api/saved-views".into(),None,cx))))
            .child(self.field("view-name","Name for this search",cx))
            .child(button("Save current search").id("save-view").disabled(self.advanced.busy).on_click(cx.listener(|t:&mut Inbox,_,cx|{
                let view=t.current_view();
                t.advanced_fetch("/api/saved-views".into(),Some(json!({"name":t.advanced.fields.get("view-name").cloned().unwrap_or_default(),"view":view})),cx);
            })));
        for v in self.advanced.views.clone() {
            let id = v["id"].as_u64().unwrap_or(0);
            let name = v["name"].as_str().unwrap_or("View").to_string();
            let view = v["view"].clone();
            p = p.child(
                h_flex()
                    .gap_2()
                    .child(button(name).id(format!("view-{id}")).on_click(cx.listener(
                        move |t: &mut Inbox, _, cx| {
                            t.advanced.query.clear();
                            if let Some(fields) = view.as_object() {
                                for (k, v) in fields {
                                    if matches!(
                                        k.as_str(),
                                        "sort"
                                            | "group"
                                            | "search"
                                            | "effort"
                                            | "status"
                                            | "impact"
                                            | "settled"
                                            | "draft"
                                            | "agent_read"
                                    ) {
                                        if let Some(s) = v.as_str() {
                                            t.advanced.query.insert(k.clone(), s.into());
                                        }
                                    } else if let Some(a) = v.as_array() {
                                        t.advanced.query.insert(
                                            k.clone(),
                                            a.iter()
                                                .map(|v|v.as_str().map(str::to_string).unwrap_or_else(||v.to_string()))
                                                .collect::<Vec<_>>()
                                                .join(","),
                                        );
                                    } else if let Some(on)=v.as_bool() {
                                        t.advanced.query.insert(k.clone(), on.to_string());
                                    }
                                }
                            }
                            t.refresh(cx);
                            cx.notify();
                        },
                    )))
                    .child(button("Replace with current search").id(format!("update-view-{id}")).small().on_click(cx.listener(move|t:&mut Inbox,_,cx|t.advanced_fetch(format!("/api/saved-views/{id}/view"),Some(json!({"view":t.current_view()})),cx))))
                    .child(button("Rename").id(format!("rename-view-{id}")).small().on_click(cx.listener(move|t:&mut Inbox,_,cx|t.advanced_fetch(format!("/api/saved-views/{id}/name"),Some(json!({"name":t.advanced.fields.get("view-name").cloned().unwrap_or_default()})),cx))))
                    .child(
                        button("Remove")
                            .id(format!("remove-view-{id}"))
                            .small()
                            .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                t.advanced_fetch(
                                    format!("/api/saved-views/{id}/remove"),
                                    Some(json!({})),
                                    cx,
                                )
                            })),
                    ),
            );
        }
        p.into_any()
    }
    pub(super) fn render_registrations(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let mut p=v_flex().gap_2().child(text("Compare the registration code with your agent before approving. Approval onto an existing session grants its whole history. Your key needs sessions:approve. Changing group or tags also needs sessions:write."))
            .child(button("Load registrations").id("load-registrations").disabled(self.advanced.busy).on_click(cx.listener(|t:&mut Inbox,_,cx|t.advanced_fetch("/api/registrations?limit=100".into(),None,cx))))
            .child(checkbox("I allow access to an existing session's full history").id("confirm-history").checked(self.advanced.confirm_history).on_change(cx.listener(|t:&mut Inbox,v:&bool,cx|{t.advanced.confirm_history= *v;cx.notify();})));
        for r in self.advanced.registrations.clone() {
            let id = r["id"].as_u64().unwrap_or(0);
            let agent = self.advanced.registration_agents.get(&id).cloned().unwrap_or_else(||r["proposed_agent"].as_str().unwrap_or("").to_string());
            let session = self.advanced.registration_sessions.get(&id).cloned().unwrap_or_else(||r["proposed_session"].as_str().unwrap_or("").to_string());
            let state = r["status"].as_str().unwrap_or("");
            let existing = self
                .sessions
                .contains_key(&(agent.clone(), session.clone()));
            let known_agent = self.sessions.keys().any(|(a, _)| a == &agent);
            let legal=|s:&str|!s.is_empty()&&s.len()<=63&&s.as_bytes()[0].is_ascii_alphanumeric()&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_'||b==b'-');
            let mut body = json!({"agent":{"name":agent,"existing":known_agent},"session":{"name":session,"existing":existing}});
            if let Some(group)=self.advanced.registration_groups.get(&id).filter(|g|g.as_str()!="keep"){body["session"]["group"]=if group=="none"{Value::Null}else{group.parse::<u64>().map_or(Value::Null,|n|json!(n))};}
            if let Some(tags)=self.advanced.registration_tags.get(&id){body["session"]["tags"]=json!(tags.split(',').map(str::trim).filter(|s|!s.is_empty()).collect::<Vec<_>>());}
            let mut row = h_flex().flex_wrap().items_center().gap_2().child(identity::session_logo(&agent, &session, &agents::list().unwrap_or_default())).child(
                text(format!(
                    "{} · {agent}/{session} · {state}",
                    r["code"].as_str().unwrap_or("")
                ))
                .flex_1(),
            );
            if state == "pending" {
                let mut groups=vec![choice("keep","Keep session group"),choice("none","No group")];groups.extend(self.management.groups.iter().filter_map(|g|Some(choice(g["id"].as_u64()?.to_string(),g["name"].as_str()?.to_string()))));
                p=p.child(v_flex().gap_2()
                    .child(input(format!("registration-agent-{id}")).placeholder("Agent namespace").value(agent.clone()).on_change(cx.listener(move|t:&mut Inbox,v:&str,cx|{t.advanced.registration_agents.insert(id,v.into());t.advanced.confirm_history=false;cx.notify();})))
                    .child(input(format!("registration-session-{id}")).placeholder("Session name").value(session.clone()).on_change(cx.listener(move|t:&mut Inbox,v:&str,cx|{t.advanced.registration_sessions.insert(id,v.into());t.advanced.confirm_history=false;cx.notify();})))
                    .child(select(format!("registration-group-{id}"),groups).selected(self.advanced.registration_groups.get(&id).map(String::as_str).unwrap_or("keep")).on_select(cx.listener(move|t:&mut Inbox,v:&str,cx|{t.advanced.registration_groups.insert(id,v.into());cx.notify();})))
                    .child(input(format!("registration-tags-{id}")).placeholder("Optional session tags (needs sessions:write)").value(self.advanced.registration_tags.get(&id).cloned().unwrap_or_default()).on_change(cx.listener(move|t:&mut Inbox,v:&str,cx|{t.advanced.registration_tags.insert(id,v.into());cx.notify();}))));
                if !legal(&agent)||!legal(&session){p=p.child(banner(Tone::Warn,"Names must start with a lowercase letter or number, use only lowercase letters, numbers, dashes or underscores, and stay within 63 characters."));}
                row = row
                    .child(
                        button(if existing {
                            "Approve existing session"
                        } else {
                            "Approve"
                        })
                        .id(format!("approve-{id}"))
                        .disabled(
                            self.advanced.busy || !legal(&agent)||!legal(&session)||(existing && !self.advanced.confirm_history),
                        )
                        .on_click(cx.listener(
                            move |t: &mut Inbox, _, cx| {
                                t.advanced_fetch(
                                    format!("/api/registrations/{id}/approve"),
                                    Some(body.clone()),
                                    cx,
                                )
                            },
                        )),
                    )
                    .child(
                        button("Reject")
                            .id(format!("reject-{id}"))
                            .disabled(self.advanced.busy)
                            .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                t.advanced_fetch(
                                    format!("/api/registrations/{id}/reject"),
                                    Some(json!({})),
                                    cx,
                                )
                            })),
                    );
            }
            if state == "approved" {
                row = row.child(
                    button("Revoke access")
                        .id(format!("revoke-{id}"))
                        .disabled(self.advanced.busy)
                        .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                            t.advanced_fetch(
                                format!("/api/registrations/{id}/revoke"),
                                Some(json!({})),
                                cx,
                            )
                        })),
                );
            }
            p = p.child(row);
        }
        if let Some(next) = self.advanced.registrations_next.clone() {
            p = p.child(
                button("More registrations")
                    .id("more-registrations")
                    .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                        t.advanced_fetch(
                            format!("/api/registrations?limit=100&cursor={}", encode(&next)),
                            None,
                            cx,
                        )
                    })),
            );
        }
        p.into_any()
    }
    fn render_tags(&mut self, cx: &mut Cx<Self>) -> AnyElement {
        let mut p=v_flex().gap_2().child(button("Load tags").id("load-tags").disabled(self.advanced.busy).on_click(cx.listener(|t:&mut Inbox,_,cx|t.advanced_fetch("/api/groups-and-tags".into(),None,cx))))
            .child(self.field("tag-name","Tag name",cx))
            .child(button("Create tag").id("create-tag").on_click(cx.listener(|t:&mut Inbox,_,cx|t.advanced_fetch("/api/tags".into(),Some(json!({"name":t.advanced.fields.get("tag-name").cloned().unwrap_or_default()})),cx))))
            .child(self.field("tag-rename","New name when renaming a tag",cx))
            .child(self.field("session-tags","Replace selected session tags, comma separated",cx))
            .child(button("Set selected session tags").id("set-session-tags").disabled(self.selected.is_none()).on_click(cx.listener(|t:&mut Inbox,_,cx|{if let Some(k)=t.selected.clone(){let tags=t.advanced.fields.get("session-tags").map(|s|s.split(',').map(str::trim).filter(|s|!s.is_empty()).collect::<Vec<_>>()).unwrap_or_default();t.advanced_fetch(format!("/api/s/{}/{}/tags",k.agent,k.session),Some(json!({"tags":tags})),cx);}})));
        p=p.child(text("Setting tags replaces the whole tag set for the selected session or agent. A tag rename or removal affects every place that uses it.").text_sm())
            .child(button("Set selected agent tags").id("set-agent-tags").disabled(self.selected.is_none()).on_click(cx.listener(|t:&mut Inbox,_,cx|{if let Some(k)=t.selected.clone(){let tags=t.advanced.fields.get("session-tags").map(|s|s.split(',').map(str::trim).filter(|s|!s.is_empty()).collect::<Vec<_>>()).unwrap_or_default();t.advanced_fetch(format!("/api/agents/{}/tags",k.agent),Some(json!({"tags":tags})),cx);}})));
        for tag in self.advanced.tags.clone() {
            let name = tag["name"].as_str().unwrap_or("").to_string();
            let target = name.clone();
            let rename = name.clone();
            let color_target = name.clone();
            p = p.child(
                h_flex()
                    .gap_2()
                    .child(
                        text(format!("{name} · {}", tag["color"].as_str().unwrap_or(""))).flex_1(),
                    )
                    .child(
                        button("Rename tag").id(format!("rename-tag-{name}")).small().on_click(cx.listener(move|t:&mut Inbox,_,cx|t.advanced_fetch(format!("/api/tags/{}/name",encode(&rename)),Some(json!({"name":t.advanced.fields.get("tag-rename").cloned().unwrap_or_default()})),cx))))
                    .child(select(format!("color-{name}"),[choice("gray","Gray"),choice("red","Red"),choice("orange","Orange"),choice("yellow","Yellow"),choice("green","Green"),choice("teal","Teal"),choice("blue","Blue"),choice("purple","Purple")]).selected(tag["color"].as_str().unwrap_or("gray")).on_select(cx.listener(move|t:&mut Inbox,v:&str,cx|t.advanced_fetch(format!("/api/tags/{}/color",encode(&color_target)),Some(json!({"color":v})),cx))))
                    .child(
                        button("Remove tag everywhere")
                            .small()
                            .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                t.advanced_fetch(
                                    format!("/api/tags/{}/remove", encode(&target)),
                                    Some(json!({})),
                                    cx,
                                )
                            })),
                    ),
            );
        }
        p.into_any()
    }
}
