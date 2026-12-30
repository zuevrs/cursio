use crate::assistants::id::AssistantId;
use super::threads::ReplyMode;

/// Accept punctuation around addresses without treating an e-mail as a mention.
pub fn address_start(prefix: &str) -> bool {
    prefix.is_empty() || prefix.ends_with(char::is_whitespace)
        || prefix.ends_with([',', ';', ':', '(', '[', '{', '"', '“', '«'])
}

pub fn query(before: &str) -> Option<&str> {
    let (prefix, token) = before.rsplit_once('@')?;
    address_start(prefix).then_some(token).filter(|s| !s.contains(char::is_whitespace))
}

pub fn matches(name: &str, token: &str) -> bool {
    name.to_lowercase().starts_with(&token.to_lowercase())
}

// An unknown or ambiguous address must never silently become a broadcast.
pub fn recipients(text: &str, names: &[(AssistantId, String)]) -> Option<Vec<AssistantId>> {
    audience(text, names).map(|(ids, _)| ids)
}

fn audience(text: &str, names: &[(AssistantId, String)]) -> Option<(Vec<AssistantId>, bool)> {
    route(text, names, &ReplyMode::All)
}

/// Resolve every address before applying a default. A single recipient is a
/// ceiling, including for @all and handoffs, until the user changes the mode.
pub fn route(text: &str, names: &[(AssistantId, String)], mode: &ReplyMode) -> Option<(Vec<AssistantId>, bool)> {
    let mut ids = Vec::new();
    let mut broadcast = false;
    let lower = text.to_lowercase();
    for (at, _) in lower.match_indices('@') {
        if !address_start(&lower[..at]) { continue; }
        let tail = &lower[at + 1..];
        let boundary = |rest: &str| rest.is_empty() || rest.starts_with(char::is_whitespace)
            || rest.starts_with([',', ':', '!', '?', ';', ')', ']', '}', '"', '”', '»']) || rest.strip_prefix('.').is_some_and(|tail| {
                tail.is_empty() || tail.starts_with(char::is_whitespace)
            });
        let mut matches = names.iter().filter(|(_, name)| {
            !name.trim().is_empty() && tail.strip_prefix(name.to_lowercase().as_str()).is_some_and(boundary)
        }).collect::<Vec<_>>();
        matches.sort_by_key(|(_, name)| std::cmp::Reverse(name.len()));
        // A member named All (or All Smith) must never turn a private address into a broadcast.
        if matches.is_empty() && tail.strip_prefix("all").is_some_and(boundary) {
            broadcast = true;
            continue;
        }
        let (id, name) = *matches.first()?;
        if matches.get(1).is_some_and(|other| other.1.to_lowercase() == name.to_lowercase()) { return None; }
        if !ids.contains(id) { ids.push(id.clone()); }
    }
    match mode {
        ReplyMode::Single(id) => {
            if broadcast || ids.iter().any(|other| other != id) || !names.iter().any(|(bot, _)| bot == id) { return None; }
            return Some((vec![id.clone()], false));
        }
        ReplyMode::Mentions if ids.is_empty() && !broadcast => return None,
        _ => {}
    }
    if broadcast || ids.is_empty() { return Some((names.iter().map(|(id, _)| id.clone()).collect(), true)); }
    Some((ids, false))
}

