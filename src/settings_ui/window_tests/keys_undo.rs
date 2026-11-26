//! The Undo of a key put on a command on the Keyboard page (b2510): the row says what was done under its name with the words of the palette's line (`Remapped New tab to ⌥⌘J`), a button `Undo`
//! stands beside its keys until the next edit, and a press on it writes what the file kept for the commands the edit changed (the line they had, or no line) as one pick. The rules of what
//! `Pick::Keys` writes are `keymap/remap_tests.rs`; this is the page doing what they say.

use super::keyboard_page::{given, hit, open, plus, touch, words};
use super::*;

#[gpui_kit::test]
fn a_key_put_on_a_row_says_so_under_it_and_undo_takes_the_line_it_wrote_out_of_the_file(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(!drawn(cx, handle).has("key-undo-new-tab"), "nothing was put on the row: nothing to take back");
    plus(cx, handle, &view, "new-tab");
    hit(cx, handle, "alt-cmd-j");
    let told = said(cx, &view);
    assert!(told.contains("keys: undo of new-tab: Remapped New tab to "), "the row says what was done, in the words of the palette's line: {told}");
    assert!(drawn(cx, handle).has("key-undo-new-tab"), "the button stands beside its keys");
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-undo-new-tab");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", None)])], "the file had no line for the command: the way back takes the line out");
    assert!(!said(cx, &view).contains("undo of"), "{}", said(cx, &view));
    assert!(!drawn(cx, handle).has("key-undo-new-tab"), "and the button goes with the note");
}

#[gpui_kit::test]
fn undo_writes_the_line_the_file_had_when_it_had_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"cmd-shift-x\"]\n"));
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-chord-new-tab-0");
    hit(cx, handle, "alt-cmd-j");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(words(&["alt-cmd-j"])))])]);
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-undo-new-tab");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(words(&["cmd-shift-x"])))])], "what the file had is what is written back");
}

#[gpui_kit::test]
fn a_replace_has_one_undo_that_puts_both_commands_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "split-right");
    hit(cx, handle, "cmd-t");
    touch(cx, handle, &view, "key-replace-split-right");
    assert_eq!(picked.borrow().len(), 1, "Replace is one pick: {:?}", picked.borrow());
    assert!(said(cx, &view).contains("keys: undo of split-right: Remapped Split right to "), "{}", said(cx, &view));
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-undo-split-right");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", None), ("split-right", None)])], "the command that lost the key has it again and the one that got it has not");
}

#[gpui_kit::test]
fn the_note_is_for_the_edit_just_made_and_a_new_recording_a_reset_or_a_removal_ends_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    plus(cx, handle, &view, "new-tab");
    hit(cx, handle, "alt-cmd-j");
    assert!(said(cx, &view).contains("undo of new-tab"));
    // A new recording, on any row, begins with no note: the earlier edit is final.
    plus(cx, handle, &view, "find");
    assert!(!said(cx, &view).contains("undo of"), "{}", said(cx, &view));
    hit(cx, handle, "escape");
    // A key taken away says nothing to undo: it is not a key put on a command.
    touch(cx, handle, &view, "key-chord-new-tab-0");
    hit(cx, handle, "backspace");
    assert!(!said(cx, &view).contains("undo of"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_key_that_programs_use_keeps_its_warning_and_the_undo_stands_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    plus(cx, handle, &view, "new-tab");
    hit(cx, handle, "ctrl-j");
    let told = said(cx, &view);
    assert!(told.contains("keys: note under new-tab: \u{2303}J is a key that a shell or an editor in a pane uses too"), "the warning is told as it always was: {told}");
    assert!(told.contains("keys: undo of new-tab: "), "{told}");
    assert!(drawn(cx, handle).has("key-undo-new-tab"));
}
