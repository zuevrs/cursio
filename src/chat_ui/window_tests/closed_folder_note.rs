//! The note that says macOS keeps the Thread's folder from the app (`chat::closed_folder`), in a window: its words stand whole, one plain button (`Open System Settings`) comes with them in a Thread
//! on this Mac, and a press on it hands System Settings the pane of Files & Folders and nothing else. The same words in a Thread on another computer, as a quiet note, and the note of the other
//! refusal of a folder have no button. A window that speaks Russian gives the button to the note in English, as a server of this person's says it, and to the note that it says itself. What the
//! engine says and when is in `acp/tests/closed_folder.rs`; the words as data are in `chat/closed_folder_tests.rs`. No agent runs, and nothing is opened: the test window records the address.

use super::live_waits::{Boxes, drawn};
use super::*;
use crate::chat::{Event, closed_folder};
use crate::i18n::Lang;

const WORDS: &str = "chat-note-closed-folder";
const BUTTON: &str = "chat-note-closed-folder-settings";

/// The note as the engine says it for a folder under the Documents of this person.
fn kept() -> String {
    closed_folder::kept_by_macos("~/Documents/app")
}

/// A message, and the note that comes with it.
fn with_note(text: String, bad: bool) -> Vec<Event> {
    vec![Event::User { text: "open the project".into(), queued: false, files: Vec::new() }, Event::Note { text, bad }]
}

fn notes_named(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-note")).collect()
}

#[gpui_kit::test]
fn a_press_on_the_button_hands_the_pane_of_files_and_folders_to_the_system_and_nothing_else(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_note(kept(), true));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key(WORDS) && boxes.contains_key(BUTTON), "the words and the button are named: {:?}", notes_named(&boxes));
    assert!(!boxes.keys().any(|name| name.starts_with("chat-note-more")), "its words are whole, none of them behind Details: {:?}", notes_named(&boxes));
    assert_eq!(cx.opened_url(), None, "the note drawn opens nothing");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, BUTTON)).unwrap();
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some(crate::screen::FILES_AND_FOLDERS_PANE), "the pane is the system's own, whatever the note says of the folder");
}

#[gpui_kit::test]
fn a_thread_on_another_computer_has_the_words_and_no_button(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_note(kept(), true));
    view.update(cx, |view, cx| view.set_machine(Some("devbox".to_string()), cx));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key(BUTTON) && !boxes.contains_key(WORDS), "the Settings of this Mac are not those of devbox: {:?}", notes_named(&boxes));
    assert!(notes_named(&boxes).iter().any(|name| name.strip_prefix("chat-note-").is_some_and(|rest| rest.bytes().all(|byte| byte.is_ascii_digit()))), "the words are still a note of the Thread: {:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn the_same_words_as_a_quiet_note_have_no_button(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_note(kept(), false));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key(BUTTON) && !boxes.contains_key(WORDS), "{:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn the_note_of_a_folder_that_the_mode_of_its_files_refuses_has_no_button(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let other = "Cursio is not allowed to read ~/Documents/app, so the agent cannot work there. Allow access to the folder, then start a new Thread.";
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_note(other.to_string(), true));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key(BUTTON) && !boxes.contains_key(WORDS), "no pane of System Settings mends this refusal: {:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_window_that_speaks_russian_gives_the_button_to_the_note_in_english_as_a_server_says_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let english = kept();
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_note(english, true));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key(WORDS) && boxes.contains_key(BUTTON), "{:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_window_that_speaks_russian_gives_the_button_to_the_note_that_it_says_itself(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let russian = kept();
    assert_ne!(russian, closed_folder::KEPT_BY_MACOS.replace("{shown}", "~/Documents/app"), "the table has these words, so the note is not in English");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_note(russian, true));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key(WORDS) && boxes.contains_key(BUTTON), "{:?}", notes_named(&boxes));
}
