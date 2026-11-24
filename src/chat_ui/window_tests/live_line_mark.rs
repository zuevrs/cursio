//! The running mark in front of the live line (his A991e, 2026-11-18, the picture `W_A` of the pair of looks of the work): six dots, two by three, 14 points in all, that make a turn in 950 ms in six
//! steps, in front of the words while the line speaks and on no other row (a row that is at work says it by its own shimmer). It asks `widgets::moves()` first, so that in reduced motion and in
//! a scripted run it stands at its first step in the same box. What the line says is in `window_tests::live_line`; the mark's own table and steps as data are in `work_motion.rs`.

use super::follow_and_line::began;
use super::glyph_field::without_motion;
use super::thought_line::{Drawn, at_rest, ended, message, tell};
use super::*;
use crate::chat::Event;
use crate::widgets;
use std::time::Duration;

/// A message that has just been sent to an agent that has said nothing.
fn at_send() -> Vec<Event> {
    vec![message("fix the build"), Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// The boxes of a frame drawn `ms` of the clock after the last.
fn at(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    frames_of(window, cx)
}

fn placed(boxes: &Drawn, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().filter(|key| key.starts_with("chat-")).collect::<Vec<_>>()))
}

/// The names of the mark in a frame, for a failure to say what stood.
fn of_the_mark(boxes: &Drawn) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-live-mark")).collect()
}

/// The step that the mark stands at in a frame, from the name that the probe was given.
fn step_of(boxes: &Drawn) -> Option<usize> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-mark-step-")).and_then(|step| step.parse().ok())
}

