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
    fn a_full_queue_stops_before_reading_any_more_tasks() {
        let tasks = [1, 2, 3];
        let first = highlights(&[], &tasks, |item| {
            assert_eq!(*item, 1);
            true
        }, 1);
        assert_eq!(first, [&1]);
        assert!(highlights(&tasks, &tasks, |_| unreachable!(), 0).is_empty());
    }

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
pub(super) fn highlights<'a, T: PartialEq + 'a>(today: impl IntoIterator<Item = &'a T>, tasks: &'a [T], active: impl Fn(&T) -> bool, limit: usize) -> Vec<&'a T> {
    let mut rows = Vec::new();
    // The limit counts distinct destinations. Check it before looking for
    // another match, even when a long history contains no other questions.
    if limit == 0 {
        return rows;
    }
    let questions = today.into_iter().chain(tasks).filter(|item| active(item));
    let others = tasks.iter().filter(|item| !active(item));
    for item in questions.chain(others) {
        if !rows.contains(&item) {
            rows.push(item);
            if rows.len() == limit {
                break;
            }
        }
    }
    rows
}

/// Only ask the adapter for its current state. A transcript cannot grant
/// dispatch permission, and Resend never starts or repeats a user turn.
#[derive(Default)]
pub(super) struct Recovery {
    requested: Option<(String, bool)>,
}

impl Recovery {
    pub(super) fn reconcile(&mut self, log: &crate::chat::ChatLog, disconnected: bool, send: impl FnOnce() -> bool) {
        use crate::chat::Item;
        if disconnected || log.over || log.agentless || log.asleep || (log.ready && !log.waking) {
            self.requested = None;
            return;
        }
        let Some(session) = log.session.as_deref().filter(|id| !id.is_empty()) else { return };
        if log.previewing() || log.loading_total.is_some() || log.working.is_some() || log.asked().is_some()
            || log.login || log.agent_signing.is_some() || log.items.is_filed() {
            return;
        }
        let start = log.voices.last().map_or(0, |voice| voice.0).max(log.brief_rows).max(log.history);
        let answered = start < log.items.len() && *log.items.memo_for("assistant-restored-answer", start, |rows| {
            let recent = &rows[start..];
            recent.iter().rposition(|row| matches!(row, Item::User { queued: false, .. }))
                .is_some_and(|at| recent[at + 1..].iter().any(|row| matches!(row, Item::Said(text) if !text.trim().is_empty())))
        });
        if !answered && log.resumed.is_none() { return }
        if self.requested.as_ref().is_some_and(|(id, replied)| id == session && (*replied || !answered)) { return }
        if send() {
            self.requested = Some((session.to_owned(), answered));
        }
    }
}
