use crate::assistants::id::AssistantId;

/// Only a word starting at a message boundary is an address.
pub(crate) fn query(before: &str) -> Option<&str> {
    let (prefix, token) = before.rsplit_once('@')?;
    (prefix.is_empty() || prefix.ends_with(char::is_whitespace))
        .then_some(token).filter(|s| !s.contains(char::is_whitespace))
}

pub(crate) fn matches(name: &str, token: &str) -> bool {
    name.to_lowercase().starts_with(&token.to_lowercase())
}

// An unknown or ambiguous address must never silently become a broadcast.
pub(crate) fn recipients(text: &str, names: &[(AssistantId, String)]) -> Option<Vec<AssistantId>> {
    let mut ids = Vec::new();
    let lower = text.to_lowercase();
    for (at, _) in lower.match_indices('@') {
        if at != 0 && !lower[..at].ends_with(char::is_whitespace) { continue; }
        let tail = &lower[at + 1..];
        let mut matches = names.iter().filter(|(_, name)| {
            tail.strip_prefix(name.to_lowercase().as_str()).is_some_and(|rest| {
                rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with([',', ':', '.', '!', '?'])
            })
        }).collect::<Vec<_>>();
        matches.sort_by_key(|(_, name)| std::cmp::Reverse(name.len()));
        let (id, name) = *matches.first()?;
        if matches.get(1).is_some_and(|other| other.1.to_lowercase() == name.to_lowercase()) { return None; }
        if !ids.contains(id) { ids.push(id.clone()); }
    }
    if ids.is_empty() { ids.extend(names.iter().map(|(id, _)| id.clone())); }
    Some(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn ambiguous_names_cannot_address_the_whole_room() {
        let names = ["Lee", "LEE"].map(|name| (AssistantId::fresh(|_| false).unwrap(), name.to_owned()));
        assert_eq!(recipients("@lee check", &names), None);
    }
}
