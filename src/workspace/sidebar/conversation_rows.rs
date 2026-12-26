//! Project groups index the full row array. Keep those indices, and keep the
//! parallel family annotations aligned even when several siblings move at once.
use std::collections::HashSet;

/// A pending pane has no binding yet. The caller first checks the owner
/// and Project from the validated tie. Neither side can silently transition
/// between a pending pane and an unrelated saved Thread.
pub(super) fn replaces_tab(
    leaves: &[u32], live: u32, tied: Option<&str>, binding: Option<&str>,
) -> bool {
    leaves == [live] && tied == binding && binding.is_none_or(|key| !key.is_empty())
}

/// Keep the same fold and exactly the children drawn by the sidebar model.
/// A family never moves in part, even while the model is changing.
pub(super) fn family_at(rows: &[usize], nest: &[crate::sidebar_nest::Nest], at: usize) -> Option<Vec<(usize, crate::sidebar_nest::Nest)>> {
    use crate::sidebar_nest::Nest;
    let pos = rows.iter().position(|&i| i == at)?;
    if rows.len() != nest.len() { return None }
    let Nest::Head(family) = &nest[pos] else { return None };
    let visible = family.kids.checked_sub(family.hidden)?;
    let end = pos.checked_add(visible)?.checked_add(1)?;
    let block = nest.get(pos..end)?;
    if rows[pos..end].iter().copied().collect::<HashSet<_>>().len() != block.len() { return None }
    for (offset, item) in block.iter().skip(1).enumerate() {
        if !matches!(item, Nest::Kid { last } if *last == (offset + 1 == visible)) { return None }
    }
    if matches!(nest.get(end), Some(Nest::Kid { .. })) { return None }
    Some(rows[pos..end].iter().copied().zip(block.iter().cloned()).collect())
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
    fn move_the_visible_family_once_without_unfolding_or_taking_a_neighbour() {
        use crate::sidebar_nest::{Family, Nest};
        let mut head = Family { kids: 3, asking: 0, folded: true, hidden: 2, foldable: 0, key: (None, 42) };
        let rows = [9, 7, 2, 1];
        let parts = [Nest::Alone, Nest::Head(head.clone()), Nest::Kid { last: true }, Nest::Alone];
        assert_eq!(family_at(&rows, &parts, 7).unwrap(), [(7, parts[1].clone()), (2, parts[2].clone())]);
        assert!(family_at(&rows, &parts, 2).is_none());
        assert!(family_at(&rows, &parts[..3], 7).is_none());
        head.hidden = 3;
        let folded = Nest::Head(head);
        assert!(family_at(&[7, 2], &[folded.clone(), Nest::Kid { last: true }], 7).is_none());
        assert_eq!(family_at(&[7, 1], &[folded.clone(), Nest::Alone], 7).unwrap(), [(7, folded)]);
    }

    #[test]
    fn only_a_single_matching_conversation_can_move() {
        assert!(replaces_tab(&[3], 3, Some("a"), Some("a")));
        assert!(!replaces_tab(&[3, 5], 3, Some("a"), Some("a")));
        assert!(!replaces_tab(&[5], 3, Some("a"), Some("a")));
        assert!(!replaces_tab(&[3], 3, None, Some("a")));
        assert!(!replaces_tab(&[3], 3, Some("b"), Some("a")));
    }

    #[test]
    fn a_pending_claim_requires_a_fresh_projection_after_commit() {
        assert!(replaces_tab(&[8], 8, None, None));
        assert!(!replaces_tab(&[8, 1], 8, None, None));
        assert!(!replaces_tab(&[8], 8, Some("other"), None));
        assert!(!replaces_tab(&[8], 8, Some(""), Some("")));
        assert!(replaces_tab(&[8], 8, Some("committed"), Some("committed")));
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
