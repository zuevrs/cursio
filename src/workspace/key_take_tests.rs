//! A key set on a command in the palette that another command has (`palette/key_take_tests.rs` has the rules): the window writes the lines of both in one pick, says at the foot which command
//! it was taken from, and the Undo writes both back as the file had them.

use super::key_remap_tests::{light_next_tab, open, palette_says, the_line};
use super::popover_kit::{click, drawn};
use crate::testkit::steps::press_keys as press;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_key_taken_from_another_command_is_written_for_both_and_said_with_its_name_and_the_undo_gives_both_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, writes) = open(cx);
    light_next_tab(cx, handle, &view);
    press(cx, handle, "cmd-enter");
    press(cx, handle, "cmd-t");
    assert_eq!(*writes.borrow(), vec![vec![("new-tab", Some(vec![])), ("next-tab", Some(vec!["cmd-t".to_string()]))]], "the lines of both are written in one pick");
    assert_eq!(palette_says(cx, &view), "no palette", "the list goes: its scrim would cover the line");
    let line = the_line(cx, &view);
    let (new, next) = (crate::keymap::table::row_of("new-tab").expect("New tab"), crate::keymap::table::row_of("next-tab").expect("Next tab"));
    assert!(line.contains(new.title()) && line.contains(next.title()) && line.contains("button \"Undo\""), "the line names the command that lost the key, with Undo: {line}");
    click(cx, handle, "key-remap-undo", "key-remap-undo");
    assert_eq!(writes.borrow().last(), Some(&vec![("new-tab", None), ("next-tab", None)]), "Undo gives both back as the file had them: no line for either");
    assert_eq!(writes.borrow().len(), 2, "one write for the key and one for the way back");
    assert!(drawn(cx, handle, "key-remap-undo").is_empty(), "the line is over after its button is pressed");
}
