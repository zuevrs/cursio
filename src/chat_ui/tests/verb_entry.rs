//! A new VERB in the live line rolls in (b2044, R29 of the study of how an agent's work is said; MENDED to the new fact of b2491, his A987a, Cursor's `minHoldMs` and `TextRoll`):
//! the words that stand stay 1200 ms from the frame in which they came in, and then the new words rise three points into their place over 300 ms as they clear while the old
//! words go up and out over the same 300 ms. It was 150 ms for the new words and 100 for the old, after a hold of 300 ms counted from the frame that first saw the new words,
//! and a verb that changed again while the last entry was young took the old's place in one frame. A new file or command under the same verb takes the place of the old in one
//! frame; nothing moves where motion is not wanted or in a run of pictures. The data is `Live`, which is told the time and reads no clock; `window_tests::verb_entry` draws it.

use crate::chat_ui::live_line::{Facts, HOLD, Live, ROLL};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn doing(words: &str) -> Facts {
    Facts { doing: Some(words.to_string()), ..Facts::default() }
}

/// A line that is up and says `first`: the first frame is at `t0`, and the line is there from 300 ms on, which is when its words came in and their hold begins: they may be
/// replaced from 1500 ms on.
fn up_with(first: &Facts, t0: Instant) -> Live {
    let mut live = Live::default();
    live.lay(Some(first), t0, true);
    assert!(live.lay(Some(first), at(t0, 300), true).line.is_some(), "the line is up");
    live
}

#[test]
fn the_hold_is_twelve_hundred_milliseconds_and_the_roll_is_three_hundred() {
    assert_eq!((HOLD, ROLL), (Duration::from_millis(1200), Duration::from_millis(300)), "Cursor's minHoldMs and TextRoll");
}

#[test]
fn a_new_verb_rolls_in_over_three_hundred_milliseconds_as_the_old_one_goes_out_once_the_old_one_has_stood_twelve_hundred() {
    let t0 = Instant::now();
    let (reading, running) = (doing("Reading src/a.rs"), doing("Running cargo test"));
    let mut live = up_with(&reading, t0);
    assert!(live.lay(Some(&running), at(t0, 400), true).line.unwrap().entry.is_none(), "the old words stand for 1200 ms from their own frame: 300 ms are no hold");
    assert!(live.lay(Some(&running), at(t0, 699), true).line.unwrap().entry.is_none());
    assert!(live.lay(Some(&running), at(t0, 1499), true).line.unwrap().entry.is_none());
    let begun = live.lay(Some(&running), at(t0, 1500), true);
    let shown = begun.line.expect("the line is there");
    assert_eq!(shown.line.verb, "Running", "the verb is the new one in the frame in which the hold ends");
    let entry = shown.entry.expect("and it rolls in");
    assert_eq!((entry.old_verb.as_str(), entry.old_rest.as_str()), ("Reading", "src/a.rs"), "over the words that go out");
    assert_eq!((entry.came, entry.went), (0.0, 0.0), "none of it has moved in the first frame");
    assert!(begun.frames, "and a frame is asked for while it goes on");
    let half = live.lay(Some(&running), at(t0, 1650), true);
    let entry = half.line.unwrap().entry.expect("still rolling");
    assert!((entry.came - 0.5).abs() < 0.01 && (entry.went - 0.5).abs() < 0.01, "at 150 ms the new words are half in and the old half out, over the same 300 ms: {entry:?}");
    let late = live.lay(Some(&running), at(t0, 1799), true).line.unwrap().entry.expect("the roll goes on to 300 ms");
    assert!(late.came < 1.0 && late.went < 1.0, "neither move is over before 300 ms: {late:?}");
    let over = live.lay(Some(&running), at(t0, 1800), true);
    assert!(over.line.unwrap().entry.is_none(), "at 300 ms the new words are in and nothing is left of the roll");
    assert!(!over.frames, "and no frame is asked for: the line at rest asks for none");
}

