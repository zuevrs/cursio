//! The Changes panel of a window that is closed. What is typed in it is written after a pause in the typing (`typed_keep`), and the pause is a task of the window's workspace, which goes with the
//! window: the words of the last moments are written by the close itself (`Workspace::keep_drafts`, the one call that a close makes), and a box that was emptied takes the file of its older words
//! with it, so that the next window does not bring them back. Words that are written already, a window that nothing was typed in, and the project that is not shown are left as they stand. A
//! close is stood in for by that call, and then by letting go of the window: what the files hold is what the next window finds. The scene is `add_key_tests`': a folder of the test's own with real
//! git and a Thread. The pause is not over where a test does not say so (`rest`): a frame does not move the clock that the pause runs by.

use super::add_key_tests::{Scene, frame, notes, open, project, scene};
use super::sent_notes_tests::write;
use super::typed_keep_tests::{comments_file, message_file, message_in_the_box, rest, root_of, said, type_message};
use super::unsaid_kept_tests::typed_in_the_place;
use super::*;
use crate::scrollsave;
use crate::workspace::typed_keep::{commit_key, unsaid_key};
use gpui_kit::TestAppContext;

/// What a window does when it is closed, as far as the words of its panel go.
fn close_hook(cx: &mut TestAppContext, scene: &Scene) {
    scene.workspace.update(cx, |ws, cx| ws.keep_drafts(cx));
}

fn read(file: &Path) -> Option<String> {
    std::fs::read_to_string(file).ok()
}

#[gpui_kit::test]
fn a_message_typed_in_the_last_moments_is_written_by_the_close_and_is_back_in_the_next_window(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-message");
    let folder = project("typed-close-message");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    let root = root_of(cx, &first);
    type_message(cx, &first, "Fix the");
    type_message(cx, &first, "Fix the first line\n\nIt was one too many.");
    assert!(!message_file(drafts.path(), &root).exists(), "the pause in the typing is not over: nothing is written while it runs");

    close_hook(cx, &first);
    assert_eq!(read(&message_file(drafts.path(), &root)).as_deref(), Some("Fix the first line\n\nIt was one too many."), "what the close writes is the last of the typing");
    drop(first);

    let second = scene(cx, &folder.0);
    open(cx, &second);
    frame(cx, &second);
    assert_eq!(message_in_the_box(cx, &second), "Fix the first line\n\nIt was one too many.", "the next window has what was typed");
}

#[gpui_kit::test]
fn words_typed_after_a_pause_wrote_the_first_ones_are_written_over_them_by_the_close(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-over");
    let folder = project("typed-close-over");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    let root = root_of(cx, &first);
    type_message(cx, &first, "Fix the first line");
    rest(cx, &first);
    assert_eq!(read(&message_file(drafts.path(), &root)).as_deref(), Some("Fix the first line"), "the pause wrote the first words");

    type_message(cx, &first, "Fix the first line\n\nAnd the line after it.");
    assert_eq!(read(&message_file(drafts.path(), &root)).as_deref(), Some("Fix the first line"), "the later words wait for their pause");
    close_hook(cx, &first);
    assert_eq!(read(&message_file(drafts.path(), &root)).as_deref(), Some("Fix the first line\n\nAnd the line after it."));
}

#[gpui_kit::test]
fn a_box_that_was_emptied_before_its_pause_was_over_leaves_no_older_words_for_the_next_window(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-emptied");
    let folder = project("typed-close-emptied");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    let root = root_of(cx, &first);
    type_message(cx, &first, "An older message");
    rest(cx, &first);
    assert!(message_file(drafts.path(), &root).exists());

    type_message(cx, &first, "");
    assert!(message_file(drafts.path(), &root).exists(), "the pause of the emptying is not over, so the file still has the older words");
    close_hook(cx, &first);
    assert!(!message_file(drafts.path(), &root).exists(), "the close takes them away with the box that was emptied");
    drop(first);

    let second = scene(cx, &folder.0);
    open(cx, &second);
    frame(cx, &second);
    assert_eq!(message_in_the_box(cx, &second), "", "so the box of the next window is empty");
}

#[gpui_kit::test]
fn a_close_that_has_nothing_new_to_write_leaves_the_files_as_they_stand(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-nothing-new");
    let folder = project("typed-close-nothing-new");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    let root = root_of(cx, &first);
    type_message(cx, &first, "Written by the pause");
    rest(cx, &first);
    assert_eq!(read(&message_file(drafts.path(), &root)).as_deref(), Some("Written by the pause"));

    // What stands on the disk now is not for a window that typed nothing since to write over.
    scrollsave::write_draft_in(drafts.path(), &[commit_key("", &root)], "Words that came after").unwrap();
    close_hook(cx, &first);
    close_hook(cx, &first);
    assert_eq!(read(&message_file(drafts.path(), &root)).as_deref(), Some("Words that came after"));
}

