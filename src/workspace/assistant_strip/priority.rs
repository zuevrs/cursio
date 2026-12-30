use super::{MOST, Pulse, groups::Groups};
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

/// Keep the source order within each group. Reserve the last slot for the current
/// assistant only if it would otherwise be hidden. The next row drives the overflow mark.
pub(super) fn visible_rows(
    pulses: impl Iterator<Item = Pulse> + Clone,
    selected: Option<usize>,
) -> (Vec<usize>, Option<Pulse>) {
    let mut ranked = [0, 1, 2].into_iter().flat_map(|group| {
        pulses.clone().enumerate().filter(move |&(_, pulse)| {
            let priority = match pulse {
                Pulse::Waiting => 0,
                Pulse::Done => 1,
                Pulse::Quiet | Pulse::Working | Pulse::Failed => 2,
            };
            priority == group
        })
    });
    let mut rows: Vec<_> = ranked.by_ref().take(MOST).map(|(index, _)| index).collect();
    let mut hidden = ranked.next().map(|(_, pulse)| pulse);
    if let Some(index) = selected.filter(|i| hidden.is_some() && !rows.contains(i) && pulses.clone().nth(*i).is_some()) {
        hidden = rows.pop().and_then(|i| pulses.clone().nth(i));
        rows.push(index);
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

fn urgency(branch: &Branch) -> usize {
    branch.counts.iter().position(|&count| count > 0).unwrap_or(STATES.len())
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
        let mut members = branch.members.clone();
        let mut children = branch.children.clone();
        children.sort_by_key(|&n| (urgency(&nodes[&Some(n)]), n));
        let closed = if let Some(n) = key {
            rows.push(Row::Header(n, depth - 1, branch.counts));
            members.sort_by_key(|&i| rank(lines[i].1));
            filtered || groups.folded(n)
        } else {
            let current = members.iter().position(|&i| Some(i) == selected);
            let (visible, overflow) = visible_rows(members.iter().map(|&i| lines[i].1), current);
            hidden = overflow;
            let mut shown: BTreeSet<_> = visible.into_iter().map(|i| members[i]).collect();
            // The compact list may displace a question for the selected row.
            // Keep every live owner reachable in the same scroll container.
            let prefix = shown.len();
            shown.extend(members.iter().copied().filter(|&i| live(lines[i].1) || required(i)));
            if shown.len() > prefix {
                hidden = members.iter().copied().filter(|i| !shown.contains(i))
                    .map(|i| lines[i].1).min_by_key(|&pulse| rank(pulse));
            }
            members.retain(|i| shown.contains(i));
            members.sort_by_key(|&i| rank(lines[i].1));
            // Emit direct questions first, then urgent branches before idle rows.
            let split = members.partition_point(|&i| lines[i].1 == Pulse::Waiting);
            tail.extend(members.drain(split..).map(Row::Member));
            false
        };
        let keep = |&i: &usize| !closed || Some(i) == selected || live(lines[i].1);
        rows.extend(members.into_iter().filter(keep).map(Row::Member));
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

    #[test]
    fn a_pick_from_overflow_keeps_the_prefix_and_appears_once() {
        let rows = |selected| visible_rows([Quiet; MOST + 8].into_iter(), selected).0;
        let prefix = (0..MOST).collect::<Vec<_>>();
        assert_eq!(rows(None), prefix);
        assert_eq!(rows(Some(1)), prefix);
        assert_eq!(rows(Some(MOST + 8)), prefix);
        let mut picked = prefix;
        picked[MOST - 1] = MOST + 6;
        assert_eq!(rows(Some(MOST + 6)), picked);
        assert_eq!(visible_rows([].into_iter(), None).0.len(), 0);
    }



    #[test]
    fn late_questions_and_unseen_results_yield_their_places_after_reading() {
        let mut states = [Quiet; 10];
        states[5] = Working;
        states[6] = Failed;
        states[7] = Done;
        states[8] = Waiting;
        states[9] = Waiting;
        assert_eq!(visible_rows(states.iter().copied(), Some(9)), (vec![8, 9, 7, 0], Some(Quiet)));
        states[8] = Quiet;
        states[9] = Quiet;
        assert_eq!(visible_rows(states.iter().copied(), None).0, [7, 0, 1, 2]);
        states[7] = Quiet;
        assert_eq!(visible_rows(states.into_iter(), None).0, [0, 1, 2, 3]);
    }

    #[test]
    fn overflow_reports_only_the_highest_remaining_priority() {
        let states = [Waiting, Waiting, Waiting, Waiting, Done, Quiet];
        assert_eq!(visible_rows(states.into_iter(), Some(5)), (vec![0, 1, 2, 5], Some(Waiting)));
        assert_eq!(visible_rows(states.into_iter(), Some(3)), (vec![0, 1, 2, 3], Some(Done)));
        assert_eq!(visible_rows(states.into_iter(), Some(99)), visible_rows(states.into_iter(), None));
    }

    #[test]
    fn every_pick_is_reachable_once_and_only_overflow_opens_the_full_list() {
        for count in 0..=MOST + 12 {
            for selected in 0..=count {
                let (rows, hidden) = visible_rows((0..count).map(|i| [Quiet, Done, Waiting][i % 3]), Some(selected));
                assert_eq!(rows.len(), count.min(MOST));
                assert_eq!(hidden.is_some(), count > MOST);
                assert_eq!(rows.iter().filter(|&&i| i == selected).count(), usize::from(selected < count));
                for (pos, index) in rows.iter().enumerate() {
                    assert!(*index < count && !rows[..pos].contains(index));
                }
            }
        }
    }
}
