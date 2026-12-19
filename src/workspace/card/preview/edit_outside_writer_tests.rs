//! The text of a file that is being changed (`edit.rs`) when another program writes the file again while the person is still deciding what to do about the first time, and when the file is put
//! away and comes back, or goes away and comes back. In a window of GPUI's test platform over a folder of the test's own: the writer is the test itself, writing ordinary files, and the window
//! is told of each write as the viewer tells it (`preview_edit_look`). What is held here is that the text, its selection and its place are where the person left them whatever the disk does, that
//! what the person is shown of the disk is the disk as it is NOW and not as it was when the first comparison was made, and that nothing the person chose on a view of the disk that is out of date
//! is written over bytes that came after it. Nothing here reaches a network or a file of a person's.

use super::at_revision_tests::{Opened, open, settle, with};
use super::edit::{Apart, Compare, Stage};
use super::follow_tests::{Folder, frames, later, show, write};
use super::moved_tests::{at, git_says_moved, keep_the_tree};
use super::*;
use crate::workspace::popover_kit::click;
use gpui_kit::TestAppContext;
use std::fs;
use std::ops::Range;

/// The key that saves: Command-S on a Mac, Control-S where Control is the key of the commands.
pub(super) fn save_key() -> &'static str {
    if cfg!(target_os = "macos") { "cmd-s" } else { "ctrl-s" }
}

/// A folder of the test's own with one file of this text, and the file.
pub(super) fn folder_with(name: &str, text: &str) -> (Folder, PathBuf) {
    let folder = Folder::new(name);
    let path = folder.file("a.txt");
    write(&path, text, 1);
    (folder, path)
}

/// A window over the folder with the file open in the panel.
pub(super) fn opened_on(cx: &mut TestAppContext, folder: &Folder, path: &Path) -> Opened {
    let opened = open(cx, &folder.0, &[]);
    show(cx, &opened, path);
    settle(cx, opened.1);
    opened
}

/// `Edit here`, and the read that it asks for.
pub(super) fn begin(cx: &mut TestAppContext, opened: &Opened) {
    with(cx, opened, |ws, window, cx| ws.preview_edit_here(window, cx));
}

pub(super) fn press(cx: &mut TestAppContext, opened: &Opened, keys: &str) {
    cx.simulate_keystrokes(opened.1, keys);
    settle(cx, opened.1);
}

/// A call on the window's state with no time going by after it, so that what it sets going has not run when it returns.
pub(super) fn ask(cx: &mut TestAppContext, opened: &Opened, act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| act(ws, window, cx))).expect("the window is open");
}

/// Where the text of the file in front stands, by the words of the harness.
pub(super) fn stage_of(cx: &mut TestAppContext, opened: &Opened) -> &'static str {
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
pub(super) fn field_text(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    opened.2.read_with(cx, |ws, cx| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| edit.field.read(cx).value().to_string()))
}

pub(super) fn dirty(cx: &mut TestAppContext, opened: &Opened) -> bool {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).is_some_and(|edit| edit.dirty))
}

/// What the foot says of the last act.
#[cfg(unix)]
fn foot_note(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    opened.2.read_with(cx, |ws, _| {
        ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).and_then(|edit| edit.foot_words()).map(|(words, _)| words)
    })
}

/// The text that the disk had when the person was last told that it was not what the text was made from: what a comparison, `Overwrite` and `Reload` work from.
pub(super) fn theirs_text(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    opened.2.read_with(cx, |ws, _| match ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| &edit.stage) {
        Some(Stage::Apart(Apart::Changed { theirs: Some(theirs), .. })) => Some(theirs.text.clone()),
        _ => None,
    })
}

/// A selection that the person made in the field.
pub(super) fn select(cx: &mut TestAppContext, opened: &Opened, range: Range<usize>) {
    let field = opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| edit.field.clone())).expect("a text is being changed");
    cx.update(|cx| field.update(cx, |field, cx| field.set_selected_range(range, cx)));
}

