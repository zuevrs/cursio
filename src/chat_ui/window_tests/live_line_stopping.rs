//! The line under the last row when a Stop is pressed and when the turn waits on helpers (b2055 and b2059), in a
//! window. A Stop is said by the line in the frame of the press, as the button at the field already says `Stopping…`, with the seconds counted from the
//! press; before this the line stayed silent for ten seconds with the old verb and the old time. A turn whose only work is helpers says what it waits
//! on, the helpers by name (`Waiting on 2 subagents`), where it said `Running 2 subagents`. What each moment says, as data, is in
//! `tests/live_line_waits.rs`. No agent runs: the Thread is told by hand, and the time is the window's motion clock, moved by the test.

use super::live_waits::{Boxes, drawn, hear, pass};
use super::*;
use crate::chat::{CANCELLING, Event};

/// A message that has just been sent to an agent that has said nothing.
fn at_send() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

fn call(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

/// A call that started a helper, as the agent tells it (the kind of the helper is `explore`).
fn helper(id: &str, title: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None }
}

/// The dashes of a name that a run of dashes stands for (the probe's slug puts one for each character that is no letter: a dot, a comma and the spaces round them).
fn squash(words: &str) -> String {
    words.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-")
}

/// What the line says, from the name that says it.
fn says(boxes: &Boxes) -> Option<String> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-says-")).map(squash)
}

/// What is drawn of the line, for the message of a failure.
fn line_names(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-live")).collect()
}

/// The seconds that the line counts, from the name of the box that holds them (`chat-live-time-4s`).
fn counted(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-time-"))
}

/// The end of a call, well.
fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

/// The Thread opened over `told`, drawn until its line has come with the words of what the agent does.
fn at_work(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    (guard, handle, terminal, view)
}

/// The same where the work is set as a person's Thread has it (`Calls::Grouped`): a run of two or more rows of work is one closed line that says how many and not which. MENDED to
/// the new fact of b2032 (say it once): a call or a helper that has a row of its own says the work by that row's shimmer and the line keeps quiet (`say_it_once.rs`), so the words of
/// the line are pinned where no row can say them, as `live_line.rs` pins the words of a call.
fn at_work_in_runs(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = grouped_window(cx, true, told);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    (guard, handle, terminal, view)
}

/// The press of the Stop at the field, as the key and the button ask it.
fn stop(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.stop_for_test(cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_stop_is_said_by_the_line_in_the_frame_of_the_press_and_the_old_words_are_gone(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = at_send();
    told.push(call("t0", "Read src/lib.rs", "read"));
    told.push(ended("t0", "Read src/lib.rs"));
    told.push(call("t1", "Read src/main.rs", "read"));
    let (_guard, handle, _terminal, view) = at_work_in_runs(cx, told);
    assert_eq!(says(&drawn(cx, handle, &view, 860.0, 900.0)).as_deref(), Some("reading-src-main-rs"), "before the Stop the line says what the agent does");
    stop(cx, handle, &view);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(says(&boxes).as_deref(), Some("stopping-the-agent"), "from the press the line says it, with no 300 ms held back and not the old call: {:?}", line_names(&boxes));
    assert!(boxes.contains_key("chat-stopping-mark"), "the button at the field says the same: {:?}", line_names(&boxes));
    assert_eq!(counted(&boxes), None, "no seconds yet: a stop is over in a moment");
}

#[gpui_kit::test]
fn the_line_counts_the_seconds_from_the_press_and_says_that_the_agent_has_not_stopped_at_ten(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = at_send();
    told.push(call("t1", "Read src/main.rs", "read"));
    let (_guard, handle, _terminal, view) = at_work(cx, told);
    stop(cx, handle, &view);
    pass(2_000);
    let early = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(counted(&early), None, "two seconds are not worth saying: {:?}", line_names(&early));
    pass(2_000);
    let four = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(says(&four).as_deref(), Some("stopping-the-agent"), "{:?}", line_names(&four));
    assert_eq!(counted(&four), Some("4s"), "the seconds are those of the Stop, not those of the turn: {:?}", line_names(&four));
    pass(6_500);
    let ten = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(ten.keys().any(|name| name.starts_with("chat-live-not-stopped")), "at ten seconds the line says that the agent has not stopped: {:?}", line_names(&ten));
    assert_eq!(says(&ten).as_deref(), Some("stopping-the-agent"), "and goes on saying Stopping: {:?}", line_names(&ten));
}

#[gpui_kit::test]
fn a_stop_that_another_window_asked_is_said_too_with_no_clock_of_its_own(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = at_send();
    told.push(call("t1", "Read src/main.rs", "read"));
    let (_guard, handle, terminal, view) = at_work(cx, told);
    hear(cx, handle, &terminal, &view, vec![Event::Working { doing: Some(CANCELLING.into()), secs: 5 }]);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(says(&boxes).as_deref(), Some("stopping-the-agent"), "the engine says that it is cancelling, and so does the line: {:?}", line_names(&boxes));
    assert_eq!(counted(&boxes), None, "the press was not here, so there is no clock to count from: {:?}", line_names(&boxes));
}

#[gpui_kit::test]
fn a_turn_that_waits_on_helpers_says_what_it_waits_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = at_send();
    told.push(helper("h1", "Read the parser"));
    told.push(helper("h2", "Write the tests"));
    let (_guard, handle, _terminal, view) = at_work_in_runs(cx, told);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(says(&boxes).as_deref(), Some("waiting-on-2-subagents-read-the-parser-write-the-tests"), "the helpers are named: {:?}", line_names(&boxes));
}

#[gpui_kit::test]
fn one_helper_is_no_wait_on_helpers_and_keeps_its_own_words(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = at_send();
    told.push(call("t0", "Read src/lib.rs", "read"));
    told.push(ended("t0", "Read src/lib.rs"));
    told.push(helper("h1", "Read the parser"));
    let (_guard, handle, _terminal, view) = at_work_in_runs(cx, told);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(says(&boxes).is_some_and(|words| !words.starts_with("waiting-on")), "one helper is a call like another: {:?}", line_names(&boxes));
}

#[gpui_kit::test]
fn helpers_beside_a_call_of_the_agent_say_the_call_that_it_makes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = at_send();
    told.push(helper("h1", "Read the parser"));
    told.push(helper("h2", "Write the tests"));
    told.push(call("t3", "Read src/main.rs", "read"));
    let (_guard, handle, _terminal, view) = at_work_in_runs(cx, told);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(says(&boxes).as_deref(), Some("reading-src-main-rs"), "the agent has a call of its own at work, and that is what it does: {:?}", line_names(&boxes));
}

#[gpui_kit::test]
fn a_stop_while_helpers_work_names_them_in_the_words_of_the_stop(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = at_send();
    told.push(helper("h1", "Read the parser"));
    told.push(helper("h2", "Write the tests"));
    let (_guard, handle, _terminal, view) = at_work(cx, told);
    stop(cx, handle, &view);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(says(&boxes).as_deref(), Some("stopping-the-agent-and-2-subagents"), "the line says what the Stop stops: {:?}", line_names(&boxes));
}
