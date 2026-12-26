//! A starter may only write into an unused composer. Edits can temporarily have no text.
pub(super) fn can_seed(draft: &str, session: bool, editing: bool, attached: bool) -> bool {
    draft.is_empty() && !session && !editing && !attached
}

/// An explicit sidebar visit takes precedence over a saved conversation on first render.
pub(super) fn restore_thread(saved_away: bool, requested_home: bool) -> bool {
    saved_away && !requested_home
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_outcomes_leave_room_for_other_work() {
        let tasks = [1, 1, 2, 3];
        let rows = highlights(&[3], &tasks, |item| *item == 3, 3);
        assert_eq!(rows, [&3, &1, &2]);
    }

    #[test]
    fn replacement_opens_the_thread_but_an_explicit_visit_recovers_home() {
        assert!(restore_thread(true, false));
        assert!(!restore_thread(true, true));
        assert!(!restore_thread(false, false));
        assert!(!restore_thread(false, true));
    }

    #[test]
    fn overnight_work_survives_a_busy_day_without_repeating_live_tasks() {
        let tasks = [1, 2, 3, 4, 5];
        let select = |today: &[i32], limit| highlights(today, &tasks, |n| *n < 3, limit).into_iter().copied().collect::<Vec<_>>();
        assert_eq!(select(&[0, 1, 3, 4], 4), [0, 1, 2, 3]);
        assert_eq!(select(&[3, 4, 5], 2), [1, 2]);
        assert!(select(&[0], 0).is_empty());
        assert_eq!(select(&[], 8), tasks);
    }

    #[test]
    fn only_a_blank_unclaimed_draft_accepts_a_starter() {
        assert!(can_seed("", false, false, false));
        for draft in [" ", "\n", "π", "a pending task"] {
            assert!(!can_seed(draft, false, false, false));
        }
        assert!(!can_seed("", true, false, false));
        assert!(!can_seed("", false, true, false));
        assert!(!can_seed("", false, false, true));
    }
}

/// Today's feed includes decisions and can omit work started on an earlier day.
/// Keep pending decisions ahead of running tasks and recent outcomes.
pub(super) fn highlights<'a, T: PartialEq>(today: &'a [T], tasks: &'a [T], active: impl Fn(&T) -> bool, limit: usize) -> Vec<&'a T> {
    let mut rows = Vec::new();
    for item in today.iter().chain(tasks).filter(|item| active(item)) {
        if rows.len() == limit {
            return rows;
        }
        if !rows.contains(&item) {
            rows.push(item);
        }
    }
    for item in tasks.iter().filter(|item| !active(item)) {
        if rows.len() == limit {
            break;
        }
        if !rows.contains(&item) {
            rows.push(item);
        }
    }
    rows
}
