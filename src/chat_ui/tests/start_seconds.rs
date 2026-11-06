//! The line of the start counts its seconds once the start is a long one (fix209, item 3): `Starting omp… 14s` from 6 s on, written as the live
//! line writes `· 40s` of a turn, so that a start that takes long reads as progress and not as a standstill; and the card knows the moments at
//! which its line is different, because nothing else asks for a frame then where motion is off.

use crate::chat_ui::cards::{COUNT_FROM, next_look, starting_words_at, starting_words_for};
use std::time::Duration;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn a_start_says_nothing_of_time_before_six_seconds_and_counts_from_there() {
    assert_eq!(COUNT_FROM, secs(6));
    assert_eq!(starting_words_at("omp", None, Duration::ZERO), "Starting omp\u{2026}");
    assert_eq!(starting_words_at("omp", None, Duration::from_millis(5900)), "Starting omp\u{2026}", "a count that reads 5s is noise");
    assert_eq!(starting_words_at("omp", None, secs(6)), "Starting omp\u{2026} 6s");
    assert_eq!(starting_words_at("omp", None, Duration::from_millis(14_900)), "Starting omp\u{2026} 14s", "whole seconds, cut and not rounded");
    assert_eq!(starting_words_at("omp", None, secs(59)), "Starting omp\u{2026} 59s");
    assert_eq!(starting_words_at("omp", None, secs(75)), "Starting omp\u{2026} 1m 15s", "the live line's own words for a longer time");
    assert_eq!(starting_words_at("omp", None, secs(600)), "Starting omp\u{2026} 10m");
    assert_eq!(starting_words_at("", None, secs(7)), "Starting the agent\u{2026} 7s");
}

#[test]
fn the_first_install_of_an_adapter_keeps_its_own_count_and_is_given_no_second_one() {
    for waited in [0, 5, 6, 30, 200] {
        for told in [0, 2, 3, 40] {
            assert_eq!(starting_words_at("pi", Some(told), secs(waited)), starting_words_for("pi", Some(told)), "told {told} s, waited {waited} s");
        }
    }
}

#[test]
fn the_card_looks_again_when_its_line_is_different_and_not_before() {
    let after = secs(20);
    assert_eq!(next_look(Duration::ZERO, after, true), Some(secs(6)), "the first moment is the count's beginning");
    assert_eq!(next_look(Duration::from_millis(5999), after, true), Some(secs(6)));
    assert_eq!(next_look(secs(6), after, true), Some(secs(7)), "then each second");
    assert_eq!(next_look(Duration::from_millis(6500), after, true), Some(secs(7)));
    assert_eq!(next_look(Duration::from_millis(19_999), after, true), Some(secs(20)), "the end of the wait is a second's end here too");
    assert_eq!(next_look(secs(20), after, true), Some(secs(21)), "and nothing is left of the wait once it is over");
    assert_eq!(next_look(secs(599), after, true), Some(secs(600)), "up to ten minutes the count is told to the second");
    assert_eq!(next_look(secs(600), after, true), Some(secs(660)), "and after them to the minute (`10m`, `11m`)");
    assert_eq!(next_look(secs(659), after, true), Some(secs(660)));
    assert_eq!(next_look(secs(660), after, true), Some(secs(720)));
    // A script's short wait comes before the count's beginning, and is gone once it is over.
    let short = Duration::from_millis(800);
    assert_eq!(next_look(Duration::ZERO, short, true), Some(short));
    assert_eq!(next_look(short, short, true), Some(secs(6)));
    // While the adapter is put on this computer the server tells the seconds, so the card counts none and looks at the end of the wait only.
    assert_eq!(next_look(Duration::ZERO, after, false), Some(after));
    assert_eq!(next_look(secs(19), after, false), Some(after));
    assert_eq!(next_look(secs(20), after, false), None);
    assert_eq!(next_look(secs(300), after, false), None);
}
