//! The Changes panel of a window that was killed: the review comments that no prompt had taken and the message of a commit that was being written are in the files that `typed_keep` writes
//! after a pause in the typing, and the next window that shows the project has them back. A kill is stood in for by letting go of the first window with nothing told to it (the files
//! stand as they were), and the second is built over the same project and the same folder of drafts. The scene is `add_key_tests`': a folder of the test's own with real git and a Thread.

use super::add_key_tests::{Scene, frame, notes, open, press, project, scene};
use super::sent_notes_tests::write;
use super::*;
use crate::scrollsave;
use crate::workspace::typed_keep::{commit_key, read_review, review_key};
use gpui_kit::TestAppContext;

pub(super) fn root_of(cx: &mut TestAppContext, scene: &Scene) -> PathBuf {
    scene.workspace.read_with(cx, |ws, _| ws.files.tree.as_ref().expect("a project is shown").root().to_path_buf())
}

/// The pause of the typing goes by, with frames of the window that see it go: what a window is to write by itself is written.
pub(super) fn rest(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_millis(400));
        frame(cx, scene);
    }
}

pub(super) fn comments_file(state: &Path, root: &Path) -> PathBuf {
    scrollsave::draft_path(state, &review_key("", root))
}

pub(super) fn message_file(state: &Path, root: &Path) -> PathBuf {
    scrollsave::draft_path(state, &commit_key("", root))
}

/// The words of the commit box are what a person typed: a field takes them as it takes a paste.
pub(super) fn type_message(cx: &mut TestAppContext, scene: &Scene, words: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            let field = ws.files.card.ship.message.clone().expect("the box is there");
            field.update(cx, |field, cx| field.set_value(words.to_string(), window, cx));
        })
    })
    .expect("the window is open");
    frame(cx, scene);
}

pub(super) fn message_in_the_box(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.workspace.read_with(cx, |ws, cx| ws.ship_text(cx))
}

pub(super) fn said(notes: &[diff::Comment]) -> Vec<&str> {
    notes.iter().map(|note| note.said.as_str()).collect()
}

#[gpui_kit::test]
fn review_comments_that_no_prompt_took_are_back_in_the_window_that_follows_a_kill(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-window-review");
    let folder = project("typed-review");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    write(cx, &first, "changed 5", "why was this changed?");
    write(cx, &first, "line 6", "and is this meant?");
    let root = root_of(cx, &first);
    rest(cx, &first);
    assert!(comments_file(drafts.path(), &root).exists(), "the comments are in a file after the pause");
    drop(first);

    let second = scene(cx, &folder.0);
    frame(cx, &second);
    let back = notes(cx, &second);
    assert_eq!(said(&back), ["why was this changed?", "and is this meant?"], "the window that follows has what was typed");
    assert!(back.iter().all(diff::Comment::is_ready), "and none of it is marked as handed over");
    assert_eq!(second.workspace.read_with(cx, |ws, _| ws.comments_waiting()), 2, "so the question at the end of the window counts them");
}

#[gpui_kit::test]
fn a_comment_that_went_to_the_prompt_is_not_kept_and_one_written_over_after_it_is(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-window-sent");
    let folder = project("typed-sent");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    write(cx, &first, "changed 5", "first words about five");
    write(cx, &first, "line 6", "words about six");
    let root = root_of(cx, &first);
    rest(cx, &first);
    assert_eq!(read_review(drafts.path(), "", &root).map(|kept| kept.len()), Some(2), "both are in the file before they go");

    press(cx, &first, "cmd-l");
    rest(cx, &first);
    assert!(!comments_file(drafts.path(), &root).exists(), "the comments that went are not words to keep: the file is taken away");

    // The note of line 5 is written over after it went: it is ready to go again, and the one of line 6 stays as it was handed over.
    open(cx, &first);
    write(cx, &first, "changed 5", "other words about five");
    rest(cx, &first);
    drop(first);

    let second = scene(cx, &folder.0);
    frame(cx, &second);
    let back = notes(cx, &second);
    assert_eq!(said(&back), ["other words about five"], "only what no prompt has taken comes back");
    assert_eq!(back[0].sent, diff::Sent::Edited, "and it says that it was written over");
}

