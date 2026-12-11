//! Backspace at the very start of the field (b3281): with the field EMPTY it takes back the last chip of the row over the field, whatever the chip is (a file as well as a Thread),
//! one chip for one press; the key that empties the field, held down, is not that press; and with words in the field only the chip of an earlier Thread comes back, as it always
//! did (`at_thread.rs`). The keys that delete to the start of the line or of a word have nothing to delete there either, and take the chip the same way.

use super::format_keys::{field_with, press, say, words};
use super::*;
use gpui_kit::component::input::{DeleteToBeginningOfLine, DeleteToPreviousWordStart};
use std::time::Duration;

/// A window with `text` in the field, the caret at its start, and two files over it (`README.md`, then `lib.rs`).
fn with_two_files(cx: &mut TestAppContext, name: &str, text: &str) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, PathBuf) {
    let (guard, handle, view) = field_with(cx, text, 0..0);
    let dir = a_project(name);
    cx.update(|cx| view.update(cx, |view, cx| view.attach(&[dir.join("README.md"), dir.join("src/lib.rs")], cx)));
    // What was typed a moment ago is not the key that is pressed now: the field has been quiet for a while.
    settled();
    (guard, handle, view, dir)
}

/// The field has been left alone for longer than the pause after which a Backspace on an empty field is a press of its own.
fn settled() {
    crate::widgets::advance_clock(Duration::from_millis(400));
}

/// What goes along with the next message, by the name of each file.
fn row(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).attached()).iter().map(|path| std::path::Path::new(path).file_name().map_or(path.clone(), |name| name.to_string_lossy().into_owned())).collect()
}

#[gpui_kit::test]
fn backspace_in_an_empty_field_takes_back_the_last_chip_of_the_row_one_for_each_press(cx: &mut TestAppContext) {
    let (_guard, handle, view, _dir) = with_two_files(cx, "backspace-empty", "");
    assert_eq!(row(cx, &view), ["README.md", "lib.rs"]);
    press(cx, handle, "backspace");
    assert_eq!(row(cx, &view), ["README.md"], "the last chip goes, whatever it is");
    press(cx, handle, "backspace");
    assert!(row(cx, &view).is_empty(), "and then the next");
    press(cx, handle, "backspace");
    assert_eq!(words(&view, cx), "", "with no chip left the key does nothing");
}

#[gpui_kit::test]
fn the_keys_that_delete_to_the_start_of_a_line_or_a_word_take_the_chip_too(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = with_two_files(cx, "backspace-keys", "");
    // The two actions that those keys run, dispatched as the window hears them: which chords run them is the library's table, and it differs from system to system.
    cx.dispatch_action(handle, DeleteToBeginningOfLine);
    assert_eq!(row(cx, &view), ["README.md"], "the key that deletes to the start of the line takes the last chip");
    cx.update(|cx| view.update(cx, |view, cx| view.attach(&[dir.join("src/lib.rs")], cx)));
    assert_eq!(row(cx, &view), ["README.md", "lib.rs"]);
    cx.dispatch_action(handle, DeleteToPreviousWordStart);
    assert_eq!(row(cx, &view), ["README.md"], "and so does the key that deletes to the start of the word");
}

#[gpui_kit::test]
fn with_words_in_the_field_a_file_stays_and_the_words_are_not_touched(cx: &mut TestAppContext) {
    let (_guard, handle, view, _dir) = with_two_files(cx, "backspace-words", "some words");
    press(cx, handle, "backspace");
    assert_eq!(row(cx, &view), ["README.md", "lib.rs"], "words in the field: Backspace at the start is not for the files");
    assert_eq!(words(&view, cx), "some words");
}

#[gpui_kit::test]
fn the_backspace_that_empties_the_field_does_not_take_the_chip_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _dir) = with_two_files(cx, "backspace-held", "");
    cx.update_window(handle, |_, window, cx| say(&view, "a", 1..1, window, cx)).unwrap();
    settled();
    // The key that deletes the last letter, and the repeat of the same held key a moment after it: the letter goes, the chips stay.
    press(cx, handle, "backspace");
    assert_eq!(words(&view, cx), "");
    press(cx, handle, "backspace");
    assert_eq!(row(cx, &view), ["README.md", "lib.rs"], "a key that is held down does not go on to the chips");
    // A press of its own, after a pause, does.
    settled();
    press(cx, handle, "backspace");
    assert_eq!(row(cx, &view), ["README.md"]);
}

/// The words are typed as a hand types them, through the input method's own door.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.update_window(handle, |_, window, cx| window.input(text, cx)).unwrap();
}

#[gpui_kit::test]
fn undo_puts_back_the_chip_that_backspace_took_off_and_a_second_undo_has_none_to_put_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, _dir) = with_two_files(cx, "chip-undo", "");
    press(cx, handle, "backspace");
    assert_eq!(row(cx, &view), ["README.md"]);
    super::format_keys::undo(cx, handle);
    assert_eq!(row(cx, &view), ["README.md", "lib.rs"], "the chip is back where it stood");
    super::format_keys::undo(cx, handle);
    assert_eq!(row(cx, &view), ["README.md", "lib.rs"], "a second Undo has no chip to put back");
}

#[gpui_kit::test]
fn undo_puts_a_chip_that_its_cross_took_off_back_between_the_others(cx: &mut TestAppContext) {
    let (_guard, handle, view, _dir) = with_two_files(cx, "chip-undo-cross", "");
    cx.update(|cx| view.update(cx, |view, cx| view.detach(0, cx)));
    assert_eq!(row(cx, &view), ["lib.rs"]);
    super::format_keys::undo(cx, handle);
    assert_eq!(row(cx, &view), ["README.md", "lib.rs"], "the first chip is the first again");
}

#[gpui_kit::test]
fn a_letter_typed_since_makes_undo_take_the_letter_back_and_leave_the_chip_off(cx: &mut TestAppContext) {
    let (_guard, handle, view, _dir) = with_two_files(cx, "chip-undo-letter", "");
    press(cx, handle, "backspace");
    typed(cx, handle, "x");
    assert_eq!(words(&view, cx), "x");
    super::format_keys::undo(cx, handle);
    assert_eq!(words(&view, cx), "", "the letter is taken back");
    assert_eq!(row(cx, &view), ["README.md"], "the chip that went before it stays off");
}

#[gpui_kit::test]
fn undo_puts_nothing_back_when_another_chip_came_or_went_since_or_the_file_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = with_two_files(cx, "chip-undo-changed", "");
    press(cx, handle, "backspace");
    cx.update(|cx| view.update(cx, |view, cx| view.detach(0, cx)));
    assert!(row(cx, &view).is_empty());
    super::format_keys::undo(cx, handle);
    assert_eq!(row(cx, &view), ["README.md"], "the chip that was taken off last is the one that comes back");
    // A chip that is put on is a change of the row: what was taken off before it is not put back.
    cx.update(|cx| view.update(cx, |view, cx| view.detach(0, cx)));
    cx.update(|cx| view.update(cx, |view, cx| view.attach(&[dir.join("src/lib.rs")], cx)));
    super::format_keys::undo(cx, handle);
    assert_eq!(row(cx, &view), ["lib.rs"]);
    // A file that is gone is not put back as a chip that cannot go along.
    cx.update(|cx| view.update(cx, |view, cx| view.detach(0, cx)));
    std::fs::remove_file(dir.join("src/lib.rs")).unwrap();
    super::format_keys::undo(cx, handle);
    assert!(row(cx, &view).is_empty());
}
