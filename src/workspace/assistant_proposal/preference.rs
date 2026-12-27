//! A person decides whether their own statement is a lasting preference.
//! Never infer assent from what the assistant said.
use std::collections::{HashMap, VecDeque};

pub(super) fn statement(raw: &str) -> Option<String> {
    if raw.len() > 2048 || raw.chars().any(char::is_control) || raw.contains(['\u{2028}', '\u{2029}']) {
        return None;
    }
    let text = super::suggestion(raw)?;
    if text != raw || text.ends_with(['?', '？', '؟', '‽']) || text.contains(['=', '/', '\\', '@'])
        || text.split_whitespace().filter(|part| part.chars().any(char::is_alphabetic)).count() < 2
    {
        return None;
    }
    Some(text)
}

/// Bounded, window-local receipts. Never keep dismissed words in the book,
/// or make a failed write count as a decision.
#[derive(Default)]
pub(in crate::workspace) struct Reviewed {
    recent: HashMap<String, HashMap<String, VecDeque<String>>>,
}

impl Reviewed {
    pub(super) fn contains(&self, owner: &str, project: &str, digest: &str) -> bool {
        self.recent.get(owner).and_then(|projects| projects.get(project))
            .is_some_and(|keys| keys.iter().any(|key| key == digest))
    }

    pub(super) fn remember(&mut self, owner: &str, project: &str, digest: String) {
        let keys = self.recent.entry(owner.into()).or_default().entry(project.into()).or_default();
        if keys.contains(&digest) { return; }
        keys.push_back(digest);
        if keys.len() > crate::assistant_memory::MOST_PROPOSED {
            keys.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_statements_can_be_reviewed() {
        for raw in ["Index by region", "Ordina per distanza", "Сначала показывать ошибки"] {
            assert_eq!(statement(raw).as_deref(), Some(raw));
        }
        for raw in ["Sort?", "Choose a format？", "A\nsecond instruction", "See /tmp", "a\tb", "a\u{2028}b",
                    "A = B", "Use a password", "Open `tool`", "a 123", "a\u{202e} b"] {
            assert!(statement(raw).is_none());
        }
    }

    #[test]
    fn dismissal_is_scoped_and_a_changed_preference_is_available() {
        let mut reviewed = Reviewed::default();
        for _ in 0..2 {
            reviewed.remember("a", "p", "digest".into());
        }
        assert!(reviewed.contains("a", "p", "digest"));
        assert!(!reviewed.contains("b", "p", "digest"));
        assert!(!reviewed.contains("a", "q", "digest"));
        assert!(!reviewed.contains("a", "p", "changed"));
        assert_eq!(reviewed.recent["a"]["p"].len(), 1);
        for n in 0..=crate::assistant_memory::MOST_PROPOSED {
            reviewed.remember("b", "p", n.to_string());
        }
        assert!(reviewed.contains("a", "p", "digest"));
    }
}
