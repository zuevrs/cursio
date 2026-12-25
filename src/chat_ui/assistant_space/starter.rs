//! A starter may only write into an unused composer. Edits can temporarily have no text.
pub(super) fn can_seed(draft: &str, session: bool, editing: bool) -> bool {
    draft.is_empty() && !session && !editing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_blank_unclaimed_draft_accepts_a_starter() {
        assert!(can_seed("", false, false));
        for draft in [" ", "\n", "π", "a pending task"] {
            assert!(!can_seed(draft, false, false));
        }
        assert!(!can_seed("", true, false));
        assert!(!can_seed("", false, true));
    }
}
