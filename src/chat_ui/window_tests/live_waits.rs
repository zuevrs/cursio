//! b727 in a window: the line at the end of the Thread of a Codex that has said, in thoughts, that it waits for the person (its adapter sends no ask
//! for the question that its own tool puts: `acp::tests::codex_waits` has the real wire). After twenty seconds of nothing more the line says that
//! the agent may be waiting for an answer and what to do, in the line and not in a second one, in a narrow pane too; it goes in the frame in which the
//! agent says anything else; and an agent whose card has no such words is never said to wait. What it says in each moment, as data, is in
//! `tests/waits_for_person.rs`. No agent runs: the Thread is told by hand and the time is the window's motion clock, moved by the test.

use super::*;
use crate::chat::Event;
use std::collections::BTreeMap;
use std::time::Duration;

pub(super) type Placed = (f32, f32, f32, f32);
pub(super) type Boxes = BTreeMap<String, Placed>;

/// The thoughts of the real wire (the chunks word for word), after the message and the start of a turn.
fn thoughts() -> Vec<Event> {
    let mut told = vec![
        Event::User { text: "ask me which of the two".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 0 },
    ];
    for text in [
        "\n\n",
        "**Waiting for your response**",
        "\n\n",
        "**Waiting for your answer**",
        "\n\n",
        "**Waiting for user input**",
        "\n\n",
        "**Waiting for user input**",
        "\n\n",
        "**Waiting for user response**",
    ] {
        told.push(Event::Thought { text: text.into() });
    }
    told
}

/// The Thread of a Codex: the window's first words are Claude's, and the agent that comes up under its own name is told before anything else.
fn of_codex() -> Vec<Event> {
    let mut told = vec![Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    told.extend(thoughts());
    told
}

/// The window drawn a few frames at `width` by `height`, at the time that it is, and the boxes that are named in the last of them.
pub(super) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// What the window is told, and one frame drawn after it, with nothing forgotten: what the frame names is what that one frame drew.
pub(super) fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// Time goes by on the window's motion clock, which the line reads.
pub(super) fn pass(ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
}

pub(super) fn names(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-live") || name == &"chat-stop").collect()
}

/// What the line says, from the name of its probe, if it says that the agent may be waiting.
pub(super) fn waits(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-waits-says-"))
}

/// One second of an agent at work that tells the window only the clock of its turn and a heartbeat, as the engine does while the prompt is open.
pub(super) fn beat_for_a_second(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, secs: u64) -> Boxes {
    pass(1000);
    hear(cx, handle, terminal, view, vec![Event::Beat, Event::Working { doing: None, secs }])
}

#[gpui_kit::test]
fn a_codex_whose_last_word_says_it_waits_is_said_to_wait_in_the_line_after_twenty_seconds_and_a_stop_is_there_to_press(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, of_codex());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    // MENDED to the new fact of b2032 (say it once): the thought has its row, which says the work by its shimmer, so the line keeps quiet until it has what no row
    // can say, which is this wait (`say_it_once.rs`); the pin of the 20 s below is as it was.
    assert!(!boxes.contains_key("chat-live-line"), "the row of the thought says the work and the line keeps quiet: {:?}", names(&boxes));
    assert_eq!(waits(&boxes), None, "it has told nothing for no time yet: {:?}", names(&boxes));
    let mut seen = Vec::new();
    for secs in 1..=30u64 {
        let boxes = beat_for_a_second(cx, handle, &terminal, &view, secs);
        seen.push((secs, waits(&boxes).map(str::to_string)));
        assert!(boxes.contains_key("chat-stop"), "the Stop that the line names is there to press: {:?}", names(&boxes));
    }
    for (secs, said) in &seen {
        assert_eq!(said.is_some(), *secs >= 20, "{secs} s: {said:?}");
    }
    let said = seen[24].1.as_deref().expect("said at 25 s");
    // DELETED (a pin of a word of the window, which the cut of the Thread's words broke): the line used to name the agent ("Codex may be waiting for your answer"); it now says "Waiting for your
    // answer? Press Stop, then reply" and names nobody, so the check that the agent is named by its card went. What the line tells the person to do is still read.
    assert!(said.contains("press-stop"), "the line says what to do: {said}");
    let boxes = hear(cx, handle, &terminal, &view, vec![Event::Beat]);
    let (line, words) = (boxes["chat-live-line"], boxes["chat-live-waits"]);
    assert!(line.3 <= 28.0, "one line still, not a box of lines: {line:?}");
    assert!(words.0 >= line.0 && words.0 + words.2 <= line.0 + line.2 + 0.5, "the words are inside the line: {words:?} in {line:?}");
}

#[gpui_kit::test]
fn the_words_stay_across_the_counts_that_come_and_go_in_the_frame_in_which_the_agent_says_anything_else(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, of_codex());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    for secs in 1..=25u64 {
        beat_for_a_second(cx, handle, &terminal, &view, secs);
    }
    assert!(waits(&hear(cx, handle, &terminal, &view, vec![Event::Beat])).is_some(), "said at 25 s");
    // The real wire: a count of tokens a minute after the last thought, and then another thought of the same kind: neither is an answer.
    let usage = hear(cx, handle, &terminal, &view, vec![Event::Usage { used: 17_550, size: 258_400, cost: None }]);
    assert!(waits(&usage).is_some(), "a count is no answer, and the words do not blink for it: {:?}", names(&usage));
    let again = hear(cx, handle, &terminal, &view, vec![Event::Thought { text: "\n\n**Waiting for user input**".into() }]);
    assert!(waits(&again).is_some(), "nor is a thought that says it waits again: {:?}", names(&again));
    // Anything else it says is: the words are gone in that frame.
    let went = hear(cx, handle, &terminal, &view, vec![Event::Said { text: "I picked the second one.".into(), fresh: true }]);
    assert_eq!(waits(&went), None, "gone in the frame in which it said it: {:?}", names(&went));
    pass(30_000);
    let later = hear(cx, handle, &terminal, &view, vec![Event::Beat]);
    assert_eq!(waits(&later), None, "an agent that spoke last said it did not wait: {:?}", names(&later));
}

#[gpui_kit::test]
fn the_same_thoughts_of_an_agent_whose_card_has_no_such_words_are_never_said_to_wait(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thoughts());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    for secs in 1..=70u64 {
        let boxes = beat_for_a_second(cx, handle, &terminal, &view, secs);
        assert_eq!(waits(&boxes), None, "{secs} s: Claude's card has no words for it: {:?}", names(&boxes));
    }
}

#[gpui_kit::test]
fn in_a_narrow_pane_the_words_are_cut_by_an_ellipsis_and_the_line_stays_one_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, of_codex());
    drawn(cx, handle, &view, 300.0, 700.0);
    pass(300);
    drawn(cx, handle, &view, 300.0, 700.0);
    for secs in 1..=25u64 {
        beat_for_a_second(cx, handle, &terminal, &view, secs);
    }
    let boxes = drawn(cx, handle, &view, 300.0, 700.0);
    let (line, words) = (boxes["chat-live-line"], boxes["chat-live-waits"]);
    assert!(waits(&boxes).is_some(), "{:?}", names(&boxes));
    assert!(line.3 <= 28.0, "the line is one line at 300 points: {line:?}");
    // MENDED to the new fact (b2492, his A987a): one line of the 14-point words is 22 high (it was 17 in 12.5); two would be 44.
    assert!(words.3 <= 24.0, "and the words are one line of it, cut and not wrapped: {words:?}");
    assert!(words.0 + words.2 <= line.0 + line.2 + 0.5, "they stop at the edge of the line: {words:?} in {line:?}");
}