#[gpui_kit::test]
fn comments_that_were_taken_back_one_by_one_leave_no_file(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-window-taken-back");
    let folder = project("typed-taken-back");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    write(cx, &first, "changed 5", "words about five");
    let root = root_of(cx, &first);
    rest(cx, &first);
    assert!(comments_file(drafts.path(), &root).exists());

    // A note whose words are put down empty is taken back from its line.
    write(cx, &first, "changed 5", "");
    rest(cx, &first);
    assert!(notes(cx, &first).is_empty());
    assert!(!comments_file(drafts.path(), &root).exists(), "a review with no comment has no file");
}

#[gpui_kit::test]
fn the_yes_that_puts_the_comments_away_takes_their_file_with_them_and_it_is_not_written_again(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-window-yes");
    let folder = project("typed-yes");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    write(cx, &first, "changed 5", "words about five");
    let root = root_of(cx, &first);
    rest(cx, &first);
    assert!(comments_file(drafts.path(), &root).exists());

    let asked = first.workspace.update(cx, |ws, cx| ws.ask_before_dropping_comments(1, cx));
    assert!(!asked, "the first press asks, and the window stays");
    assert!(comments_file(drafts.path(), &root).exists(), "a question that is not answered takes nothing away");
    first.workspace.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1)));
    assert!(first.workspace.update(cx, |ws, cx| ws.ask_before_dropping_comments(1, cx)), "the same press again is the yes");
    assert!(!comments_file(drafts.path(), &root).exists(), "the comments were put away, so what was written of them goes");
    rest(cx, &first);
    assert!(!comments_file(drafts.path(), &root).exists(), "and the end that follows does not write them again");
}

#[gpui_kit::test]
fn the_message_of_a_commit_that_was_being_written_is_back_in_the_window_that_follows_a_kill(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-window-message");
    let folder = project("typed-message");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    type_message(cx, &first, "Change line five\n\nIt said changed.");
    let root = root_of(cx, &first);
    rest(cx, &first);
    assert!(message_file(drafts.path(), &root).exists(), "the message is in a file after the pause");
    drop(first);

    let second = scene(cx, &folder.0);
    open(cx, &second);
    frame(cx, &second);
    assert_eq!(message_in_the_box(cx, &second), "Change line five\n\nIt said changed.", "the box of the window that follows holds what was typed");

    // The box is emptied (what a commit that went does, or the person's own hand): the file goes with the words, and a third window starts with an empty box.
    type_message(cx, &second, "");
    rest(cx, &second);
    assert!(!message_file(drafts.path(), &root).exists());
    drop(second);
    let third = scene(cx, &folder.0);
    open(cx, &third);
    frame(cx, &third);
    assert_eq!(message_in_the_box(cx, &third), "");
}

#[gpui_kit::test]
fn the_box_that_a_commit_emptied_takes_its_file_at_once(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-window-committed");
    let folder = project("typed-committed");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    type_message(cx, &first, "Change line five");
    let root = root_of(cx, &first);
    rest(cx, &first);
    assert!(message_file(drafts.path(), &root).exists());

    // What `ship_did` does when the commit went: the box is emptied with no key, and the file follows in the same breath, so a kill right after the commit does not bring the message back.
    cx.update_window(first.handle, |_, window, cx| {
        first.workspace.update(cx, |ws, cx| {
            let field = ws.files.card.ship.message.clone().expect("the box is there");
            field.update(cx, |field, cx| field.set_value("", window, cx));
            ws.typed_commit_changed(&root, cx);
        })
    })
    .expect("the window is open");
    assert!(!message_file(drafts.path(), &root).exists());
}

#[gpui_kit::test]
fn the_words_of_a_box_that_is_given_to_another_project_are_in_their_file_before_the_switch_is_over(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-window-switch");
    let folder = project("typed-switch-one");
    let other = project("typed-switch-two");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    type_message(cx, &first, "Words for the first project");
    let root = root_of(cx, &first);

    // The panel goes to the other project and the box is given the words of that one, with no pause that the words of the first could be written in.
    first.workspace.update(cx, |ws, _| ws.files.tree = Some(files::Tree::far(other.0.clone())));
    frame(cx, &first);
    assert_eq!(message_in_the_box(cx, &first), "", "the box is the other project's now");
    assert_eq!(std::fs::read_to_string(message_file(drafts.path(), &root)).ok().as_deref(), Some("Words for the first project"), "and what was in it is in its file");
}
