//! A Stop that the agent does not hear: a turn that goes on after the first Stop stood on `Stopping…` for ever, because a press on it sends nothing
//! and the one thing that ends a program that ignores a stop is a second one. After ten seconds the Thread says that the agent has not stopped,
//! the button is the live square again with the tip `Force stop`, and a press on it sends that second stop, which the engine reads as leave. No
//! agent runs: the Thread is told by hand, what the window says to the agent is read from `said_so`, and the time is the window's motion clock,
//! which the test moves.

use super::super::live_line::not_stopped_words;
use super::super::view_draft::{FORCE_STOP, STOP_WAIT, StopLook, StopWait, stop_words};
use super::live_waits::{Boxes, drawn, hear, pass};
use super::*;
use crate::chat::{CANCELLING, Event};
use std::time::{Duration, Instant};

/// A turn that runs: his message, the start, and what the agent does.
fn a_turn_that_runs() -> Vec<Event> {
    vec![
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("thinking".into()), secs: 3 },
    ]
}

/// What the line of the Thread says of a Stop that was not heard, from the name of its probe.
fn not_stopped(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-not-stopped-says-"))
}

/// What is drawn of the Stop and of the line, for the message of a failure.
fn stops(boxes: &Boxes) -> Vec<&str> {
    boxes
        .keys()
        .map(String::as_str)
        .filter(|name| name.starts_with("chat-stop") || name.starts_with("chat-stopping") || name.starts_with("chat-force") || name.starts_with("chat-live"))
        .collect()
}

/// The press of a control, in the window, by the name that a script knows it by.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, name)).expect("the window is open");
}

#[gpui_kit::test]
fn a_stop_that_the_agent_does_not_hear_is_a_force_stop_after_ten_seconds_and_its_press_is_the_second_stop(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_runs());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    let running = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(running.contains_key("chat-live-line") && running.contains_key("chat-stop-mark"), "a turn at work, with its line and its Stop: {:?}", stops(&running));
    assert_eq!(not_stopped(&running), None, "nothing is said of a stop that nobody asked for: {:?}", stops(&running));

    // The press is the first stop, and the engine says that it is cancelling, as it does at the first one; the agent hears nothing and goes on.
    forget_told();
    press(cx, handle, "chat-stop");
    assert_eq!(said_so(), vec![crate::chat::Input::Cancel], "the press is the first stop");
    let first = hear(cx, handle, &terminal, &view, vec![Event::Working { doing: Some(CANCELLING.into()), secs: 4 }]);
    assert!(first.contains_key("chat-stopping-mark") && !first.contains_key("chat-force-stop"), "from the press it is Stopping: {:?}", stops(&first));

    // At nine seconds nothing is changed: a press sends nothing, the button is the Stopping one and the line says nothing of the agent.
    pass(9_000);
    let waiting = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(waiting.contains_key("chat-stopping-mark"), "at 9 s the button is still Stopping: {:?}", stops(&waiting));
    assert!(!waiting.contains_key("chat-stop-mark") && !waiting.contains_key("chat-force-stop"), "and not the square of Stop or Force stop: {:?}", stops(&waiting));
    assert_eq!(not_stopped(&waiting), None, "the line has not said anything yet: {:?}", stops(&waiting));
    press(cx, handle, "chat-stop");
    assert_eq!(said_so(), vec![crate::chat::Input::Cancel], "a press at 9 s sends nothing: the stop is still on its way");

    // At eleven seconds the agent has not stopped: the button is Force stop, the line says whose it is, and a press is the second stop.
    pass(2_000);
    let deaf = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(deaf.contains_key("chat-force-stop"), "at 11 s the button is Force stop: {:?}", stops(&deaf));
    assert!(deaf.contains_key("chat-stop-mark") && !deaf.contains_key("chat-stopping-mark"), "the live square again, no longer Stopping: {:?}", stops(&deaf));
    assert_eq!(not_stopped(&deaf), Some("claude-code-has-not-stopped"), "the line says that the agent has not stopped: {:?}", stops(&deaf));
    let (line, words) = (deaf["chat-live-line"], deaf["chat-live-not-stopped"]);
    assert!(line.3 <= 28.0, "one line still: {line:?}");
    assert!(words.0 >= line.0 && words.0 + words.2 <= line.0 + line.2 + 0.5, "the words are inside the line: {words:?} in {line:?}");
    // The line has the button that does it, in the word that says what it does, beside the words; a press on it is the second stop, and the button at the field is the same press.
    let force = deaf["chat-live-force-stop"];
    assert!(force.0 >= line.0 && force.0 + force.2 <= line.0 + line.2 + 0.5 && force.1 >= line.1 - 0.5 && force.1 + force.3 <= line.1 + line.3 + 0.5, "the button is inside the line: {force:?} in {line:?}");
    press(cx, handle, "chat-live-force-stop");
    assert_eq!(said_so(), vec![crate::chat::Input::Cancel, crate::chat::Input::Cancel], "a press on the Force stop of the line is the second stop");
    press(cx, handle, "chat-force-stop");
    assert_eq!(said_so(), vec![crate::chat::Input::Cancel; 3], "and a press on Force stop at the field is the same press");

    // The engine reads the second stop as leave and says that the program is over. What the Thread shows then is what it shows of any program
    // that ended: its rows stay, the band says that the agent stopped and offers Resume and the Terminal, and nothing says Stop any more.
    hear(cx, handle, &terminal, &view, vec![Event::Over]);
    let over = drawn(cx, handle, &view, 860.0, 900.0);
    for kept in ["msg-box-0", "chat-ended", "chat-ended-line", "chat-ended-resume", "chat-ended-terminal"] {
        assert!(over.contains_key(kept), "after the agent left the Thread shows {kept}: {:?}", over.keys().filter(|name| name.starts_with("chat-") || name.starts_with("msg-")).collect::<Vec<_>>());
    }
    for gone in ["chat-stop", "chat-stopping", "chat-force-stop", "chat-live-line", "chat-live-not-stopped", "chat-live-force-stop"] {
        assert!(!over.contains_key(gone), "and nothing says {gone}: {:?}", stops(&over));
    }
}

