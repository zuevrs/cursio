//! A new verb in the live line comes in (b2044, R29 of the study of how an agent's work is said; `gif_verb_change`): the new words rise three points into their place over 150 ms as they
//! clear and the old words go up and out over 100 ms, only where the VERB changes and only after the words have stood for 300 ms; a new file or command under the same verb takes the
//! place of the old in one frame, and so does a verb that changes again while the last entry is young. The data is in `tests/verb_entry.rs`.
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
fn a_new_verb_comes_in_over_the_old_one_and_a_new_file_under_the_same_verb_does_not(cx: &mut TestAppContext) {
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
        at_rest(window, cx);
        let first = at(window, cx, 0);
        assert_eq!(says(&first), Some("running-cargo-build"), "a run of two calls is one shut line, and the line says the call that goes on: {:?}", of_the_line(&first));
        assert!(!first.contains_key("chat-live-ghost"), "the first words of a line come with its fade and no entry");

        // The call is over and a read begins: the verb changes. The new words are held for 300 ms, as all words are, and then they come in as the old ones go.
        tell(window, cx, &terminal, &view, vec![ended("b", "cargo build"), began("c", "Read src/z.rs", "read")]);
        assert_eq!(says(&at(window, cx, 299)), Some("running-cargo-build"), "the old words stand until the new have stood for 300 ms");
        let coming = at(window, cx, 1);
        assert_eq!(says(&coming), Some("reading-src-z-rs"));
        assert!(coming.contains_key("chat-live-ghost"), "the old words are over the new, going up and out: {:?}", of_the_line(&coming));
        let (clear, under) = verb_now();
        assert!(clear < 0.05, "the new verb has not cleared in the frame that it comes: {clear}");
        assert!((under - 3.0).abs() < 0.2, "and stands three points under its place: {under}");
        let half = at(window, cx, 75);
        assert!(half.contains_key("chat-live-ghost"), "the old words are on their way at 75 ms of their 100");
        assert!(verb_now().0 > 0.5, "and the new verb is mostly clear: {}", verb_now().0);
        let over = at(window, cx, 75);
        assert!(!over.contains_key("chat-live-ghost"), "at 150 ms nothing of the old words is left: {:?}", of_the_line(&over));
        let (clear, under) = verb_now();
        assert!(clear > 0.99 && under.abs() < 0.01, "and the verb is whole and in its place: {clear}, {under}");

        // A new file under the same verb takes the place of the old in one frame: nothing goes up and nothing comes in.
        tell(window, cx, &terminal, &view, vec![ended("c", "Read src/z.rs"), began("d", "Read src/y.rs", "read")]);
        let same = at(window, cx, 300);
        assert_eq!(says(&same), Some("reading-src-y-rs"));
        assert!(!same.contains_key("chat-live-ghost"), "the verb is the same, so no entry: {:?}", of_the_line(&same));
        let (clear, under) = verb_now();
        assert!(clear > 0.99 && under.abs() < 0.01, "{clear}, {under}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn calls_that_each_last_a_moment_make_the_words_change_and_not_dance(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![message("fix the build"), Event::Started, began("a", "Read src/a.rs", "read"), ended("a", "Read src/a.rs"), began("b", "Read src/b.rs", "read")];
    let (_guard, handle, terminal, view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        assert_eq!(says(&at(window, cx, 0)), Some("reading-src-b-rs"));
        // The verb changes: it comes in.
        tell(window, cx, &terminal, &view, vec![ended("b", "Read src/b.rs"), began("c", "cargo test", "execute")]);
        let entered = at(window, cx, 300);
        assert_eq!((says(&entered), entered.contains_key("chat-live-ghost")), (Some("running-cargo-test"), true), "the first change comes in: {:?}", of_the_line(&entered));
        // It changes again a moment after, inside the calm of 1.2 s from the last entry: the new words take the place at once.
        at(window, cx, 150);
        tell(window, cx, &terminal, &view, vec![ended("c", "cargo test"), began("d", "Read src/d.rs", "read")]);
        let quick = at(window, cx, 300);
        assert_eq!(says(&quick), Some("reading-src-d-rs"));
        assert!(!quick.contains_key("chat-live-ghost"), "a verb that changes again at once is taken in one frame: {:?}", of_the_line(&quick));
        // After the calm the next change of verb comes in again.
        at(window, cx, 1500);
        tell(window, cx, &terminal, &view, vec![ended("d", "Read src/d.rs"), began("e", "cargo clippy", "execute")]);
        let calm = at(window, cx, 300);
        assert_eq!((says(&calm), calm.contains_key("chat-live-ghost")), (Some("running-cargo-clippy"), true), "after the calm it comes in: {:?}", of_the_line(&calm));
    })
    .unwrap();
}