pub(super) fn selection(cx: &mut TestAppContext, opened: &Opened) -> Option<Range<usize>> {
    opened.2.read_with(cx, |ws, cx| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| edit.field.read(cx).selected_range()))
}

fn kept(cx: &mut TestAppContext, opened: &Opened) -> usize {
    opened.2.read_with(cx, |ws, _| ws.files.card.drafts.paths().count())
}

pub(super) fn on_disk(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

/// What stood in the file when the person began, what the first program wrote, and what the second wrote after it.
pub(super) const BEGAN: &str = "a\nb\nc\nd\ne\n";
pub(super) const FIRST: &str = "a\nb\nc\nd\ne\nf\n";
pub(super) const SECOND: &str = "a\nb\nc\nd\ne\nf\ng\n";

/// The person has typed before the first line; another program has written the file, and a save was refused: the bar is up, with the text kept.
fn first_conflict(cx: &mut TestAppContext, name: &str) -> (Folder, PathBuf, Opened) {
    let (folder, path) = folder_with(name, BEGAN);
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    write(&path, FIRST, 5);
    press(cx, &opened, save_key());
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(FIRST));
    (folder, path, opened)
}

/// `Compare` pressed, and the comparison that it works out come.
pub(super) fn compared(cx: &mut TestAppContext, opened: &Opened) {
    click(cx, opened.1, "preview-edit-", "preview-edit-compare");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, opened), "compared");
}

#[gpui_kit::test]
fn a_second_write_while_the_bar_is_up_is_the_file_that_the_comparison_is_made_from(cx: &mut TestAppContext) {
    let (_folder, path, opened) = first_conflict(cx, "ow-bar-second");
    // The person goes on typing under the bar, and selects something.
    press(cx, &opened, "y");
    select(cx, &opened, 2..4);
    let typed = field_text(cx, &opened);
    assert_eq!(typed.as_deref(), Some("xya\nb\nc\nd\ne\n"));

    write(&path, SECOND, 6);
    with(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND), "the bar is about the file as it is now");
    assert_eq!(field_text(cx, &opened), typed, "what was typed under the bar is where it was");
    assert_eq!(selection(cx, &opened), Some(2..4), "and so is the selection");
    assert!(dirty(cx, &opened));
    assert_eq!(on_disk(&path), SECOND, "nothing is written by a look");

    compared(cx, &opened);
    click(cx, opened.1, "preview-edit-", "preview-edit-carry");
    settle(cx, opened.1);
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xya\nb\nc\nd\ne\nf\ng\n"), "the person's change is on the file that both programs wrote");
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), "xya\nb\nc\nd\ne\nf\ng\n");
    assert_eq!(stage_of(cx, &opened), "editing");
}

#[gpui_kit::test]
fn a_second_write_while_the_comparison_is_being_worked_out_is_not_lost_when_it_is_done(cx: &mut TestAppContext) {
    let (_folder, path, opened) = first_conflict(cx, "ow-working-second");
    ask(cx, &opened, |ws, window, cx| ws.preview_edit_compare(window, cx));
    assert_eq!(stage_of(cx, &opened), "comparing");
    // The other program writes again, and the window looks at the disk as it does at every change that it hears of, while the comparison is still being worked out.
    write(&path, SECOND, 6);
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    // What was set going is let run with no time going by and no frame drawn: the viewer's own look at the file, which a frame may bring, is not what is held here.
    cx.run_until_parked();
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND), "the person is not left with a comparison with a file that is not there any more");
    assert_ne!(stage_of(cx, &opened), "compared", "the comparison that was made of the first write is not the one that stands");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\n"));
    assert_eq!(on_disk(&path), SECOND);
}

#[gpui_kit::test]
fn a_second_write_that_the_window_was_looking_at_when_compare_was_pressed_is_not_lost(cx: &mut TestAppContext) {
    let (_folder, path, opened) = first_conflict(cx, "ow-look-compare");
    write(&path, SECOND, 6);
    // The look at the disk is out, and `Compare` is pressed before it has come back.
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    ask(cx, &opened, |ws, window, cx| ws.preview_edit_compare(window, cx));
    cx.run_until_parked();
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND), "what the look was to say is said: the disk is the second write");
    assert_eq!(on_disk(&path), SECOND);
}

