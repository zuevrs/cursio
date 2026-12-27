//! Merge untouched fields before asking for a fresh review.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Original {
    pub name: String,
    pub role: String,
    pub rules: String,
}

// One local undo per window. Never persist history or offer it on a newer revision.
pub(crate) struct Previous<T> {
    pub(super) id: T,
    pub(super) revision: u64,
    pub(super) values: Original,
    pub(super) committed: Original,
}

impl<T: Eq> Previous<T> {
    pub(super) fn available(&self, id: &T, revision: u64, current: &Original) -> bool {
        self.id == *id && self.revision == revision && self.committed == *current
    }
}

impl Original {
    // A second Escape confirms only the exact draft the user was warned about.
    pub(super) fn needs_confirmation(&self, role: &str, rules: &str, warned: Option<&Self>) -> bool {
        let matches = |values: &Self| values.role == role && values.rules == rules;
        !matches(self) && !warned.is_some_and(matches)
    }

    pub(super) fn still_reviewed<T: Eq>(&self, owner: &T, revision: u64, current: &T, seen: u64, preview: Option<&Self>) -> bool {
        owner == current && revision == seen && preview == Some(self)
    }

    // Carry forward changes the author never touched. Keep both versions
    // available when two writers edited the same field.
    pub(super) fn reconcile(&self, draft: &mut Self, latest: &Self) -> bool {
        let merge = |base: &String, mine: &mut String, saved: &String| {
            if mine == base {
                mine.clone_from(saved);
            }
            saved != base && mine != saved
        };
        draft.name.clone_from(&latest.name);
        let role = merge(&self.role, &mut draft.role, &latest.role);
        let rules = merge(&self.rules, &mut draft.rules, &latest.rules);
        role || rules
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_protects_cleared_fields_and_rearms_after_more_typing() {
        let saved = Original { name: "V".into(), role: "a".into(), rules: "b".into() };
        let cleared = Original { rules: String::new(), ..saved.clone() };
        assert!(!saved.needs_confirmation(&saved.role, &saved.rules, None));
        assert!(saved.needs_confirmation(&saved.role, "", None));
        assert!(!saved.needs_confirmation(&saved.role, "", Some(&cleared)));
        assert!(saved.needs_confirmation("", "", Some(&cleared)));
        assert!(saved.needs_confirmation(&saved.role, "c", Some(&cleared)));
    }

    #[test]
    fn undo_requires_the_committed_fields_even_after_a_file_restore() {
        let saved = Original { name: "K".into(), role: "Reader".into(), rules: String::new() };
        let manual = Original { rules: "Use metric units".into(), ..saved.clone() };
        let previous = Previous { id: 8, revision: 3, values: manual.clone(), committed: saved.clone() };
        assert!(previous.available(&8, 3, &saved));
        assert!(!previous.available(&8, 3, &manual));
        assert!(!previous.available(&9, 3, &saved));
        assert!(!previous.available(&8, 4, &saved));
    }

    #[test]
    fn a_previous_review_cannot_authorize_another_profile_revision_or_draft() {
        let first = Original { name: "A".into(), role: "R".into(), rules: "X".into() };
        let cleared = Original { rules: String::new(), ..first.clone() };
        assert!(first.still_reviewed(&1, 2, &1, 2, Some(&first)));
        assert!(!first.still_reviewed(&1, 2, &2, 2, Some(&first)));
        assert!(!first.still_reviewed(&1, 2, &1, 3, Some(&first)));
        assert!(!first.still_reviewed(&1, 2, &1, 2, Some(&cleared)));
        assert!(!first.still_reviewed(&1, 2, &1, 2, None));
    }

    #[test]
    fn concurrent_changes_preserve_unedited_fields_and_detect_repeat_conflicts() {
        let base = Original { name: "A".into(), role: "a".into(), rules: "b".into() };
        let mut mine = Original { rules: String::new(), ..base.clone() };
        let latest = Original { name: "B".into(), role: "c".into(), ..base.clone() };
        assert!(!base.reconcile(&mut mine, &latest));
        assert_eq!(mine.role, latest.role);
        assert!(mine.rules.is_empty());
        let next = Original { rules: "d".into(), ..latest.clone() };
        assert!(latest.reconcile(&mut mine, &next));
        assert!(mine.rules.is_empty());
        let same = mine.clone();
        assert!(!next.reconcile(&mut mine, &same));
    }

    #[test]
    fn rename_and_an_unrelated_update_leave_draft_edits_intact() {
        let saved = Original { name: "Jay".into(), role: "Editor".into(), rules: "Ask first".into() };
        let mut mine = Original { role: "Reader".into(), ..saved.clone() };
        let renamed = Original { name: "Finch".into(), ..saved.clone() };
        assert!(!saved.reconcile(&mut mine, &renamed));
        assert_eq!(mine.name, renamed.name);
        assert_ne!(mine.role, saved.role);
        assert!(!renamed.reconcile(&mut mine, &renamed));
        assert_ne!(mine.role, saved.role);
    }
}
