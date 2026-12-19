//! The text of a file of the project changed where it is read (`edit.rs`, `edit_view.rs`), in a window of GPUI's test platform over a folder of the test's own: what is typed goes to the
//! field and Command-S writes it in the format the file had; a file that another program wrote, replaced or took away is not written over, and the person decides with both texts in front
//! of them; a text that was changed stays where it is when the file is put away and comes back with its cursor, its selection and its undo; a text that was not changed follows the disk.
//! The keys are pressed through the window's real input path and the buttons are clicked by the names that they have. Nothing here reaches a network or a file of a person's.

use super::at_revision_tests::{Opened, open, settle, with};
use super::edit::{Apart, Compare, Stage};
use super::follow_tests::{Folder, show, write};
use super::*;
use crate::workspace::popover_kit::click;
use gpui_kit::TestAppContext;
use std::fs;

/// The key that saves: Command-S on a Mac, Control-S where Control is the key of the commands.
fn save_key() -> &'static str {
    if cfg!(target_os = "macos") { "cmd-s" } else { "ctrl-s" }
}

fn undo_key() -> &'static str {
    if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" }
}

/// A folder of the test's own with one file of this text, and the file.
fn folder_with(name: &str, text: &str) -> (Folder, PathBuf) {
    let folder = Folder::new(name);
    let path = folder.file("a.txt");
    write(&path, text, 1);
    (folder, path)
}

/// A window over the folder with the file open in the panel.
fn opened_on(cx: &mut TestAppContext, folder: &Folder, path: &Path) -> Opened {
    let opened = open(cx, &folder.0, &[]);
    show(cx, &opened, path);
    settle(cx, opened.1);
    opened
}

/// `Edit here`, and the read that it asks for.
fn begin(cx: &mut TestAppContext, opened: &Opened) {
    with(cx, opened, |ws, window, cx| ws.preview_edit_here(window, cx));
    settle(cx, opened.1);
}

fn press(cx: &mut TestAppContext, opened: &Opened, keys: &str) {
    cx.simulate_keystrokes(opened.1, keys);
    settle(cx, opened.1);
}

/// Where the text of the file in front stands, by the words of the harness.
fn stage_of(cx: &mut TestAppContext, opened: &Opened) -> &'static str {
    opened.2.read_with(cx, |ws, _| match ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| &edit.stage) {
        None => "none",
        Some(Stage::Reading) => "reading",
        Some(Stage::Editing) => "editing",
        Some(Stage::Saving) => "saving",
        Some(Stage::Apart(Apart::Changed { compare: Compare::Closed, .. })) => "changed",
        Some(Stage::Apart(Apart::Changed { compare: Compare::Working, .. })) => "comparing",
        Some(Stage::Apart(Apart::Changed { compare: Compare::Ready { .. }, .. })) => "compared",
        Some(Stage::Apart(Apart::Changed { compare: Compare::Cannot(_), .. })) => "cannot compare",
        Some(Stage::Apart(Apart::Gone(_))) => "gone",
        Some(Stage::Apart(Apart::Refused(_))) => "refused",
    })
}

/// What the field holds, if the file in front is being changed.
fn field_text(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    opened.2.read_with(cx, |ws, cx| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| edit.field.read(cx).value().to_string()))
}

fn dirty(cx: &mut TestAppContext, opened: &Opened) -> bool {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).is_some_and(|edit| edit.dirty))
}

/// What the foot says of the last act.
fn foot_note(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    opened.2.read_with(cx, |ws, _| {
        ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).and_then(|edit| edit.foot_words()).map(|(words, _)| words)
    })
}

/// The words of the note that the pane in front has in its corner.
fn corner(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    cx.update(|cx| opened.2.read(cx).panes[&1].note.as_ref().map(|note| note.text.clone()))
}

fn kept(cx: &mut TestAppContext, opened: &Opened) -> usize {
    opened.2.read_with(cx, |ws, _| ws.files.card.drafts.paths().count())
}

