//! What wants the person, in the order it is taken. The key that goes to the next pane that wants a look and the first tray of the Board take what asks first, then what failed,
//! then what finished while nobody looked (`activity::Stand`); of two that stand alike, the one that has waited longest comes first, and of two that have waited alike the one
//! nearer the tab in front. What finished unseen is news for a day and no longer: after that it counts as seen. And what a pane rang about counts as seen once the person has had the
//! pane in front for a second, so that a pane passed through on the way to another keeps its ring.

use crate::activity::Stand;
use std::cmp::Reverse;
use std::time::Duration;

/// How long a finish that nobody looked at stays news: after a day it counts as seen and the pane stops asking for a look.
pub(super) const UNSEEN_FOR: Duration = Duration::from_secs(24 * 60 * 60);

/// How long a pane must be in front, in a window that is in front, before what it rang about counts as seen.
pub(super) const SEEN_AFTER: Duration = Duration::from_secs(1);

/// What a pane that wants a look is, for the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Want {
    /// How it stands in the one order of agents.
    pub(super) stand: Stand,
    /// For how long it has stood so.
    pub(super) waited: Duration,
    /// How many tabs it is after the one in front, going round: the nearer comes first of two that have waited alike.
    pub(super) steps: usize,
}

impl Want {
    /// What a pane that stands as `stand` for `waited` wants of the person, `steps` tabs after the one in front. None for a pane that wants no look: one that works or is at rest,
    /// and a finish that was not seen for a day (`gone_by`). What asks or failed is never old enough to be let go: it still needs the person.
    pub(super) fn of(stand: Stand, waited: Duration, steps: usize) -> Option<Want> {
        (stand.wants_a_look() && !(stand == Stand::Unread && gone_by(waited))).then_some(Want { stand, waited, steps })
    }

    /// The key that puts wants in order, the first being the one to take: the most pressing, then the longest wait, then the nearest.
    pub(super) fn order(&self) -> (u8, Reverse<Duration>, usize) {
        (self.stand.rank(), Reverse(self.waited), self.steps)
    }
}

/// Whether a finish that nobody looked at for `waited` is old enough to count as seen.
pub(super) fn gone_by(waited: Duration) -> bool {
    waited >= UNSEEN_FOR
}

/// How long a pane must be in front before what it rang about counts as seen: a second. The scripted app and the tests are not made wait, for their clocks do not run between a press
/// and the look at what it did.
pub(super) fn seen_after() -> Duration {
    if cfg!(test) || crate::widgets::deterministic_clock() { Duration::ZERO } else { SEEN_AFTER }
}

/// Whether a pane that has been in front for `looked` has been looked at for as long as `after` asks.
pub(super) fn seen_by(looked: Duration, after: Duration) -> bool {
    looked >= after
}

/// For a card of the Board: how long it has waited, as the order takes it (seconds), which is how long it has stood as it stands for a card that wants a look and nothing for one that
/// does not, so that the cards of what is at work stay where the tabs put them and do not move while their agents work.
pub(super) fn waited_secs(stand: Stand, standing_for: u64) -> u64 {
    if stand.wants_a_look() { standing_for } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn first(mut wants: Vec<Want>) -> Want {
        wants.sort_by_key(Want::order);
        wants[0]
    }

    #[test]
    fn what_asks_comes_before_what_failed_and_that_before_what_finished_whatever_the_waits() {
        let asks = Want::of(Stand::NeedsYou, secs(5), 3).expect("it asks");
        let failed = Want::of(Stand::Failed, secs(500), 1).expect("it failed");
        let unseen = Want::of(Stand::Unread, secs(5_000), 1).expect("it finished");
        assert_eq!(first(vec![unseen, failed, asks]), asks);
        assert_eq!(first(vec![unseen, failed]), failed);
    }

    #[test]
    fn of_two_that_stand_alike_the_one_that_waited_longest_comes_first_and_then_the_nearer() {
        let old = Want::of(Stand::NeedsYou, secs(900), 4).expect("it asks");
        let new = Want::of(Stand::NeedsYou, secs(30), 1).expect("it asks");
        assert_eq!(first(vec![new, old]), old, "the older ask is taken before the nearer one");
        let near = Want::of(Stand::Unread, secs(60), 1).expect("it finished");
        let far = Want::of(Stand::Unread, secs(60), 3).expect("it finished");
        assert_eq!(first(vec![far, near]), near, "two that waited alike: the nearer");
    }

    #[test]
    fn only_what_asks_failed_or_finished_unseen_wants_a_look() {
        for stand in [Stand::Running, Stand::Draft, Stand::Done] {
            assert_eq!(Want::of(stand, secs(10), 1), None, "{stand:?} wants no look");
        }
        for stand in [Stand::NeedsYou, Stand::Failed, Stand::Unread] {
            assert!(Want::of(stand, secs(10), 1).is_some(), "{stand:?} wants one");
        }
    }

    #[test]
    fn a_finish_nobody_looked_at_for_a_day_counts_as_seen_but_an_ask_or_a_failure_never_does() {
        let almost = UNSEEN_FOR - secs(1);
        assert!(Want::of(Stand::Unread, almost, 1).is_some(), "just under a day it is news still");
        assert_eq!(Want::of(Stand::Unread, UNSEEN_FOR, 1), None, "a day on it is let go of");
        assert_eq!(Want::of(Stand::Unread, UNSEEN_FOR * 3, 1), None);
        assert!(Want::of(Stand::NeedsYou, UNSEEN_FOR * 3, 1).is_some(), "a question that waits for days still needs the person");
        assert!(Want::of(Stand::Failed, UNSEEN_FOR * 3, 1).is_some(), "so does a failure");
        assert!(gone_by(UNSEEN_FOR) && !gone_by(almost));
    }

    #[test]
    fn a_pane_counts_as_looked_at_after_a_second_in_front() {
        assert!(!seen_by(Duration::from_millis(999), SEEN_AFTER), "passing through is not looking");
        assert!(seen_by(SEEN_AFTER, SEEN_AFTER));
        assert!(seen_by(secs(30), SEEN_AFTER));
        assert!(seen_by(Duration::ZERO, Duration::ZERO), "where no wait is asked a pane in front is looked at at once");
        assert_eq!(seen_after(), Duration::ZERO, "the tests are not made wait");
    }

    #[test]
    fn a_card_of_the_board_waits_only_where_it_wants_a_look() {
        assert_eq!(waited_secs(Stand::NeedsYou, 90), 90);
        assert_eq!(waited_secs(Stand::Unread, 40), 40);
        assert_eq!(waited_secs(Stand::Running, 600), 0, "the cards of what works keep the order of the tabs");
        assert_eq!(waited_secs(Stand::Done, 600), 0);
    }
}
