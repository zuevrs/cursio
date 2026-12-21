//! The text of a file that was put away with changes that were not saved (`edit.rs`), when another program renames a file of the very same size, dated the very same, over the file's name while it is
//! away. The viewer tells that a file was written by its size and the time it was written, and those are the same here, so only the bytes say that it is another file: the text that comes back is told
//! that the disk is not what it was made from whether a look at the disk or a save comes first, and nothing is written over the file that took the place. The comparison can be left, and the file put away and
//! brought back again, with the text and its selection where the person left them; a file that was replaced by a copy of itself is no news. In a window of GPUI's test platform over a folder of the test's
//! own. Nothing here reaches a network, an agent, or a file of a person's.

use super::super::at_revision_tests::{Opened, settle};
use super::super::edit_outside_writer_tests::{BEGAN, ask, begin, compared, dirty, field_text, folder_with, on_disk, opened_on, press, save_key, select, selection, stage_of, theirs_text};
use super::super::follow_tests::{Folder, show, write};
use super::super::*;
use crate::workspace::popover_kit::click;
use gpui_kit::TestAppContext;
use std::fs;

/// What the person typed on the file as it began: an `x` before the first line.
const DRAFT: &str = "xa\nb\nc\nd\ne\n";
/// What another program puts at the name: as long as the file was, with its last letter in capitals.
const REPLACED: &str = "a\nb\nc\nd\nE\n";
/// The person's line put onto it.
const CARRIED: &str = "xa\nb\nc\nd\nE\n";

/// How many texts are kept for files that are put away.
fn kept(cx: &mut TestAppContext, opened: &Opened) -> usize {
    opened.2.read_with(cx, |ws, _| ws.files.card.drafts.paths().count())
}

/// The files whose text was changed and not saved, as the window would tell a person who closes it.
fn unsaved(cx: &mut TestAppContext, opened: &Opened) -> Vec<PathBuf> {
    opened.2.read_with(cx, |ws, _| ws.files.card.unsaved_paths())
}

/// The text of the file that the text in front was made from.
fn stands_on(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).and_then(|edit| edit.base.as_ref()).map(|base| base.text.clone()))
}

/// The person has typed before the first line and selected some of it, and another file is in front: the text is kept for the file.
fn put_away(cx: &mut TestAppContext, name: &str) -> (Folder, PathBuf, PathBuf, Opened) {
    let (folder, path) = folder_with(name, BEGAN);
    let other = folder.file("b.txt");
    write(&other, "bee\n", 1);
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    select(cx, &opened, 2..4);
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    show(cx, &opened, &other);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "none", "the other file is in front");
    assert_eq!(kept(cx, &opened), 1, "the text of the first is kept");
    (folder, path, other, opened)
}

/// Another program writes `text` to a file of its own, dated as the file at `path` is, and renames it over that name: the size and the time of what is at the name are what they were.
fn rename_over(folder: &Folder, path: &Path, text: &str) {
    let before = stamp_of(path);
    let aside = folder.file("aside.tmp");
    write(&aside, text, 1);
    fs::rename(&aside, path).unwrap();
    assert_eq!(stamp_of(path), before, "the file that took the name has the size and the time that the file had");
}

#[gpui_kit::test]
fn a_kept_text_whose_file_was_renamed_over_by_one_of_the_same_size_and_time_comes_back_as_a_conflict(cx: &mut TestAppContext) {
    let (folder, path, _other, opened) = put_away(cx, "same-size-back");
    rename_over(&folder, &path, REPLACED);
    assert_eq!(unsaved(cx, &opened), vec![path.clone()], "the text is still the person's to save");

    show(cx, &opened, &path);
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed", "the bytes say that it is not the file that the text was made from, whatever the size and the time say");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(REPLACED), "the person is shown the file that is there");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT), "the text is where it was");
    assert_eq!(selection(cx, &opened), Some(2..4), "with its selection");
    assert!(dirty(cx, &opened));
    assert_eq!(kept(cx, &opened), 0, "it is in front, and no longer kept");
    assert_eq!(stands_on(cx, &opened).as_deref(), Some(BEGAN), "and it still stands on the file that it was made from");
    assert_eq!(on_disk(&path), REPLACED, "a look writes nothing");
    assert_eq!(unsaved(cx, &opened), vec![path.clone()]);
}

#[gpui_kit::test]
fn a_save_asked_for_the_moment_such_a_text_comes_back_writes_nothing_over_the_file_that_took_the_place(cx: &mut TestAppContext) {
    let (folder, path, _other, opened) = put_away(cx, "same-size-save");
    rename_over(&folder, &path, REPLACED);

    // The file comes back and the save is asked for before the look at the disk has answered: the text is still the one of the file as it was read, and the save is what finds out.
    ask(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    assert_eq!(stage_of(cx, &opened), "editing", "the disk has not been asked yet");
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_save(cx));
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), REPLACED, "the bytes that came while the text was away are not written over");
    assert_eq!(stage_of(cx, &opened), "changed", "the person is told that the file is not the one that the text was made from");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(REPLACED));
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT), "and the text is kept");
    assert_eq!(selection(cx, &opened), Some(2..4));
    assert!(dirty(cx, &opened));
    assert_eq!(unsaved(cx, &opened), vec![path.clone()]);
}

#[gpui_kit::test]
fn the_comparison_of_such_a_text_can_be_left_and_the_file_put_away_and_brought_back_and_the_person_chooses_on_the_file_that_is_there(cx: &mut TestAppContext) {
    let (folder, path, other, opened) = put_away(cx, "same-size-compare");
    rename_over(&folder, &path, REPLACED);
    show(cx, &opened, &path);
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed");

    // The comparison is opened and left.
    compared(cx, &opened);
    click(cx, opened.1, "preview-edit-", "preview-edit-back");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed", "the person is back at the bar");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    assert_eq!(selection(cx, &opened), Some(2..4));
    assert_eq!(on_disk(&path), REPLACED, "a comparison writes nothing");

    // The file is put away again and brought back: the person has still to choose, on the file that is there.
    show(cx, &opened, &other);
    settle(cx, opened.1);
    assert_eq!(kept(cx, &opened), 1, "a text that waits for the person's choice is kept");
    show(cx, &opened, &path);
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(REPLACED));
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    assert_eq!(selection(cx, &opened), Some(2..4));
    assert_eq!(stands_on(cx, &opened).as_deref(), Some(BEGAN));
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), REPLACED, "a save of the text writes nothing over the file that took the place");
    assert_eq!(stage_of(cx, &opened), "changed");

    // The person carries their line onto the file that is there, and saves: the file has both.
    compared(cx, &opened);
    click(cx, opened.1, "preview-edit-", "preview-edit-carry");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "editing");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(CARRIED));
    assert_eq!(on_disk(&path), REPLACED, "a carry writes nothing");
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), CARRIED, "the save is written on what the disk holds");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
    assert!(unsaved(cx, &opened).is_empty());
}

#[gpui_kit::test]
fn a_kept_text_whose_file_was_renamed_over_by_a_copy_of_itself_comes_back_with_nothing_to_choose(cx: &mut TestAppContext) {
    let (folder, path, _other, opened) = put_away(cx, "same-size-copy");
    rename_over(&folder, &path, BEGAN);
    show(cx, &opened, &path);
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "editing", "the bytes are the bytes that the text was made from: another file with them is no news");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    assert_eq!(selection(cx, &opened), Some(2..4));
    assert!(dirty(cx, &opened));

    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), DRAFT, "the save goes through");
    assert!(!dirty(cx, &opened));
}
