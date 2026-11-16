//! A new VERB in the live line comes in (b2044, R29 of the study of how an agent's work is said): the new words rise three points into their place over 150 ms as
//! they clear, and the old words go up and out over 100 ms; a new file or command under the same verb takes the place of the old in one frame, and so does a
//! verb that changes again while the last entry is still young; nothing moves where motion is not wanted or in a run of pictures. The data is `Live`, which is
//! told the time and reads no clock; `window_tests::verb_entry` draws it.

use crate::chat_ui::live_line::{Facts, Live};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn doing(words: &str) -> Facts {
    Facts { doing: Some(words.to_string()), ..Facts::default() }
}

/// A line that is up and says `first`: the first frame is at `t0`, and the line is there from 300 ms on.
fn up_with(first: &Facts, t0: Instant) -> Live {
    let mut live = Live::default();
    live.lay(Some(first), t0, true);
    assert!(live.lay(Some(first), at(t0, 300), true).line.is_some(), "the line is up");
    live
}

#[test]
fn a_new_verb_comes_in_over_a_hundred_and_fifty_milliseconds_as_the_old_one_goes_out_over_a_hundred() {
    let t0 = Instant::now();
    let (reading, running) = (doing("Reading src/a.rs"), doing("Running cargo test"));
    let mut live = up_with(&reading, t0);
    assert!(live.lay(Some(&running), at(t0, 400), true).line.unwrap().entry.is_none(), "the new words stand for 300 ms before the line takes them");
    assert!(live.lay(Some(&running), at(t0, 699), true).line.unwrap().entry.is_none());
    let begun = live.lay(Some(&running), at(t0, 700), true);
    let shown = begun.line.expect("the line is there");
    assert_eq!(shown.line.verb, "Running", "the verb is the new one in the frame in which the hold ends");
    let entry = shown.entry.expect("and it comes in");
    assert_eq!((entry.old_verb.as_str(), entry.old_rest.as_str()), ("Reading", "src/a.rs"), "over the words that go out");
    assert_eq!((entry.came, entry.went), (0.0, 0.0), "none of it has moved in the first frame");
    assert!(begun.frames, "and a frame is asked for while it goes on");
    let half = live.lay(Some(&running), at(t0, 775), true);
    let entry = half.line.unwrap().entry.expect("still coming");
    assert!((entry.came - 0.5).abs() < 0.01 && (entry.went - 0.75).abs() < 0.01, "at 75 ms the new words are half in and the old three quarters out: {entry:?}");
    let out = live.lay(Some(&running), at(t0, 800), true).line.unwrap().entry.expect("the new words are still coming");
    assert_eq!(out.went, 1.0, "the old words are gone after 100 ms");
    assert!(out.came < 1.0);
    let over = live.lay(Some(&running), at(t0, 850), true);
    assert!(over.line.unwrap().entry.is_none(), "at 150 ms the new words are in and nothing is left of the entry");
    assert!(!over.frames, "and no frame is asked for: the line at rest asks for none");
}

#[test]
fn a_new_file_or_command_under_the_same_verb_takes_the_place_of_the_old_in_one_frame() {
    let t0 = Instant::now();
    let mut live = up_with(&doing("Reading src/a.rs"), t0);
    let next = doing("Reading src/b.rs");
    live.lay(Some(&next), at(t0, 400), true);
    let taken = live.lay(Some(&next), at(t0, 700), true);
    let shown = taken.line.unwrap();
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str()), ("Reading", "src/b.rs"));
    assert!(shown.entry.is_none(), "the verb did not change, so nothing comes in: {shown:?}");
    assert!(!taken.frames);
}

#[test]
fn a_verb_that_changes_again_while_the_last_entry_is_young_is_taken_in_one_frame() {
    let t0 = Instant::now();
    let mut live = up_with(&doing("Reading src/a.rs"), t0);
    let (running, editing, searching) = (doing("Running cargo test"), doing("Editing src/a.rs"), doing("Searching the code"));
    live.lay(Some(&running), at(t0, 400), true);
    assert!(live.lay(Some(&running), at(t0, 700), true).line.unwrap().entry.is_some(), "the first change of verb comes in");
    // A third of a second later the verb changes again, 300 ms before the words of the last entry are 1.2 s old: it is taken at once.
    live.lay(Some(&editing), at(t0, 800), true);
    let quick = live.lay(Some(&editing), at(t0, 1100), true).line.unwrap();
    assert_eq!(quick.line.verb, "Editing");
    assert!(quick.entry.is_none(), "a run of calls that each last a third of a second does not make the words dance");
    // After the calm of 1.2 s from the first entry (700 ms + 1200 ms) the next change of verb comes in again.
    live.lay(Some(&searching), at(t0, 1950), true);
    let calm = live.lay(Some(&searching), at(t0, 2250), true).line.unwrap();
    assert_eq!(calm.line.verb, "Searching");
    assert!(calm.entry.is_some(), "the next verb comes in: {calm:?}");
}

#[test]
fn where_motion_is_not_wanted_the_verb_is_taken_in_one_frame_and_nothing_asks_for_a_frame() {
    let t0 = Instant::now();
    let mut live = Live::default();
    let reading = doing("Reading src/a.rs");
    live.lay(Some(&reading), t0, false);
    live.lay(Some(&reading), at(t0, 300), false);
    let running = doing("Running cargo test");
    live.lay(Some(&running), at(t0, 400), false);
    let taken = live.lay(Some(&running), at(t0, 700), false);
    let shown = taken.line.unwrap();
    assert_eq!(shown.line.verb, "Running");
    assert!(shown.entry.is_none() && !taken.frames, "no entry and no frame: {shown:?}");
}

#[test]
fn a_run_of_pictures_takes_the_new_verb_in_the_next_frame_with_no_entry() {
    let t0 = Instant::now();
    let steady = |words: &str| Facts { steady: true, ..doing(words) };
    let mut live = Live::default();
    live.lay(Some(&steady("Reading src/a.rs")), t0, true);
    let laid = live.lay(Some(&steady("Running cargo test")), at(t0, 1), true);
    let shown = laid.line.unwrap();
    assert_eq!(shown.line.verb, "Running", "no hold in a run of pictures");
    assert!(shown.entry.is_none(), "and nothing that depends on how long a script took: {shown:?}");
}

#[test]
fn a_line_that_goes_and_comes_back_has_forgotten_the_entry_it_was_in() {
    let t0 = Instant::now();
    let mut live = up_with(&doing("Reading src/a.rs"), t0);
    let running = doing("Running cargo test");
    live.lay(Some(&running), at(t0, 400), true);
    assert!(live.lay(Some(&running), at(t0, 700), true).line.unwrap().entry.is_some());
    live.lay(None, at(t0, 750), true);
    let back = doing("Searching the code");
    live.lay(Some(&back), at(t0, 800), true);
    let again = live.lay(Some(&back), at(t0, 1100), true).line.unwrap();
    assert_eq!(again.line.verb, "Searching");
    assert!(again.entry.is_none(), "it comes as a line comes, with its fade, and not with an entry of a verb that went before it: {again:?}");
}
