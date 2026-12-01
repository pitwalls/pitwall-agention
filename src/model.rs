//! General API v10 models used by the inbox. Unknown additive fields are ignored.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ThreadKey {
    pub agent: String,
    pub session: String,
    #[serde(rename = "id")] pub number: u64,
}
impl ThreadKey {
    pub fn path(&self) -> String {
        format!("/api/t/{}", self.number)
    }
    pub fn id(&self) -> String { format!("{}:{}:{}", self.agent, self.session, self.number) }
    pub fn ask_id(&self, ask: u64) -> String {
        // Full legal operator names can exceed the SDK's 128-character ID limit.
        format!("{:x}", Sha256::digest(format!("{}:{ask}", self.id()).as_bytes()))
    }
}
#[derive(Clone, Debug, Deserialize)]
pub struct Thread {
    #[serde(flatten)] pub key: ThreadKey,
    pub title: String,
    pub last_seq: u64,
    pub unread: u64,
    pub open_asks: OpenAsks,
    #[serde(default)] pub archived: bool,
    #[serde(default)] pub settled_by: Option<Author>,
}
#[derive(Clone, Debug, Default, Deserialize)]
pub struct OpenAsks { pub count: u32 }
#[derive(Clone, Debug, Deserialize)]
pub struct ThreadPage { pub threads: Vec<Thread>, pub next: Option<String>, #[serde(default)] pub total:Option<u64>, #[serde(default)] pub as_of:Option<String> }
#[derive(Clone, Debug, Deserialize)]
pub struct WaitPage { pub threads: Vec<Thread>, pub since: String }
#[derive(Clone, Debug, Deserialize)]
pub struct Detail {
    pub thread: Thread, pub messages: Vec<Message>,
    #[serde(default)] pub participants: Vec<Participant>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Message {
    pub seq: u64,
    pub live: bool,
    #[serde(default)] pub author: Author,
    #[serde(default)] pub references: Vec<serde_json::Value>,
    #[serde(default)] pub pull_requests: Vec<serde_json::Value>,
    #[serde(default)] pub branches: Vec<serde_json::Value>,
    #[serde(default)] pub withdrawals: Vec<serde_json::Value>,
    #[serde(default)] pub method: Option<String>,
    #[serde(default)] pub settles: bool,
    #[serde(default)] pub attachments: Vec<Attachment>,
    #[serde(default)] pub answers: Vec<AnswerRead>,
    #[serde(default)] pub text: String,
    #[serde(default)] pub detail: String,
    #[serde(default)] pub asks: Vec<Ask>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Ask {
    pub number: u64,
    pub question: String,
    pub suggestions: Vec<Suggestion>,
    pub multiple: bool,
    pub impact: String,
    pub open: bool,
    #[serde(default)] pub answer: Option<AnswerResult>,
    #[serde(default)] pub withdrawal: Option<Withdrawal>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Suggestion { pub label: String, pub description: String }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Sessions { pub agents: Vec<SessionAgent>, pub next: Option<String> }
#[derive(Clone, Debug, Deserialize)]
pub struct SessionAgent { pub agent: String, pub sessions: Vec<Session> }
#[derive(Clone, Debug, Deserialize)]
pub struct Session {
    pub session: String, pub status: Option<SessionStatus>,
    #[serde(default)] pub group: Option<serde_json::Value>,
    #[serde(default)] pub tags: Vec<String>,
    #[serde(default)] pub unread_updates:u64,
    #[serde(default)] pub presence:Option<serde_json::Value>,
    #[serde(default)] pub bridge_version: Option<String>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct SessionStatus { pub state: String, pub title: Option<String>, #[serde(default)] pub goal:Option<String>, #[serde(default)] pub note:Option<String>, #[serde(default)] pub percent:Option<i64> }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Author {
    #[serde(default)] pub kind: String,
    #[serde(default)] pub name: String,
    #[serde(default)] pub agent: String,
    #[serde(default)] pub session: String,
}
impl Author {
    pub fn label(&self) -> String {
        if self.kind == "session" { format!("{} / {}", self.agent, self.session) }
        else if !self.name.is_empty() { self.name.clone() } else { "Operator".into() }
    }
}
#[derive(Clone, Debug, Deserialize)]
pub struct Participant { pub actor: Author, pub role: String, pub read_through: u64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Attachment { pub name: String, pub size: u64, #[serde(rename="type")] pub mime: String, #[serde(default)] pub missing: bool }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct AnswerResult { #[serde(default)] pub declined: bool, #[serde(default)] pub labels: Vec<String>, #[serde(default)] pub text: Option<String> }
#[derive(Clone, Debug, Deserialize)]
pub struct AnswerRead { #[serde(default)] pub ask:u64, #[serde(default)] pub ask_live:bool, #[serde(default)] pub picks:Vec<i64>, pub question: String, #[serde(default)] pub declined: bool, #[serde(default)] pub labels: Vec<String>, #[serde(default)] pub text: Option<String> }
#[derive(Clone, Debug, Deserialize)]
pub struct Withdrawal { pub reason: String }
#[derive(Clone, Debug, Serialize)]
pub struct Answer {
    pub ask: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub declined: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub picks: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub text: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Write {
    pub request_id: String,
    #[serde(flatten)] pub extra: std::collections::BTreeMap<String,serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub attachments: Vec<UploadRef>,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub settles: bool,
    pub seen_through: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub answers: Vec<Answer>,
    #[serde(skip_serializing_if = "Option::is_none")] pub text: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Pending { pub key: ThreadKey, pub write: Write, pub ask_id: Option<String>, pub start:bool }

pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legal_operator_names_fit_the_host_question_id_limit() {
        let k = ThreadKey { agent: "a".repeat(63), session: "s".repeat(63), number: 9007199254740991 };
        assert!(k.ask_id(9007199254740991).len() <= 128);
        assert_ne!(k.ask_id(1), k.ask_id(2));
    }
    #[test]
    fn opaque_cursors_are_encoded_as_single_query_values() {
        assert_eq!(encode("a+b/c?d=e&f"), "a%2Bb%2Fc%3Fd%3De%26f");
    }
    #[test]
    fn a_decline_omits_picks_and_text() {
        let a = Answer { ask: 2, declined: true, picks: vec![], text: None };
        assert_eq!(serde_json::to_value(a).unwrap(), serde_json::json!({"ask":2,"declined":true}));
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Attention {
    pub unread_threads: u64,
    #[serde(default)] pub pending_registrations: u32,
    #[serde(default)] pub refused_bridges: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Upload {pub upload:String,pub name:String}
#[derive(Clone, Debug, serde::Serialize)]
pub struct UploadRef {pub upload:String}