#[gpui_kit::test]
fn a_second_write_that_the_window_was_looking_at_when_back_was_pressed_is_not_lost(cx: &mut TestAppContext) {
    let (_folder, path, opened) = first_conflict(cx, "ow-look-back");
    compared(cx, &opened);
    write(&path, SECOND, 6);
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    ask(cx, &opened, |ws, window, cx| ws.preview_edit_back(window, cx));
    cx.run_until_parked();
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND), "the bar that comes back is about the file as it is now");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\n"));
}

#[gpui_kit::test]
fn a_second_write_that_the_window_was_looking_at_when_carry_was_pressed_is_told_to_the_person_after_it(cx: &mut TestAppContext) {
    let (_folder, path, opened) = first_conflict(cx, "ow-look-carry");
    compared(cx, &opened);
    write(&path, SECOND, 6);
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    ask(cx, &opened, |ws, window, cx| ws.preview_edit_carry(window, cx));
    cx.run_until_parked();
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\nf\n"), "the text is the person's change on the file that they were shown");
    assert_eq!(stage_of(cx, &opened), "changed", "and the person is told that the file is not that file now");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND));
    assert_eq!(on_disk(&path), SECOND);
}

#[gpui_kit::test]
fn a_second_write_that_the_window_was_looking_at_when_reload_was_pressed_is_taken_after_it(cx: &mut TestAppContext) {
    let (_folder, path, opened) = first_conflict(cx, "ow-look-reload");
    write(&path, SECOND, 6);
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    // The first press only asks; the second lets the person's text go for the file as the window knows it, which is not the file now.
    ask(cx, &opened, |ws, window, cx| ws.preview_edit_reload(window, cx));
    ask(cx, &opened, |ws, window, cx| ws.preview_edit_reload(window, cx));
    cx.run_until_parked();
    assert_eq!(field_text(cx, &opened).as_deref(), Some(SECOND), "the text is the file as it is on the disk now");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
    assert_eq!(on_disk(&path), SECOND);
}

#[gpui_kit::test]
fn a_carry_that_was_chosen_on_the_first_write_never_reaches_the_disk_over_the_second(cx: &mut TestAppContext) {
    let (_folder, path, opened) = first_conflict(cx, "ow-stale-carry");
    compared(cx, &opened);
    // The second write comes after the comparison was made, and the window has not looked at it when `Carry` is pressed.
    write(&path, SECOND, 6);
    click(cx, opened.1, "preview-edit-", "preview-edit-carry");
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), SECOND, "a carry writes nothing");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\nf\n"), "the text is the person's change on the file that they were shown");

    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), SECOND, "the save finds that the disk is not what the text stands on, and writes nothing");
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND));
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\nf\n"), "and the text is where it was");
    assert!(dirty(cx, &opened));
}

#[gpui_kit::test]
fn an_overwrite_that_was_chosen_on_the_first_write_does_not_write_over_the_second_and_a_new_choice_does(cx: &mut TestAppContext) {
    let (_folder, path, opened) = first_conflict(cx, "ow-stale-overwrite");
    compared(cx, &opened);
    click(cx, opened.1, "preview-edit-", "preview-edit-back");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed");

    write(&path, SECOND, 6);
    click(cx, opened.1, "preview-edit-", "preview-edit-overwrite");
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), SECOND, "the bytes that came after what the person was shown are not written over");
    assert_eq!(stage_of(cx, &opened), "changed", "the person is shown the file as it is now");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND));
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\n"));
    assert!(dirty(cx, &opened));

    click(cx, opened.1, "preview-edit-", "preview-edit-overwrite");
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), "xa\nb\nc\nd\ne\n", "the choice that was made on the file as it is now is the one that is kept");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_write_that_the_system_refused_keeps_the_text_and_the_retry_does_not_write_over_what_came_after(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let (_folder, path, opened) = first_conflict(cx, "ow-refused-retry");
    // The other program made the file read-only, and the person chooses `Overwrite`.
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
    click(cx, opened.1, "preview-edit-", "preview-edit-overwrite");
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), FIRST, "the write was refused: nothing is written");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert_eq!(foot_note(cx, &opened), Some(crate::quick_edit::Refusal::ReadOnly.words()), "the foot says why");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\n"), "the text is kept");
    assert!(dirty(cx, &opened));

    // The file can be written again, and the other program has written it once more before the person tries again.
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    write(&path, SECOND, 6);
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), SECOND, "the retry is checked against the disk as it is, and the newer bytes stay");
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND));
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\n"));
}

