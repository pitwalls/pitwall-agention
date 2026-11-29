//! Neutral, in-memory operator v1. No socket, credentials or personal data.
use pitwall_extension_test::{NetReply, NetRequest, NetResponse};
use serde_json::{json, Value};
use std::sync::Mutex;

#[derive(Default)]
pub struct Operator { pub state: Mutex<State> }
#[derive(Default)]
pub struct State {
    pub requests: Vec<(String,String,Value)>,
    pub writes: Vec<Value>,
    pub answered: bool,
    pub archived: bool,
    pub read: bool,
    pub reject: bool,
    pub auth_status: Option<u16>,
    pub fail_write: bool,
    pub limit_wait: bool,
    pub discovery_status: Option<u16>,
    pub unsupported: bool,
    pub hold_threads: bool,
    pub thread_replies: Vec<NetReply>,
    pub waits: Vec<NetReply>,
}
impl Operator {
    pub fn handle(&self, req: NetRequest, reply: NetReply) {
        let mut s = self.state.lock().unwrap();
        let path = req.url.path().to_string();
        let body: Value = req.body.as_ref().map(|b| serde_json::from_slice(b).unwrap()).unwrap_or(Value::Null);
        s.requests.push((req.method.clone(),req.url.to_string(),body.clone()));
        if path == "/api/operator" {
            assert!(!req.headers.iter().any(|h| h.name.eq_ignore_ascii_case("authorization")), "discovery is public");
            let status = s.discovery_status.unwrap_or(200);
            let versions = if s.unsupported { vec![2] } else { vec![1] };
            respond(req,reply,status,json!({"versions":versions})); return;
        }
        // Reference is resolved by Pitwall before the fake receives the request.
        if s.reject || !req.headers.iter().any(|h| h.name.eq_ignore_ascii_case("authorization") && h.value == "Bearer test-operator-key") {
            let status = s.auth_status.unwrap_or(401);
            respond(req,reply,status,json!({"error":{"code":if status == 404 {"not_found"}else{"unauthenticated"},"message":"The key does not allow this operation"}})); return;
        }
        let result = if path == "/api/operator/v1/sessions" {
            json!({"agents":[{"agent":"builder","tags":[],"sessions":[{"session":"agent-one","status":{"state":"working","title":"Prepare release"}}],"truncated":false}]})
        } else if path == "/api/operator/v1/threads" {
            if s.hold_threads { s.thread_replies.push(reply); return; }
            json!({"threads": if s.archived {vec![]}else{vec![thread(&s)]},"total":if s.archived {0}else{1},"as_of":"position-1"})
        } else if path == "/api/operator/v1/wait" {
            if s.limit_wait {
                s.limit_wait = false;
                reply(Ok(NetResponse {status:429,headers:vec![pitwall_extension_test::NetHeader{name:"Retry-After".into(),value:"6".into()}],body:serde_json::to_vec(&json!({"error":{"code":"rate_limited","message":"Try later"}})).unwrap(),url:req.url.to_string()}));
                return;
            }
            assert!(s.waits.is_empty(), "only one outstanding long poll");
            s.waits.push(reply); return;
        } else if path == "/api/operator/v1/s/builder/agent-one/threads/7" {
            json!({"thread":thread(&s),"messages":[{"seq":3,"live":true,"author":{"kind":"agent"},"created_at":"2026-01-01T00:00:00Z","text":"The release is ready to review.","asks":[{"number":2,"question":"Publish this release?","suggestions":[{"label":"Publish","description":"Make the release available"},{"label":"Wait","description":"Keep it in review"}],"multiple":false,"impact":"blocking","priority":"normal","open":!s.answered}]}],"cursors":{},"marks":{},"files":{"count":0,"bytes":0},"pull_requests":{"links":[],"truncated":false},"branches":{"links":[],"truncated":false}})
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
                s.writes.push(body);
            }
            json!({"thread":7,"seq":4,"asks":[]})
        } else if path.ends_with("/archive") && req.method == "POST" {
            assert_eq!(body,json!({"through":3})); s.archived = true; json!({"marks":{}})
        } else if path.ends_with("/read") && req.method == "POST" {
            assert_eq!(body,json!({"through":3})); s.read = true; json!({"cursors":{}})
        } else { panic!("unexpected operator route: {} {}",req.method,path); };
        respond(req,reply,200,result);
    }
    #[allow(dead_code)]
    pub fn release_threads(&self) {
        let (replies, body) = {
            let mut s = self.state.lock().unwrap();
            (std::mem::take(&mut s.thread_replies), json!({"threads":[thread(&s)]}))
        };
        for reply in replies {
            reply(Ok(NetResponse {status:200,headers:vec![],body:serde_json::to_vec(&body).unwrap(),url:"https://operator.example/api/operator/v1/threads".into()}));
        }
    }
    #[allow(dead_code)]
    pub fn wake(&self) {
        let waits = std::mem::take(&mut self.state.lock().unwrap().waits);
        for reply in waits { reply(Ok(NetResponse {status:200,headers:vec![],body:serde_json::to_vec(&json!({"threads":[],"since":"position-next"})).unwrap(),url:"https://operator.example/api/operator/v1/wait".into()})); }
    }
}
fn thread(s: &State) -> Value { json!({"agent":"builder","session":"agent-one","number":7,"title":"Release approval","created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z","last_seq":3,"read_through":0,"message_count":1,"archived":s.archived,"status":if s.answered {"answered"}else{"open"},"links":{"pull_requests":0,"branches":0},"credential_active":true,"unread":if s.read {0}else{1},"open_asks":{"count":if s.answered {0}else{1},"asks":if s.answered {vec![]}else{vec![json!({"number":2,"seq":3})]},"blocking":!s.answered,"overdue":false}}) }
fn respond(req: NetRequest, reply: NetReply, status:u16, body:Value) { reply(Ok(NetResponse {status, headers:vec![],body:serde_json::to_vec(&body).unwrap(),url:req.url.to_string()})); }
