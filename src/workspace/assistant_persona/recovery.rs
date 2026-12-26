//! Merge untouched fields before asking for a fresh review.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Original {
    pub name: String,
    pub role: String,
    pub rules: String,
}

impl Original {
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