#[gpui_kit::test]
fn a_write_again_that_was_chosen_while_the_file_was_gone_does_not_write_over_a_file_that_came_back(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("ow-again-stale", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    fs::remove_file(&path).unwrap();
    with(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    assert_eq!(stage_of(cx, &opened), "gone");

    // Another program makes the file again, with words of its own, and the button is pressed before the window has looked.
    write(&path, "theirs\n", 8);
    click(cx, opened.1, "preview-edit-", "preview-edit-again");
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), "theirs\n", "the file that is there now is not written over");
    assert_eq!(stage_of(cx, &opened), "changed", "the person is shown what is there now");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some("theirs\n"));
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\n"), "and the text is kept");
}

#[gpui_kit::test]
fn a_comparison_that_was_open_when_the_file_was_put_away_has_the_keys_when_it_comes_back(cx: &mut TestAppContext) {
    let (folder, path, opened) = first_conflict(cx, "ow-away-compared");
    compared(cx, &opened);
    let other = folder.file("b.txt");
    write(&other, "bee\n", 1);

    show(cx, &opened, &other);
    settle(cx, opened.1);
    assert_eq!(kept(cx, &opened), 1, "the text that waits for the person's choice is kept");
    show(cx, &opened, &path);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "compared", "the disk is what it was: the comparison is where it was");
    press(cx, &opened, "escape");
    assert_eq!(stage_of(cx, &opened), "changed", "the first Esc leaves the comparison, as it does for one that was never put away");
    press(cx, &opened, "y");
    assert!(field_text(cx, &opened).is_some_and(|text| text.contains('y')), "and the keyboard is in the text");
}

#[gpui_kit::test]
fn a_comparison_that_was_open_when_the_file_was_put_away_meets_a_write_that_came_while_it_was_away(cx: &mut TestAppContext) {
    let (folder, path, opened) = first_conflict(cx, "ow-away-written");
    compared(cx, &opened);
    let other = folder.file("b.txt");
    write(&other, "bee\n", 1);
    show(cx, &opened, &other);
    settle(cx, opened.1);

    write(&path, SECOND, 6);
    show(cx, &opened, &path);
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed", "the comparison was of a file that is not there any more");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND));
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\n"));
    press(cx, &opened, "y");
    assert!(field_text(cx, &opened).is_some_and(|text| text.contains('y')), "the keyboard is in the text");
}

#[gpui_kit::test]
fn a_bar_that_was_up_when_the_file_was_put_away_comes_back_with_the_text_and_the_selection_and_the_newest_disk(cx: &mut TestAppContext) {
    let (_folder, path, opened) = first_conflict(cx, "ow-away-bar");
    select(cx, &opened, 2..4);
    with(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
    assert_eq!(stage_of(cx, &opened), "none");
    assert_eq!(kept(cx, &opened), 1);

    write(&path, SECOND, 6);
    show(cx, &opened, &path);
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(SECOND), "the bar is about the file as it is now");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\nc\nd\ne\n"));
    assert_eq!(selection(cx, &opened), Some(2..4));
    assert_eq!(on_disk(&path), SECOND);
}

