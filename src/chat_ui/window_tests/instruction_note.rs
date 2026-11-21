//! The note that says an instruction file changed after the session began (`fix172` t5), in a window: its words stand whole and are never cut behind `Details`,
//! one plain button `New Thread` stands at their right and asks the window for a new Thread in this one's place, a narrow pane wraps the words and keeps the
//! button, the button does nothing while the agent works (and says so), and a failure that has the same words is an ordinary red note with no button. The
//! words as data are in `chat/instruction_note_tests.rs`; what the engine says and when is in `acp/tests/instruction_files.rs`. No agent runs.

use super::*;
use crate::chat::{Event, How};
use std::collections::BTreeMap;

type Placed = (f32, f32, f32, f32);

const WORDS: &str = "AGENTS.md changed after this session began; the agent reads it only when a session begins";
const AT_WORK: &str = "The agent is at work. Stop it first, then start a new Thread.";

fn the_note(bad: bool) -> Event {
    Event::Note { text: WORDS.to_string(), bad }
}

/// A message, the note that comes before its turn, and the turn that ended.
fn after_a_turn(note: Event) -> Vec<Event> {
    vec![
        Event::User { text: "and now?".into(), queued: false, files: Vec::new() },
        note,
        Event::Started,
        Event::Said { text: "An answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window drawn a few frames at `width` by `height`, and the boxes that the last of them named.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> BTreeMap<String, Placed> {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        for _ in 0..4 {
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

fn notes_named(boxes: &BTreeMap<String, Placed>) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-note")).collect()
}

#[gpui_kit::test]
fn the_note_stands_whole_in_two_lines_with_one_button_at_its_right_and_nothing_is_behind_details(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(the_note(false)));
    let boxes = drawn(cx, handle, &view, 1400.0, 700.0);
    let words = boxes.get("chat-note-instruction").copied().unwrap_or_else(|| panic!("the words are named: {:?}", notes_named(&boxes)));
    let button = boxes.get("chat-note-instruction-new").copied().unwrap_or_else(|| panic!("the button is named: {:?}", notes_named(&boxes)));
    assert!(!boxes.keys().any(|name| name.starts_with("chat-note-more")), "no Details: {:?}", notes_named(&boxes));
    assert!(button.0 >= words.0 + words.2 - 1.0, "the button stands at the right of the words: {button:?} after {words:?}");
    // Mended to the new fact: the small print is 13 points (`THREAD_META`, it was 12.5), and the sentence of 90 letters no longer stands in the 674 points that the column gives its words, so
    // even the widest pane sets it on two lines of 19.5, whole, with the button at its right (it was one line).
    assert!((words.3 - 39.0).abs() <= 1.0, "two lines where the pane is wide: {words:?}");
    assert!(button.3 >= 23.0, "a thumb finds it: {button:?}");
}

#[gpui_kit::test]
fn a_narrow_pane_wraps_the_words_and_keeps_the_button_inside_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(the_note(false)));
    let boxes = drawn(cx, handle, &view, 380.0, 700.0);
    let words = boxes.get("chat-note-instruction").copied().unwrap_or_else(|| panic!("the words are named: {:?}", notes_named(&boxes)));
    let button = boxes.get("chat-note-instruction-new").copied().unwrap_or_else(|| panic!("the button is named: {:?}", notes_named(&boxes)));
    assert!(words.3 > 40.0, "the words are on more than the two lines of a wide pane at 380 points: {words:?}");
    assert!(button.0 + button.2 <= 381.0, "the button is inside the pane: {button:?}");
    assert!(!boxes.keys().any(|name| name.starts_with("chat-note-more")), "still no Details: {:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_press_on_the_button_asks_the_window_for_a_new_thread_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(the_note(false)));
    let (seen, _listening) = watch_events(&view, cx);
    drawn(cx, handle, &view, 860.0, 700.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-note-instruction-new")).unwrap();
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["new"], "one new Thread, asked of the window that owns the pane");
}

#[gpui_kit::test]
fn a_press_while_the_agent_works_asks_for_nothing_and_says_why(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let said = vec![
        Event::User { text: "and now?".into(), queued: false, files: Vec::new() },
        the_note(false),
        Event::Started,
        Event::Working { doing: None, secs: 0 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let (seen, _listening) = watch_events(&view, cx);
    drawn(cx, handle, &view, 860.0, 700.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-note-instruction-new")).unwrap();
    cx.run_until_parked();
    assert!(seen.borrow().is_empty(), "a new Thread lets go of the one that runs: {:?}", seen.borrow());
    cx.update_window(handle, |_, _, cx| {
        assert!(quiet_notes(&terminal, cx).iter().any(|text| text == AT_WORK), "{:?}", quiet_notes(&terminal, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_same_words_as_a_failure_are_an_ordinary_red_note_with_no_button(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(the_note(true)));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-note-instruction-new") && !boxes.contains_key("chat-note-instruction"), "{:?}", notes_named(&boxes));
}
