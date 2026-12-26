//! Project groups index the full row array. Keep those indices, and keep the
//! parallel family annotations aligned even when several siblings move at once.
use std::collections::HashSet;

/// A live Thread must own the entire tab, including floating panes. An
/// unresolved or stale tie cannot stand in for the original tab.
pub(super) fn replaces_tab(
    leaves: &[u32], live: u32, tied: Option<&str>, binding: &str,
) -> bool {
    leaves == [live] && tied == Some(binding)
}

pub(super) fn retain_project_rows<T>(rows: &mut Vec<usize>, nest: &mut Vec<T>, moved: &HashSet<usize>) {
    if !nest.is_empty() {
        let mut positions = rows.iter();
        nest.retain(|_| positions.next().is_none_or(|at| !moved.contains(at)));
    }
    rows.retain(|at| !moved.contains(at));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_single_matching_conversation_can_move() {
        assert!(replaces_tab(&[3], 3, Some("a"), "a"));
        assert!(!replaces_tab(&[3, 5], 3, Some("a"), "a"));
        assert!(!replaces_tab(&[5], 3, Some("a"), "a"));
        assert!(!replaces_tab(&[3], 3, None, "a"));
        assert!(!replaces_tab(&[3], 3, Some("b"), "a"));
    }

    #[test]
    fn sorted_groups_keep_original_places_and_family_links() {
        let mut rows = vec![7, 3, 5, 2, 1];
        let mut nest = vec![0, 1, 2, 3, 4];
        retain_project_rows(&mut rows, &mut nest, &HashSet::from([7, 2, 8]));
        assert_eq!(rows, [3, 5, 1]);
        assert_eq!(nest, [1, 2, 4]);
    }

    #[test]
    fn collapse_restores_the_original_rows_on_the_next_projection() {
        let source = vec![0, 4];
        for (visible, expected) in [(vec![4], vec![0]), (vec![], source.clone()), (vec![0, 4], vec![])] {
            let mut rows = source.clone();
            let mut nest = Vec::<usize>::new();
            retain_project_rows(&mut rows, &mut nest, &visible.into_iter().collect());
            assert_eq!(rows, expected);
            assert!(nest.is_empty());
        }
    }
}
