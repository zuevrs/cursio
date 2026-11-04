//! The note that says a session cannot be opened in this Thread and that a new tab opens it (`fix172` t2b), in a window: its words stand whole, one plain button
//! `New tab` stands at their right and asks the window for that very session in a new tab, leaving this Thread as it is; the notes that came before the last ask
//! and the notes of other words have no button. What the engine says and when is in `acp/tests/omp_resume_missing.rs`. No agent runs.

use super::*;
use crate::chat::Event;
use crate::sessions::{Past, Product};
use std::collections::BTreeMap;

type Placed = (f32, f32, f32, f32);

const OTHER_FOLDER: &str = "Could not open that session: omp cannot open a session of another folder in this Thread; New tab opens it where it was made";
const CANCELLED: &str = "Could not open that session: omp cancelled the switch to that session";

/// The session of another folder that the window of omp's sessions asked for. Its folder, `/other`, is NOT on this disk, so the window cannot open a tab for it by
/// itself (`notes/new_tab.rs`, `a_tab_can_open`): every test of this file is about the note that stays, red, with its button. `opens_by_itself.rs` has the folder that is there.
fn past() -> Past {
    Past {
        product: Product::Omp,
        id: "dddd4444".into(),
        title: "Work on another project".into(),
        cwd: PathBuf::from("/other"),
        at: crate::sessions::wall_now(),
        file: Some(PathBuf::from("/omp/sessions/--other--/2026-10-27T08-00-00-000Z_dddd4444.jsonl")),
        archived: false,
        named: false,
    }
}

fn refusal(text: &str) -> Vec<Event> {
    vec![Event::Note { text: text.to_string(), bad: true }]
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

/// The sessions that a press asked for in a new tab, by their ids.
fn watch_new_tabs(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (std::rc::Rc<std::cell::RefCell<Vec<String>>>, impl Sized + use<>) {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            let name = match event {
                ChatEvent::ResumeOmp(past) => format!("tab {}", past.id),
                _ => "other".to_string(),
            };
            kept.borrow_mut().push(name);
        })
    });
    (seen, listening)
}

/// A Thread that had one turn, in which the window asked for `past()` (what `resume_here` does) and the refusal came back as `told`.
fn refused(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, one_turn());
    cx.update(|cx| view.update(cx, |view, cx| view.remember_refusal(&past(), cx)));
    super::message_time::tell(cx, handle, &terminal, &view, told);
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn the_note_stands_whole_with_one_button_at_its_right_and_nothing_is_behind_details(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = refused(cx, refusal(OTHER_FOLDER));
    let boxes = drawn(cx, handle, &view, 1400.0, 700.0);
    let words = boxes.get("chat-note-refused").copied().unwrap_or_else(|| panic!("the words are named: {:?}", notes_named(&boxes)));
    let button = boxes.get("chat-note-refused-tab").copied().unwrap_or_else(|| panic!("the button is named: {:?}", notes_named(&boxes)));
    assert!(!boxes.keys().any(|name| name.starts_with("chat-note-more")), "no Details: {:?}", notes_named(&boxes));
    assert!(button.0 >= words.0 + words.2 - 1.0, "the button stands at the right of the words: {button:?} after {words:?}");
    // The words are long (a sentence of 120 letters): on the Thread's column they take two lines, not more, and the button is level with their middle.
    assert!(words.3 < 60.0, "two lines at most where the pane is wide: {words:?}");
    let middle = |placed: Placed| placed.1 + placed.3 / 2.0;
    assert!((middle(button) - middle(words)).abs() < 2.0, "the button is level with the middle of the words: {button:?} and {words:?}");
    assert!(button.3 >= 23.0, "a thumb finds it: {button:?}");
}

#[gpui_kit::test]
fn a_narrow_pane_wraps_the_words_and_keeps_the_button_inside_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = refused(cx, refusal(OTHER_FOLDER));
    let boxes = drawn(cx, handle, &view, 380.0, 700.0);
    let words = boxes.get("chat-note-refused").copied().unwrap_or_else(|| panic!("the words are named: {:?}", notes_named(&boxes)));
    let button = boxes.get("chat-note-refused-tab").copied().unwrap_or_else(|| panic!("the button is named: {:?}", notes_named(&boxes)));
    assert!(words.3 > 30.0, "the words are on more than one line at 380 points: {words:?}");
    assert!(button.0 + button.2 <= 381.0, "the button is inside the pane: {button:?}");
}

#[gpui_kit::test]
fn a_press_on_the_button_asks_for_that_session_in_a_new_tab_and_for_nothing_else(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = refused(cx, refusal(OTHER_FOLDER));
    let (seen, _listening) = watch_new_tabs(&view, cx);
    drawn(cx, handle, &view, 860.0, 700.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-note-refused-tab")).unwrap();
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["tab dddd4444"], "the session that was asked for, whole, and this Thread is left as it is");
}

#[gpui_kit::test]
fn a_refusal_with_no_ask_of_the_window_before_it_is_an_ordinary_red_note(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, one_turn());
    super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-note-refused-tab") && !boxes.contains_key("chat-note-refused"), "{:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_refusal_that_came_before_the_last_ask_has_no_button_for_a_session_it_was_not_about(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, one_turn());
    super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    cx.update(|cx| view.update(cx, |view, cx| view.remember_refusal(&past(), cx)));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-note-refused-tab"), "the note is of an earlier ask: {:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_failure_that_names_no_new_tab_has_no_button(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = refused(cx, refusal(CANCELLED));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-note-refused-tab") && !boxes.contains_key("chat-note-refused"), "{:?}", notes_named(&boxes));
}

mod opens_by_itself;