/// A handoff is an explicit leading address on a fresh line of the live answer.
/// Do not scan prose, forwarded history, markdown quotes, links or code.
pub fn handoffs(text: &str, names: &[(AssistantId, String)]) -> Vec<AssistantId> {
    let mut peers = Vec::new();
    let mut fence = None;
    let mut html_end = None;
    let mut inline = false;
    let mut quote = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some((marker, width)) = fence {
            if trimmed.starts_with(marker) && trimmed.trim_start_matches(marker).trim().is_empty()
                && trimmed.trim().len() >= width { fence = None; }
            continue;
        }
        if let Some(end) = html_end {
            if trimmed.to_ascii_lowercase().contains(end) { html_end = None; }
            continue;
        }
        let lower = trimmed.to_lowercase();
        if let Some(end) = [("<pre", "</pre>"), ("<code", "</code>"), ("<blockquote", "</blockquote>"),
            ("<!--", "-->")].into_iter().find_map(|(start, end)| lower.starts_with(start).then_some(end))
        {
            if !lower.contains(end) { html_end = Some(end); }
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let marker = trimmed.as_bytes()[0] as char;
            fence = Some((marker, trimmed.len() - trimmed.trim_start_matches(marker).len()));
            quote = false;
            continue;
        }
        if trimmed.is_empty() { quote = false; inline = false; continue; }
        if trimmed.starts_with('>') { quote = true; }
        let in_code = inline;
        if line.matches('`').count() % 2 == 1 { inline = !inline; }
        if quote || in_code || !line.starts_with('@') { continue; }
        if lower.strip_prefix("@all").is_some_and(|tail| !tail.starts_with(char::is_alphanumeric)) { continue; }
        let first = lower[1..].split('@').next().unwrap_or_default();
        let Some((ids, false)) = audience(&format!("@{first}"), names) else { continue };
        for id in ids {
            if !peers.contains(&id) { peers.push(id); }
        }
    }
    peers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unquoted_live_addresses_can_wake_a_member() {
        let names = ["Lee", "Mo"].map(|name| (AssistantId::fresh(|_| false).unwrap(), name.to_owned()));
        for text in [
            "> copied\n@Mo quoted", "`snippet\n@Mo code`", "    @Mo indented", "~~~~\n@Mo code\n~~~~",
            "<blockquote>\n@Mo quoted\n</blockquote>", "someone said ‘@Mo’", "@all @Mo", "@all\n@all",
            r#"{"kind":"peer_context_data","text":"@Mo"}"#,
        ] {
            assert!(handoffs(text, &names).is_empty(), "{text}");
        }
        assert_eq!(handoffs("> old\n\n@Lee please\n@Lee repeat", &names), vec![names[0].0.clone()]);
    }

    #[test]
    fn only_a_standalone_prefix_suggests_members() {
        assert_eq!(query("mail@example"), None);
        assert_eq!(query("ask @"), Some(""));
        assert_eq!(query("ask @Анна now"), None);
        let token = query("@Ann also @АН").unwrap();
        assert!(matches("Анна Ли", token));
        assert!(!matches("Диана", token));
    }

    #[test]
    fn explicit_broadcast_still_validates_every_address() {
        let names = ["Lee", "Lee Jin", "Mo"].map(|name| (AssistantId::fresh(|_| false).unwrap(), name.to_owned()));
        assert_eq!(recipients("@Lee Jin, ask @MO @mo", &names), Some(vec![names[1].0.clone(), names[2].0.clone()]));
        assert_eq!(recipients("@ALL: check @Mo", &names), recipients("check", &names));
        assert_eq!(recipients("@all @missing", &names), None);
        assert_eq!(recipients("review (@missing)", &names), None);
        assert_eq!(recipients("@all;@missing", &names), None);
        assert_eq!(recipients("review (@Mo)", &names), Some(vec![names[2].0.clone()]));
        assert_eq!(recipients("@allies", &names), None);
        assert_eq!(recipients("@all.example", &names), None);
        assert_eq!(recipients("@Lee,@Mo", &names), Some(vec![names[0].0.clone(), names[2].0.clone()]));
        let mut reserved = names.clone();
        reserved[1].1 = "All".into();
        assert_eq!(recipients("@all", &reserved), Some(vec![names[1].0.clone()]));
    }

    #[test]
    fn ambiguous_names_cannot_address_the_whole_room() {
        let names = ["Lee", "LEE"].map(|name| (AssistantId::fresh(|_| false).unwrap(), name.to_owned()));
        assert_eq!(recipients("@lee check", &names), None);
    }
}
