//! The sentence for a rate limit that names a wait: a wait of any number of seconds is told in whole minutes, and none of them stops the program.

use super::*;

#[test]
fn a_wait_of_any_number_of_seconds_is_told_in_whole_minutes_and_never_stops_the_program() {
    for secs in [u64::MAX, u64::MAX - 1, u64::MAX - 59, u64::MAX - 60, u64::MAX / 60 * 60, u64::MAX / 60 * 60 + 1] {
        let said = Unreachable::RateLimit { wait_secs: Some(secs) }.words();
        assert!(said.starts_with("GitHub's rate limit is reached; try again in "), "{secs}: {said}");
        // A wait of years is told with a long number, and never with the few digits of one that wrapped round.
        assert!(said.chars().filter(char::is_ascii_digit).count() >= 10, "{secs} seconds are told as a long wait, and not as a short one: {said}");
    }
}
