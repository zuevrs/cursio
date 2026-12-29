use crate::assistants::id::AssistantId;

/// Only a word starting at a message boundary is an address.
pub fn query(before: &str) -> Option<&str> {
    let (prefix, token) = before.rsplit_once('@')?;
    (prefix.is_empty() || prefix.ends_with(char::is_whitespace) || prefix.ends_with(','))
        .then_some(token).filter(|s| !s.contains(char::is_whitespace))
}

pub fn matches(name: &str, token: &str) -> bool {
    name.to_lowercase().starts_with(&token.to_lowercase())
}

// An unknown or ambiguous address must never silently become a broadcast.
pub fn recipients(text: &str, names: &[(AssistantId, String)]) -> Option<Vec<AssistantId>> {
    let mut ids = Vec::new();
    let mut broadcast = false;
    let lower = text.to_lowercase();
    for (at, _) in lower.match_indices('@') {
        if at != 0 && !lower[..at].ends_with(char::is_whitespace) && !lower[..at].ends_with(',') { continue; }
        let tail = &lower[at + 1..];
        let boundary = |rest: &str| rest.is_empty() || rest.starts_with(char::is_whitespace)
            || rest.starts_with([',', ':', '!', '?']) || rest.strip_prefix('.').is_some_and(|tail| {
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
    if broadcast || ids.is_empty() { return Some(names.iter().map(|(id, _)| id.clone()).collect()); }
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
    fn explicit_broadcast_still_validates_every_address() {
        let names = ["Lee", "Lee Jin", "Mo"].map(|name| (AssistantId::fresh(|_| false).unwrap(), name.to_owned()));
        assert_eq!(recipients("@Lee Jin, ask @MO @mo", &names), Some(vec![names[1].0.clone(), names[2].0.clone()]));
        assert_eq!(recipients("@ALL: check @Mo", &names), recipients("check", &names));
        assert_eq!(recipients("@all @missing", &names), None);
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