#[test]
fn a_new_file_or_command_under_the_same_verb_takes_the_place_of_the_old_in_one_frame() {
    let t0 = Instant::now();
    let mut live = up_with(&doing("Reading src/a.rs"), t0);
    let next = doing("Reading src/b.rs");
    live.lay(Some(&next), at(t0, 400), true);
    let held = live.lay(Some(&next), at(t0, 1499), true).line.unwrap();
    assert_eq!(held.line.rest, "src/a.rs", "it too waits for the hold of the words that stand");
    let taken = live.lay(Some(&next), at(t0, 1500), true);
    let shown = taken.line.unwrap();
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str()), ("Reading", "src/b.rs"));
    assert!(shown.entry.is_none(), "the verb did not change, so nothing rolls in: {shown:?}");
    assert!(!taken.frames);
}

#[test]
fn calls_that_each_last_a_third_of_a_second_change_the_words_once_in_a_while_and_what_is_said_is_what_the_agent_does_then() {
    // MENDED to the new fact (b2491): this was "a verb that changes again while the last entry is young is taken in one frame" (a calm of 1.2 s after an entry). The words that stand
    // are now held for 1200 ms from their own frame, whatever comes, so a run of short calls does not make them dance, and the words that take the place of the old are the call at
    // that frame and never one that went by while the hold was on.
    let t0 = Instant::now();
    let mut live = up_with(&doing("Reading src/a.rs"), t0);
    let (running, editing, searching) = (doing("Running cargo test"), doing("Editing src/a.rs"), doing("Searching the code"));
    live.lay(Some(&running), at(t0, 400), true);
    assert!(live.lay(Some(&running), at(t0, 1500), true).line.unwrap().entry.is_some(), "the first change of verb rolls in");
    // The agent goes on from call to call, each a third of a second: the words that came in at 1500 ms stay until 2700.
    live.lay(Some(&editing), at(t0, 1800), true);
    let still = live.lay(Some(&editing), at(t0, 2100), true).line.unwrap();
    assert_eq!(still.line.verb, "Running", "the words that stand are held, not changed at each call");
    let held = live.lay(Some(&searching), at(t0, 2699), true).line.unwrap();
    assert_eq!(held.line.verb, "Running");
    assert!(held.entry.is_none(), "a run of calls that each last a third of a second does not make the words dance");
    let then = live.lay(Some(&searching), at(t0, 2700), true).line.unwrap();
    assert_eq!(then.line.verb, "Searching", "what the agent does THEN is said, and the editing that went by is not");
    assert!(then.entry.is_some(), "and the new verb rolls in: {then:?}");
}

#[test]
fn where_motion_is_not_wanted_the_verb_is_taken_in_one_frame_after_the_hold_and_nothing_asks_for_a_frame() {
    let t0 = Instant::now();
    let mut live = Live::default();
    let reading = doing("Reading src/a.rs");
    live.lay(Some(&reading), t0, false);
    live.lay(Some(&reading), at(t0, 300), false);
    let running = doing("Running cargo test");
    live.lay(Some(&running), at(t0, 400), false);
    assert_eq!(live.lay(Some(&running), at(t0, 1499), false).line.unwrap().line.verb, "Reading", "the hold is for the reader and stays where motion is not wanted");
    let taken = live.lay(Some(&running), at(t0, 1500), false);
    let shown = taken.line.unwrap();
    assert_eq!(shown.line.verb, "Running");
    assert!(shown.entry.is_none() && !taken.frames, "no roll and no frame: {shown:?}");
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
    assert!(live.lay(Some(&running), at(t0, 1500), true).line.unwrap().entry.is_some());
    live.lay(None, at(t0, 1550), true);
    let back = doing("Searching the code");
    live.lay(Some(&back), at(t0, 1600), true);
    let again = live.lay(Some(&back), at(t0, 1900), true).line.unwrap();
    assert_eq!(again.line.verb, "Searching");
    assert!(again.entry.is_none(), "it comes as a line comes, with its fade, and not with an entry of a verb that went before it: {again:?}");
}
