use super::{MOST, Pulse, groups::Groups};
use std::collections::{BTreeMap, btree_map::Entry};

/// Keep the same prefix when a result is read. An open or live bot outside
/// that prefix gets its own row without displacing another bot.
fn visible_rows(
    pulses: impl Iterator<Item = Pulse>,
    selected: Option<usize>,
    required: impl Fn(usize) -> bool,
) -> (Vec<usize>, Option<Pulse>) {
    let mut rows = Vec::new();
    let mut hidden = None;
    for (i, pulse) in pulses.enumerate() {
        if i < MOST || Some(i) == selected || live(pulse) || required(i) {
            rows.push(i);
        } else if hidden.is_none_or(|held| rank(pulse) < rank(held)) {
            hidden = Some(pulse);
        }
    }
    (rows, hidden)
}

#[derive(Default)]
struct Branch {
    members: Vec<usize>,
    children: Vec<u64>,
    counts: [usize; 5],
    pinned: bool,
}

#[derive(Debug)]
pub(super) enum Row {
    Header(u64, usize, [usize; 5]),
    Member(usize),
}

pub(super) const STATES: [Pulse; 5] = [Pulse::Waiting, Pulse::Failed, Pulse::Done, Pulse::Working, Pulse::Quiet];

fn live(pulse: Pulse) -> bool {
    matches!(pulse, Pulse::Waiting | Pulse::Working)
}

fn rank(pulse: Pulse) -> usize {
    STATES.iter().position(|&state| pulse == state).unwrap()
}

/// Build only from the current window's lines. Propagate each subtree once,
/// even for a long chain of parents with no direct members.
#[cfg(test)]
fn tree(groups: &Groups, lines: &[(&str, Pulse)], selected: Option<usize>) -> (Vec<Row>, Option<Pulse>) {
    tree_with(groups, lines, selected, |_| false)
}

