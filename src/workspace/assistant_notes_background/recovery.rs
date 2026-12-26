use super::{Do, First, Pause, Stage};

/// A skip can follow a failed run. Only the last actual run decides whether to retry.
pub(super) fn retryable(stage: Option<Stage>) -> bool {
    matches!(stage, Some(Stage::Failed | Stage::TimedOut | Stage::Offline))
}

/// A skipped tick must never turn an uncertain start into a second launch.
pub(super) fn needs_check(stage: Option<Stage>, missed: bool) -> bool {
    retryable(stage) || (missed && matches!(stage, None | Some(Stage::Finished)))
}

pub(super) fn available(first: First, able: bool, open: bool, within_limits: bool, needs_check: bool, failures: usize) -> Vec<Do> {
    let may = able && within_limits && !open;
    let mut acts = Vec::new();
    match first {
        First::Trial if may => acts.push(Do::Try),
        First::SwitchOn if able && !open => acts.push(Do::TurnOn),
        First::Running => {
            acts.push(Do::Pause);
            if needs_check && may {
                acts.push(Do::Check);
            }
        }
        First::Paused(why) if able && !open => {
            if may && (why == Pause::Changed || (why == Pause::Failures && failures > 0) || needs_check) {
                acts.push(Do::Check);
            }
            acts.push(Do::Resume);
        }
        _ => {}
    }
    acts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hold_is_answered_only_after_a_known_outcome() {
        for stage in [Stage::Unproven, Stage::Waiting, Stage::Running, Stage::Blocked, Stage::Claimed, Stage::Interrupted] {
            assert!(!needs_check(Some(stage), true));
        }
        assert!(needs_check(Some(Stage::Finished), true));
        assert!(!needs_check(Some(Stage::Finished), false));
        assert!(needs_check(None, true));
    }

    #[test]
    fn one_failed_run_can_be_checked_again_without_rearming() {
        for stage in [Stage::Failed, Stage::TimedOut, Stage::Offline] {
            let retry = retryable(Some(stage));
            assert_eq!(available(First::Running, true, false, true, retry, 1), [Do::Pause, Do::Check]);
            assert_eq!(available(First::Running, true, true, true, retry, 1), [Do::Pause]);
            assert_eq!(available(First::Running, false, false, true, retry, 1), [Do::Pause]);
            assert_eq!(available(First::Running, true, false, false, retry, 1), [Do::Pause]);
        }
        for stage in [Stage::Finished, Stage::Waiting, Stage::Stopped, Stage::Unproven] {
            assert!(!retryable(Some(stage)));
        }
        assert!(!retryable(None));
    }
}