#[gpui_kit::test]
fn a_close_of_a_window_that_nothing_was_typed_in_writes_no_file(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-untouched");
    let folder = project("typed-close-untouched");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    frame(cx, &first);
    let root = root_of(cx, &first);
    close_hook(cx, &first);
    for file in [message_file(drafts.path(), &root), comments_file(drafts.path(), &root), scrollsave::draft_path(drafts.path(), &unsaid_key("", &root))] {
        assert!(!file.exists(), "{} was made for a panel that nothing was typed in", file.display());
    }
}

#[gpui_kit::test]
fn a_pause_that_runs_after_the_close_does_not_bring_older_words_back(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-late");
    let folder = project("typed-close-late");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    let root = root_of(cx, &first);
    type_message(cx, &first, "First words");
    rest(cx, &first);
    type_message(cx, &first, "Second words");
    close_hook(cx, &first);
    assert_eq!(read(&message_file(drafts.path(), &root)).as_deref(), Some("Second words"));

    // The window goes on (the close was not let through, or the app is not over): what `ship_did` does when the commit went empties the box, and the file follows in the same breath. The pause that
    // began with the second words runs after that.
    cx.update_window(first.handle, |_, window, cx| {
        first.workspace.update(cx, |ws, cx| {
            let field = ws.files.card.ship.message.clone().expect("the box is there");
            field.update(cx, |field, cx| field.set_value("", window, cx));
            ws.typed_commit_changed(&root, cx);
        })
    })
    .expect("the window is open");
    assert!(!message_file(drafts.path(), &root).exists());
    rest(cx, &first);
    assert!(!message_file(drafts.path(), &root).exists(), "a pause that waited before the emptying writes what the box holds now, which is none");

    type_message(cx, &first, "Third words");
    rest(cx, &first);
    assert_eq!(read(&message_file(drafts.path(), &root)).as_deref(), Some("Third words"), "and words typed after it are written as any are");
}

#[gpui_kit::test]
fn the_close_writes_the_words_of_the_project_that_is_shown_and_keeps_those_of_the_one_put_away(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-two");
    let one = project("typed-close-one");
    let other = project("typed-close-other");
    let first = scene(cx, &one.0);
    open(cx, &first);
    let root = root_of(cx, &first);
    type_message(cx, &first, "Words for the first project");

    // The panel goes to the other project: the words that were in the box are in their file before the box is given another's.
    first.workspace.update(cx, |ws, _| ws.files.tree = Some(files::Tree::far(other.0.clone())));
    frame(cx, &first);
    let other_root = root_of(cx, &first);
    assert_ne!(root, other_root, "the panel shows the other project");
    type_message(cx, &first, "Words for the other project");
    close_hook(cx, &first);

    assert_eq!(read(&message_file(drafts.path(), &other_root)).as_deref(), Some("Words for the other project"), "the project that is shown has what is in the box");
    assert_eq!(read(&message_file(drafts.path(), &root)).as_deref(), Some("Words for the first project"), "the one that was put away has its own words, and the close did not write the other's over them");
}

#[gpui_kit::test]
fn comments_put_down_in_the_last_moments_are_written_by_the_close(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-comments");
    let folder = project("typed-close-comments");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    write(cx, &first, "changed 5", "why was this changed?");
    let root = root_of(cx, &first);
    assert!(!comments_file(drafts.path(), &root).exists(), "the pause in the typing is not over");
    close_hook(cx, &first);
    assert!(comments_file(drafts.path(), &root).exists(), "the close wrote the comments");
    drop(first);

    let second = scene(cx, &folder.0);
    frame(cx, &second);
    let back = notes(cx, &second);
    assert_eq!(said(&back), ["why was this changed?"], "the next window has the comment");
}

#[gpui_kit::test]
fn comments_taken_back_before_the_pause_was_over_leave_no_file_after_the_close(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-taken-back");
    let folder = project("typed-close-taken-back");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    write(cx, &first, "changed 5", "words about five");
    let root = root_of(cx, &first);
    rest(cx, &first);
    assert!(comments_file(drafts.path(), &root).exists());

    write(cx, &first, "changed 5", "");
    assert!(comments_file(drafts.path(), &root).exists(), "the pause of the taking back is not over");
    close_hook(cx, &first);
    assert!(!comments_file(drafts.path(), &root).exists(), "a review with no comment has no file");
}

#[gpui_kit::test]
fn words_typed_for_a_line_and_not_put_down_are_written_by_the_close(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-close-unsaid");
    let folder = project("typed-close-unsaid");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    typed_in_the_place(cx, &first, "changed 5", Some("a comment that nobody put down"));
    let root = root_of(cx, &first);
    let file = scrollsave::draft_path(drafts.path(), &unsaid_key("", &root));
    assert!(!file.exists(), "the pause in the typing is not over");
    close_hook(cx, &first);
    assert!(file.exists(), "the close wrote the words");
    drop(first);

    let second = scene(cx, &folder.0);
    frame(cx, &second);
    open(cx, &second);
    assert_eq!(typed_in_the_place(cx, &second, "changed 5", None), "a comment that nobody put down", "under its own line they are back");
}
