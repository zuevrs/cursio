//! Which of two readings of one agent's limits was told later: what the feed asks when a read, an answer or what the last run kept would take the place of a reading that is held, and what the file of the
//! last run asks when it is written (`last`). One question with one answer, so that the feed and the file never disagree about which reading stands.
//!
//! A reading carries the time of the clock that stamped it, and a clock can step back after it has stamped something (a person set it, a computer woke with a wrong one, a time server put it right). What it
//! stamped before it stepped is dated in the future, and by its time alone it would stand over every reading that the clock tells next until the clock has caught up: hours, perhaps, of figures that are not
//! the plan's any more. So a time that is further ahead of the clock than `AHEAD` is out of reach: no clock could have told it yet, it comes after every time that one could have, and the first reading that the
//! clock can have told takes its place. Among times that are in reach, and among those that are not, the later is the later one as ever. Within `AHEAD` a time is taken as it is, so that a window whose clock
//! is a little behind another's does not turn its readings away.

use super::{Limits, Shown};

/// How far ahead of the clock the time of a reading may be and still be taken as it is: what is further ahead is out of reach (see above).
pub(super) const AHEAD: i64 = 600;

/// When a reading was told, as far as it puts readings in order: a time that is out of reach of the clock `now` comes after every time that the clock could have told, and among such times the later is the later
/// one, as they were told by the same clock before it stepped. A reading that has no time comes before every one that has.
pub(super) fn told_when(seen_at: i64, now: i64) -> (bool, i64) {
    (seen_at > 0 && seen_at <= now.saturating_add(AHEAD), seen_at)
}

/// Whether something that was told at `told` was told no earlier than something told at `than`, by the clock `now`: the question of `newer` for two plain times (a time that no clock could have told yet is
/// the earlier one, `told_when`), and the same answer at a tie. What the page of the accounts asks where the reading in an account's folder meets the limit that the store kept of it.
pub fn told_no_earlier(told: i64, than: i64, now: i64) -> bool {
    told_when(told, now) >= told_when(than, now)
}

/// Of two readings of one agent's limits, the one that was told later by the clock `now` (`told_when`): the second, where they were told at the same time, for it is the one that was asked for. A held reading
/// that has no window left (every one has reset) says nothing on any card, and it keeps no reading that has one out of its place, whatever time it was told at: one that was told a little ahead of a clock that
/// stepped back, and has run out before the clock caught up, is not the later one against what the files say now.
pub(super) fn newer(first: Option<Limits>, second: Option<Limits>, now: i64) -> Option<Limits> {
    match (first, second) {
        // An explicitly empty report clears older readings. Only windows
        // that actually expired lose to a still-live, earlier reading.
        (Some(first), Some(second)) if first.has_a_window() && first.live(now).is_none() && second.live(now).is_some() => Some(second),
        (Some(first), Some(second)) => Some(if told_no_earlier(second.seen_at, first.seen_at, now) { second } else { first }),
        (first, None) => first,
        (None, second) => second,
    }
}

/// Of two readings of every agent, the one that was told later by the clock `now` (the second, where they were told at the same time).
pub(super) fn newest(first: Shown, second: Shown, now: i64) -> Shown {
    Shown {
        claude: newer(first.claude, second.claude, now),
        codex: newer(first.codex, second.codex, now),
        antigravity: newer(first.antigravity, second.antigravity, now),
        cursor: newer(first.cursor, second.cursor, now),
        grok: newer(first.grok, second.grok, now),
        omp: newer(first.omp, second.omp, now),
    }
}
