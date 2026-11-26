//! The seconds that a Thread at work counts change where they stand. The time of the live line (`10s` into `11s`), the count of a start (`Starting omp… 6s`) and the count of a Stop
//! that the agent has not answered are plain text in digits of one width, which a second changes once, in the frame that tells it: nothing rolls, nothing is held back for the next
//! number, and nothing beside them moves. What does still roll is a count of rows (`Explored 12 files`) and a subagent's words; `count_rolls.rs` has those. No agent runs: the Thread is told
//! by hand, on the window's motion clock, which each test moves a second at a time.
//!
//! The test platform draws every glyph in one width, so no width of digits can be seen in it: the tests that measure run over a text system of their own as well (`over_figures`, in which a `1`
//! is narrow unless the run asks for tabular figures), and say that the box is the same width for every number of the same length, never what the width is.

use super::live_waits::{Boxes, Placed, drawn, hear, pass};
use super::tabular_figures::over_figures;
use super::*;
use crate::chat::Event;
use crate::widgets;

fn at_send() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

fn the_agent_is_not_up() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: None }]
}

fn placed(boxes: &Boxes, name: &str) -> Placed {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().filter(|key| key.starts_with("chat-")).collect::<Vec<_>>()))
}

/// The names of a frame that say that a count rolls: a rolling count has a second name, which ends so.
fn rolling(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.ends_with("-rolling")).collect()
}

/// The seconds that the line counts, from the name of the box that holds them (`chat-live-time-4s`).
fn counted(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-time-"))
}

/// What the line draws that is not its time: the boxes of the line, its words and its mark, as they stand. The mark says its pose in a second name of its own, the one thing that is
/// allowed to change with the clock, so the names that say a step or a pose are left out.
fn beside_the_time(boxes: &Boxes) -> Vec<(String, Placed)> {
    boxes
        .iter()
        .filter(|(name, _)| {
            name.starts_with("chat-live") && !name.starts_with("chat-live-time") && !name.starts_with("chat-live-mark-eyes-")
        })
        .map(|(name, at)| (name.clone(), *at))
        .collect()
}

/// The two boxes begin at one point and are as tall as each other.
fn same_place(one: Placed, other: Placed) -> bool {
    (one.0 - other.0).abs() < 0.01 && (one.1 - other.1).abs() < 0.01 && (one.3 - other.3).abs() < 0.01
}

/// The Thread opened over `told`, drawn until its line has come.
fn at_work(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    (guard, handle, terminal, view)
}

fn the_time_of_the_line_counts_a_second_at_a_time_where_it_stands(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = at_work(cx, at_send());
    hear(cx, handle, &terminal, &view, vec![Event::Working { doing: None, secs: 10 }]);
    let first = drawn(cx, handle, &view, 860.0, 900.0);
    let (time, rest) = (placed(&first, "chat-live-time"), beside_the_time(&first));
    assert!(!rest.is_empty(), "the line has its words: {:?}", first.keys().filter(|name| name.starts_with("chat-live")).collect::<Vec<_>>());
    assert_eq!(counted(&first), Some("10s"), "the line says ten seconds from the tenth");
    // Eight seconds, one at a time: the box says the second that was told in the frame that is told it, never rolls, and stays where it was.
    let mut widths = vec![time.2];
    for secs in 11..=18u64 {
        pass(1_000);
        hear(cx, handle, &terminal, &view, vec![Event::Working { doing: None, secs }]);
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(rolling(&boxes).is_empty(), "{secs} s: nothing of the time rolls: {:?}", rolling(&boxes));
        assert_eq!(counted(&boxes), Some(format!("{secs}s").as_str()), "{secs} s: the box says the second that was told, with no number held back for the next");
        let now = placed(&boxes, "chat-live-time");
        assert!(same_place(now, time), "{secs} s: the time stands where it stood: {now:?} and {time:?}");
        widths.push(now.2);
        assert_eq!(beside_the_time(&boxes), rest, "{secs} s: nothing else of the line moved");
    }
    // Every number of two digits is told the same width by the engine's own measure (in the run over the narrow ones, a `1` is narrow unless the run asks for tabular figures).
    assert!(widths.iter().all(|width| (width - widths[0]).abs() < 0.01), "the time is the same width at every second from 10 to 18: {widths:?}");
}

#[gpui_kit::test]
fn the_time_of_the_line_counts_a_second_at_a_time_in_the_frame_that_tells_it_and_never_rolls(cx: &mut TestAppContext) {
    the_time_of_the_line_counts_a_second_at_a_time_where_it_stands(cx);
}

