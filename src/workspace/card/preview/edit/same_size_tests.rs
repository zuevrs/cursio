//! The text of a file (`edit.rs`) when another program renames a file of the very same size, dated the very same, over the file's name: while the text is open, and while it is put away with changes that
//! were not saved. The size and the time of the file are the same, so the viewer asks the system which file it is as well (`Stamp`): the file that is open is noticed by the next look, with no save and no
//! leaving, and a text that was put away is told by the bytes when it comes back, whether a look at the disk or a save comes first. Nothing is written over the file that took the place. The comparison can be
//! left, the text and its selection stay where the person left them, the person can carry the text onto the file that is there, and a file that was replaced by a copy of itself is no news. In a window of
//! GPUI's test platform over a folder of the test's own. Nothing here reaches a network, an agent, or a file of a person's.

use super::super::at_revision_tests::{Opened, settle, with};
use super::super::edit_outside_writer_tests::{BEGAN, ask, begin, compared, dirty, field_text, folder_with, on_disk, opened_on, press, save_key, select, selection, stage_of, theirs_text};
use super::super::follow_tests::{Folder, frames, later, open, said, show, write};
use super::super::moved_tests::keep_the_tree;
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
/// What a second program puts at the name after the first: as long again, with its fourth line in capitals.
const REPLACED_AGAIN: &str = "a\nb\nc\nD\ne\n";
/// The person's line put onto that.
const CARRIED_AGAIN: &str = "xa\nb\nc\nD\ne\n";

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

/// The size of a file and the time it was written: what the viewer told one file from another by before it asked which file it is.
fn size_and_time(path: &Path) -> (u64, std::time::SystemTime) {
    let meta = fs::metadata(path).unwrap();
    (meta.len(), meta.modified().unwrap())
}

/// Another program writes `text` to a file of its own, dated as the file at `path` is, and renames it over that name: the size and the time of what is at the name are what they were, and the file is another.
fn rename_over(folder: &Folder, path: &Path, text: &str) {
    let (before, number) = (size_and_time(path), stamp_of(path).and_then(|stamp| stamp.id));
    let aside = folder.file("aside.tmp");
    write(&aside, text, 1);
    fs::rename(&aside, path).unwrap();
    assert_eq!(size_and_time(path), before, "the file that took the name has the size and the time that the file had");
    assert!(number.is_some(), "the disk gives a file a number");
    assert_ne!(stamp_of(path).and_then(|stamp| stamp.id), number, "and the file that took the name has a number of its own");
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

#[test]
fn a_file_that_took_the_place_with_the_size_and_the_time_of_the_one_that_was_read_is_not_the_file_that_was_read() {
    let (folder, path) = folder_with("same-size-stamp", BEGAN);
    let was = stamp_of(&path).expect("the file is there");
    rename_over(&folder, &path, REPLACED);
    let now = stamp_of(&path);
    assert!(now.is_some_and(|now| now.has_the_size_and_time_of(&was)), "the size and the time are what they were");
    assert!(!is_as_read(now, Some(was), None), "and the viewer does not take it for the file that it read");
    assert!(is_as_read(stamp_of(&path), now, None), "while the file that is looked at again is as it was read");
}

#[gpui_kit::test]
fn a_file_that_another_of_the_same_size_and_time_took_the_place_of_is_read_again_by_the_next_look_and_left_alone_after_it(cx: &mut TestAppContext) {
    let folder = Folder::new("same-size-viewer");
    let path = folder.file("a.txt");
    write(&path, BEGAN, 1);
    let opened = open(cx, &folder.0);
    keep_the_tree(cx, &opened);
    show(cx, &opened, &path);
    assert_eq!(said(cx, &opened), "a\nb\nc\nd\ne");

    // A mark in the place of what was read: a read that happened would take it away.
    let mark = |cx: &mut TestAppContext| opened.2.update(cx, |ws, _| ws.files.card.preview.as_mut().unwrap().set_file(Shown::Said("mark".to_string())));
    mark(cx);
    for _ in 0..3 {
        later(cx, 3);
        frames(cx, &opened);
    }
    assert_eq!(said(cx, &opened), "said: mark", "the file is the file that was read, so it is not read again, though the system is asked which file it is at each look");

    rename_over(&folder, &path, REPLACED);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "a\nb\nc\nd\nE", "another file with the size and the time of the first is read by the next look, and what shows is what is in it");

    mark(cx);
    for _ in 0..3 {
        later(cx, 3);
        frames(cx, &opened);
    }
    assert_eq!(said(cx, &opened), "said: mark", "and it is read once: the look that found it took the number of the file that is there");
}