#[gpui_kit::test]
fn a_file_that_goes_away_and_comes_back_is_the_same_file_and_the_text_is_where_it_was(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("ow-gone-back", "one\ntwo\nthree\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    select(cx, &opened, 2..5);

    let aside = folder.file("aside.txt");
    fs::rename(&path, &aside).unwrap();
    with(cx, &opened, |ws, _, cx| ws.preview_follow(true, cx));
    assert_eq!(stage_of(cx, &opened), "gone");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xone\ntwo\nthree\n"), "the text is kept while the file is not there");
    assert_eq!(selection(cx, &opened), Some(2..5));

    fs::rename(&aside, &path).unwrap();
    with(cx, &opened, |ws, _, cx| ws.preview_follow(true, cx));
    assert_eq!(stage_of(cx, &opened), "editing", "the very file is back: there is nothing to choose");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xone\ntwo\nthree\n"));
    assert_eq!(selection(cx, &opened), Some(2..5));
    assert!(dirty(cx, &opened));
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), "xone\ntwo\nthree\n");
}

#[gpui_kit::test]
fn a_file_that_goes_away_and_comes_back_with_other_words_is_a_conflict_and_the_text_is_kept(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("ow-gone-other", "one\ntwo\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    select(cx, &opened, 1..3);

    fs::remove_file(&path).unwrap();
    with(cx, &opened, |ws, _, cx| ws.preview_follow(true, cx));
    assert_eq!(stage_of(cx, &opened), "gone");
    write(&path, "one\ntwo\nthree\n", 7);
    with(cx, &opened, |ws, _, cx| ws.preview_follow(true, cx));
    assert_eq!(stage_of(cx, &opened), "changed", "a file that is there is not the one that the text was made from");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some("one\ntwo\nthree\n"));
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xone\ntwo\n"));
    assert_eq!(selection(cx, &opened), Some(1..3));
    assert_eq!(on_disk(&path), "one\ntwo\nthree\n");
}

#[gpui_kit::test]
fn a_file_that_is_moved_while_its_text_is_changed_is_followed_with_the_text_the_selection_and_the_save(cx: &mut TestAppContext) {
    let folder = Folder::new("ow-moved");
    let path = folder.file("a.txt");
    write(&path, "one\ntwo\nthree\n", 1);
    let opened = super::follow_tests::open(cx, &folder.0);
    keep_the_tree(cx, &opened);
    show(cx, &opened, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    select(cx, &opened, 2..5);

    let new = folder.file("new/b.txt");
    fs::create_dir_all(new.parent().unwrap()).unwrap();
    fs::rename(&path, &new).unwrap();
    git_says_moved(cx, &opened, "a.txt", "new/", files::Mark::Untracked);
    later(cx, 3);
    frames(cx, &opened);
    settle(cx, opened.1);
    assert_eq!(at(cx, &opened), Some((new.clone(), "new/b.txt".to_string())), "the viewer went with the file");
    assert_eq!(stage_of(cx, &opened), "editing", "it is the same file under another name: nothing to choose");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xone\ntwo\nthree\n"));
    assert_eq!(selection(cx, &opened), Some(2..5));
    assert!(dirty(cx, &opened));

    press(cx, &opened, save_key());
    assert_eq!(on_disk(&new), "xone\ntwo\nthree\n", "the save is to the new name");
    assert!(!path.exists(), "and the old name is not made again");
}

#[gpui_kit::test]
fn a_text_that_was_kept_for_a_file_that_was_renamed_while_it_was_away_is_written_again_when_asked(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("ow-renamed-away", "a\nb\n");
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    select(cx, &opened, 1..3);
    with(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
    assert_eq!(kept(cx, &opened), 1);

    let new = folder.file("renamed.txt");
    fs::rename(&path, &new).unwrap();
    show(cx, &opened, &path);
    settle(cx, opened.1);
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, &opened), "gone", "the file that was kept for is not at that name now");
    assert_eq!(field_text(cx, &opened).as_deref(), Some("xa\nb\n"), "the text came back");
    assert_eq!(selection(cx, &opened), Some(1..3), "with its selection");

    click(cx, opened.1, "preview-edit-", "preview-edit-again");
    settle(cx, opened.1);
    assert_eq!(on_disk(&path), "xa\nb\n", "the text is written where the person had it");
    assert_eq!(on_disk(&new), "a\nb\n", "and the file that was renamed is not touched");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
}
