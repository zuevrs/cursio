//! Reapply a draft only when another writer changed unrelated settings.
#[derive(PartialEq, Eq)]
pub(super) struct Original {
    pub name: String,
    pub role: String,
    pub rules: String,
}

impl Original {
    pub(super) fn retry_at(&self, latest: &Self, revision: u64) -> Option<u64> {
        (self == latest).then_some(revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrelated_updates_allow_another_review_but_conflicting_edits_require_reopening() {
        let saved = Original { name: "Jay".into(), role: "Editor".into(), rules: "Ask first".into() };
        assert_eq!(saved.retry_at(&saved, 7), Some(7));
        for (name, role, rules) in [("Jay", "", "Ask first"), ("Jay", "Editor", ""), ("Finch", "Editor", "Ask first")] {
            let current = Original { name: name.into(), role: role.into(), rules: rules.into() };
            assert_eq!(saved.retry_at(&current, 8), None);
        }
    }
}
