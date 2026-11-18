//! A new verb in the live line rolls in (b2044, R29 of the study of how an agent's work is said; `gif_verb_change`; MENDED to the new fact of b2491, his A987a, Cursor's `minHoldMs`
//! and `TextRoll`): the words that stand stay 1200 ms from the frame in which they came in, and then the new words rise three points into their place over 300 ms as they clear and the
//! old words go up and out over the same 300 ms, only where the VERB changes; a new file or command under the same verb takes the place of the old in one frame (after the same
//! hold). It was 150 ms and 100 ms, after 300 ms from the frame that first saw the new words, and a verb that changed again while the last entry was young took the old's place at
//! once. The data is in `tests/verb_entry.rs`.
//!
//! The Thread is a person's (`grouped_window`): a run of two calls is one shut line, so no row says the call that goes on and the line under it does.

use super::follow_and_line::began;
use super::thought_line::{Drawn, at_rest, ended, message, tell};
use super::*;
use crate::chat::Event;
use crate::widgets;
use std::time::Duration;

/// The boxes of a frame drawn `ms` of the clock after the last, with nothing left in them from an earlier frame.
fn at(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    frames_of(window, cx)
}

/// The name that says what the line says, if there is a line.
fn says(boxes: &Drawn) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-says-"))
}

/// The names of the line in a frame, for a failure to say what stood.
fn of_the_line(boxes: &Drawn) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-live")).collect()
}

/// How clear the verb of the line is and how far under its place it stands, as the probe was told in the last frame. The probe adds up the offsets of every motion scope
/// that a box stands in (the list's own among them), so how far the verb is under its place is its offset beyond the line's.
fn verb_now() -> (f32, f32) {
    let verb = crate::probe::drawn_of("chat-live-verb").expect("the verb of the line is drawn");
    let line = crate::probe::drawn_of("chat-live-line").expect("the line is drawn");
    (verb.4, verb.6 - line.6)
}

#[gpui_kit::test]
fn a_new_verb_rolls_in_over_the_old_one_after_the_hold_and_a_new_file_under_the_same_verb_does_not(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![
        message("fix the build"),
        Event::Started,
        Event::Working { doing: None, secs: 0 },
        began("a", "Read src/a.rs", "read"),
        ended("a", "Read src/a.rs"),
        began("b", "cargo build", "execute"),
    ];
    let (_guard, handle, terminal, view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        // The line comes in the third frame of the first drawing, 400 ms after the first (`at_rest` draws three frames 200 ms apart): that is when its words came in, and the clock
        // is 200 ms on from it. Their hold ends at 1200 ms from that frame, 1000 ms from here.
        at_rest(window, cx);
        let first = at(window, cx, 0);
        assert_eq!(says(&first), Some("running-cargo-build"), "a run of two calls is one shut line, and the line says the call that goes on: {:?}", of_the_line(&first));
        assert!(!first.contains_key("chat-live-ghost"), "the first words of a line come with its fade and no entry");

        // The call is over and a read begins: the verb changes. The words that stand are held for 1200 ms from their own frame, and then the new ones roll in as the old ones go.
        tell(window, cx, &terminal, &view, vec![ended("b", "cargo build"), began("c", "Read src/z.rs", "read")]);
        assert_eq!(says(&at(window, cx, 999)), Some("running-cargo-build"), "the old words stand until they have stood for 1200 ms: 300 ms are no hold");
        let coming = at(window, cx, 1);
        assert_eq!(says(&coming), Some("reading-src-z-rs"));
        assert!(coming.contains_key("chat-live-ghost"), "the old words are over the new, going up and out: {:?}", of_the_line(&coming));
        let (clear, under) = verb_now();
        assert!(clear < 0.05, "the new verb has not cleared in the frame that it comes: {clear}");
        assert!((under - 3.0).abs() < 0.2, "and stands three points under its place: {under}");
        // Both moves are the same 300 ms, on the curve of the roll (`Tempo::ROLL`): at 150 ms they are half way.
        let way = widgets::Tempo::ROLL.curve.at(0.5);
        let half = at(window, cx, 150);
        assert!(half.contains_key("chat-live-ghost"), "the old words are on their way at 150 ms of their 300");
        let (clear, under) = verb_now();
        assert!((clear - way).abs() < 0.03 && (under - 3.0 * (1.0 - way)).abs() < 0.1, "the new verb is {way:.2} of the way in at half the roll: {clear}, {under}");
        let over = at(window, cx, 150);
        assert!(!over.contains_key("chat-live-ghost"), "at 300 ms nothing of the old words is left: {:?}", of_the_line(&over));
        let (clear, under) = verb_now();
        assert!(clear > 0.99 && under.abs() < 0.01, "and the verb is whole and in its place: {clear}, {under}");

        // A new file under the same verb takes the place of the old in one frame, once the words that stand have stood for 1200 ms from the frame in which they came: nothing goes up
        // and nothing comes in.
        tell(window, cx, &terminal, &view, vec![ended("c", "Read src/z.rs"), began("d", "Read src/y.rs", "read")]);
        assert_eq!(says(&at(window, cx, 899)), Some("reading-src-z-rs"), "the file waits for the hold too");
        let same = at(window, cx, 1);
        assert_eq!(says(&same), Some("reading-src-y-rs"));
        assert!(!same.contains_key("chat-live-ghost"), "the verb is the same, so no entry: {:?}", of_the_line(&same));
        let (clear, under) = verb_now();
        assert!(clear > 0.99 && under.abs() < 0.01, "{clear}, {under}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn calls_that_each_last_a_moment_make_the_words_change_once_in_a_while_and_not_dance(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![message("fix the build"), Event::Started, began("a", "Read src/a.rs", "read"), ended("a", "Read src/a.rs"), began("b", "Read src/b.rs", "read")];
    let (_guard, handle, terminal, view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        assert_eq!(says(&at(window, cx, 0)), Some("reading-src-b-rs"));
        // The verb changes: it comes in, once the words that stand have stood for 1200 ms (1000 ms from here).
        tell(window, cx, &terminal, &view, vec![ended("b", "Read src/b.rs"), began("c", "cargo test", "execute")]);
        let entered = at(window, cx, 1000);
        assert_eq!((says(&entered), entered.contains_key("chat-live-ghost")), (Some("running-cargo-test"), true), "the first change comes in: {:?}", of_the_line(&entered));
        // It changes again a moment after, inside the hold of the words that came in with it: they stay, and nothing dances.
        at(window, cx, 400);
        tell(window, cx, &terminal, &view, vec![ended("c", "cargo test"), began("d", "Read src/d.rs", "read")]);
        let quick = at(window, cx, 300);
        assert_eq!(says(&quick), Some("running-cargo-test"), "the words that stand are held, not changed at each call: {:?}", of_the_line(&quick));
        assert!(!quick.contains_key("chat-live-ghost"), "and nothing goes up or comes in: {:?}", of_the_line(&quick));
        // Then the next call is over too and another begins: after the hold the line says what the agent does THEN, and the read that went by is never said.
        tell(window, cx, &terminal, &view, vec![ended("d", "Read src/d.rs"), began("e", "Read src/e.rs", "read")]);
        let calm = at(window, cx, 500);
        assert_eq!((says(&calm), calm.contains_key("chat-live-ghost")), (Some("reading-src-e-rs"), true), "after the hold it comes in, and it is the call of that moment: {:?}", of_the_line(&calm));
    })
    .unwrap();
}
