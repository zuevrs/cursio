//! The text of a file that is first read for changing (`edit.rs`) when another program writes the file after the read has seen it and before the text is in the field. The viewer takes the
//! write for told the moment it tells the window, and does not tell it again, so the look that the window was asked for while the text was still coming has to be made when the text lands. What is
//! held here: a text that was not changed follows the disk, a text that was changed is held and is compared, carried and saved on what the disk holds, and nothing is written over bytes that came
//! after the read. The write is made by the test inside the read itself (`quick_edit::AFTER_SEEN`), so that the order does not depend on the scheduler. Nothing here reaches a network or a file of
//! a person's.

use super::at_revision_tests::{Opened, settle};
use super::edit_outside_writer_tests::{BEGAN, FIRST, SECOND, ask, compared, dirty, field_text, folder_with, on_disk, opened_on, press, save_key, stage_of, theirs_text};
use super::follow_tests::{Folder, write};
use super::*;
use crate::workspace::popover_kit::click;
use gpui_kit::TestAppContext;

/// What the text was made from: the file as it was when it was last read or followed.
fn base_text(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    opened.2.read_with(cx, |ws, _| {
        ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).and_then(|edit| edit.base.as_ref()).map(|base| base.text.clone())
    })
}

/// The file is opened for changing; another program writes it after the read has seen it; the text lands. `told` is whether the viewer has told the window of the write while the text was
/// still coming, as it does when it sees the file change.
fn read_while_written(cx: &mut TestAppContext, name: &str, told: bool) -> (Folder, PathBuf, Opened) {
    let (folder, path) = folder_with(name, BEGAN);
    let opened = opened_on(cx, &folder, &path);
    cx.run_until_parked();
    let writer = path.clone();
    crate::quick_edit::AFTER_SEEN.with(|slot| *slot.borrow_mut() = Some(Box::new(move || write(&writer, FIRST, 5))));
    ask(cx, &opened, |ws, window, cx| ws.preview_edit_here(window, cx));
    assert_eq!(stage_of(cx, &opened), "reading", "the text has not come back yet");
    if told {
        ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
        assert_eq!(stage_of(cx, &opened), "reading", "a look cannot be made while the text is coming");
    }
    cx.run_until_parked();
    assert_eq!(on_disk(&path), FIRST, "the write came after the read had seen the file");
    (folder, path, opened)
}

#[gpui_kit::test]
fn a_write_after_the_first_read_saw_the_file_is_followed_when_the_viewer_told_of_it(cx: &mut TestAppContext) {
    let (_folder, _path, opened) = read_while_written(cx, "first-read-told", true);
    assert_eq!(stage_of(cx, &opened), "editing");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(FIRST), "the text is the file as it is now");
    assert_eq!(base_text(cx, &opened).as_deref(), Some(FIRST), "and so is what it is made from");
    assert!(!dirty(cx, &opened), "nothing was typed, so nothing is held");
}

#[gpui_kit::test]
fn the_first_read_lands_what_it_saw_and_only_a_look_moves_it_on(cx: &mut TestAppContext) {
    // The window was told of nothing: the read lands the file as it saw it, the policy of the first read is the same as it was.
    let (_folder, path, opened) = read_while_written(cx, "first-read-silent", false);
    assert_eq!(stage_of(cx, &opened), "editing");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(BEGAN));
    assert_eq!(base_text(cx, &opened).as_deref(), Some(BEGAN));
    assert_eq!(on_disk(&path), FIRST);
    // The look that the viewer tells of a later write is what finds it.
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    cx.run_until_parked();
    assert_eq!(field_text(cx, &opened).as_deref(), Some(FIRST));
    assert!(!dirty(cx, &opened));
}

#[gpui_kit::test]
fn a_change_typed_on_a_text_that_followed_late_is_compared_carried_and_saved_on_the_disk(cx: &mut TestAppContext) {
    let (_folder, path, opened) = read_while_written(cx, "first-read-carry", true);
    press(cx, &opened, "x");
    let typed = "xa\nb\nc\nd\ne\nf\n";
    assert_eq!(field_text(cx, &opened).as_deref(), Some(typed), "the person typed on the file as it is");
    assert!(dirty(cx, &opened));

    // The second program writes again; the save is refused, and nothing of the second program's is written over.
    write(&path, SECOND, 6);
    press(cx, &opened, save_key());
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND));
    assert_eq!(on_disk(&path), SECOND);
    assert_eq!(field_text(cx, &opened).as_deref(), Some(typed), "what was typed is where it was");

    // Compare, carry the person's change onto what the disk holds, and try the save again.
    compared(cx, &opened);
    click(cx, opened.1, "preview-edit-", "preview-edit-carry");
    settle(cx, opened.1);
    let carried = "xa\nb\nc\nd\ne\nf\ng\n";
    assert_eq!(field_text(cx, &opened).as_deref(), Some(carried));
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), carried, "the retry is written on what the disk holds, with both programs' lines");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
}
