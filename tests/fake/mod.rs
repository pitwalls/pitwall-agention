//! Neutral, in-memory general API v10. No socket, credentials or personal data.
use pitwall_extension_test::{NetReply, NetRequest, NetResponse};
use serde_json::{json, Value};
use std::sync::Mutex;

#[derive(Default)]
pub struct Operator { pub state: Mutex<State> }
#[derive(Default)]
pub struct State {
    pub requests: Vec<(String,String,Value)>,
    pub uploads: Vec<Vec<u8>>,
    pub starts: Vec<Value>,
    pub operator_message: bool,
    pub foreign_edit: bool,
    pub extra_status: Option<u16>,
    pub registration_decision: Option<Value>,
    pub registration_status: Option<String>,
    pub saved_views: Vec<Value>,
    pub tags: Vec<Value>,
    pub groups:Vec<Value>,
    pub truncated_tags:bool,
    pub session_group:Option<u64>,
    pub session_log:Vec<Value>,
    pub extra_sessions:usize,
    pub hold_log:bool,
    pub log_replies:Vec<NetReply>,
    pub log_read:u64,
    pub bulk_action:Option<Value>,
    pub bulk_status:Option<u16>,
    pub list_total:Option<u64>,
    pub writes: Vec<Value>,
    pub answered: bool,
    pub pending_registrations: u32,
    pub thread_id: Option<u64>,
    pub legacy_server: bool,
    pub settled: bool,
    pub attachments: bool,
    pub missing_attachment: bool,
    pub bridge_version: Option<String>,
    pub archived: bool,
    pub read: bool,
    pub reject: bool,
    pub auth_status: Option<u16>,
    pub fail_write: bool,
    pub limit_wait: bool,
    pub discovery_status: Option<u16>,
    pub unsupported: bool,
    pub hold_attention: bool,
    pub attention_replies: Vec<(NetReply, NetResponse)>,
    pub hold_writes: bool,
    pub write_replies: Vec<NetReply>,
    pub hold_threads: bool,
    pub thread_replies: Vec<NetReply>,
    pub waits: Vec<NetReply>,
}
impl Operator {
    pub fn handle(&self, req: NetRequest, reply: NetReply) {
        let mut s = self.state.lock().unwrap();
        let path = req.url.path().to_string();
        let body: Value = req.body.as_ref().map(|b| serde_json::from_slice(b).unwrap_or(Value::Null)).unwrap_or(Value::Null);
        s.requests.push((req.method.clone(),req.url.to_string(),body.clone()));
        assert!(!path.starts_with("/api/operator"), "retired routes must never be called");
        assert!(req.headers.iter().any(|h| h.name.eq_ignore_ascii_case("Agention-API") && h.value == "10"), "every general API request states version 10");
        if s.legacy_server { reply(Ok(NetResponse {status:404,headers:vec![],body:br#"{}"#.to_vec(),url:req.url.to_string()})); return; }
        if s.unsupported { respond(req,reply,400,json!({"error":{"code":"unsupported_version","message":"Use the server's supported API"}})); return; }
        // Reference is resolved by Pitwall before the fake receives the request.
        if s.reject || !req.headers.iter().any(|h| h.name.eq_ignore_ascii_case("authorization") && h.value == "Bearer test-operator-key") {
            let status = s.auth_status.unwrap_or(401);
            respond(req,reply,status,json!({"error":{"code":if status == 404 {"not_found"}else{"unauthenticated"},"message":"The key does not allow this operation"}})); return;
        }
        if path == "/api/attention" {
            let response = NetResponse {status:s.discovery_status.unwrap_or(200),headers:api_headers(),body:serde_json::to_vec(&json!({"unread_threads":if s.read||s.archived {0}else{1},"pending_registrations":s.pending_registrations,"refused_bridges":0})).unwrap(),url:req.url.to_string()};
            if s.hold_attention { s.attention_replies.push((reply,response)); } else { reply(Ok(response)); }
            return;
        }
        if path.starts_with("/api/s/")&&path.ends_with("/threads")&&req.method=="POST"{assert!(body.get("seen_through").is_none());s.starts.push(body);respond(req,reply,200,json!({"thread_id":42,"seq":1,"asks":[]}));return;}
        if body.get("replaces").is_some()&&s.foreign_edit {respond(req,reply,403,json!({"error":{"code":"not_allowed","message":"only the author replaces it"}}));return;}
        if path.contains("/uploads") && !path.ends_with("/remove") {
            s.uploads.push(req.body.clone().unwrap_or_default());
            respond(req,reply,200,json!({"upload":"abcdefghijklmnopqrstuv","name":"build.log","size":12,"type":"text/plain","served_type":"text/plain; charset=utf-8","expires_at":"2026-12-02T00:00:00Z"}));return;
        }
        if path.contains("/messages/3/files/") {
            reply(Ok(NetResponse{status:200,headers:api_headers(),body:b"build passed".to_vec(),url:req.url.to_string()}));return;
        }
        if path=="/api/threads/actions/matching"||path=="/api/threads/actions" {
            if let Some(status)=s.bulk_status{respond(req,reply,status,json!({"error":{"code":"stale","message":"count changed"}}));return;}
            if path.ends_with("/matching"){assert_eq!(body["as_of"],"position-1");assert_eq!(body["expected"],1);assert!(body["filters"].get("sort").is_none());}else{assert_eq!(body["threads"],json!([{"thread_id":7,"through":3}]));assert!(body.get("expected").is_none());}
            s.bulk_action=Some(body.clone());
            match body["action"].as_str().unwrap(){"read"=>s.read=true,"unread"=>s.read=false,"read_and_archive"=>{if s.answered{s.archived=true;s.read=true;}},"decline_read_and_archive"=>{s.answered=true;s.archived=true;s.read=true;},_=>panic!("unknown bulk action")}
            respond(req,reply,200,json!({"acted":[{"thread_id":7}],"declined":[],"kept":[]}));return;
        }
        if path.ends_with("/updates")&&req.method=="GET"{
            if s.hold_log{s.log_replies.push(reply);return;}
            let before=req.url.query_pairs().find(|(k,_)|k=="before").and_then(|(_,v)|v.parse::<u64>().ok()).unwrap_or(u64::MAX);
            let updates=s.session_log.iter().filter(|u|u["seq"].as_u64().is_some_and(|seq|seq<before)).take(50).cloned().collect::<Vec<_>>();
            respond(req,reply,200,json!({"updates":updates,"read_through":s.log_read}));return;
        }
        if path.ends_with("/updates/read")&&req.method=="POST"{let through=body["through"].as_u64().unwrap();assert!(s.session_log.iter().any(|u|u["seq"]==through));s.log_read=through;respond(req,reply,200,json!({"read_through":through}));return;}
        let advanced=path.starts_with("/api/groups")||path.ends_with("/group")||path.starts_with("/api/registrations")||path.starts_with("/api/saved-views")||path=="/api/groups-and-tags"||path.starts_with("/api/tags")||path.ends_with("/tags")||path.ends_with("/remove");
        if advanced {
            if let Some(status)=s.extra_status{respond(req,reply,status,json!({"error":{"code":"not_found","message":"private server detail with test-operator-key"}}));return;}
            let result=if path=="/api/registrations" {json!({"registrations":[{"id":9,"code":"ABCDE-FGHJK","status":s.registration_status.as_deref().unwrap_or("pending"),"proposed_agent":"builder","proposed_session":"agent-one","created_at":"2026-12-01T00:00:00Z","expires_at":"2026-12-02T00:00:00Z"}]})}
            else if path.contains("/registrations/"){s.registration_decision=Some(body.clone());let status=if path.ends_with("/approve"){"approved"}else if path.ends_with("/reject"){"rejected"}else{"revoked"};s.registration_status=Some(status.into());s.pending_registrations=s.pending_registrations.saturating_sub(1);json!({"registration":{"id":9,"code":"ABCDE-FGHJK","status":status,"proposed_agent":"builder","proposed_session":"agent-one"}})}
            else if path=="/api/saved-views"&&req.method=="POST"{let v=json!({"id":4,"name":body["name"],"view":body["view"]});s.saved_views.push(v.clone());v}
            else if path=="/api/saved-views"{json!({"views":s.saved_views})}
            else if path=="/api/groups-and-tags"{json!({"groups":s.groups,"tags":s.tags,"truncated":s.truncated_tags})}
            else if path=="/api/groups"{let id=s.groups.iter().filter_map(|g|g["id"].as_u64()).max().unwrap_or(0)+1;let g=json!({"id":id,"name":body["name"],"color":body.get("color").cloned().unwrap_or(json!("blue")),"sessions":0});s.groups.push(g.clone());g}
            else if path=="/api/groups/order"{let ids=body["groups"].as_array().unwrap();assert_eq!(ids.len(),s.groups.len());let mut groups=Vec::new();for id in ids{assert!(!groups.iter().any(|g:&Value|g["id"]==*id));groups.push(s.groups.iter().find(|g|g["id"]==*id).unwrap().clone());}s.groups=groups;json!({})}
            else if path.starts_with("/api/groups/"){let parts=path.split('/').collect::<Vec<_>>();let id=parts[3].parse::<u64>().unwrap();if parts[4]=="remove"{s.groups.retain(|g|g["id"]!=id);if s.session_group==Some(id){s.session_group=None;}}else{let group=s.groups.iter_mut().find(|g|g["id"]==id).unwrap();group[parts[4]]=body[parts[4]].clone();}json!({})}
            else if path.ends_with("/group"){s.session_group=body["group"].as_u64();json!({})}
            else if path=="/api/tags"{s.tags.push(body.clone());body.clone()}
            else{json!({})};
            respond(req,reply,200,result);return;
        }
        let result = if path == "/api/sessions" {
            sessions(&s)
        } else if path == "/api/threads" {
            if s.hold_threads { s.thread_replies.push(reply); return; }
            json!({"threads": vec![thread(&s)],"total":s.list_total.unwrap_or(if s.archived {0}else{1}),"as_of":"position-1"})
        } else if path == "/api/wait" {
            if s.limit_wait {
                s.limit_wait = false;
                reply(Ok(NetResponse {status:429,headers:{let mut headers=api_headers();headers.push(pitwall_extension_test::NetHeader{name:"Retry-After".into(),value:"6".into()});headers},body:serde_json::to_vec(&json!({"error":{"code":"rate_limited","message":"Try later"}})).unwrap(),url:req.url.to_string()}));
                return;
            }
            assert!(s.waits.is_empty(), "only one outstanding long poll");
            s.waits.push(reply); return;
        } else if path == format!("/api/t/{}",s.thread_id.unwrap_or(7)) {
            json!({"thread":thread(&s),"messages":[{"seq":3,"live":true,"author":if s.operator_message {json!({"kind":"person","name":"Operator"})}else{json!({"kind":"session","agent":"builder","session":"agent-one"})},"answers":if s.operator_message&&s.answered{vec![json!({"ask":2,"ask_live":true,"ask_seq":1,"question":"Continue?","declined":true})]}else{vec![]},"authority":{"kind":"session","agent":"builder","session":"agent-one"},"method":"signed_request","created_at":"2026-01-01T00:00:00Z","text":"The release is ready to review.","attachments":attachments(&s),"asks":[{"number":2,"question":"Publish this release?","suggestions":[{"label":"Publish","description":"Make the release available"},{"label":"Wait","description":"Keep it in review"}],"multiple":false,"impact":"blocking","priority":"normal","open":!s.answered,"answer":if s.answered {answer(&s)} else {Value::Null}}]}],"participants":[{"actor":{"kind":"person","name":"Operator"},"role":"audience","read_through":if s.read {3}else{0}},{"actor":{"kind":"session","agent":"builder","session":"agent-one"},"role":"requester","read_through":3}],"marks":{},"files":{"count":0,"bytes":0},"pull_requests":{"links":[],"truncated":false},"branches":{"links":[],"truncated":false}})
        } else if path.ends_with("/messages") && req.method == "POST" {
            assert_eq!(body["seen_through"],3,"only acknowledge messages actually loaded");
            assert!(body["request_id"].as_str().is_some_and(|id| !id.is_empty()));
            if s.fail_write { s.fail_write = false; respond(req,reply,503,json!({"error":{"code":"internal","message":"Try again"}})); return; }
            if !s.writes.iter().any(|w| w["request_id"] == body["request_id"]) {
                if let Some(answer) = body["answers"].as_array().and_then(|a| a.first()) {
                    assert_eq!(answer["ask"],2);
                    if answer["declined"] == true { assert!(answer.get("picks").is_none()); assert!(answer.get("text").is_none()); }
                    s.answered = true;
                }
                if body["settles"] == true { assert!(s.answered, "settling cannot leave open asks"); s.settled = true; }
                s.writes.push(body);
            }
            if s.hold_writes { s.write_replies.push(reply); return; }
            json!({"thread_id":s.thread_id.unwrap_or(7),"seq":4,"asks":[]})
        } else if path.ends_with("/archive") && req.method == "POST" {
            assert_eq!(body,json!({"through":3})); assert!(s.answered,"open questions prevent archive"); s.archived = true; json!({"marks":{}})
        } else if path.ends_with("/unread") && req.method == "POST" {
            assert_eq!(body,json!({"from":3})); s.read = false; json!({"participants":[]})
        } else if path.ends_with("/read") && req.method == "POST" {
            assert_eq!(body,json!({"through":3})); s.read = true; json!({"cursors":{}})
        } else { panic!("unexpected operator route: {} {}",req.method,path); };
        respond(req,reply,200,result);
    }
    #[allow(dead_code)]
    pub fn release_attention(&self) {
        let replies = std::mem::take(&mut self.state.lock().unwrap().attention_replies);
        for (reply, response) in replies { reply(Ok(response)); }
    }
    #[allow(dead_code)]
    pub fn release_writes(&self) {
        let replies = std::mem::take(&mut self.state.lock().unwrap().write_replies);
        for reply in replies { reply(Ok(NetResponse {status:200,headers:api_headers(),body:br#"{"thread_id":7,"seq":4,"asks":[]}"#.to_vec(),url:"https://operator.example/api/t/7/messages".into()})); }
    }
    #[allow(dead_code)]
    pub fn release_threads(&self) {
        let (replies, body) = {
            let mut s = self.state.lock().unwrap();
            (std::mem::take(&mut s.thread_replies), json!({"threads":[thread(&s)]}))
        };
        for reply in replies {
            reply(Ok(NetResponse {status:200,headers:api_headers(),body:serde_json::to_vec(&body).unwrap(),url:"https://operator.example/api/threads".into()}));
        }
    }
    #[allow(dead_code)]
    pub fn wake(&self) {
        let waits = std::mem::take(&mut self.state.lock().unwrap().waits);
        for reply in waits { reply(Ok(NetResponse {status:200,headers:api_headers(),body:serde_json::to_vec(&json!({"threads":[],"since":"position-next"})).unwrap(),url:"https://operator.example/api/wait".into()})); }
    }
}
fn thread(s: &State) -> Value { json!({"agent":"builder","session":"agent-one","id":s.thread_id.unwrap_or(7),"title":"Release approval","settled_by":if s.settled {json!({"kind":"person","name":"Operator"})}else{Value::Null},"created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z","last_seq":3,"read_through":0,"message_count":1,"archived":s.archived,"status":if s.answered {"answered"}else{"open"},"links":{"pull_requests":0,"branches":0},"credential_active":true,"unread":if s.read {0}else{1},"open_asks":{"count":if s.answered {0}else{1},"asks":if s.answered {vec![]}else{vec![json!({"number":2,"seq":3})]},"blocking":!s.answered,"overdue":false}}) }
fn respond(req: NetRequest, reply: NetReply, status:u16, body:Value) { reply(Ok(NetResponse {status, headers:api_headers(),body:serde_json::to_vec(&body).unwrap(),url:req.url.to_string()})); }

fn api_headers() -> Vec<pitwall_extension_test::NetHeader> { vec![pitwall_extension_test::NetHeader {name:"Agention-API".into(),value:"10".into()}] }

fn answer(s: &State) -> Value {
    let sent = s.writes.iter().rev().find_map(|w| w["answers"].as_array().and_then(|a|a.first())).cloned().unwrap_or_else(||json!({}));
    let picks = sent["picks"].as_array().cloned().unwrap_or_default();
    let labels:Vec<_> = picks.into_iter().filter_map(|p| match p.as_u64() {Some(0)=>Some("Publish"),Some(1)=>Some("Wait"),_=>None}).collect();
    json!({"seq":4,"declined":sent["declined"].as_bool().unwrap_or(false),"labels":labels,"text":sent["text"]})
}

fn attachments(s:&State)->Vec<Value>{
    if !s.attachments{return vec![];}
    let mut file=json!({"name":"result.png","file":"aaaaaaaaaaaaaaaaaaaaaa","size":256,"type":"image/png"});
    if s.missing_attachment{file["missing"]=json!(true);}
    vec![file]
}

fn sessions(s:&State)->Value{
 let mut first=json!({"session":"agent-one","created_at":"2026-12-01T00:00:00Z","tags":["release"],"presence":{"quiet":false},"registrations":[],"unread_updates":s.session_log.iter().filter(|u|u["seq"].as_u64().is_some_and(|n|n>s.log_read)).count(),"threads":{"total":1,"unread":1,"stranded":0,"settled":0},"open_asks":{"count":1,"blocking_count":1},"status":{"state":"working","title":"Prepare release","goal":"Ship the release","note":"Tests complete","percent":80,"updated_at":"2026-12-01T00:00:00Z"}});
 if let Some(group)=s.session_group.and_then(|id|s.groups.iter().find(|g|g["id"]==id).cloned()){first["group"]=group;}
 if let Some(bridge)=&s.bridge_version{first["bridge_version"]=json!(bridge);}
 let mut rows=vec![first];for n in 0..s.extra_sessions{rows.push(json!({"session":format!("session-{n:03}"),"created_at":"2026-12-01T00:00:00Z","tags":[],"presence":{"quiet":true},"registrations":[],"unread_updates":0,"threads":{"total":0,"unread":0,"stranded":0,"settled":0},"open_asks":{"count":0,"blocking_count":0}}));}
 json!({"agents":[{"agent":"builder","tags":[],"sessions":rows,"truncated":false}]})
}
