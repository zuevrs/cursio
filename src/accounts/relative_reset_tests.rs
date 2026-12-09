//! What an agent says about a limit is outside text (an error body, a page a proxy answered with), and `parse_reset_at` read a span after each `try again in`, `resets in` and the like. The words of
//! the whole rest of the text were cut out for each of them though only the first three are read, so a message of a hundred thousand of them took the square of its size: minutes for a megabyte.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// More than this of one thread's CPU time for a message of a few hundred kilobytes is a fault; read in linear time it takes a few milliseconds.
const MOST: Duration = Duration::from_millis(300);

const NOW: i64 = 1_760_000_000;

#[test]
fn a_message_of_markers_that_name_no_span_is_read_in_linear_time_and_says_no_time() {
    for (what, unit) in [("a marker and a word", "try again in x "), ("a marker and a sentence", "resets in a few minutes. "), ("a marker and a window", "retry in 5 window "), ("every marker", "try again in resets in reset in retry in available in ")] {
        let message = unit.repeat(400_000 / unit.len());
        let begun = thread_cpu_time();
        let found = parse_reset_at(&message, NOW);
        let cpu = thread_cpu_time().saturating_sub(begun);
        assert!(cpu < MOST, "{what}: {cpu:?} for {} bytes", message.len());
        assert_eq!(found, None, "{what}: no time was said");
    }
}

#[test]
fn a_span_after_a_marker_is_read_wherever_in_the_message_it_stands() {
    let said = |words: &str| parse_reset_at(words, NOW);
    assert_eq!(said("Rate limit exceeded. Try again in 5 minutes."), Some(NOW + 300));
    assert_eq!(said("limit reached, resets in 2h"), Some(NOW + 7_200));
    assert_eq!(said("retry in 30s"), Some(NOW + 30));
    assert_eq!(said("unreset in 5 minutes"), None, "a word that only ends in the marker is another word");
    assert_eq!(said("retry in 5h window, retry in 2 hours"), Some(NOW + 7_200), "the span of a window is passed by and the next is read");
    let late = format!("{}try again in 3 hours", "try again in x ".repeat(10_000));
    assert_eq!(said(&late), Some(NOW + 10_800), "the first marker that has a span decides, however many have none before it");
}
