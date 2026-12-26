//! Search only the labels supplied by the assistant's own destinations.
pub(super) fn index(fields: &[&str]) -> String {
    fields.join("\n").to_lowercase()
}

pub(super) fn matches(index: &str, words: &[&str]) -> bool {
    words.iter().all(|word| index.contains(word))
}

/// A pending, foreign or duplicate pane blocks the saved row until the
/// conflict clears. Picking the first matching pane depends on hash order.
pub(super) fn local_holder<T>(mut claims: impl Iterator<Item = (T, bool)>) -> Result<Option<T>, ()> {
    match claims.next() {
        None => Ok(None),
        Some((pane, true)) if claims.next().is_none() => Ok(Some(pane)),
        _ => Err(()),
    }
}

/// A stale row cannot fall back to another conversation of the same assistant.
pub(super) fn current<T>(seen: u64, revision: Option<u64>, target: Option<&T>, eligible: impl FnOnce(&T) -> bool) -> bool {
    revision == Some(seen) && target.is_none_or(eligible)
}

/// The first answer may supply a binding while the list is open. The pane
/// must still belong to the same assistant in the same Project.
pub(super) fn same_place<A: Eq, P: Eq>(owner: &A, project: &P, now: &A, folder: &P) -> bool {
    owner == now && project == folder
}

/// The palette outlives its row. Match the session as well as the slot, since
/// a retry can attach a conversation while a prompt has the keyboard.
pub(super) fn ticket(owner: &str, revision: u64, binding: &str, generation: u64, session: &str, archived: bool) -> Option<String> {
    if [owner, binding, session].iter().any(|field| field.is_empty() || field.contains(char::is_control)) {
        return None;
    }
    Some(format!("{owner}\t{revision}\t{binding}\t{generation}\t{session}\t{archived}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_live_rows_recover_only_after_the_conflict_clears() {
        for mut claims in [vec![(11, true), (47, false)], vec![(11, true), (47, true)]] {
            for _ in 0..2 {
                assert_eq!(local_holder(claims.iter().copied()), Err(()));
                claims.reverse();
            }
            claims.pop();
            assert_eq!(local_holder(claims.into_iter()), Ok(Some(11)));
        }
        assert_eq!(local_holder([(17, false)].into_iter()), Err(()));
        assert_eq!(local_holder(std::iter::empty::<(u32, bool)>()), Ok(None));
    }

    #[test]
    fn pending_selection_never_follows_a_reassigned_pane() {
        assert!(same_place(&1, &2, &1, &2));
        assert!(!same_place(&1, &2, &1, &3));
        assert!(!same_place(&1, &2, &3, &2));
    }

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

#[cfg(test)]
#[test]
fn retry_and_archive_invalidate_a_pending_edit() {
    let first = ticket("a", 1, "b", 3, "s", false).unwrap();
    for other in [
        ticket("a", 1, "b", 3, "s", true),
        ticket("a", 1, "b", 3, "t", false),
        ticket("a", 1, "b", 4, "s", false),
        ticket("a", 2, "b", 3, "s", false),
        ticket("a", 1, "c", 3, "s", false),
        ticket("x", 1, "b", 3, "s", false),
    ] {
        assert_ne!(other.as_deref(), Some(first.as_str()));
    }
    assert!(ticket("a", 1, "b", 3, "x\ty", false).is_none());
}