#[gpui_kit::test]
fn the_mark_is_in_front_of_the_words_in_a_box_of_fourteen_points_while_the_line_speaks(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let boxes = at(window, cx, 0);
        assert!(boxes.contains_key("chat-live-line"), "the line speaks: {:?}", boxes.keys().filter(|key| key.starts_with("chat-")).collect::<Vec<_>>());
        let (mark, verb, line) = (placed(&boxes, "chat-live-mark-turning"), placed(&boxes, "chat-live-verb"), placed(&boxes, "chat-live-line"));
        assert_eq!(of_the_mark(&boxes).iter().filter(|name| name.ends_with("turning") || name.ends_with("still")).count(), 1, "one mark: {:?}", of_the_mark(&boxes));
        assert!((mark.2 - 14.0).abs() < 0.01 && (mark.3 - 14.0).abs() < 0.01, "14 points in all: {mark:?}");
        assert!((verb.0 - (mark.0 + mark.2) - S1).abs() < 0.5, "the words begin one gap after the mark: the mark {mark:?}, the verb {verb:?}");
        assert!(((mark.1 + mark.3 / 2.0) - (line.1 + line.3 / 2.0)).abs() < 0.6, "and it stands in the middle of the line: the mark {mark:?}, the line {line:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_mark_comes_and_goes_with_the_words_of_the_line_and_is_on_no_other_row(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(560.0), px(700.0)));
        window.bounds_changed(cx);
        let early = frames_of(window, cx);
        assert!(of_the_mark(&early).is_empty(), "the line waits its 300 ms, and the mark with it: {:?}", of_the_mark(&early));
        at_rest(window, cx);
        let speaking = at(window, cx, 0);
        assert!(speaking.contains_key("chat-live-mark-turning"), "the line speaks, and the mark turns before its words: {:?}", of_the_mark(&speaking));
        // The text of the answer comes: the text is the sign that the agent works, the line says nothing, and so the mark is not there.
        tell(window, cx, &terminal, &view, vec![Event::Said { text: "Here is the first paragraph of the answer.".into(), fresh: true }]);
        for ms in [0, 300, 2_000] {
            let boxes = at(window, cx, ms);
            assert!(of_the_mark(&boxes).is_empty(), "{ms} ms into the answer: no words of the line, no mark: {:?}", of_the_mark(&boxes));
        }
        // A call begins and its row shimmers: the row has no mark either, and it says the work alone.
        tell(window, cx, &terminal, &view, vec![began("t1", "Read src/main.rs", "read")]);
        for ms in [0, 300, 2_000] {
            let boxes = at(window, cx, ms);
            assert!(boxes.contains_key("chat-tool-2"), "{ms} ms: the row of the call is drawn: {:?}", boxes.keys().filter(|key| key.starts_with("chat-")).collect::<Vec<_>>());
            assert!(of_the_mark(&boxes).is_empty(), "{ms} ms: and has no mark in front of it: {:?}", of_the_mark(&boxes));
        }
        // The call ends: no row and no text says the work, and the line comes back after 300 ms with its mark.
        tell(window, cx, &terminal, &view, vec![ended("t1", "Read src/main.rs")]);
        assert!(of_the_mark(&at(window, cx, 299)).is_empty(), "the gap is a moment old: no line, no mark");
        let back = at(window, cx, 1);
        assert!(back.contains_key("chat-live-mark-turning") && back.contains_key("chat-live-line"), "the line is back with its mark: {:?}", of_the_mark(&back));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_mark_makes_a_turn_in_950_milliseconds_in_six_steps_of_the_motion_clock(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let first = at(window, cx, 0);
        let start = step_of(&first).expect("the mark stands at a step");
        assert!(start < 6, "one of six steps: {start}");
        // A turn later it stands at the same step, whatever the step was.
        assert_eq!(step_of(&at(window, cx, 950)), Some(start), "after 950 ms it is where it was");
        assert_eq!(step_of(&at(window, cx, 1_900)), Some(start), "and after two turns");
        // A step is 158.3 ms: a hop of 160 ms always lands on another step, and six of them are about one turn.
        let mut seen = vec![start];
        for _ in 0..6 {
            let step = step_of(&at(window, cx, 160)).expect("the mark stands at a step");
            assert_ne!(Some(&step), seen.last(), "160 ms later it has gone on: {seen:?} then {step}");
            seen.push(step);
        }
        // A frame a moment later is at the same step or the next, never further: the mark is as steady as the clock that it reads.
        let here = step_of(&at(window, cx, 0)).expect("a step");
        let next = step_of(&at(window, cx, 20)).expect("a step");
        assert!((next + 6 - here) % 6 <= 1, "20 ms move it by one step at the most: {here} then {next}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_mark_stands_still_at_its_first_step_in_the_same_box_where_motion_is_not_wanted(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
    })
    .unwrap();
    // Mended to the new fact (his A1083a, b4001; rule 8): the one message of this Thread keeps the strip's room at its left now, and the words are laid out again for it one frame after the pane is measured
    // (what a frame asks of the next is done between two updates, not inside one), so the box of the turning mark is read from the settled frame, as the still one is below.
    super::strip_narrow::settle(cx, handle);
    let turning = cx
        .update_window(handle, |_, window, cx| {
            let boxes = at(window, cx, 0);
            placed(&boxes, "chat-live-mark-turning")
        })
        .unwrap();
    without_motion(cx, |cx| {
        cx.update_window(handle, |_, window, cx| {
            for ms in [0, 158, 1, 316, 475, 950] {
                let boxes = at(window, cx, ms);
                assert!(boxes.contains_key("chat-live-mark-still"), "{ms} ms: it is there and stands still: {:?}", of_the_mark(&boxes));
                assert!(!boxes.contains_key("chat-live-mark-turning"), "{ms} ms: it does not turn: {:?}", of_the_mark(&boxes));
                assert_eq!(step_of(&boxes), Some(0), "{ms} ms: it stands at its first step, whatever the clock says");
                let still = placed(&boxes, "chat-live-mark-still");
                assert!(
                    (still.0 - turning.0).abs() < 0.01 && (still.1 - turning.1).abs() < 0.01 && (still.2 - turning.2).abs() < 0.01 && (still.3 - turning.3).abs() < 0.01,
                    "{ms} ms: in the box of the mark that turns, so that nothing beside it moves when it stops: {still:?} and {turning:?}"
                );
            }
        })
        .unwrap();
    });
}
