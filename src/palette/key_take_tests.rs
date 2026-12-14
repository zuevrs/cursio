//! A key set on a command where the command stands in the list, when the key is another command's: it is taken from that command and the window is told to write both, with what each wrote before, so
//! that the Undo at the foot gives both back (`key_recorder`, `keymap::remap`). On a PC a key that Windows keeps for itself is refused with its reason, and the recording stays.

use super::key_recorder_tests::{Heard, begin, open, press, recording, refused};
use super::*;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_key_that_another_command_has_is_taken_from_it_and_the_window_is_told_to_write_both(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, vec![Entry::command(Command::NextTab)]);
    // The app's keys are bound, so that what a press runs is found by asking the keymap.
    cx.update(crate::app::bind_keys);
    begin(cx, handle, &palette);
    let (new, next) = (crate::keymap::table::row_of("new-tab").expect("New tab"), crate::keymap::table::row_of("next-tab").expect("Next tab"));
    press(cx, handle, "cmd-t");
    let told = heard.borrow().clone();
    let [Heard::Remap { now, before, words }] = told.as_slice() else { panic!("the window was told the key, and nothing else: {told:?}") };
    assert_eq!(*now, vec![("new-tab", Some(vec![])), ("next-tab", Some(vec!["cmd-t".to_string()]))], "New tab is left with no key, and Next tab has the key in the place of its own");
    assert_eq!(*before, vec![("new-tab", None), ("next-tab", None)], "the file had a line for neither: the way back takes both out");
    assert!(words.contains(new.title()) && words.contains(next.title()), "the words name both commands: {words:?}");
    assert_eq!(recording(cx, &palette), None, "the recording is over");
}

#[gpui_kit::test]
fn a_key_that_windows_keeps_is_refused_with_its_reason_on_a_pc_and_the_recording_stays(cx: &mut TestAppContext) {
    crate::keymap::windows::as_a_pc(|| {
        let (_guard, handle, palette, heard) = open(cx, vec![Entry::command(Command::NextTab)]);
        cx.update(crate::app::bind_keys);
        begin(cx, handle, &palette);
        press(cx, handle, "alt-tab");
        assert_eq!(recording(cx, &palette), Some(Command::NextTab), "the recording goes on");
        assert!(refused(cx, &palette).is_some_and(|why| !why.is_empty()), "the reason is kept to be said in the well");
        assert!(heard.borrow().is_empty(), "nothing was set: {:?}", heard.borrow());
        press(cx, handle, "ctrl-alt-j");
        assert!(matches!(heard.borrow().as_slice(), [Heard::Remap { .. }]), "the press after the refused one is the key: {:?}", heard.borrow());
    });
}

#[gpui_kit::test]
fn a_key_that_a_program_in_a_pane_is_given_is_set_and_the_line_says_what_it_costs(cx: &mut TestAppContext) {
    crate::keymap::windows::as_a_pc(|| {
        let (_guard, handle, palette, heard) = open(cx, vec![Entry::command(Command::NextTab)]);
        cx.update(crate::app::bind_keys);
        begin(cx, handle, &palette);
        press(cx, handle, "ctrl-j");
        let told = heard.borrow().clone();
        let [Heard::Remap { words, .. }] = told.as_slice() else { panic!("the window was told the key, and nothing else: {told:?}") };
        let cost = crate::keymap::edit::care(&crate::keymap::edit::Token::Chord(crate::keymap::chord::Chord::parse("ctrl-j").expect("a chord"))).expect("a shell is given Control and J");
        assert!(words.contains(&cost), "the line says what the key costs the programs in a pane: {words:?}");
    });
}
