//! A selection can be as long as the history of a pane and most of it blank: the lines that come before the words are passed in one go, and the selection is made ready in a
//! moment however many there are.

use super::*;
use std::time::{Duration, Instant};

#[test]
fn a_selection_that_begins_with_a_hundred_thousand_blank_lines_is_made_ready_in_a_moment() {
    let selected = format!("{}the words\n", "\n".repeat(100_000));
    let started = Instant::now();
    let text = for_agent(&selected);
    let took = started.elapsed();
    assert_eq!(text.as_deref(), Some("the words"));
    assert!(took < crate::testkit::slack_for(Duration::from_secs(1)), "a hundred thousand blank lines took {took:?}");
}