#[test]
fn the_time_of_the_line_is_told_one_width_for_every_digit_in_a_text_system_with_narrow_ones() {
    over_figures("the_time_of_the_line_is_told_one_width_for_every_digit", the_time_of_the_line_counts_a_second_at_a_time_where_it_stands);
}

fn the_count_of_a_stop_goes_up_a_second_at_a_time_where_it_stands(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let mut told = at_send();
    told.push(Event::ToolBegan { id: "t1".into(), title: "Read src/main.rs".into(), kind: "read".into(), parent: None, agent: None, args: None });
    let (_guard, handle, _terminal, view) = at_work(cx, told);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.stop_for_test(cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let mut first: Option<Placed> = None;
    let mut widths = Vec::new();
    for secs in 1..=9u64 {
        pass(1_000);
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(rolling(&boxes).is_empty(), "{secs} s after the press: nothing of the count rolls: {:?}", rolling(&boxes));
        if secs < 3 {
            assert_eq!(counted(&boxes), None, "{secs} s after the press: two seconds are not worth saying");
            continue;
        }
        assert_eq!(counted(&boxes), Some(format!("{secs}s").as_str()), "{secs} s after the press: the count is that of the Stop, a second at a time");
        let now = placed(&boxes, "chat-live-time");
        assert!(first.is_none_or(|at| same_place(now, at)), "{secs} s: the count stands where it stood: {now:?} and {first:?}");
        first.get_or_insert(now);
        widths.push(now.2);
    }
    assert!(widths.iter().all(|width| (width - widths[0]).abs() < 0.01), "the count is one width at every second from 3 to 9: {widths:?}");
}

#[gpui_kit::test]
fn the_count_of_a_stop_goes_up_a_second_at_a_time_and_never_rolls(cx: &mut TestAppContext) {
    the_count_of_a_stop_goes_up_a_second_at_a_time_where_it_stands(cx);
}

#[test]
fn the_count_of_a_stop_is_told_one_width_for_every_digit_in_a_text_system_with_narrow_ones() {
    over_figures("the_count_of_a_stop_is_told_one_width_for_every_digit", the_count_of_a_stop_goes_up_a_second_at_a_time_where_it_stands);
}

fn the_count_of_a_start_changes_each_second_where_it_stands(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_agent_is_not_up());
    drawn(cx, handle, &view, 860.0, 900.0);
    // The count begins at six seconds of the start and goes on a second at a time; the line is told the time by the clock, as the live line is.
    let mut seen: Vec<(u64, Boxes)> = Vec::new();
    for secs in 1..=19u64 {
        pass(1_000);
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        if secs >= 6 {
            assert!(rolling(&boxes).is_empty(), "{secs} s into the start: nothing rolls: {:?}", rolling(&boxes));
            seen.push((secs, boxes));
        }
    }
    assert_eq!(seen.len(), 14, "a look each second from the sixth to the nineteenth");
    let first = placed(&seen[0].1, "chat-starting");
    for (secs, boxes) in &seen {
        let line = placed(boxes, "chat-starting");
        assert!(same_place(line, first), "{secs} s: the line stands where it stood: {line:?} and {first:?}");
    }
    // The line is one width for every count of the same number of digits: the single digits of 6 to 9 and the two digits of 10 to 19.
    for (shape, what) in [(6..=9u64, "one digit"), (10..=19u64, "two digits")] {
        let widths: Vec<f32> = seen.iter().filter(|(secs, _)| shape.contains(secs)).map(|(_, boxes)| placed(boxes, "chat-starting").2).collect();
        assert!(widths.iter().all(|width| (width - widths[0]).abs() < 0.01), "the line of a start is one width while its count has {what}: {widths:?}");
    }
    // And its words are a box of their own, so that what changes is told apart from the spinner beside it.
    let words: Vec<f32> = seen.iter().filter(|(secs, _)| (10..=19).contains(secs)).map(|(_, boxes)| placed(boxes, "chat-starting-words").2).collect();
    assert!(words.iter().all(|width| (width - words[0]).abs() < 0.01), "the words of the start are one width from 10 to 19: {words:?}");
}

#[gpui_kit::test]
fn the_count_of_a_start_changes_each_second_in_place(cx: &mut TestAppContext) {
    the_count_of_a_start_changes_each_second_where_it_stands(cx);
}

#[test]
fn the_count_of_a_start_is_told_one_width_for_every_digit_in_a_text_system_with_narrow_ones() {
    over_figures("the_count_of_a_start_is_told_one_width_for_every_digit", the_count_of_a_start_changes_each_second_where_it_stands);
}
