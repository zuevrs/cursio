//! The keys that the tips of the field's foot say (the owner's A959, P4; Cursor's tips do): the model's chip has a tip while its menu is shut, and the tip says the key that opens that
//! menu from the field (Command-/, Control-/ on a PC), which the Thread reads where it reads Option-Command-L; dictation's tip says its own key as the settings give it, and the way to the
//! end (`render::dictation_key_words`, the pill's tip) says the key of the table's `thread-end`.

use super::menus_and_slash::{drawn_again, point_at, rested};
use super::model_agent_tabs::{press, seen, window_of};
use super::*;

/// The field, with `words` written in it and the keyboard in it: a key that is pressed now is the field's own to hear first, and the Thread's after it.
fn field_with(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value(words, window, cx);
                input.focus(window, cx);
            })
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_key_of_the_models_opens_their_first_menu_from_the_field_also_where_words_are_written_and_it_is_not_asked_again_once_dismissed(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _calm) = window_of(cx);
    let rest = seen(cx, handle);
    assert!(rest.contains_key("chat-model-picker") && !rest.contains_key("chat-model-menu"), "the chip is drawn and its menu is shut: {:?}", names_with(&rest, "chat-"));
    field_with(cx, handle, &view, "fix the tests");
    let open = press(cx, handle, if crate::keymap::windows::windows_keys() { "ctrl-/" } else { "cmd-/" });
    assert!(open.contains_key("chat-model-menu"), "the key opened the first menu with words in the field: {:?}", names_with(&open, "chat-model"));
    assert_eq!(view.read_with(cx, |view, cx| view.draft(cx)), "fix the tests", "a chord types nothing into the words");
    // Dismissed, it is shut, and it is not wished open again at the next draw (the wish was served once).
    // (The menu says it is dismissed when the update of the key is over, so what is drawn after that is read.)
    press(cx, handle, "escape");
    let shut = seen(cx, handle);
    assert!(!shut.contains_key("chat-model-menu"), "Escape shuts it: {:?}", names_with(&shut, "chat-model"));
    let later = seen(cx, handle);
    assert!(!later.contains_key("chat-model-menu"), "it stays shut: {:?}", names_with(&later, "chat-model"));
    assert!(!view.read_with(cx, |view, _| view.row.model_by_key.get()), "what the key asked is forgotten once the menu is dismissed");
    // The same key in an empty field opens it too.
    field_with(cx, handle, &view, "");
    let again = press(cx, handle, if crate::keymap::windows::windows_keys() { "ctrl-/" } else { "cmd-/" });
    assert!(again.contains_key("chat-model-menu"), "and in an empty field: {:?}", names_with(&again, "chat-model"));
}

#[gpui_kit::test]
fn a_rest_on_the_models_chip_brings_up_its_tip_and_none_comes_while_the_menu_it_opened_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _calm) = window_of(cx);
    seen(cx, handle);
    cx.update_window(handle, |_, window, cx| point_at(window, cx, "chat-model-picker")).unwrap();
    rested(cx);
    let tipped = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(tipped.contains_key("tooltip"), "a pointer at rest on the chip is told what it does: {:?}", names_with(&tipped, ""));
    // The menu is opened by the key with the pointer where it rests: the tip is not drawn over it, and the rest that follows brings none.
    field_with(cx, handle, &view, "");
    let open = press(cx, handle, if crate::keymap::windows::windows_keys() { "ctrl-/" } else { "cmd-/" });
    assert!(open.contains_key("chat-model-menu"), "the menu is open: {:?}", names_with(&open, "chat-model"));
    assert!(!open.contains_key("tooltip"), "the tip is gone with the menu over it: {:?}", names_with(&open, ""));
    rested(cx);
    let later = seen(cx, handle);
    assert!(later.contains_key("chat-model-menu") && !later.contains_key("tooltip"), "no tip over the open menu: {:?}", names_with(&later, ""));
}

#[test]
fn the_key_of_the_models_is_said_in_the_words_of_the_window() {
    // The table binds neither: the Thread reads it, as it reads the plan's (`opens_the_models`), so the words are the one place that says it.
    assert_eq!(view_hunks::model_menu_key(), if crate::keymap::windows::windows_keys() { "Ctrl+/" } else { "\u{2318}/" });
    assert!(crate::keymap::live::hint("thread-end").is_some(), "the way to the end has the key of the table to say");
}
