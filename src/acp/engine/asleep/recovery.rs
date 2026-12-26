//! A retry belongs to the profile that asked for sign-in. A matching display name
//! or session id is insufficient. None is the agent's own login.
use std::path::Path;

#[derive(Default)]
pub(crate) struct Recovery {
    pub(crate) reviewing: bool,
    pub(crate) draft: bool,
    changed: bool,
}

impl Recovery {
    pub(crate) fn require_review(&mut self) {
        self.reviewing = true;
    }

    pub(crate) fn finish(&mut self) -> bool {
        std::mem::take(&mut self.reviewing)
    }

    // Latch the mismatch: another restart must not hide an intervening switch.
    pub(crate) fn replacement(&mut self, original: Option<&Path>, started: Option<&Path>) {
        self.changed |= original != started;
    }

    pub(crate) fn accepts(&self, original: Option<&Path>, selected: Option<&Path>) -> bool {
        !self.changed && original == selected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_challenges_have_a_single_completion() {
        let mut recovery = Recovery::default();
        assert!(!recovery.finish());
        recovery.require_review();
        recovery.draft = true;
        recovery.require_review();
        assert!(recovery.finish());
        assert!(!recovery.finish());
        assert!(recovery.draft);
    }

    #[test]
    fn only_the_original_profile_can_reopen_even_after_another_restart() {
        let profiles = [None, Some(Path::new("one/work")), Some(Path::new("two/work"))];
        for source in profiles {
            for started in profiles {
                for selected in profiles {
                    let mut recovery = Recovery::default();
                    recovery.replacement(source, started);
                    recovery.replacement(source, source);
                    assert_eq!(recovery.accepts(source, selected), source == started && source == selected);
                }
            }
        }
    }
}
