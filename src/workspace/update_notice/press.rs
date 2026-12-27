use crate::update_check::follow::{Stage, Status};

/// What stands at the right end of an agent's row in the list, as its update stands: the button itself, or the word that says how it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tail {
    /// Nothing is going on: the row's button (or nothing, where its card knows no line).
    Button,
    /// The line runs: a spinner and `Updating`.
    Going,
    /// `Update all` has not come to this row yet: `Waiting`.
    Waiting,
    /// The update took: a tick, and the row says what it is on now.
    Done,
    /// The update failed or needs the person: `Open in Terminal`.
    Terminal,
}

// A failed read leaves the current offer in charge of the retry route.
pub(super) fn follow_tail(stage: &Stage) -> Option<Tail> {
    match stage.status() {
        Some(Status::Took) => Some(Tail::Done),
        Some(Status::Going) => Some(Tail::Going),
        Some(Status::NeedsYou) => Some(Tail::Terminal),
        Some(Status::Failed) => None,
        Some(Status::Waits) | None => Some(Tail::Waiting),
    }
}

// A background refresh can move a row or change its action between paint and release.
// Resolve the displayed offer again, including its confirmation step.
pub(super) fn resolve<T: Eq, A: Eq>(
    rows: &[T],
    expected: &T,
    shown: A,
    current: impl FnOnce(&T) -> A,
) -> Option<usize> {
    let at = rows.iter().position(|row| row == expected)?;
    (current(&rows[at]) == shown).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn losing_the_tab_or_version_read_never_acknowledges_installation() {
        use crate::update_check::follow::{Ending, Seen, ending};
        assert_eq!(follow_tail(&Stage::Typed), Some(Tail::Waiting));
        assert_eq!(follow_tail(&Stage::Typed.after(Seen::Ended)), None);
        let reading = Stage::Running.after(Seen::Ended);
        assert_eq!(follow_tail(&reading), Some(Tail::Going));
        for failure in [Ending::NotEnded, Ending::NotRun, ending(Some("3"), Err("offline".into()))] {
            assert_eq!(follow_tail(&Stage::Over(failure)), None);
        }
        assert_eq!(follow_tail(&Stage::Over(ending(Some("3"), Ok("3".into())))), Some(Tail::Terminal));
        assert_eq!(follow_tail(&Stage::Over(Ending::Took { now: "4".into() })), Some(Tail::Done));
    }

    #[test]
    fn completion_failure_and_retry_follow_only_the_displayed_offer() {
        let first = ("a", 7);
        let target = ("b", 9);
        let other = ("c", 9);
        let mut rows = vec![first, target, other];
        let press = |rows: &[_], shown, actual| resolve(rows, &target, shown, |_| actual);
        assert_eq!(press(&rows, 1, 1), Some(1));
        rows.remove(0);
        assert_eq!(press(&rows, 1, 1), Some(0));
        assert_eq!(press(&rows, 1, 2), None);
        assert_eq!(press(&rows, 2, 2), Some(0));
        rows[0].1 += 1;
        assert_eq!(press(&rows, 2, 2), None);
        rows.clear();
        assert_eq!(press(&rows, 2, 2), None);
    }
}
