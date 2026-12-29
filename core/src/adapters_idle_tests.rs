//! When an install that goes on has brought nothing (`grown_at`, the clock behind `idle_for`): the moment is that of the look that found the folder other than the look before found it, and a
//! look that finds the same size leaves it where it was. The tests give the looks the times they want, so none of them waits.

use super::*;

fn seen(who: &str, bytes: Option<u64>, grew: Instant) -> Sized {
    Sized { who: who.into(), at: grew, bytes, looking: false, grew }
}

#[test]
fn a_folder_that_is_found_the_same_keeps_the_moment_it_last_changed() {
    let start = Instant::now();
    let before = seen("Codex", Some(40 << 20), start);
    assert_eq!(grown_at(Some(&before), "Codex", Some(40 << 20), start + Duration::from_secs(90)), start);
    let nothing_yet = seen("Codex", None, start);
    assert_eq!(grown_at(Some(&nothing_yet), "Codex", None, start + Duration::from_secs(90)), start, "no folder at two looks is nothing that came");
}

#[test]
fn a_folder_that_is_found_other_than_before_has_the_moment_of_the_look_that_found_it() {
    let start = Instant::now();
    let later = start + Duration::from_secs(61);
    let before = seen("Codex", Some(40 << 20), start);
    assert_eq!(grown_at(Some(&before), "Codex", Some(41 << 20), later), later, "it came");
    let nothing_yet = seen("Codex", None, start);
    assert_eq!(grown_at(Some(&nothing_yet), "Codex", Some(1 << 10), later), later, "the first bytes are what came, too");
}

#[test]
fn the_first_look_and_the_look_for_another_agent_begin_the_count() {
    let start = Instant::now();
    let later = start + Duration::from_secs(30);
    assert_eq!(grown_at(None, "Codex", None, later), later);
    let before = seen("Claude Code", Some(40 << 20), start);
    assert_eq!(grown_at(Some(&before), "Codex", Some(40 << 20), later), later, "another agent's install does not lend its time");
}
