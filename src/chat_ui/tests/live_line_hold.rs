//! How long the words of the live line stand before other words take their place (b2491, his A987a «они не упираются прямо в чат»; Cursor's `minHoldMs` 1200 and `TextRoll` 300): the
//! words that came in stay 1200 ms from the frame in which they came in, whatever the agent does meanwhile, and a change of the VERB then rolls in over 300 ms. It was 300 ms from the
//! frame that first saw the new words. The numbers are the window's (`widgets::Dur::HOLD`, `widgets::Tempo::ROLL`), and the line takes them from there. A stop, a retry and a run of
//! pictures are told in their own frame all the same. The data is `Live`, which is told the time and reads no clock; `verb_entry` pins the roll and `window_tests::live_line` draws it.

use crate::chat::Retrying;
use crate::chat_ui::live_line::{Facts, HOLD, Live, ROLL, Stopped};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn doing(words: &str) -> Facts {
    Facts { doing: Some(words.to_string()), ..Facts::default() }
}

/// The verb that the line says at `ms`, with these facts (the line must be up).
fn verb_at(live: &mut Live, t0: Instant, facts: &Facts, ms: u64) -> String {
    live.lay(Some(facts), at(t0, ms), true).line.unwrap_or_else(|| panic!("the line is up at {ms} ms")).line.verb
}

/// A line that says `Working`, whose words came in at 300 ms: the first frame is at `t0`.
fn up(t0: Instant) -> Live {
    let mut live = Live::default();
    live.lay(Some(&Facts::default()), t0, true);
    assert!(live.lay(Some(&Facts::default()), at(t0, 300), true).line.is_some(), "the line comes at 300 ms");
    live
}

#[test]
fn the_hold_and_the_roll_are_the_numbers_of_the_window_and_the_hold_is_not_the_roll() {
    assert_eq!(HOLD, crate::widgets::Dur::HOLD, "the line's hold is the window's hold (Cursor's minHoldMs)");
    assert_eq!(ROLL, crate::widgets::Tempo::ROLL.time, "the line's roll is the window's roll (Cursor's TextRoll)");
    assert_eq!((HOLD, ROLL), (Duration::from_millis(1200), Duration::from_millis(300)));
}

#[test]
fn the_hold_is_counted_from_the_frame_in_which_the_old_words_came_in_and_not_from_the_frame_that_first_saw_the_new_ones() {
    let t0 = Instant::now();
    let mut live = up(t0);
    let reading = doing("Reading a.rs");
    // The call is first seen late, when the hold is nearly over: the words that stand have stood since 300 ms, so they go at 1500 and not at 1450 + 1200.
    assert_eq!(verb_at(&mut live, t0, &reading, 1450), "Working");
    assert_eq!(verb_at(&mut live, t0, &reading, 1499), "Working", "one millisecond short of the 1200");
    assert_eq!(verb_at(&mut live, t0, &reading, 1500), "Reading", "the words that wait take the place in the first frame after the hold");
}

#[test]
fn the_words_that_took_the_place_are_held_for_twelve_hundred_milliseconds_in_their_turn() {
    let t0 = Instant::now();
    let mut live = up(t0);
    let (reading, editing) = (doing("Reading a.rs"), doing("Editing a.rs"));
    assert_eq!(verb_at(&mut live, t0, &reading, 1500), "Reading");
    // The agent goes on at once to another call: its words wait for the 1200 of the words that stand now, from 1500.
    assert_eq!(verb_at(&mut live, t0, &editing, 1600), "Reading");
    assert_eq!(verb_at(&mut live, t0, &editing, 2699), "Reading", "a hold that was over once does not make the next one shorter");
    assert_eq!(verb_at(&mut live, t0, &editing, 2700), "Editing");
}

#[test]
fn the_new_words_are_the_ones_that_the_agent_does_when_the_hold_ends_and_what_it_did_on_the_way_is_not_said() {
    let t0 = Instant::now();
    let mut live = up(t0);
    for (ms, call) in [(400, "Reading a.rs"), (700, "Editing b.rs"), (1000, "Searching for x")] {
        assert_eq!(verb_at(&mut live, t0, &doing(call), ms), "Working", "{call} goes by while the hold is on");
    }
    assert_eq!(verb_at(&mut live, t0, &doing("Running cargo test"), 1500), "Running", "and the call that goes on then is the one said");
}

#[test]
fn a_stop_a_retry_and_a_run_of_pictures_do_not_wait_for_the_hold() {
    let t0 = Instant::now();
    // A stop is told in the frame that it is pressed in.
    let mut live = up(t0);
    let reading = doing("Reading a.rs");
    assert_eq!(verb_at(&mut live, t0, &reading, 400), "Working");
    let stopping = Facts { stopped: Stopped::Pressed(0), ..reading.clone() };
    assert_eq!(verb_at(&mut live, t0, &stopping, 450), "Stopping", "at 450 ms and not at 1500");
    // A retry is told in its own frame too.
    let mut live = up(t0);
    let retrying = Retrying { attempt: 1, of: 3, left: Some(5) };
    let shown = live.lay_with(Some(&Facts::default()), Some(retrying), at(t0, 450), true).line.expect("the line is up");
    assert_eq!(shown.line.verb, "Retrying");
    // A run of pictures has no time to wait for: each frame says what its facts say.
    let mut live = Live::default();
    let steady = |words: &str| Facts { steady: true, ..doing(words) };
    assert_eq!(verb_at(&mut live, t0, &steady("Reading a.rs"), 0), "Reading");
    assert_eq!(verb_at(&mut live, t0, &steady("Editing a.rs"), 10), "Editing");
}

#[test]
fn where_motion_is_not_wanted_the_hold_stands_and_only_the_roll_goes() {
    let t0 = Instant::now();
    let mut live = Live::default();
    live.lay(Some(&Facts::default()), t0, false);
    live.lay(Some(&Facts::default()), at(t0, 300), false);
    let reading = doing("Reading a.rs");
    for ms in [400, 900, 1499] {
        assert_eq!(live.lay(Some(&reading), at(t0, ms), false).line.unwrap().line.verb, "Working", "{ms} ms: reduced motion reads as slowly as any other");
    }
    let taken = live.lay(Some(&reading), at(t0, 1500), false);
    let shown = taken.line.unwrap();
    assert_eq!(shown.line.verb, "Reading");
    assert!(shown.entry.is_none() && !taken.frames, "no roll, and no frame asked for");
}

#[test]
fn a_frame_is_asked_for_while_the_hold_goes_on_so_that_the_new_words_come_in_the_frame_that_ends_it() {
    let t0 = Instant::now();
    let mut live = up(t0);
    let reading = doing("Reading a.rs");
    assert!(live.lay(Some(&reading), at(t0, 400), true).frames, "the hold is on: the line must be drawn again when it is over");
    assert!(live.lay(Some(&reading), at(t0, 1499), true).frames);
    live.lay(Some(&reading), at(t0, 1500), true);
    assert!(live.lay(Some(&reading), at(t0, 1500 + ROLL.as_millis() as u64), true).line.is_some_and(|shown| shown.entry.is_none()));
}
