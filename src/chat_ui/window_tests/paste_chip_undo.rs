//! Undo with a long paste the last thing done to the draft takes its chip away, as the pill that Cursor makes of one goes with the Undo of its field, and the next Undo is the field's
//! own; once a letter is typed, the paste is not the last step and Undo is what it was. The rule under it is `paste_chip/tests.rs`.
use super::format_keys::{field_with, undo, words};
use super::*;
use crate::testkit::chords;

/// A text of fifty lines, long enough to be a chip, the word `tag` first on each line so that two texts are two.
fn long(tag: &str) -> String {
    (1..=50).map(|n| format!("{tag} line {n:04}: the quick brown fox jumps over it\n")).collect()
}

/// `text` is on the clipboard and the system's paste (Command and V on a Mac) is pressed with the keyboard in the field.
fn paste(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        window.press(&chords::secondary("v"), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The words are typed as a hand types them, through the input method's own door.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.update_window(handle, |_, window, cx| window.input(text, cx)).unwrap();
    cx.run_until_parked();
}

/// What the field has among its files, by the name of each file.
fn kept(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).files.iter().map(|file| Path::new(&file.path).file_name().unwrap().to_string_lossy().into_owned()).collect())
}

#[gpui_kit::test]
fn undo_right_after_a_long_paste_takes_its_chip_away_and_the_next_undo_is_the_fields_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    typed(cx, handle, "what is this");
    paste(cx, handle, &long("alpha"));
    assert_eq!(kept(cx, &view).len(), 1, "the paste is a chip");
    undo(cx, handle);
    assert!(kept(cx, &view).is_empty(), "Undo took the chip away");
    assert_eq!(words(&view, cx), "what is this", "the words that were typed are as they were");
    undo(cx, handle);
    assert!(kept(cx, &view).is_empty(), "the next Undo does not bring the chip back: it is the field's own");
}

#[gpui_kit::test]
fn a_letter_typed_after_the_paste_makes_undo_the_fields_own_and_the_chip_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    paste(cx, handle, &long("beta"));
    typed(cx, handle, "x");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "", "the letter is taken back");
    assert_eq!(kept(cx, &view).len(), 1, "the paste was not the last step: the chip stays");
}

#[gpui_kit::test]
fn a_second_paste_is_the_last_step_and_undo_takes_its_chip_and_not_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    paste(cx, handle, &long("gamma"));
    paste(cx, handle, &long("delta"));
    assert_eq!(kept(cx, &view).len(), 2, "two chips");
    undo(cx, handle);
    assert_eq!(kept(cx, &view).len(), 1, "the second paste was the last step");
}
