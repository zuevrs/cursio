//! Search only the labels supplied by the assistant's own destinations.
pub(super) fn index(fields: &[&str]) -> String {
    fields.join("\n").to_lowercase()
}

pub(super) fn matches(index: &str, words: &[&str]) -> bool {
    words.iter().all(|word| index.contains(word))
}

/// A stale row cannot fall back to another conversation of the same assistant.
pub(super) fn current<T>(seen: u64, revision: Option<u64>, target: Option<&T>, eligible: impl FnOnce(&T) -> bool) -> bool {
    revision == Some(seen) && target.is_none_or(eligible)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combine_owner_role_project_and_title_in_any_order() {
        let row = index(&["Éva", "Review changes", "Garden", "Test roses"]);
        assert!(matches(&row, &["ros", "éva", "gard", "review"]));
        assert!(matches(&row, &[]));
        assert!(!matches(&row, &["ros", "orchard"]));
    }

    #[test]
    fn same_title_in_two_projects_stays_scoped() {
        let rows = ["Garden", "Library"].map(|project| index(&["Ada", project, "Review"]));
        assert_eq!(rows.iter().filter(|row| matches(row, &["review"])).count(), 2);
        assert_eq!(rows.iter().position(|row| matches(row, &["review", "lib"])), Some(1));
    }

    #[test]
    fn recheck_the_exact_target_even_if_the_assistant_is_unchanged() {
        let eligible = |id: &u64| *id == 7;
        assert!(current(3, Some(3), Some(&7), eligible));
        assert!(!current(3, Some(3), Some(&8), eligible));
        assert!(!current(3, Some(4), Some(&7), eligible));
        assert!(!current(3, None, None, eligible));
    }
}
