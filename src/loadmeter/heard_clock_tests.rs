//! A reading that another computer told holds that computer's clock, and a meter line counts how old a reading is against the clock of this one: a
//! reading is dated by the moment that it was heard, so that two clocks that disagree are not read as a computer that went silent.

use super::*;

const NOW: i64 = 1_700_000_000;

fn told(at: i64) -> Reading {
    Reading { cpu: Some(42.5), memory: 61.0, disk: 78.0, at }
}

#[test]
fn a_heard_reading_is_dated_by_the_moment_it_was_heard_and_keeps_what_it_measured() {
    let mut ring = Ring::default();
    ring.push_heard(told(7), NOW);
    assert_eq!(ring.latest(), Some(&Reading { cpu: Some(42.5), memory: 61.0, disk: 78.0, at: NOW }));
}

/// A far clock that ran behind made every line stale at once, and one that ran ahead kept a computer that had gone silent live until this clock caught up.
#[test]
fn a_far_clock_that_is_wrong_does_not_make_a_live_line_stale_nor_a_silent_one_live() {
    for far in [NOW - 86_400, NOW - 300, NOW - 13, NOW, NOW + 13, NOW + 3_600, 0, i64::MAX] {
        let mut ring = Ring::default();
        ring.push_heard(told(far), NOW);
        assert_eq!(ring.state_at(NOW + STALE_AFTER_SECS), MeterState::Live(clock_hms(NOW)), "a far clock of {far}");
        assert_eq!(ring.state_at(NOW + STALE_AFTER_SECS + 1), MeterState::Stale, "a far clock of {far}");
    }
}