pub(super) fn tree_with(
    groups: &Groups,
    lines: &[(&str, Pulse)],
    selected: Option<usize>,
    required: impl Fn(usize) -> bool,
) -> (Vec<Row>, Option<Pulse>) {
    let mut nodes = BTreeMap::<Option<u64>, Branch>::new();
    for (i, &(id, pulse)) in lines.iter().enumerate() {
        let group = groups.group(id);
        let fresh = !nodes.contains_key(&group);
        let branch = nodes.entry(group).or_default();
        branch.members.push(i);
        branch.counts[rank(pulse)] += 1;
        branch.pinned |= selected == Some(i) || live(pulse);
        if !fresh {
            continue;
        }
        let mut cursor = group;
        while let Some(n) = cursor {
            cursor = groups.parent(n);
            match nodes.entry(cursor) {
                Entry::Occupied(mut parent) => {
                    parent.get_mut().children.push(n);
                    break;
                }
                Entry::Vacant(parent) => parent.insert(Branch::default()).children.push(n),
            }
        }
    }
    nodes.entry(None).or_default();
    let mut order = vec![None];
    let mut pos = 0;
    while pos < order.len() {
        let node = &nodes[&order[pos]];
        order.extend(node.children.iter().copied().map(Some));
        pos += 1;
    }
    for &key in order.iter().rev().flatten() {
        let counts = nodes[&Some(key)].counts;
        let pinned = nodes[&Some(key)].pinned;
        let parent = nodes.get_mut(&groups.parent(key)).unwrap();
        parent.pinned |= pinned;
        for (sum, count) in parent.counts.iter_mut().zip(counts) {
            *sum += count;
        }
    }

    let mut rows = Vec::new();
    let mut hidden = None;
    let mut tail = Vec::new();
    let mut stack = vec![(None, 0, false)];
    while let Some((key, depth, filtered)) = stack.pop() {
        let branch = &nodes[&key];
        let members = &branch.members;
        let mut children = branch.children.clone();
        children.sort_unstable();
        let closed = if let Some(n) = key {
            rows.push(Row::Header(n, depth - 1, branch.counts));
            filtered || groups.folded(n)
        } else {
            let current = members.iter().position(|&i| Some(i) == selected);
            let (visible, overflow) = visible_rows(members.iter().map(|&i| lines[i].1), current, |i| required(members[i]));
            hidden = overflow;
            // Keep ungrouped bots together after the groups, even while waiting.
            tail.extend(visible.into_iter().map(|i| Row::Member(members[i])));
            false
        };
        let keep = |&i: &usize| !closed || Some(i) == selected || live(lines[i].1);
        if key.is_some() {
            rows.extend(members.iter().copied().filter(keep).map(Row::Member));
        }
        for n in children.into_iter().rev() {
            if !closed || nodes[&Some(n)].pinned {
                stack.push((Some(n), depth + 1, closed));
            }
        }
    }
    rows.extend(tail);
    (rows, hidden)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Pulse::*;
    use std::collections::BTreeSet;

    #[test]
    fn even_a_quiet_owner_of_a_hidden_tab_keeps_its_tree() {
        let groups = Groups::default();
        let lines = [("a", Quiet), ("b", Quiet), ("c", Quiet), ("d", Quiet), ("e", Quiet), ("f", Quiet)];
        let (rows, more) = tree_with(&groups, &lines, None, |i| i == 5);
        assert!(rows.iter().any(|row| matches!(row, Row::Member(5))));
        assert_eq!(more, Some(Quiet));
    }

    #[test]
    fn overflow_cannot_bury_a_live_owner_or_steal_a_group_slot() {
        let groups = Groups::read("z\t6", |_| true).unwrap();
        let mut lines = vec![("z", Waiting)];
        let ids = (0..MOST + 5).map(|i| format!("id{i}")).collect::<Vec<_>>();
        lines.extend(ids.iter().map(|id| (id.as_str(), Waiting)));
        lines.push(("focus", Quiet));
        let (rows, more) = tree(&groups, &lines, Some(lines.len() - 1));
        assert!(more.is_none());
        let shown = rows.into_iter().filter_map(|row| match row {
            Row::Member(i) => Some(i),
            _ => None,
        }).collect::<BTreeSet<_>>();
        assert_eq!(shown, (0..lines.len()).collect());
    }

    #[test]
    fn mixed_subtrees_survive_restart_and_recompute_after_attention_clears() {
        let mut groups = Groups::read("a\t7\nb\t9\nc\t9\nd\t4\ne\t9\n>9\t7\n>7\t4\n", |_| true).unwrap();
        let mut lines = [("a", Failed), ("b", Waiting), ("c", Working), ("d", Done), ("e", Quiet), ("x", Quiet)];
        for n in [7, 4] {
            assert!(groups.toggle(n));
        }
        let restored = Groups::read(&groups.encode(), |_| true).unwrap();
        let members = |g: &Groups, input: &[(&str, Pulse)]| tree(g, input, Some(4)).0.into_iter().filter_map(|row| match row {
            Row::Member(i) => Some(i),
            _ => None,
        }).collect::<Vec<_>>();
        let rows = tree(&restored, &lines, Some(4)).0;
        assert!(matches!(rows[0], Row::Header(4, 0, [1, 1, 1, 1, 1])));
        assert!(matches!(rows[2], Row::Header(9, 2, [1, 0, 0, 1, 1])));
        assert_eq!(members(&restored, &lines), [1, 2, 4, 5]);
        let mut direct = restored.clone();
        assert!(direct.closed(9));
        assert!(direct.toggle(9));
        assert!(!direct.closed(9));
        assert_eq!(members(&direct, &lines).len(), lines.len());
        lines[1].1 = Quiet;
        lines[2].1 = Quiet;
        assert_eq!(members(&restored, &lines), [4, 5]);
        assert!(groups.toggle(4));
        assert_eq!(members(&groups, &lines), [3, 4, 5]);
        assert!(groups.toggle(7));
        assert_eq!(members(&groups, &lines), [3, 0, 1, 2, 4, 5]);
        assert!(tree(&groups, &lines[5..], None).0.len() == 1);
    }

    // Selection now extends the stable prefix instead of replacing its last member.
    #[test]
    fn switching_between_visible_bots_keeps_the_prefix_and_open_owners() {
        for selected in [None, Some(0), Some(3), Some(5), Some(7), Some(99)] {
            let (rows, hidden) = visible_rows([Quiet; 8].into_iter(), selected, |i| i == 5 || i == 7);
            assert_eq!(rows, [0, 1, 2, 3, 5, 7]);
            assert_eq!(hidden, Some(Quiet));
        }
    }

    // Reading a result changes its badge only. Neither a member nor its group moves.
    #[test]
    fn clearing_attention_preserves_the_order_of_groups_members_and_ungrouped_bots() {
        let groups = Groups::read("a\t7\nb\t7\nc\t4\nd\t4", |_| true).unwrap();
        let mut lines = [("a", Quiet), ("b", Waiting), ("c", Quiet), ("d", Done), ("e", Quiet), ("f", Waiting)];
        for i in [3, 1, 5, 0, 4, 2] {
            let (rows, hidden) = tree(&groups, &lines, Some(i));
            assert_eq!(hidden, None);
            let order = rows.into_iter().filter_map(|row| match row {
                Row::Member(index) => Some(index),
                _ => None,
            }).collect::<Vec<_>>();
            assert_eq!(order, [2, 3, 0, 1, 4, 5]);
            lines[i].1 = Quiet;
        }
    }

    #[test]
    fn only_hidden_bots_set_the_overflow_badge() {
        let states = [Quiet, Done, Quiet, Quiet, Quiet, Working, Done, Failed, Waiting];
        let rows = |selected| visible_rows(states.into_iter(), selected, |_| false);
        assert_eq!(rows(None), (vec![0, 1, 2, 3, 5, 8], Some(Failed)));
        assert_eq!(rows(Some(7)), (vec![0, 1, 2, 3, 5, 7, 8], Some(Done)));
        assert_eq!(rows(Some(99)), rows(None));
    }

    #[test]
    fn every_pick_is_reachable_once_and_only_overflow_opens_the_full_list() {
        for count in 0..=MOST + 12 {
            for selected in 0..=count {
                let (rows, hidden) = visible_rows((0..count).map(|i| [Quiet, Done, Waiting][i % 3]), Some(selected), |_| false);
                assert_eq!(hidden.is_some(), count > rows.len());
                assert_eq!(rows.iter().filter(|&&i| i == selected).count(), usize::from(selected < count));
                assert!(rows.windows(2).all(|pair| pair[0] < pair[1]));
                assert!(rows.iter().all(|&index| index < count));
            }
        }
    }
}
