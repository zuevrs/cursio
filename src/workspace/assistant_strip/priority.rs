use super::{MOST, Pulse};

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

pub(super) fn group_rows(visible: &mut [usize], item: impl Fn(usize) -> (Pulse, Option<u64>)) {
    visible.sort_by_key(|&i| {
        let (pulse, group) = item(i);
        (!matches!(pulse, Pulse::Waiting), group.unwrap_or(u64::MAX))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use Pulse::*;

    #[test]
    fn a_group_stays_together_without_displacing_a_question_or_reordering_others() {
        let lines = [(Waiting, None), (Done, Some(1)), (Done, None), (Working, None), (Quiet, Some(1))];
        let mut visible = [0, 1, 2, 3, 4];
        group_rows(&mut visible, |i| lines[i]);
        assert_eq!(visible, [0, 1, 4, 2, 3]);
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