// ---- the wait and the words, as data

/// The wait is the engine's own ten seconds, it begins with the first Stop of a turn and no later one moves it, and it is read only while a Stop of this
/// window stands.
#[test]
fn the_wait_is_the_ten_seconds_of_the_engine_and_the_first_stop_begins_it() {
    let engine = include_str!("../../acp/engine.rs");
    assert!(engine.contains("const CANCEL_TAKES: Duration = Duration::from_secs(10);"), "the engine's wait moved: the Thread's moves with it");
    assert_eq!(STOP_WAIT, Duration::from_secs(10));
    let t0 = Instant::now();
    let at = |secs: u64| t0 + Duration::from_secs(secs);
    let first = StopWait::default().sent(false, t0);
    assert_eq!(first.sent(true, at(7)), first, "a second Stop (Escape, a press on Force stop) is no new wait");
    assert_ne!(first.sent(false, at(30)), first, "the first Stop of the next turn begins its own, whatever an earlier turn left");
    for (secs, unheard) in [(0, false), (9, false), (10, true), (11, true), (600, true)] {
        assert_eq!(first.unheard(true, at(secs)), unheard, "{secs} s after the first Stop");
    }
    assert!(!first.unheard(false, at(60)), "no Stop of this window stands, so there is nothing to wait for");
    assert!(!StopWait::default().unheard(true, at(60)), "a clock that was never begun is not read");
}

/// The three looks of the button and the words of the line.
#[test]
fn the_button_has_three_looks_and_the_line_names_the_agent_that_has_not_stopped() {
    assert_eq!(StopLook::of(false, false), StopLook::Stop);
    assert_eq!(StopLook::of(true, false), StopLook::Stopping);
    assert_eq!(StopLook::of(true, true), StopLook::Force);
    assert_eq!((StopLook::Stop.words(), StopLook::Stopping.words(), StopLook::Force.words()), (stop_words(false), stop_words(true), FORCE_STOP));
    assert_eq!(FORCE_STOP, "Force stop");
    assert_eq!(not_stopped_words("Claude Code"), "Claude Code has not stopped");
    assert_eq!(not_stopped_words("  "), "The agent has not stopped");
    assert_eq!(not_stopped_words(""), "The agent has not stopped");
}
