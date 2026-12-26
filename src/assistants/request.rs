//! Only a standalone request to create another conversation is eligible for a local offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    NewChat,
}

pub fn intent(raw: &str) -> Option<Intent> {
    if raw.len() > 160 || raw.chars().any(char::is_control) {
        return None;
    }
    let lower = raw.trim_matches(' ').to_lowercase();
    if lower == "/new-chat" {
        return Some(Intent::NewChat);
    }
    let words = lower.strip_suffix(['.', '!']).unwrap_or(&lower);
    let words = words.strip_prefix("please ").or_else(|| words.strip_prefix("пожалуйста, ")).unwrap_or(words);
    // Only a standalone creation request belongs to the local UI. A longer message goes to the agent.
    let tokens: Vec<_> = words.split_whitespace().collect();
    match tokens.as_slice() {
        ["create" | "start", "a", "new", "chat" | "thread"]
        | ["create" | "start", "another" | "new", "chat" | "thread"]
        | ["еще" | "ещё", "чат", "сделай"]
        | ["сделай" | "создай", "еще" | "ещё", "чат" | "тред"]
        | ["сделай" | "создай" | "создать" | "начни", "новый" | "другой", "чат" | "тред"]
        | ["создай" | "сделай", "еще" | "ещё", "один", "чат" | "тред"] => Some(Intent::NewChat),
        _ => None,
    }
}
