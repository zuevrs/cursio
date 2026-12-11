//! b822 in a window (`fix195` t3): the title of a thought of Codex that says it waits for the person is not the same in each run. `Waiting for async
//! answer` came after the four titles of the first runs, and the card said them by a list, so the line at the end of the Thread said `Working` for ever
//! over a wait for an answer. The card says it by a rule now (`vendors::codex::waits_for_an_answer`), and the line names the wait for these titles as it
//! does for the first four (`live_waits.rs`): after twenty seconds of nothing more, in the line and not in a second one. The pill at the field is not drawn
//! beside it (A933a), and a title that waits for something else (`Waiting for the build`) is not said to wait for the person. No agent runs: the Thread is told by
//! hand and the time is the window's motion clock, moved by the test. The rule itself, as data, is in `tests/waits_rule.rs`.

use super::live_waits::{Boxes, beat_for_a_second, drawn, hear, names, pass, waits};
use super::*;
use crate::chat::Event;

/// A Codex at work whose last word is ONE thought, titled `title`, as the adapter sends it.
fn of_codex_titled(title: &str) -> Vec<Event> {
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "ask me which of the two".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 0 },
        Event::Thought { text: "\n\n".into() },
        Event::Thought { text: format!("**{title}**") },
    ]
}

/// What the line says at 19 s and at 20 s of a Codex whose last thought is titled `title`, and the boxes of the frame at 25 s.
fn the_line_for(cx: &mut TestAppContext, title: &str) -> (Option<String>, Option<String>, Boxes) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, of_codex_titled(title));
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    let (mut at_19, mut at_20, mut last) = (None, None, Boxes::new());
    for secs in 1..=25u64 {
        last = beat_for_a_second(cx, handle, &terminal, &view, secs);
        match secs {
            19 => at_19 = waits(&last).map(str::to_string),
            20 => at_20 = waits(&last).map(str::to_string),
            _ => {}
        }
    }
    (at_19, at_20, last)
}

fn is_said_to_wait(cx: &mut TestAppContext, title: &str) {
    let (at_19, at_20, boxes) = the_line_for(cx, title);
    assert_eq!(at_19, None, "{title}: nothing is said before twenty seconds: {:?}", names(&boxes));
    let said = at_20.unwrap_or_else(|| panic!("{title}: the line says that the agent may be waiting at 20 s: {:?}", names(&boxes)));
    // DELETED (a pin of a word of the window, which the cut of the Thread's words broke): the line used to name the agent ("Codex may be waiting for your answer"); it now says "Waiting for your
    // answer? Press Stop, then reply" and names nobody, so the check that the agent is named by its card went. What the line tells the person to do is still read.
    assert!(said.contains("press-stop"), "{title}: the line says what to do: {said}");
    assert!(boxes.contains_key("chat-stop"), "{title}: the Stop that the line names is there to press: {:?}", names(&boxes));
    assert!(!boxes.contains_key("chat-edge"), "{title}: the pill at the field is not drawn beside the line (A933a): {:?}", names(&boxes));
    let (line, words) = (boxes["chat-live-line"], boxes["chat-live-waits"]);
    assert!(line.3 <= 28.0, "{title}: one line still, not a box of lines: {line:?}");
    assert!(words.0 >= line.0 && words.0 + words.2 <= line.0 + line.2 + 0.5, "{title}: the words are inside the line: {words:?} in {line:?}");
}

#[gpui_kit::test]
fn a_thought_titled_waiting_for_async_answer_is_said_to_wait_after_twenty_seconds_and_the_pill_is_gone(cx: &mut TestAppContext) {
    is_said_to_wait(cx, "Waiting for async answer");
}

#[gpui_kit::test]
fn a_thought_titled_waiting_for_answer_is_said_to_wait_after_twenty_seconds(cx: &mut TestAppContext) {
    is_said_to_wait(cx, "Waiting for answer");
}

#[gpui_kit::test]
fn a_thought_titled_waiting_for_an_answer_is_said_to_wait_after_twenty_seconds(cx: &mut TestAppContext) {
    is_said_to_wait(cx, "Waiting for an answer");
}

#[gpui_kit::test]
fn a_thought_that_waits_for_a_program_is_not_said_to_wait_for_the_person_whatever_the_time(cx: &mut TestAppContext) {
    for title in ["Waiting for the build", "Waiting for async job"] {
        let (_, at_20, boxes) = the_line_for(cx, title);
        assert_eq!(at_20, None, "{title}: the agent waits for a program and not for the person: {:?}", names(&boxes));
        assert!(!boxes.contains_key("chat-edge"), "{title}: the pill at the field is not drawn: the row of the thought says the work (A933a)");
        // MENDED to the new fact of b2032 (say it once): the thought has its row, which says the work, and a wait for a program is no wait that the line has to say.
        assert!(!boxes.contains_key("chat-live-line"), "{title}: the row of the thought says the work and the line keeps quiet: {:?}", names(&boxes));
    }
}

#[gpui_kit::test]
fn the_words_go_in_the_frame_in_which_the_agent_says_anything_else_after_a_title_of_the_new_kind(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, of_codex_titled("Waiting for async answer"));
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    for secs in 1..=25u64 {
        beat_for_a_second(cx, handle, &terminal, &view, secs);
    }
    assert!(waits(&hear(cx, handle, &terminal, &view, vec![Event::Beat])).is_some(), "said at 25 s");
    let went = hear(cx, handle, &terminal, &view, vec![Event::Said { text: "I picked the second one.".into(), fresh: true }]);
    assert_eq!(waits(&went), None, "gone in the frame in which it said anything else: {:?}", names(&went));
}