fn on_disk(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[gpui_kit::test]
fn a_text_file_is_changed_where_it_is_read_and_saved_in_the_format_it_was_read_in(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("save", "one\r\ntwo\r\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    }
    let opened = opened_on(cx, &folder, &path);
    assert!(opened.2.read_with(cx, |ws, _| ws.preview_can_edit_at(&path)), "a plain text file of the project can be changed where it is read");

    begin(cx, &opened);
    assert_eq!(stage_of(cx, &opened), "editing");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("one\ntwo\n"), "the field has LF at every line end, whatever the file has");
    assert!(!dirty(cx, &opened));

    press(cx, &opened, "x");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xone\ntwo\n"), "what is typed is in the field");
    assert!(dirty(cx, &opened));
    assert_eq!(fs::read(&path).unwrap(), b"one\r\ntwo\r\n", "nothing is written before a save");

    press(cx, &opened, save_key());
    assert_eq!(fs::read(&path).unwrap(), b"xone\r\ntwo\r\n", "the line ends are the ones that the file had");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640, "the mode of the file is the one that it had");
    }
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened), "what is written is what the field holds");
    assert_eq!(foot_note(cx, &opened).as_deref(), Some("Saved"));
}

#[gpui_kit::test]
fn a_file_with_a_mark_at_its_head_keeps_it_through_a_save(cx: &mut TestAppContext) {
    let folder = Folder::new("mark");
    let path = folder.file("a.txt");
    write(&path, "", 1);
    fs::write(&path, b"\xEF\xBB\xBFone\n").unwrap();
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    assert_eq!(field_text(cx, &opened).as_deref(), Some("one\n"), "the mark is not a letter of the text");
    press(cx, &opened, "x");
    press(cx, &opened, save_key());
    assert_eq!(fs::read(&path).unwrap(), b"\xEF\xBB\xBFxone\n");
}

/// `text` as UTF-16 after a byte order mark, the little end first: what Windows PowerShell 5.1 writes with `>`.
fn utf16(text: &str) -> Vec<u8> {
    [&[0xFF, 0xFE][..], &text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat()
}

#[gpui_kit::test]
fn a_file_in_utf16_is_shown_as_text_and_saved_in_utf16_with_its_mark_and_its_line_ends(cx: &mut TestAppContext) {
    let folder = Folder::new("utf16");
    let path = folder.file("a.txt");
    write(&path, utf16("one\r\ntwo\r\n"), 1);
    let opened = opened_on(cx, &folder, &path);
    assert_eq!(super::follow_tests::said(cx, &opened), "one\ntwo", "the viewer has the text of a file that Windows wrote, and not the card of a file that is not text");
    begin(cx, &opened);
    assert_eq!(field_text(cx, &opened).as_deref(), Some("one\ntwo\n"), "the mark is not a letter of the text");
    press(cx, &opened, "x");
    press(cx, &opened, save_key());
    assert_eq!(fs::read(&path).unwrap(), utf16("xone\r\ntwo\r\n"), "the mark, the byte order and the line ends are the ones that the file had");
}

#[gpui_kit::test]
fn a_file_in_utf16_that_another_program_wrote_is_not_written_over_and_the_text_is_kept(cx: &mut TestAppContext) {
    let folder = Folder::new("utf16-conflict");
    let path = folder.file("a.txt");
    write(&path, utf16("one\r\ntwo\r\n"), 1);
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    write(&path, utf16("one\r\ntwo\r\nthree\r\n"), 5);

    press(cx, &opened, save_key());
    assert_eq!(fs::read(&path).unwrap(), utf16("one\r\ntwo\r\nthree\r\n"), "the bytes that came in the meantime are not written over");
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xone\ntwo\n"), "the person's text is where it was");
    assert!(dirty(cx, &opened));
}

#[gpui_kit::test]
fn the_keys_of_the_file_are_not_taken_from_the_field_while_the_text_is_changed(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("keys", "one\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    // `g` and `/` are the keys of the lines (go to a line, find); here they are letters.
    press(cx, &opened, "g space / j k");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("g /jkone\n"));
    assert!(opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().is_some_and(|preview| preview.finding.is_none())), "no find opened over the field");
}