#[gpui_kit::test]
fn a_text_that_was_not_changed_follows_a_file_of_the_same_size_and_time_that_took_the_place_of_the_one_it_was_read_from(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("same-size-clean", BEGAN);
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    assert_eq!(field_text(cx, &opened).as_deref(), Some(BEGAN));
    assert!(!dirty(cx, &opened));

    rename_over(&folder, &path, REPLACED);
    with(cx, &opened, |ws, _, cx| ws.preview_follow(true, cx));
    assert_eq!(stage_of(cx, &opened), "editing", "nothing was changed, so there is nothing to choose");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(REPLACED), "the text is the file that is there");
    assert!(!dirty(cx, &opened));

    // The person goes on from it, and the save is made on the file that is there.
    press(cx, &opened, "x");
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), CARRIED, "the line is written on the file that took the place");
    assert!(!dirty(cx, &opened));
    assert!(unsaved(cx, &opened).is_empty());
}

#[gpui_kit::test]
fn a_file_of_the_same_size_and_time_that_took_the_place_of_one_with_a_text_in_it_is_noticed_by_the_next_look_with_no_save_and_no_leaving(cx: &mut TestAppContext) {
    let folder = Folder::new("same-size-open");
    let path = folder.file("a.txt");
    write(&path, BEGAN, 1);
    let opened = open(cx, &folder.0);
    keep_the_tree(cx, &opened);
    show(cx, &opened, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    select(cx, &opened, 2..4);
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    assert_eq!(stage_of(cx, &opened), "editing");

    // The file is not saved and not left: the next look of the viewer at the disk finds the other file.
    rename_over(&folder, &path, REPLACED);
    later(cx, 3);
    frames(cx, &opened);
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed", "the file that is there is not the file that the text was made from, whatever its size and its time say");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(REPLACED), "the person is shown the file that is there");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT), "the text is where it was");
    assert_eq!(selection(cx, &opened), Some(2..4), "with its selection");
    assert!(dirty(cx, &opened));
    assert_eq!(stands_on(cx, &opened).as_deref(), Some(BEGAN), "and it stands on the file that it was made from");
    assert_eq!(on_disk(&path), REPLACED, "a look writes nothing");
    assert_eq!(unsaved(cx, &opened), vec![path.clone()], "the text is still the person's to save");
}

#[gpui_kit::test]
fn a_save_asked_for_before_the_look_has_found_a_file_of_the_same_size_and_time_that_took_the_place_writes_nothing_over_it(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("same-size-open-save", BEGAN);
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    select(cx, &opened, 2..4);

    // The save is asked for in the moment that the other file takes the place, before any look of the viewer: the save is what finds out.
    rename_over(&folder, &path, REPLACED);
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_save(cx));
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), REPLACED, "the bytes that came are not written over");
    assert_eq!(stage_of(cx, &opened), "changed", "the person is told that the file is not the one that the text was made from");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(REPLACED));
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT), "and the text is kept");
    assert_eq!(selection(cx, &opened), Some(2..4));
    assert!(dirty(cx, &opened));
}

#[gpui_kit::test]
fn a_text_with_changes_meets_such_a_file_at_the_next_look_and_the_person_can_leave_the_comparison_and_carry_the_text_onto_a_second_one(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("same-size-compare-open", BEGAN);
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    select(cx, &opened, 2..4);
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));

    // The first file takes the place, and the look finds it: nothing was saved and the file was not left.
    rename_over(&folder, &path, REPLACED);
    with(cx, &opened, |ws, _, cx| ws.preview_follow(true, cx));
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(REPLACED));
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT), "the text is where it was");
    assert_eq!(selection(cx, &opened), Some(2..4));
    assert!(dirty(cx, &opened));
    assert_eq!(on_disk(&path), REPLACED, "a look writes nothing");

    // The comparison is opened and left: the person is back at the bar, and the text is as it was.
    compared(cx, &opened);
    click(cx, opened.1, "preview-edit-", "preview-edit-back");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    assert_eq!(selection(cx, &opened), Some(2..4));
    assert_eq!(on_disk(&path), REPLACED, "a comparison writes nothing");

    // A second file takes the place while a comparison is up: it is found in its turn, and the person is shown the file that is there.
    compared(cx, &opened);
    rename_over(&folder, &path, REPLACED_AGAIN);
    with(cx, &opened, |ws, _, cx| ws.preview_follow(true, cx));
    assert_eq!(stage_of(cx, &opened), "changed", "the comparison was of a file that is not there now");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(REPLACED_AGAIN));
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    assert_eq!(selection(cx, &opened), Some(2..4));
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), REPLACED_AGAIN, "a save of the text writes nothing over the file that took the place");
    assert_eq!(stage_of(cx, &opened), "changed");

    // The person carries their line onto the file that is there, and saves: the file has both.
    compared(cx, &opened);
    click(cx, opened.1, "preview-edit-", "preview-edit-carry");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "editing");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(CARRIED_AGAIN));
    assert_eq!(on_disk(&path), REPLACED_AGAIN, "a carry writes nothing");
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), CARRIED_AGAIN, "the save is written on what the disk holds");
    assert!(!dirty(cx, &opened));
    assert!(unsaved(cx, &opened).is_empty());
}
