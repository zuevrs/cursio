//! Undo with a long paste the last thing done to the draft takes its chip away, as the pill that Cursor makes of one goes with the Undo of its field, and the next Undo is the field's
//! own; once a letter is typed, the paste is not the last step and Undo is what it was. Redo straight after that Undo brings the chip back, as Cursor's brings back what its editor holds no
//! history of, and is the field's own once anything else was done. The rule under it is `paste_chip/tests.rs`.
use super::format_keys::{field_with, undo, words};
use super::*;
use crate::testkit::chords;
use gpui_kit::component::input::Redo;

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

/// The key that brings back what Undo took: the Redo of the field.
fn redo(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    dispatch_action(cx, handle, Box::new(Redo));
}

#[gpui_kit::test]
fn redo_right_after_the_undo_of_a_long_paste_brings_its_chip_back_and_undo_takes_it_away_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    typed(cx, handle, "what is this");
    paste(cx, handle, &long("alpha"));
    let chip = kept(cx, &view);
    assert_eq!(chip.len(), 1, "the paste is a chip");
    undo(cx, handle);
    assert!(kept(cx, &view).is_empty(), "Undo took the chip away");
    redo(cx, handle);
    assert_eq!(kept(cx, &view), chip, "Redo brought the same chip back");
    assert_eq!(words(&view, cx), "what is this", "and the words that were typed are as they were");
    undo(cx, handle);
    assert!(kept(cx, &view).is_empty(), "the chip is the last step again, so the next Undo takes it away once more");
    redo(cx, handle);
    assert_eq!(kept(cx, &view), chip, "and Redo brings it back again");
}

#[gpui_kit::test]
fn a_redo_with_nothing_undone_and_the_redo_of_a_chip_that_stands_do_nothing_to_the_chips(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    paste(cx, handle, &long("beta"));
    redo(cx, handle);
    assert_eq!(kept(cx, &view).len(), 1, "Redo of a chip that nothing took away leaves it alone, and does not put another");
    undo(cx, handle);
    redo(cx, handle);
    redo(cx, handle);
    assert_eq!(kept(cx, &view).len(), 1, "one Undo is brought back by one Redo, not two");
}

#[gpui_kit::test]
fn a_letter_typed_after_the_undo_lets_the_chip_go_and_redo_is_the_fields_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    paste(cx, handle, &long("gamma"));
    undo(cx, handle);
    typed(cx, handle, "x");
    redo(cx, handle);
    assert!(kept(cx, &view).is_empty(), "a letter is the last step now: the chip stays away");
    assert_eq!(words(&view, cx), "x", "and the field's own Redo has nothing to bring back");
}

#[gpui_kit::test]
fn the_fields_own_undo_after_the_chip_went_leaves_redo_to_the_field_and_the_chip_stays_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    typed(cx, handle, "x");
    paste(cx, handle, &long("delta"));
    undo(cx, handle);
    undo(cx, handle);
    assert_eq!(words(&view, cx), "", "the second Undo is the field's own and takes the letter back");
    redo(cx, handle);
    assert_eq!(words(&view, cx), "x", "Redo is the field's own now and brings the letter back");
    assert!(kept(cx, &view).is_empty(), "the chip that Undo took before them is let go of with them");
    redo(cx, handle);
    assert!(kept(cx, &view).is_empty(), "and a second Redo does not bring it");
}

#[gpui_kit::test]
fn a_second_paste_after_the_undo_is_a_step_of_its_own_and_redo_does_not_bring_the_first_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    paste(cx, handle, &long("epsilon"));
    undo(cx, handle);
    paste(cx, handle, &long("zeta"));
    let second = kept(cx, &view);
    assert_eq!(second.len(), 1);
    redo(cx, handle);
    assert_eq!(kept(cx, &view), second, "Redo has nothing of the first paste to bring: only the second chip stands");
}

#[gpui_kit::test]
fn a_chip_whose_file_is_gone_is_not_brought_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    paste(cx, handle, &long("eta"));
    let path = cx.update(|cx| view.read(cx).files[0].path.clone());
    undo(cx, handle);
    std::fs::remove_file(&path).expect("the kept text is a file");
    redo(cx, handle);
    assert!(kept(cx, &view).is_empty(), "a chip with no file behind it would send nothing: it stays away");
}