#[gpui_kit::test]
fn a_file_that_cannot_be_written_back_as_it_is_is_not_taken_and_the_corner_says_why(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("mixed", "one\r\ntwo\nthree\r\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    assert_eq!(stage_of(cx, &opened), "none", "a file that mixes line ends would be changed by a save: it is not taken");
    assert_eq!(corner(cx, &opened), Some(crate::quick_edit::Refusal::MixedEnds.words()));
    assert_eq!(on_disk(&path), "one\r\ntwo\nthree\r\n");
}

#[gpui_kit::test]
fn a_file_that_is_not_the_plain_text_of_this_project_has_no_edit_here(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("modes", "one\n");
    let opened = opened_on(cx, &folder, &path);
    assert!(opened.2.read_with(cx, |ws, _| ws.preview_can_edit_at(&path)));
    // An older revision of the file is read only, and so is a file of another computer.
    with(cx, &opened, |ws, _, _| {
        if let Some(preview) = ws.files.card.preview.as_mut() {
            preview.at = Some(At::new("HEAD"));
        }
    });
    assert!(!opened.2.read_with(cx, |ws, _| ws.preview_can_edit_at(&path)), "the file as it was at a revision is not changed");
    with(cx, &opened, |ws, _, _| {
        if let Some(preview) = ws.files.card.preview.as_mut() {
            preview.at = None;
            preview.far = true;
        }
    });
    assert!(!opened.2.read_with(cx, |ws, _| ws.preview_can_edit_at(&path)), "a file of another computer is not changed here");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_file_that_is_read_only_on_the_disk_is_not_taken(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let (folder, path) = folder_with("readonly", "one\n");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    assert_eq!(stage_of(cx, &opened), "none");
    assert_eq!(corner(cx, &opened), Some(crate::quick_edit::Refusal::ReadOnly.words()));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
}

#[gpui_kit::test]
fn a_file_that_another_program_wrote_is_not_written_over_and_both_texts_are_kept(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("conflict", "a\nb\nc\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    write(&path, "a\nb\nc\nd\n", 5);

    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), "a\nb\nc\nd\n", "what the other program wrote is not written over");
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\n"), "the person's text is where it was");
    assert!(dirty(cx, &opened));
}

#[gpui_kit::test]
fn the_changes_of_the_person_are_set_against_the_disks_and_the_ones_picked_are_carried_forward(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("carry", "a\nb\nc\nd\ne\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    // The person changes the first line (with the keys) and another program adds a line at the end.
    press(cx, &opened, "x");
    write(&path, "a\nb\nc\nd\ne\nf\n", 5);
    press(cx, &opened, save_key());
    assert_eq!(stage_of(cx, &opened), "changed");

    click(cx, opened.1, "preview-edit-", "preview-edit-compare");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "compared");
    let (shares, picked) = opened.2.read_with(cx, |ws, _| match ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| &edit.stage) {
        Some(Stage::Apart(Apart::Changed { compare: Compare::Ready { carry, picked }, .. })) => (carry.shares.len(), picked.clone()),
        _ => (0, Vec::new()),
    });
    assert_eq!((shares, picked), (1, vec![true]), "one change, carried unless it is left out");

    click(cx, opened.1, "preview-edit-", "preview-edit-carry");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "editing");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\nf\n"), "the disk's text with the person's change on it");
    assert_eq!(on_disk(&path), "a\nb\nc\nd\ne\nf\n", "nothing is written by a carry");

    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), "xa\nb\nc\nd\ne\nf\n");
    assert_eq!(foot_note(cx, &opened).as_deref(), Some("Saved"));
}

