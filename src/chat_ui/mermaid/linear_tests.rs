//! The label of a diagram is outside text, and a run of `<` in it was looked at again, to the end of the label, from each one of them for the `>` that no tag has so far from its `<`: the square of
//! the label, over half a second for the most that is read (`MOST_SOURCE`) and seconds in the test build.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// More than this of one thread's CPU time for the biggest diagram that is read is a fault; read in linear time it takes a few milliseconds.
const MOST: Duration = Duration::from_millis(400);

fn colours() -> Colors {
    let hex = |text: &str| text.to_string();
    Colors { text: hex("#e6e6e6"), dim: hex("#999999"), line: hex("#aaaaaa"), fill: hex("#223344"), stroke: hex("#5588cc"), ground: hex("#101010"), frame: hex("#1a2433") }
}

#[test]
fn a_label_that_is_a_run_of_tag_openers_is_read_in_linear_time_in_every_kind_of_diagram() {
    let run = "<".repeat(MOST_SOURCE - 200);
    for (what, source) in [
        ("a node of a flowchart", format!("flowchart LR\nA[{run}]\n")),
        ("a node of a flowchart, with a `>` at the very end", format!("flowchart LR\nA[{run}>]\n")),
        ("a message", format!("sequenceDiagram\nA->>B: {run}\n")),
        ("a note", format!("sequenceDiagram\nA->>B: x\nNote over A,B: {run}\n")),
    ] {
        let begun = thread_cpu_time();
        let _ = draw(&source, &colours());
        let cpu = thread_cpu_time().saturating_sub(begun);
        assert!(cpu < MOST, "{what}: {cpu:?} for {} bytes", source.len());
    }
}

#[test]
fn a_tag_in_a_label_is_left_out_when_it_is_no_longer_than_a_tag_is_and_a_break_is_a_line() {
    let long = |letters: usize| format!("x<{}>y", "a".repeat(letters));
    assert_eq!(clean_label(&long(23), 80), "xy", "the longest that is a tag");
    assert_eq!(clean_label(&long(24), 80), long(24), "one more is words that have a `<` and a `>` in them");
    assert_eq!(clean_label("a<br/>b<br />c<BR>d", 80), "a\nb\nc\nd");
    assert_eq!(clean_label("<b>bold</b> and <i more", 80), "bold and <i more", "a `<` that no `>` follows is a letter");
}
