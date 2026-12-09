//! Agent identity uses the public sidebar kind, never a guessed session name.
use super::*;

pub(super) fn logo(kind: &str) -> AnyElement {
    let path = match kind {
        "claude" => Some("assets/agents/claude.svg"),
        "codex" => Some("assets/agents/codex.svg"),
        "gemini" => Some("assets/agents/gemini.svg"),
        "copilot" => Some("assets/agents/copilot.svg"),
        "cursor" => Some("assets/agents/cursor.svg"),
        "qwen" => Some("assets/agents/qwen.svg"),
        _ => None,
    };
    match path {
        Some(path) => image_asset(path).w(px(18.)).h(px(18.)).flex_shrink_0().label(format!("{kind} logo")).into_any(),
        None => icon(Icon::Terminal).text_color(Token::Text3).into_any(),
    }
}

pub(super) fn session_logo(agent: &str, session: &str, local: &[agents::Agent]) -> AnyElement {
    // All local bridges use the namespace "pitwall"; only the session id
    // identifies which actual provider owns a local agent.
    let kind = local.iter().find(|a| a.id == session).map(|a| a.kind.as_str()).unwrap_or(agent);
    logo(kind)
}