#[gpui_kit::test]
fn a_change_that_is_left_out_is_not_carried_and_a_carry_is_one_step_of_the_undo(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("left-out", "a\nb\nc\nd\ne\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    write(&path, "a\nb\nc\nd\ne\nf\n", 5);
    press(cx, &opened, save_key());
    click(cx, opened.1, "preview-edit-", "preview-edit-compare");
    settle(cx, opened.1);
    click(cx, opened.1, "preview-edit-", "preview-edit-share-0");
    settle(cx, opened.1);
    let picked = opened.2.read_with(cx, |ws, _| match ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| &edit.stage) {
        Some(Stage::Apart(Apart::Changed { compare: Compare::Ready { picked, .. }, .. })) => picked.clone(),
        _ => Vec::new(),
    });
    assert_eq!(picked, vec![false], "a press on the change leaves it out");

    // Back to the text, and the same comparison, with the change carried this time: the undo brings the person's text back.
    click(cx, opened.1, "preview-edit-", "preview-edit-back");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\n"), "going back does not touch the person's text");
    click(cx, opened.1, "preview-edit-", "preview-edit-compare");
    settle(cx, opened.1);
    click(cx, opened.1, "preview-edit-", "preview-edit-carry");
    settle(cx, opened.1);
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\nf\n"));
    press(cx, &opened, undo_key());
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\n"), "the carry is one step, and the undo takes it back");
}

#[gpui_kit::test]
fn a_change_that_clashes_with_the_disks_cannot_be_carried_and_the_disks_lines_are_shown_beside_it(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("clash", "a\nb\nc\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    // The person types before the first line; another program rewrites the same line.
    press(cx, &opened, "x");
    write(&path, "A, an agent's\nb\nc\n", 5);
    press(cx, &opened, save_key());
    click(cx, opened.1, "preview-edit-", "preview-edit-compare");
    settle(cx, opened.1);
    let (clash, carried) = opened.2.read_with(cx, |ws, _| match ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| &edit.stage) {
        Some(Stage::Apart(Apart::Changed { compare: Compare::Ready { carry, picked }, .. })) => (carry.shares[0].clash, Workspace::carried_now(carry, picked)),
        _ => (false, usize::MAX),
    });
    assert!(clash, "both changed the same line");
    assert_eq!(carried, 0, "a change that clashes is not carried whatever is picked");
    let names = crate::workspace::popover_kit::drawn(cx, opened.1, "preview-edit-");
    assert!(!names.contains(&"preview-edit-share-0".to_string()), "a change that clashes has no press to carry it: {names:?}");
}

#[gpui_kit::test]
fn overwrite_writes_the_persons_text_over_the_file_as_it_is_now_and_checks_it_again(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("overwrite", "a\nb\nc\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    write(&path, "other\n", 5);
    press(cx, &opened, save_key());
    assert_eq!(stage_of(cx, &opened), "changed");

    click(cx, opened.1, "preview-edit-", "preview-edit-overwrite");
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), "xa\nb\nc\n", "the person's text is the one that is kept");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
}

