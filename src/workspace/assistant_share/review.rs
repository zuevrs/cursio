use super::codec::{Words, still_current};

/// The original stays intact even when the recipient declines a field.
#[derive(Clone)]
pub(super) struct Review {
    pub original: String,
    pub source: Words,
    pub selected: Words,
}

impl Review {
    pub fn new(original: String, source: Words) -> Self {
        let selected = Words { name: source.name.clone(), role: source.role.clone(), ..Words::default() };
        Self { original, source, selected }
    }

    pub fn toggle(&self, index: usize) -> Self {
        Self { selected: self.selected.toggled(&self.source, index), ..self.clone() }
    }

    pub fn draft(&self, clipboard: Option<&str>, taken: bool, offered: bool) -> Option<Words> {
        if !still_current(Some(&self.original), clipboard) {
            return None;
        }
        let mut draft = self.selected.clone();
        if taken {
            draft.name.clear();
        }
        if !offered {
            draft.agent.clear();
        }
        draft.encode()?;
        Some(draft)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approve_independently_and_recheck_at_delivery() {
        let source = Words { name: "Ada".into(), role: "Review".into(), instructions: "Ask first".into(), agent: "codex".into() };
        let line = source.encode().unwrap();
        let review = Review::new(line.clone(), Words::decode(&line).unwrap());
        let draft = review.draft(Some(&line), true, true).unwrap();
        assert_eq!(draft, Words { role: source.role.clone(), ..Words::default() });
        let approved = review.toggle(2).toggle(3);
        assert!(approved.draft(None, false, true).is_none());
        assert!(approved.draft(Some("replacement"), false, true).is_none());
        assert_eq!(approved.draft(Some(&line), false, true), Some(source.clone()));
        let missing = approved.draft(Some(&line), true, false).unwrap();
        assert!(missing.agent.is_empty() && missing.name.is_empty());
        assert_eq!(missing.instructions, source.instructions);
        assert!(review.toggle(1).draft(Some(&line), true, true).is_none());
        assert_eq!(review.selected.instructions, "");
    }

    #[test]
    fn instructions_only_need_consent_and_can_be_revoked() {
        let words = Words { instructions: "Compare risks".into(), ..Words::default() };
        let line = words.encode().unwrap();
        let review = Review::new(line.clone(), words.clone());
        assert!(review.draft(Some(&line), false, true).is_none());
        assert_eq!(review.toggle(2).draft(Some(&line), false, true), Some(words));
        assert!(review.toggle(2).toggle(2).draft(Some(&line), false, true).is_none());
    }
}
