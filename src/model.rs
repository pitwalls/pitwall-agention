//! The subset of operator v1 used by the inbox. Unknown additive fields are ignored.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ThreadKey {
    pub agent: String,
    pub session: String,
    pub number: u64,
}
impl ThreadKey {
    pub fn path(&self) -> String {
        format!("/api/operator/v1/s/{}/{}/threads/{}", encode(&self.agent), encode(&self.session), self.number)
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
}
#[derive(Clone, Debug, Default, Deserialize)]
pub struct OpenAsks { pub count: u32 }
#[derive(Clone, Debug, Deserialize)]
pub struct ThreadPage { pub threads: Vec<Thread>, pub next: Option<String> }
#[derive(Clone, Debug, Deserialize)]
pub struct WaitPage { pub threads: Vec<Thread>, pub since: String }
#[derive(Clone, Debug, Deserialize)]
pub struct Detail { pub thread: Thread, pub messages: Vec<Message> }
#[derive(Clone, Debug, Deserialize)]
pub struct Message {
    pub seq: u64,
    pub live: bool,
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
}
#[derive(Clone, Debug, Deserialize)]
pub struct Suggestion { pub label: String, pub description: String }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Sessions { pub agents: Vec<SessionAgent>, pub next: Option<String> }
#[derive(Clone, Debug, Deserialize)]
pub struct SessionAgent { pub agent: String, pub sessions: Vec<Session> }
#[derive(Clone, Debug, Deserialize)]
pub struct Session { pub session: String, pub status: Option<SessionStatus> }
#[derive(Clone, Debug, Deserialize)]
pub struct SessionStatus { pub state: String, pub title: Option<String> }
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
    pub seen_through: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub answers: Vec<Answer>,
    #[serde(skip_serializing_if = "Option::is_none")] pub text: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Pending { pub key: ThreadKey, pub write: Write, pub ask_id: Option<String> }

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
