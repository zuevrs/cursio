//! What the agent is told of an undo (`files_put_back`): the first names of the files that are back as they were, and how many others there were. What was left as it was is no file that is back.

use super::*;
use crate::checkpoint::{Skipped, Why};

fn report(restored: &[&str], deleted: &[&str]) -> Report {
    Report { restored: restored.iter().map(|name| name.to_string()).collect(), deleted: deleted.iter().map(|name| name.to_string()).collect(), ..Report::default() }
}

/// What a window tells: these names, and this many others.
fn told(names: &[&str], more: usize) -> (Vec<String>, usize) {
    (names.iter().map(|name| name.to_string()).collect(), more)
}

#[test]
fn the_files_put_back_are_told_by_the_first_three_names_and_a_count_of_the_rest() {
    let cases = [
        (report(&[], &[]), told(&[], 0)),
        (report(&["a.rs", "b.rs"], &[]), told(&["a.rs", "b.rs"], 0)),
        // A file that the turn made and the undo took away is a file that is back as it was before the turn too.
        (report(&["a.rs", "b.rs"], &["c.rs"]), told(&["a.rs", "b.rs", "c.rs"], 0)),
        (report(&["a.rs"], &["b.rs", "c.rs", "d.rs", "e.rs"]), told(&["a.rs", "b.rs", "c.rs"], 2)),
        (report(&["a.rs", "b.rs", "c.rs", "d.rs", "e.rs"], &[]), told(&["a.rs", "b.rs", "c.rs"], 2)),
        // A name that is in both lists, or twice in one, is one file.
        (report(&["a.rs"], &["a.rs"]), told(&["a.rs"], 0)),
        (report(&["a.rs", "a.rs", "b.rs"], &[]), told(&["a.rs", "b.rs"], 0)),
    ];
    for (put_back, want) in cases {
        assert_eq!(files_put_back(&put_back), want, "{put_back:?}");
    }
}

#[test]
fn what_was_left_as_it_was_is_not_told_as_back() {
    let left = Report { skipped: vec![Skipped { path: "mine.rs".into(), why: Why::Changed }], ..report(&["a.rs"], &[]) };
    assert_eq!(files_put_back(&left), told(&["a.rs"], 0), "a file that was changed since stays as it is: the agent is not told it is back");
    let only_left = Report { skipped: vec![Skipped { path: "mine.rs".into(), why: Why::Changed }], ..Report::default() };
    assert_eq!(files_put_back(&only_left), told(&[], 0), "nothing is back, so nothing is told");
}

#[test]
fn a_very_long_name_is_cut_whole_and_keeps_its_ending() {
    let long = format!("{}.rs", "e\u{301}".repeat(TOLD_NAME * 3));
    let (names, more) = files_put_back(&report(&[&long], &[]));
    assert_eq!(more, 0);
    assert_eq!(names.len(), 1);
    assert!(names[0].chars().count() <= TOLD_NAME, "{} chars", names[0].chars().count());
    assert!(names[0].ends_with(".rs"), "the end of the name stays: {}", names[0]);
    let chars: Vec<char> = names[0].chars().collect();
    assert!(chars.iter().enumerate().all(|(at, ch)| *ch != '\u{301}' || (at > 0 && chars[at - 1] == 'e')), "no mark is left without its letter: {:?}", names[0]);
}
