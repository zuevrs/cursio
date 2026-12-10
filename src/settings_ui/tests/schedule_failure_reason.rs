//! The one line under an automation whose last run failed says why in the first words the run's note has (`failure_reason`): the first line that says something, cut at a whole letter.

use super::*;
use crate::runs::{Run, Status};

fn failed(note: Option<&str>) -> Run {
    Run { id: 1, schedule: "ask".into(), started: 1, finished: Some(2), status: Status::Failed, why: "manual".into(), seats: Vec::new(), note: note.map(str::to_string), read: false }
}

#[test]
fn the_reason_is_the_first_line_that_says_something_and_none_where_the_run_said_nothing() {
    let reason = |note: Option<&str>| schedules::failure_reason(&failed(note));
    assert_eq!(reason(Some("\n   \n  key refused  \nsecond line")).as_deref(), Some("key refused"));
    assert_eq!(reason(None), None);
    assert_eq!(reason(Some("  \n\t\n")), None);
}

#[test]
fn a_long_reason_is_cut_at_a_whole_letter_and_never_inside_a_family_of_emoji_or_a_letter_with_its_accents() {
    let reason = |note: &str| schedules::failure_reason(&failed(Some(note))).expect("a reason");
    assert_eq!(reason(&"a".repeat(300)).chars().count(), 90);
    // The family of four is seven scalar values: it does not fit in the one place left, so it goes whole or not at all.
    let family = format!("{}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466} and more", "a".repeat(88));
    assert_eq!(reason(&family), "a".repeat(88));
    let accents = format!("{}e\u{301}\u{302} and more", "a".repeat(89));
    assert_eq!(reason(&accents), "a".repeat(89));
}