#[gpui_kit::test]
fn reload_takes_the_file_as_it_is_now_after_a_second_press_and_not_before(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("reload", "a\nb\nc\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    write(&path, "other\n", 5);
    press(cx, &opened, save_key());

    click(cx, opened.1, "preview-edit-", "preview-edit-reload");
    settle(cx, opened.1);
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\n"), "the first press only asks");
    assert_eq!(stage_of(cx, &opened), "changed");

    click(cx, opened.1, "preview-edit-", "preview-edit-reload");
    settle(cx, opened.1);
    assert_eq!(field_text(cx, &opened).as_deref(), Some("other\n"), "the second press takes the disk's text");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
    assert_eq!(on_disk(&path), "other\n");
}

#[gpui_kit::test]
fn a_file_that_the_disk_has_with_the_same_words_is_not_a_conflict(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("same-words", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    // An agent wrote the very text that is being saved.
    write(&path, "xa\nb\n", 5);
    press(cx, &opened, save_key());
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
    assert_eq!(on_disk(&path), "xa\nb\n");
}

#[gpui_kit::test]
fn a_file_that_was_written_with_the_same_bytes_is_not_a_conflict_and_a_save_goes_through(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("touched", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    // Another program saved the file again without changing a word.
    write(&path, "a\nb\n", 9);
    with(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    assert_eq!(stage_of(cx, &opened), "editing", "the same words are no news");
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), "xa\nb\n");
}

#[gpui_kit::test]
fn a_file_that_another_program_replaced_with_another_file_is_a_conflict_for_a_changed_text(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("replaced", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    let other = folder.file("other.txt");
    write(&other, "replaced\n", 5);
    fs::rename(&other, &path).unwrap();
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), "replaced\n", "the file that took the name is not written over");
    assert_eq!(stage_of(cx, &opened), "changed");
}

#[gpui_kit::test]
fn a_text_that_was_not_changed_follows_the_file_when_something_else_writes_it(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("follow", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    write(&path, "a\nb\nc\n", 5);
    with(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    assert_eq!(field_text(cx, &opened).as_deref(), Some("a\nb\nc\n"));
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
    assert_eq!(foot_note(cx, &opened).as_deref(), Some("Updated: the file changed on the disk."));
}

#[gpui_kit::test]
fn a_file_that_was_taken_away_is_written_again_only_when_asked_and_with_its_mode(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("gone", "a\nb\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    }
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    fs::remove_file(&path).unwrap();
    with(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    assert_eq!(stage_of(cx, &opened), "gone");
    assert!(!path.exists(), "the file is not made again by itself");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\n"), "the person's text is kept");

    click(cx, opened.1, "preview-edit-", "preview-edit-again");
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), "xa\nb\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
    }
    assert_eq!(stage_of(cx, &opened), "editing");
}

#[gpui_kit::test]
fn a_file_that_became_a_folder_is_refused_and_nothing_is_written_in_it(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("folder", "a\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    press(cx, &opened, save_key());
    assert!(path.is_dir(), "a folder is not replaced");
    assert_ne!(stage_of(cx, &opened), "editing", "the person is told: {:?}", stage_of(cx, &opened));
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\n"));
}

#[gpui_kit::test]
fn a_text_that_was_changed_is_kept_when_the_file_is_put_away_and_comes_back_as_it_was_left(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("kept", "one\ntwo\nthree\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    // A selection that the person made.
    let field = opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| edit.field.clone())).unwrap();
    cx.update(|cx| field.update(cx, |field, cx| field.set_selected_range(2..5, cx)));

    with(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
    assert_eq!(stage_of(cx, &opened), "none", "the file is put away");
    assert_eq!(kept(cx, &opened), 1, "its changed text is kept");
    assert!(corner(cx, &opened).is_some_and(|words| words.contains("a.txt")), "the corner says that it is kept and for which file");
    assert_eq!(on_disk(&path), "one\ntwo\nthree\n", "nothing was written");

    show(cx, &opened, &path);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "editing", "the text is back in its field");
    assert_eq!(kept(cx, &opened), 0);
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xone\ntwo\nthree\n"));
    assert!(dirty(cx, &opened));
    let (same, selected) = opened.2.read_with(cx, |ws, cx| {
        let back = ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| edit.field.clone());
        (back.as_ref() == Some(&field), back.map(|back| back.read(cx).selected_range()))
    });
    assert!(same, "it is the very field that was put away");
    assert_eq!(selected, Some(2..5), "its selection is where it was");

    // The undo history came back with the text.
    press(cx, &opened, undo_key());
    assert_eq!(field_text(cx, &opened).as_deref(), Some("one\ntwo\nthree\n"));
}

#[gpui_kit::test]
fn a_text_that_was_changed_is_kept_when_another_file_is_opened(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("another", "one\n");
    let other = folder.file("b.txt");
    write(&other, "bee\n", 1);
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");

    show(cx, &opened, &other);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "none", "the other file is read as before");
    assert_eq!(kept(cx, &opened), 1);
    let note = opened.2.read_with(cx, |ws, _| ws.preview_can_edit_at(&other));
    assert!(note);

    show(cx, &opened, &path);
    settle(cx, opened.1);
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xone\n"));
}

#[gpui_kit::test]
fn a_text_that_was_saved_is_no_draft_when_the_file_is_put_away(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("clean", "one\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    press(cx, &opened, save_key());
    with(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
    assert_eq!(kept(cx, &opened), 0, "nothing is kept of a text that is what the file holds");
    assert_eq!(corner(cx, &opened), None);
}

#[gpui_kit::test]
fn a_kept_text_meets_a_file_that_changed_while_it_was_away_as_a_conflict(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("away", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    with(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
    write(&path, "a\nb\nc\n", 5);

    show(cx, &opened, &path);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed", "the disk is looked at again when the file comes back");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\n"));
    assert_eq!(on_disk(&path), "a\nb\nc\n");
}

#[gpui_kit::test]
fn esc_steps_back_from_the_comparison_and_then_puts_the_file_away_keeping_the_text(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("esc", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    write(&path, "a\nb\nc\n", 5);
    press(cx, &opened, save_key());
    click(cx, opened.1, "preview-edit-", "preview-edit-compare");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "compared");

    press(cx, &opened, "escape");
    assert_eq!(stage_of(cx, &opened), "changed", "the first Esc leaves the comparison");
    press(cx, &opened, "escape");
    assert_eq!(stage_of(cx, &opened), "none", "the second puts the file away");
    assert_eq!(kept(cx, &opened), 1, "and the text that waits for the person's choice is kept");
}

#[gpui_kit::test]
fn a_comparison_that_the_disk_ends_gives_the_keyboard_back_to_the_text(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("compare-over", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    write(&path, "a\nb\nc\n", 5);
    press(cx, &opened, save_key());
    click(cx, opened.1, "preview-edit-", "preview-edit-compare");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "compared");

    // Another program writes the file again while the two texts are side by side: the comparison is of a file that is not there any more, and what is typed next goes into the text.
    write(&path, "a\nb\nc\nd\n", 6);
    with(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    assert_eq!(stage_of(cx, &opened), "changed", "the person is told of the file as it is now, and the comparison is closed");
    press(cx, &opened, "y");
    assert!(field_text(cx, &opened).is_some_and(|text| text.contains('y')), "the keyboard is in the text again");
}

#[gpui_kit::test]
fn discard_lets_the_text_go_after_a_second_press_and_the_file_is_read_as_before(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("discard", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    click(cx, opened.1, "preview-edit-", "preview-edit-discard");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "editing", "the first press only asks");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\n"));
    click(cx, opened.1, "preview-edit-", "preview-edit-discard");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "none");
    assert_eq!(kept(cx, &opened), 0, "what was discarded is not kept");
    assert_eq!(on_disk(&path), "a\nb\n");
}

#[gpui_kit::test]
fn a_save_of_ones_own_does_not_come_back_as_a_conflict_with_the_frames_that_follow(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("own-save", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), "xa\nb\n");
    // The file was heard to change by the viewer: it looks at the disk, and finds what it wrote.
    for _ in 0..3 {
        super::follow_tests::later(cx, 3);
        super::follow_tests::frames(cx, &opened);
        with(cx, &opened, |ws, _, cx| {
            ws.preview_follow(true, cx);
            ws.preview_edit_look(cx);
        });
    }
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
}

#[gpui_kit::test]
fn the_harness_says_where_the_text_stands_and_which_files_have_a_text_that_was_kept(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("describe", "a\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    let said = cx.update(|cx| opened.2.read(cx).describe(cx));
    assert!(said.contains("preview edit: editing, not saved"), "{said}");
    with(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
    let said = cx.update(|cx| opened.2.read(cx).describe(cx));
    assert!(said.contains("preview unsaved:") && said.contains("a.txt"), "{said}");
}

#[gpui_kit::test]
fn what_a_script_types_goes_into_the_text_that_is_changed_and_nowhere_else(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("typed", "one\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    with(cx, &opened, |ws, window, cx| ws.type_text("hello ", window, cx));
    assert_eq!(field_text(cx, &opened).as_deref(), Some("hello one\n"), "the words are at the cursor of the text");
    assert!(dirty(cx, &opened), "a typed word is a change");
    assert_eq!(on_disk(&path), "one\n");
}
